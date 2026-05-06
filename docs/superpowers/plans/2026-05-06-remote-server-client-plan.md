# Remote Server & Client Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 实现简单 gRPC 服务器和客户端轮询逻辑，验证 gRPC 连接和交互

**Architecture:**
- 独立服务器项目 `remote-server/`，通过 gRPC 提供任务轮询接口
- 客户端 `llama-cli-manager` 通过 `RemoteGrpcClient` 轮询服务器获取任务并提交答案
- 共享 `llama.proto` 协议文件

**Tech Stack:** Rust, tonic (gRPC), prost (protobuf)

---

## 文件结构

```
computing-bank/
├── llama-cli-manager/
│   └── src/grpc/
│       ├── proto/
│       │   └── llama.proto          # 修改: 新增 Task/Stats/Empty 消息
│       ├── remote_client.rs         # 修改: 实现 poll_task/submit_answer
│       └── mod.rs                   # 修改: 导出新增类型
└── remote-server/                   # 新建: 独立服务器项目
    ├── Cargo.toml
    ├── src/
    │   └── main.rs                  # 新建: 服务器入口
    └── proto/
        └── llama.proto              # 新建: 共享协议（与客户端相同）
```

---

## Task 1: 更新 llama.proto 协议文件

**Files:**
- Modify: `llama-cli-manager/src/grpc/proto/llama.proto`

- [ ] **Step 1: 添加新消息类型和 RPC 方法**

```protobuf
syntax = "proto3";

package llama;

service LlamaService {
  // 轮询获取任务
  rpc PollTask(Empty) returns (Task);
  // 提交答案
  rpc SubmitAnswer(Answer) returns (Empty);
  // 获取统计（调试用）
  rpc GetStats(Empty) returns (Stats);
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

message Task {
  string id = 1;
  string prompt = 2;
}

message Stats {
  int32 total_tasks = 1;
  int32 pending_tasks = 2;
  int32 completed_tasks = 3;
}

message Empty {}
```

- [ ] **Step 2: 运行 cargo build 验证 proto 编译**

Run: `cd llama-cli-manager && cargo build`
Expected: 编译成功，生成新的 `Task`、`Stats` 类型

---

## Task 2: 创建 remote-server 项目

**Files:**
- Create: `D:/workspace/computing-bank/remote-server/Cargo.toml`
- Create: `D:/workspace/computing-bank/remote-server/src/main.rs`
- Create: `D:/workspace/computing-bank/remote-server/proto/llama.proto`
- Create: `D:/workspace/computing-bank/remote-server/build.rs`

- [ ] **Step 1: 创建 Cargo.toml**

```toml
[package]
name = "remote-server"
version = "0.1.0"
edition = "2021"

[dependencies]
tokio = { version = "1", features = ["full"] }
tonic = "0.12"
prost = "0.13"
tracing = "0.1"
tracing-subscriber = "0.3"

[build-dependencies]
tonic-build = "0.12"
```

- [ ] **Step 2: 创建 build.rs**

```rust
fn main() {
    tonic_build::compile_protos("proto/llama.proto").unwrap();
}
```

- [ ] **Step 3: 复制 llama.proto 到服务器项目**

Copy from `llama-cli-manager/src/grpc/proto/llama.proto`

- [ ] **Step 4: 创建 src/main.rs**

```rust
mod proto {
    tonic::include_proto!("llama");
}

use std::sync::Arc;
use tokio::sync::Mutex;
use tonic::{Request, Response, Status};
use proto::llama_service_server::{LlamaService, LlamaServiceServer};
use proto::{Task, Answer, Stats, Empty};

#[derive(Default)]
struct TaskState {
    id: String,
    prompt: String,
    status: &'static str,
}

pub struct LlamaServer {
    tasks: Arc<Mutex<Vec<TaskState>>,
}

impl LlamaServer {
    pub fn new() -> Self {
        let tasks = vec![
            TaskState { id: "1".into(), prompt: "Hello, how are you?".into(), status: "pending" },
            TaskState { id: "2".into(), prompt: "What is the capital of France?".into(), status: "pending" },
            TaskState { id: "3".into(), prompt: "Explain photosynthesis in one sentence.".into(), status: "pending" },
        ];
        Self { tasks: Arc::new(Mutex::new(tasks)) }
    }
}

#[tonic::async_trait]
impl LlamaService for LlamaServer {
    async fn poll_task(
        &self,
        _request: Request<Empty>,
    ) -> Result<Response<Task>, Status> {
        let mut tasks = self.tasks.lock().await;
        if let Some(task) = tasks.iter_mut().find(|t| t.status == "pending") {
            task.status = "processing";
            return Ok(Response::new(Task {
                id: task.id.clone(),
                prompt: task.prompt.clone(),
            }));
        }
        Err(Status::not_found("No pending tasks"))
    }

    async fn submit_answer(
        &self,
        request: Request<Answer>,
    ) -> Result<Response<Empty>, Status> {
        let answer = request.into_inner();
        let mut tasks = self.tasks.lock().await;
        if let Some(task) = tasks.iter_mut().find(|t| t.id == answer.id) {
            task.status = "completed";
            tracing::info!("Task {} completed", task.id);
        }
        Ok(Response::new(Empty {}))
    }

    async fn get_stats(
        &self,
        _request: Request<Empty>,
    ) -> Result<Response<Stats>, Status> {
        let tasks = self.tasks.lock().await;
        let total = tasks.len();
        let pending = tasks.iter().filter(|t| t.status == "pending").count();
        let completed = tasks.iter().filter(|t| t.status == "completed").count();
        Ok(Response::new(Stats {
            total_tasks: total as i32,
            pending_tasks: pending as i32,
            completed_tasks: completed as i32,
        }))
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();
    let addr = "0.0.0.0:50052".parse()?;
    let server = LlamaServer::new();
    tracing::info!("Remote Llama Server listening on {}", addr);
    tonic::transport::Server::builder()
        .add_service(LlamaServiceServer::new(server))
        .serve(addr)
        .await?;
    Ok(())
}
```

- [ ] **Step 5: 创建 proto/mod.rs**

```rust
pub mod llama {
    tonic::include_proto!("llama");
}
```

- [ ] **Step 6: 运行 cargo build 验证服务器项目编译**

Run: `cd remote-server && cargo build`
Expected: 编译成功

---

## Task 3: 实现客户端 poll_task 和 submit_answer

**Files:**
- Modify: `llama-cli-manager/src/grpc/remote_client.rs`

- [ ] **Step 1: 实现 poll_task 方法**

```rust
pub async fn poll_task(&mut self) -> Result<Option<Task>, Box<dyn std::error::Error + Send + Sync>> {
    let request = Empty {};
    match self.client.poll_task(request).await {
        Ok(response) => Ok(Some(response.into_inner())),
        Err(status) if status.code() == tonic::Code::NotFound => Ok(None),
        Err(e) => Err(Box::new(e)),
    }
}
```

- [ ] **Step 2: 实现 submit_answer 方法**

```rust
pub async fn submit_answer(&mut self, answer: &Answer) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    self.client.submit_answer(answer.clone()).await?;
    Ok(())
}
```

- [ ] **Step 3: 运行 cargo build 验证客户端编译**

Run: `cd llama-cli-manager && cargo build`
Expected: 编译成功

---

## Task 4: 测试验证

**Files:**
- Test: 手动启动服务器和客户端进行集成测试

- [ ] **Step 1: 启动远程服务器**

Run: `cd remote-server && cargo run`
Expected: 输出 "Remote Llama Server listening on 0.0.0.0:50052"

- [ ] **Step 2: 使用 grpcurl 测试服务器**

```bash
# 测试 PollTask
grpcurl -plaintext -d '{}' localhost:50052 llama.LlamaService/PollTask

# 测试 GetStats
grpcurl -plaintext -d '{}' localhost:50052 llama.LlamaService/GetStats
```

- [ ] **Step 3: 验证任务轮询和提交（待客户端完成后）**

客户端启动后，观察服务器日志是否显示任务完成

---

**Plan complete and saved to `docs/superpowers/plans/2026-05-06-remote-server-client-plan.md`**

**Two execution options:**

**1. Subagent-Driven (recommended)** - I dispatch a fresh subagent per task, review between tasks, fast iteration

**2. Inline Execution** - Execute tasks in this session using executing-plans, batch execution with checkpoints

**Which approach?**
