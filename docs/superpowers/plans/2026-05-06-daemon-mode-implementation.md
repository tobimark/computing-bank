# Daemon Mode Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 实现守护进程模式，让 CLI 命令（infer、stop 等）通过 gRPC 与长期运行的 Daemon 进程通信。

**Architecture:** Daemon 进程启动 gRPC Server (:38427) 监听本地连接，接收 CLI 命令。远程通信通过 gRPC Client 连接外部服务器。ModelRunner 管理本地 llama-cli 推理。

**Tech Stack:** Rust, tonic (gRPC), tokio, clap

---

## File Structure

| 文件 | 操作 | 职责 |
|------|------|------|
| `src/daemon.rs` | Create | 守护进程生命周期管理 |
| `src/commands/start.rs` | Modify | 启动守护进程 |
| `src/commands/stop.rs` | Modify | 通过 gRPC 停止守护进程 |
| `src/commands/infer.rs` | Modify | 通过 gRPC 发送 prompt |
| `src/grpc/server.rs` | Modify | 实现 gRPC Server 处理 Chat |
| `src/grpc/remote_client.rs` | Create | 连接远程 gRPC 服务 |
| `src/config.rs` | Modify | 添加 remote_grpc 配置 |
| `config.toml` | Modify | 更新配置 |

---

## Task 1: 扩展 Proto 定义

**Files:**
- Modify: `src/grpc/proto/llama.proto:1-19`
- Modify: `src/grpc/proto/mod.rs` (regenerate)

- [ ] **Step 1: 更新 proto 添加 Shutdown 方法**

```protobuf
syntax = "proto3";

package llama;

service LlamaService {
  // CLI 端：接收问题并返回回答
  rpc Chat(Question) returns (Answer);
  // 关闭守护进程
  rpc Shutdown(Empty) returns (Empty);
}

message Question {
  string id = 1;
  string prompt = 2;
}

message Answer {
  string id = 1;
  string content = 2;
  bool done = 3;
}

message Empty {}
```

- [ ] **Step 2: 重新编译 proto**

Run: `cd llama-cli-manager && cargo build --release`
Expected: 生成 `src/grpc/proto/llama.rs` 更新

---

## Task 2: 添加 remote_grpc 配置

**Files:**
- Modify: `src/config.rs:44-76`
- Modify: `config.toml`

- [ ] **Step 1: 在 config.rs 中添加 RemoteGrpcConfig**

在 `RemoteConfig` 后添加：

```rust
#[derive(Debug, Deserialize, Clone)]
pub struct RemoteGrpcConfig {
    pub address: String,
    #[serde(default = "default_poll_interval")]
    pub poll_interval_ms: u64,
}

fn default_poll_interval() -> u64 { 1000 }
```

在 `Config` 结构体中添加：

```rust
pub remote_grpc: RemoteGrpcConfig,
```

- [ ] **Step 2: 更新 config.toml**

```toml
[remote_grpc]
address = "localhost:50051"
poll_interval_ms = 1000
```

注意：移除旧的 `[remote]` section 或保留（根据后续 Task 4 决定）。

---

## Task 3: 创建 gRPC Server 实现

**Files:**
- Modify: `src/grpc/server.rs:1-51`

- [ ] **Step 1: 实现 Shutdown 方法**

```rust
use crate::grpc::proto::llama::{
    llama_service_server::LlamaService,
    Answer, Empty, Question,
};
use tonic::{Request, Response, Status};

pub struct LlamaServer {
    shutdown_tx: tokio::sync::oneshot::Sender<()>,
}

impl LlamaServer {
    pub fn new(shutdown_tx: tokio::sync::oneshot::Sender<()>) -> Self {
        Self { shutdown_tx }
    }
}

#[tonic::async_trait]
impl LlamaService for LlamaServer {
    async fn chat(
        &self,
        request: Request<Question>,
    ) -> Result<Response<Answer>, Status> {
        let question = request.into_inner();
        // TODO: 调用 ModelRunner 处理
        Ok(Response::new(Answer {
            id: question.id,
            content: "".to_string(),
            done: true,
        }))
    }

    async fn shutdown(
        &self,
        _request: Request<Empty>,
    ) -> Result<Response<Empty>, Status> {
        let _ = self.shutdown_tx.send(());
        Ok(Response::new(Empty {}))
    }
}
```

- [ ] **Step 2: 更新 gRPC server 启动逻辑，传入 shutdown_tx**

---

## Task 4: 创建 daemon.rs 管理生命周期

**Files:**
- Create: `src/daemon.rs:1-80`

- [ ] **Step 1: 创建 daemon.rs**

```rust
use crate::config::Config;
use crate::grpc::proto::llama::llama_service_server::LlamaServiceServer;
use crate::grpc::remote_client::RemoteGrpcClient;
use crate::grpc::server::LlamaServer;
use crate::model::runner::ModelRunner;
use std::sync::Arc;
use tokio::sync::oneshot;
use tonic::transport::Server;

pub struct Daemon {
    config: Config,
    runner: Arc<ModelRunner>,
    shutdown_tx: Option<oneshot::Sender<()>>,
}

impl Daemon {
    pub fn new(config: Config, runner: Arc<ModelRunner>) -> Self {
        Self {
            config,
            runner,
            shutdown_tx: None,
        }
    }

    pub async fn run(&mut self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let (shutdown_tx, shutdown_rx) = oneshot::channel();
        self.shutdown_tx = Some(shutdown_tx);

        let addr = format!(
            "{}:{}",
            self.config.grpc.host,
            self.config.grpc.port
        ).parse()?;

        let llama_server = LlamaServer::new(shutdown_tx);
        let svc = LlamaServiceServer::new(llama_server);

        let handle = tokio::spawn(async move {
            Server::builder()
                .add_service(svc)
                .serve(addr)
                .await
        });

        // 等待 shutdown 信号
        let _ = shutdown_rx.await;
        let _ = handle.await;

        Ok(())
    }

    pub fn shutdown(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
    }
}
```

---

## Task 5: 修改 start 命令启动守护进程

**Files:**
- Modify: `src/commands/start.rs:1-39`

- [ ] **Step 1: 重写 start 命令**

```rust
use crate::config::Config;
use crate::daemon::Daemon;
use crate::model::runner::ModelRunner;
use std::sync::Arc;

pub async fn run(model: Option<&str>) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let config = Config::load()?;

    let model_name = model
        .map(String::from)
        .unwrap_or_else(|| config.model.default_model.clone());

    if model_name.is_empty() {
        return Err("No model specified and no default model configured".into());
    }

    tracing::info!("Starting Llama CLI Manager with model: {}", model_name);

    let runner = Arc::new(ModelRunner::new(config.clone()));
    runner.start(&model_name).await?;

    let mut daemon = Daemon::new(config, runner);
    daemon.run().await?;

    Ok(())
}
```

---

## Task 6: 修改 infer 命令使用 gRPC 客户端

**Files:**
- Modify: `src/commands/infer.rs:1-25`
- Create: `src/grpc/client.rs` (本地 gRPC 客户端)

- [ ] **Step 1: 创建本地 gRPC 客户端**

```rust
use crate::config::Config;
use crate::grpc::proto::llama::{llama_service_client::LlamaServiceClient, Question};
use tonic::transport::Channel;

pub struct LocalClient {
    client: LlamaServiceClient<Channel>,
}

impl LocalClient {
    pub async fn connect(addr: &str) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let client = LlamaServiceClient::connect(addr).await?;
        Ok(Self { client })
    }

    pub async fn chat(&mut self, prompt: &str) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
        let request = Question {
            id: "cli".to_string(),
            prompt: prompt.to_string(),
        };
        let response = self.client.chat(request).await?;
        Ok(response.into_inner().content)
    }

    pub async fn shutdown(&mut self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        use crate::grpc::proto::llama::Empty;
        self.client.shutdown(Empty {}).await?;
        Ok(())
    }
}
```

- [ ] **Step 2: 修改 infer 命令**

```rust
use crate::commands::grpc_client::LocalClient;
use crate::config::Config;

pub async fn run(prompt: &str) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let config = Config::load()?;
    let addr = format!("http://{}:{}",
        config.grpc.host,
        config.grpc.port
    );

    let mut client = LocalClient::connect(&addr).await?;

    println!("Prompt: {}", prompt);
    print!("Response: ");

    let response = client.chat(prompt).await?;
    println!("{}", response);

    Ok(())
}
```

---

## Task 7: 修改 stop 命令使用 gRPC

**Files:**
- Modify: `src/commands/stop.rs:1-20`

- [ ] **Step 1: 重写 stop 命令**

```rust
use crate::commands::grpc_client::LocalClient;
use crate::config::Config;

pub async fn run() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let config = Config::load()?;
    let addr = format!("http://{}:{}",
        config.grpc.host,
        config.grpc.port
    );

    let mut client = LocalClient::connect(&addr).await?;
    client.shutdown().await?;

    println!("Daemon stopped");
    Ok(())
}
```

---

## Task 8: 创建远程 gRPC 客户端

**Files:**
- Create: `src/grpc/remote_client.rs:1-60`

- [ ] **Step 1: 创建 remote_client.rs**

```rust
use crate::config::RemoteGrpcConfig;
use crate::grpc::proto::llama::{llama_service_client::LlamaServiceClient, Answer, Question};
use tonic::transport::Channel;

pub struct RemoteGrpcClient {
    client: LlamaServiceClient<Channel>,
    poll_interval_ms: u64,
}

impl RemoteGrpcClient {
    pub async fn connect(config: &RemoteGrpcConfig) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let client = LlamaServiceClient::connect(format!("http://{}", config.address)).await?;
        Ok(Self {
            client,
            poll_interval_ms: config.poll_interval_ms,
        })
    }

    pub async fn poll_task(&mut self) -> Result<Option<Question>, Box<dyn std::error::Error + Send + Sync>> {
        // TODO: 实现轮询逻辑
        // 返回 None 表示当前没有任务
        Ok(None)
    }

    pub async fn submit_answer(&mut self, answer: Answer) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        // TODO: 实现答案提交
        Ok(())
    }
}
```

---

## Task 9: 更新 config.toml

**Files:**
- Modify: `config.toml`

- [ ] **Step 1: 更新配置**

```toml
[model]
models_dir = ".\\models"
default_model = "Qwen3-0.6B-Q8_0.gguf"
llama_cli_path = ".\\llama-b9037-bin-win-cpu-x64\\llama-cli.exe"

[grpc]
host = "127.0.0.1"
port = 38427

[remote_grpc]
address = "localhost:50051"
poll_interval_ms = 1000

[model_params]
ngl = 99
temp = 0.6
top_k = 20
top_p = 0.95
context_size = 40960
max_tokens = 32768
```

---

## Task 10: 编译验证

- [ ] **Step 1: 运行 cargo build --release**

Run: `cd llama-cli-manager && cargo build --release`
Expected: 编译成功，无错误

- [ ] **Step 2: 测试 start 命令**

Run: `./target/release/llama-cli-manager.exe start`
Expected: 模型启动，gRPC Server 监听 127.0.0.1:38427

- [ ] **Step 3: 测试 infer 命令（新窗口）**

Run: `./target/release/llama-cli-manager.exe infer "你好"`
Expected: 通过 gRPC 获取响应

---

## 依赖更新

在 `Cargo.toml` 中无需添加新依赖，tonic 已支持 gRPC。

---

Plan complete and saved to `docs/superpowers/plans/2026-05-06-daemon-mode-implementation.md`.

**Two execution options:**

**1. Subagent-Driven (recommended)** - I dispatch a fresh subagent per task, review between tasks, fast iteration

**2. Inline Execution** - Execute tasks in this session using executing-plans, batch execution with checkpoints

Which approach?