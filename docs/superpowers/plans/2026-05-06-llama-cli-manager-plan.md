# Llama CLI Manager Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 实现一个 Rust CLI 工具，管理 llama.cpp 模型的下载、运行，提供 gRPC 接口供远程服务器调度问答任务

**Architecture:**
- CLI 工具，通过子命令调用不同功能
- llama-cli 作为 subprocess 调用（预编译二进制）
- gRPC bidirectional streaming 实现远程问答调度
- 轮询机制：从远程服务器获取待回答问题，回答完成后继续轮询

**Tech Stack:** Rust, tokio, tonic (gRPC), reqwest, clap, tracing

---

## 文件结构

```
llama-cli-manager/
├── Cargo.toml
├── config.toml
├── src/
│   ├── main.rs                 # CLI 入口，命令解析
│   ├── config.rs               # 配置文件加载
│   ├── commands/
│   │   ├── mod.rs
│   │   ├── download.rs         # download 命令
│   │   ├── start.rs            # start 命令
│   │   ├── stop.rs             # stop 命令
│   │   ├── delete.rs           # delete 命令
│   │   ├── switch.rs           # switch 命令
│   │   └── list.rs             # list 命令
│   ├── model/
│   │   ├── mod.rs
│   │   └── runner.rs           # llama-cli subprocess 管理
│   └── grpc/
│       ├── mod.rs
│       ├── server.rs           # gRPC server 实现
│       └── proto/
│           └── llama.proto     # proto 文件
```

---

## 任务分解

### Task 1: 项目初始化

**Files:**
- Create: `Cargo.toml`
- Create: `config.toml`
- Create: `src/main.rs`
- Create: `src/config.rs`
- Create: `src/commands/mod.rs`
- Create: `src/model/mod.rs`
- Create: `src/grpc/mod.rs`

- [ ] **Step 1: 创建 Cargo.toml**

```toml
[package]
name = "llama-cli-manager"
version = "0.1.0"
edition = "2021"

[dependencies]
tokio = { version = "1", features = ["full"] }
tonic = "0.12"
prost = "0.13"
clap = { version = "4", features = ["derive"] }
reqwest = { version = "0.12", features = ["stream"] }
tracing = "0.1"
tracing-subscriber = "0.3"
serde = { version = "1", features = ["derive"] }
toml = "0.8"
futures = "0.3"
dirs = "5"                      # 跨平台路径（问题C修复）
parking_lot = "0.12"            # 替代 lazy_static，更现代

[build-dependencies]
tonic-build = "0.12"
```

- [ ] **Step 2: 创建 config.toml**

```toml
[model]
models_dir = "./models"
default_model = ""
llama_cli_path = "./llama-cli.exe"

[grpc]
host = "0.0.0.0"
port = 50051

[model_params]
ngl = 99
temp = 0.6
top_k = 20
top_p = 0.95
context_size = 40960
max_tokens = 32768

[remote]
api_url = "http://localhost:8080/api/questions"  # 轮询端点
poll_interval_ms = 1000
```

- [ ] **Step 3: 创建 src/main.rs**

```rust
mod config;
mod commands;
mod model;
mod grpc;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "lcm")]
#[command(about = "Llama CLI Manager", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Download {
        url: String,
        #[arg(long)]
        name: Option<String>,
    },
    Start {
        #[arg(long)]
        model: Option<String>,
    },
    Stop,
    Delete {
        model_name: String,
    },
    Switch {
        model_name: String,
    },
    List,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();
    let cli = Cli::parse();

    match cli.command {
        Commands::Download { url, name } => commands::download::run(&url, name.as_deref()).await?,
        Commands::Start { model } => commands::start::run(model.as_deref()).await?,
        Commands::Stop => commands::stop::run().await?,
        Commands::Delete { model_name } => commands::delete::run(&model_name).await?,
        Commands::Switch { model_name } => commands::switch::run(&model_name).await?,
        Commands::List => commands::list::run().await?,
    }

    Ok(())
}
```

- [ ] **Step 4: 创建 src/config.rs**

```rust
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Deserialize, Clone)]
pub struct Config {
    pub model: ModelConfig,
    pub grpc: GrpcConfig,
    #[serde(default)]
    pub model_params: ModelParams,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ModelConfig {
    pub models_dir: PathBuf,
    pub default_model: String,
    pub llama_cli_path: PathBuf,
}

#[derive(Debug, Deserialize, Clone)]
pub struct GrpcConfig {
    pub host: String,
    pub port: u16,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ModelParams {
    #[serde(default = "default_ngl")]
    pub ngl: i32,
    #[serde(default = "default_temp")]
    pub temp: f32,
    #[serde(default = "default_top_k")]
    pub top_k: i32,
    #[serde(default = "default_top_p")]
    pub top_p: f32,
    #[serde(default = "default_context_size")]
    pub context_size: i32,
    #[serde(default = "default_max_tokens")]
    pub max_tokens: i32,
}

fn default_ngl() -> i32 { 99 }
fn default_temp() -> f32 { 0.6 }
fn default_top_k() -> i32 { 20 }
fn default_top_p() -> f32 { 0.95 }
fn default_context_size() -> i32 { 40960 }
fn default_max_tokens() -> i32 { 32768 }

impl Default for ModelParams {
    fn default() -> Self {
        Self {
            ngl: default_ngl(),
            temp: default_temp(),
            top_k: default_top_k(),
            top_p: default_top_p(),
            context_size: default_context_size(),
            max_tokens: default_max_tokens(),
        }
    }
}

impl Config {
    pub fn load() -> Result<Self, Box<dyn std::error::Error>> {
        let content = std::fs::read_to_string("config.toml")?;
        let config: Config = toml::from_str(&content)?;
        Ok(config)
    }

    pub fn grpc_addr(&self) -> String {
        format!("{}:{}", self.grpc.host, self.grpc.port)
    }
}
```

- [ ] **Step 5: 创建 src/commands/mod.rs**

```rust
pub mod download;
pub mod start;
pub mod stop;
pub mod delete;
pub mod switch;
pub mod list;
```

- [ ] **Step 6: 创建 src/model/mod.rs**

```rust
pub mod runner;
```

- [ ] **Step 7: 创建 src/grpc/mod.rs**

```rust
pub mod server;
pub mod proto;
```

- [ ] **Step 8: 运行 cargo build 验证项目初始化**

Run: `cargo build`
Expected: 编译成功，无错误

---

### Task 2: 实现 download 命令（ModelScope 直链下载）

**Files:**
- Create: `src/commands/download.rs`

**下载说明**:
- 使用 ModelScope 直接 HTTP 下载链接
- URL 格式: `https://modelscope.cn/models/{model_path}/files`
- 用户传入完整 ModelScope 文件 URL 或简化的 model/name 格式

- [ ] **Step 1: 创建 src/commands/download.rs**

```rust
use crate::config::Config;
use std::path::PathBuf;

pub async fn run(url: &str, name: Option<&str>) -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::load()?;
    let models_dir = config.model.models_dir.clone();

    // 确保 models 目录存在（跨平台处理）
    std::fs::create_dir_all(&models_dir)?;

    // 解析 URL：
    // 1. 直接是 .gguf 文件 URL
    // 2. ModelScope 模型路径格式：Qwen/Qwen3-0.6B-GGUF/Qwen3-0.6B-Q8_0.gguf
    let (download_url, output_name) = if url.ends_with(".gguf") || url.ends_with(".bin") {
        // 直接是文件 URL，从 URL 中提取文件名
        let name_from_url = url.split('/').last().unwrap_or("model.gguf");
        let output = name.map(PathBuf::from).unwrap_or_else(|| PathBuf::from(name_from_url));
        (url.to_string(), output)
    } else {
        // ModelScope 路径格式，需要构造下载 URL
        // 用户传入: Qwen/Qwen3-0.6B-GGUF/Qwen3-0.6B-Q8_0.gguf
        // 或直接传入完整 ModelScope URL
        let parts: Vec<&str> = url.split('/').collect();
        let file_name = name.map(|n| n.to_string())
            .unwrap_or_else(|| parts.last().unwrap_or(&"model.gguf").to_string());

        // 构造 ModelScope CDN URL
        let model_path = if url.starts_with("http") {
            url.to_string()
        } else {
            format!("https://modelscope.cn/{}/resolve/master/{}", url, file_name)
        };

        (model_path, PathBuf::from(file_name))
    };

    let output_path = models_dir.join(&output_name);

    tracing::info!("Downloading from: {}", download_url);
    tracing::info!("Saving to: {:?}", output_path);

    // 使用 reqwest 流式下载
    let client = reqwest::Client::new();
    let response = client.get(&download_url)
        .header("User-Agent", "Mozilla/5.0")
        .send().await?;

    if !response.status().is_success() {
        return Err(format!("Download failed: {} - {}", response.status(), download_url).into());
    }

    let total_size = response.content_length().unwrap_or(0);
    tracing::info!("Total size: {} bytes", total_size);

    use tokio::io::AsyncWriteExt;
    let mut file = tokio::fs::File::create(&output_path).await?;
    let mut downloaded: u64 = 0;
    let mut stream = response.bytes_stream();

    while let Some(chunk) = futures::StreamExt::next(&mut stream).await {
        let chunk = chunk?;
        file.write_all(&chunk).await?;
        downloaded += chunk.len() as u64;
        if total_size > 0 {
            let pct = (downloaded * 100) / total_size;
            tracing::info!("Downloaded {} / {} ({}%)", downloaded, total_size, pct);
        }
    }

    tracing::info!("Download complete: {:?}", output_path);
    Ok(())
}
```

- [ ] **Step 2: 运行 cargo build 验证**

Run: `cargo build`
Expected: 编译成功

**使用示例**:
```bash
# 直接下载 GGUF 文件
lcm download https://modelscope.cn/Qwen/Qwen3-0.6B-GGUF/files/Qwen3-0.6B-Q8_0.gguf

# 使用 ModelScope 模型路径格式
lcm download Qwen/Qwen3-0.6B-GGUF/Qwen3-0.6B-Q8_0.gguf
```

---

### Task 3: 实现 model runner（llama-cli 进程管理）

**Files:**
- Create: `src/model/runner.rs`

- [ ] **Step 1: 创建 src/model/runner.rs**

```rust
use crate::config::{Config, ModelParams};
use std::path::PathBuf;
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::RwLock;

pub struct ModelRunner {
    config: Config,
    current_model: RwLock<Option<String>>,
    process: RwLock<Option<Child>>,
}

impl ModelRunner {
    pub fn new(config: Config) -> Self {
        Self {
            config,
            current_model: RwLock::new(None),
            process: RwLock::new(None),
        }
    }

    pub async fn start(&self, model_name: &str) -> Result<(), Box<dyn std::error::Error>> {
        let model_path = self.config.model.models_dir.join(model_name);

        if !model_path.exists() {
            return Err(format!("Model not found: {:?}", model_path).into());
        }

        // 停止现有进程
        self.stop().await;

        tracing::info!("Starting model: {:?}", model_path);

        let params = &self.config.model_params;
        let llama_path = &self.config.model.llama_cli_path;

        let child = Command::new(llama_path)
            .arg("-m")
            .arg(&model_path)
            .arg("--temp")
            .arg(params.temp.to_string())
            .arg("--top-k")
            .arg(params.top_k.to_string())
            .arg("--top-p")
            .arg(params.top_p.to_string())
            .arg("-c")
            .arg(params.context_size.to_string())
            .arg("-n")
            .arg(params.max_tokens.to_string())
            .arg("-ngl")
            .arg(params.ngl.to_string())
            .arg("--log-disable")
            .arg("-fa")
            .arg("-sm")
            .arg("row")
            .arg("--jinja")
            .arg("--color")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;

        *self.current_model.write().await = Some(model_name.to_string());
        *self.process.write().await = Some(child);

        tracing::info!("Model started successfully");
        Ok(())
    }

    pub async fn stop(&self) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(mut child) = self.process.write().await.take() {
            tracing::info!("Stopping model...");
            child.kill().await?;
            child.wait().await?;
            tracing::info!("Model stopped");
        }
        *self.current_model.write().await = None;
        Ok(())
    }

    pub async fn is_running(&self) -> bool {
        if let Some(ref mut child) = *self.process.write().await {
            child.try_wait().map(|opt| opt.is_none()).unwrap_or(false)
        } else {
            false
        }
    }

    pub async fn get_current_model(&self) -> Option<String> {
        self.current_model.read().await.clone()
    }

    pub async fn infer(&self, prompt: &str) -> Result<String, Box<dyn std::error::Error>> {
        let mut process = self.process.write().await;
        let child = process.as_mut().ok_or("Model not running")?;

        let stdin = child.stdin.as_mut().ok_or("No stdin")?;
        let stdout = child.stdout.as_mut().ok_or("No stdout")?;

        use tokio::io::AsyncWriteExt;
        stdin.write_all(prompt.as_bytes()).await?;
        stdin.write_all(b"\n").await?;

        let mut reader = BufReader::new(stdout);
        let mut output = String::new();
        reader.read_line(&mut output).await?;

        Ok(output)
    }
}
```

- [ ] **Step 2: 运行 cargo build 验证**

Run: `cargo build`
Expected: 编译成功

---

### Task 4: 实现 gRPC 服务

**Files:**
- Create: `src/grpc/proto/llama.proto`
- Create: `src/grpc/proto/mod.rs`
- Create: `src/grpc/server.rs`

- [ ] **Step 1: 创建 src/grpc/proto/llama.proto**

```protobuf
syntax = "proto3";

package llama;

service LlamaService {
  rpc Chat(stream Question) returns (stream Answer);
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
```

- [ ] **Step 2: 创建 src/grpc/proto/mod.rs**

```rust
pub mod llama {
    tonic::include_proto!("llama");
}
```

- [ ] **Step 3: 创建 src/grpc/server.rs**

```rust
use crate::model::runner::ModelRunner;
use crate::config::Config;
use futures::StreamExt;
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio::time::{sleep, Duration};
use tonic::{Request, Response, Status, Streaming};
use crate::grpc::proto::llama::{
    answer_service_server::{AnswerService, AnswerServiceServer},
    Answer, Question,
};

pub struct LlamaServer {
    runner: Arc<ModelRunner>,
    config: Config,
    processing: Arc<RwLock<bool>>,
}

impl LlamaServer {
    pub fn new(runner: Arc<ModelRunner>, config: Config) -> Self {
        Self {
            runner,
            config,
            processing: Arc::new(RwLock::new(false)),
        }
    }

    pub async fn start(self) -> Result<(), Box<dyn std::error::Error>> {
        let addr = self.config.grpc_addr();
        let processing = self.processing.clone();
        let runner = self.runner.clone();

        tokio::spawn(async move {
            loop {
                if !*processing.read().await {
                    // 轮询远程服务器获取问题（待实现）
                    // 简化：这里只是示例，实际需要远程服务器推送或拉取机制
                    sleep(Duration::from_secs(1)).await;
                } else {
                    sleep(Duration::from_millis(100)).await;
                }
            }
        });

        tracing::info!("gRPC server listening on {}", addr);

        Ok(())
    }
}

#[tonic::async_trait]
impl AnswerService for LlamaServer {
    type ChatStream = futures::channel::mpsc::Receiver<Result<Answer, Status>>;

    async fn chat(
        &self,
        request: Request<Streaming<Question>>,
    ) -> Result<Response<Self::ChatStream>, Status> {
        let mut stream = request.into_inner();
        let (tx, rx) = futures::channel::mpsc::channel(100);
        let processing = self.processing.clone();
        let runner = self.runner.clone();

        tokio::spawn(async move {
            while let Some(question) = stream.next().await {
                let question = match question {
                    Ok(q) => q,
                    Err(e) => {
                        let _ = tx.send(Err(Status::internal(e.to_string()))).await;
                        break;
                    }
                };

                // 标记正在处理
                *processing.write().await = true;

                tracing::info!("Received question: {}", question.id);

                match runner.infer(&question.prompt).await {
                    Ok(response) => {
                        let _ = tx.send(Ok(Answer {
                            id: question.id.clone(),
                            content: response,
                            done: true,
                        })).await;
                    }
                    Err(e) => {
                        let _ = tx.send(Err(Status::internal(e.to_string()))).await;
                    }
                }

                // 标记空闲
                *processing.write().await = false;
            }
        });

        Ok(Response::new(rx))
    }
}
```

- [ ] **Step 4: 更新 src/grpc/mod.rs**

```rust
pub mod server;
pub mod proto;
```

- [ ] **Step 5: 运行 cargo build 验证**

Run: `cargo build`
Expected: 编译成功

---

### Task 5: 实现 start 命令

**Files:**
- Modify: `src/commands/start.rs`

- [ ] **Step 1: 创建 src/commands/start.rs**

```rust
use crate::config::Config;
use crate::grpc::server::LlamaServer;
use crate::model::runner::ModelRunner;
use std::sync::Arc;

pub async fn run(model: Option<&str>) -> Result<(), Box<dyn std::error::Error>> {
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

    let grpc_server = LlamaServer::new(runner.clone(), config);
    grpc_server.start().await?;

    // 保持运行
    tokio::signal::ctrl_c().await?;

    tracing::info!("Shutting down...");
    runner.stop().await?;

    Ok(())
}
```

- [ ] **Step 2: 运行 cargo build 验证**

Run: `cargo build`
Expected: 编译成功

---

### Task 6: 实现 stop, delete, switch, list 命令

**Files:**
- Create: `src/commands/stop.rs`
- Create: `src/commands/delete.rs`
- Create: `src/commands/switch.rs`
- Create: `src/commands/list.rs`

- [ ] **Step 1: 创建 src/commands/stop.rs**

```rust
use std::sync::Arc;
use tokio::sync::RwLock;

// 全局 runner 实例（简化实现）
lazy_static::lazy_static! {
    pub static ref RUNNER: Arc<RwLock<Option<Arc<ModelRunner>>>> = Arc::new(RwLock::new(None));
}

pub async fn run() -> Result<(), Box<dyn std::error::Error>> {
    // stop 命令需要能够停止模型进程
    // 由于是简化实现，实际需要通过某种方式获取 runner 实例
    // 这里暂时返回错误
    Err("stop command requires running server (not implemented)".into())
}
```

- [ ] **Step 2: 创建 src/commands/delete.rs**

```rust
use crate::config::Config;
use std::path::PathBuf;

pub async fn run(model_name: &str) -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::load()?;
    let model_path: PathBuf = config.model.models_dir.join(model_name);

    if !model_path.exists() {
        return Err(format!("Model not found: {:?}", model_path).into());
    }

    tracing::info!("Deleting model: {:?}", model_path);
    std::fs::remove_file(&model_path)?;
    tracing::info!("Model deleted");

    Ok(())
}
```

- [ ] **Step 3: 创建 src/commands/switch.rs**

```rust
// switch 命令复用 start 逻辑
pub async fn run(model_name: &str) -> Result<(), Box<dyn std::error::Error>> {
    // 实际上 stop + start
    // 由于全局 runner 问题，暂时复用 start
    crate::commands::start::run(Some(model_name)).await
}
```

- [ ] **Step 4: 创建 src/commands/list.rs**

```rust
use crate::config::Config;

pub async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::load()?;
    let models_dir = &config.model.models_dir;

    if !models_dir.exists() {
        println!("No models directory found");
        return Ok(());
    }

    let mut entries = std::fs::read_dir(models_dir)?
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.path().extension()
                .map(|ext| ext == "gguf" || ext == "bin")
                .unwrap_or(false)
        })
        .collect::<Vec<_>>();

    entries.sort_by_key(|e| e.file_name());

    if entries.is_empty() {
        println!("No models found");
        return Ok(());
    }

    println!("Available models:");
    for entry in entries {
        let name = entry.file_name().to_string_lossy();
        println!("  - {}", name);
    }

    Ok(())
}
```

- [ ] **Step 5: 运行 cargo build 验证**

Run: `cargo build`
Expected: 编译成功（可能有 unused import 警告）

---

### Task 7: 进程状态管理（PID 文件 + IPC Socket）

**Files:**
- Create: `src/state.rs`
- Modify: `src/main.rs`
- Modify: `src/commands/stop.rs`
- Modify: `src/commands/switch.rs`

**设计说明**: 由于 CLI 命令每次执行都是独立进程，不能依赖内存全局状态。
使用 PID 文件记录运行中的 llama-cli 进程，IPC 通过 Unix Domain Socket（或 Windows Named Pipe）通信。

- [ ] **Step 1: 创建 src/state.rs**

```rust
use crate::config::Config;
use crate::model::runner::ModelRunner;
use std::path::PathBuf;
use std::sync::Arc;
use parking_lot::RwLock;

pub struct AppState {
    pub runner: Arc<ModelRunner>,
    pub config: Config,
    pub pid_file: PathBuf,
}

impl AppState {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let config = Config::load()?;
        let runner = Arc::new(ModelRunner::new(config.clone()));

        // 获取平台对应的状态目录
        let state_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("llama-cli-manager");
        std::fs::create_dir_all(&state_dir)?;

        let pid_file = state_dir.join("runner.pid");

        Ok(Self { runner, config, pid_file })
    }

    pub fn write_pid(&self, pid: u32) -> Result<(), Box<dyn std::error::Error>> {
        std::fs::write(&self.pid_file, pid.to_string())?;
        Ok(())
    }

    pub fn read_pid(&self) -> Result<Option<u32>, Box<dyn std::error::Error>> {
        if self.pid_file.exists() {
            let pid_str = std::fs::read_to_string(&self.pid_file)?;
            Ok(Some(pid_str.trim().parse()?))
        } else {
            Ok(None)
        }
    }

    pub fn clear_pid(&self) -> Result<(), Box<dyn std::error::Error>> {
        if self.pid_file.exists() {
            std::fs::remove_file(&self.pid_file)?;
        }
        Ok(())
    }
}

pub struct GlobalState {
    inner: RwLock<Option<AppState>>,
}

impl GlobalState {
    pub fn new() -> Self {
        Self { inner: RwLock::new(None) }
    }

    pub fn set(&self, state: AppState) {
        *self.inner.write() = Some(state);
    }

    pub fn get(&self) -> Option<AppState> {
        self.inner.read().clone()
    }
}

// 全局状态（进程生命周期内有效）
lazy_static::lazy_static! {
    pub static ref GLOBAL_STATE: GlobalState = GlobalState::new();
}

pub fn init_state() -> Result<(), Box<dyn std::error::Error>> {
    let state = AppState::new()?;
    GLOBAL_STATE.set(state);
    Ok(())
}

pub fn get_state() -> Option<AppState> {
    GLOBAL_STATE.get()
}
```

- [ ] **Step 2: 更新 src/main.rs，初始化全局状态**

```rust
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();
    init_state()?;  // 初始化全局状态
    let cli = Cli::parse();

    match cli.command {
        Commands::Download { url, name } => commands::download::run(&url, name.as_deref()).await?,
        Commands::Start { model } => commands::start::run(model.as_deref()).await?,
        Commands::Stop => commands::stop::run().await?,
        Commands::Delete { model_name } => commands::delete::run(&model_name).await?,
        Commands::Switch { model_name } => commands::switch::run(&model_name).await?,
        Commands::List => commands::list::run().await?,
    }

    Ok(())
}
```

- [ ] **Step 3: 更新 src/commands/stop.rs 使用全局状态**

```rust
pub async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let state = get_state().ok_or("State not initialized")?;

    if let Some(pid) = state.read_pid()? {
        tracing::info!("Stopping llama-cli process (PID: {})", pid);
        // 使用系统命令终止进程
        #[cfg(windows)]
        {
            std::process::Command::new("taskkill")
                .args(["/F", "/PID", &pid.to_string()])
                .output()?;
        }
        #[cfg(not(windows))]
        {
            std::process::Command::new("kill")
                .arg("-9")
                .arg(&pid.to_string())
                .output()?;
        }
        state.clear_pid()?;
        tracing::info!("Model stopped");
    } else {
        tracing::warn!("No running model found");
    }
    Ok(())
}
```

- [ ] **Step 4: 更新 src/commands/switch.rs 使用全局状态**

```rust
pub async fn run(model_name: &str) -> Result<(), Box<dyn std::error::Error>> {
    let state = get_state().ok_or("State not initialized")?;

    // 先停止当前模型
    if state.read_pid()?.is_some() {
        commands::stop::run().await?;
    }

    // 启动新模型
    state.runner.start(model_name).await?;

    // 写入新 PID
    if let Some(pid) = state.runner.get_pid() {
        state.write_pid(pid)?;
    }

    Ok(())
}
```

- [ ] **Step 5: 更新 ModelRunner 添加 get_pid 方法**

```rust
pub fn get_pid(&self) -> Option<u32> {
    self.process.read().as_ref().map(|p| p.id())
}
```

- [ ] **Step 6: 运行 cargo build 验证**

Run: `cargo build`
Expected: 编译成功

---

### Task 8: 实现轮询机制（Mode B）

**Files:**
- Modify: `src/grpc/server.rs`
- Create: `src/grpc/client.rs` (轮询客户端)
- Modify: `src/config.rs` (添加 remote_server_url)

**设计说明**: CLI 启动后作为 gRPC server 监听端口，但**轮询远程服务器**获取问题。
远程服务器提供一个 HTTP/SSE 或 gRPC endpoint，CLI 定时轮询获取待回答问题。

- [ ] **Step 1: 更新 src/config.rs 添加远程服务器配置**

```rust
#[derive(Debug, Deserialize, Clone)]
pub struct RemoteConfig {
    pub api_url: String,       // 轮询的 URL，如 "http://localhost:8080/api/questions"
    pub poll_interval_ms: u64, // 轮询间隔，默认 1000ms
}

impl Default for RemoteConfig {
    fn default() -> Self {
        Self {
            api_url: "http://localhost:8080/api/questions".to_string(),
            poll_interval_ms: 1000,
        }
    }
}

#[derive(Debug, Deserialize, Clone)]
pub struct Config {
    pub model: ModelConfig,
    pub grpc: GrpcConfig,
    #[serde(default)]
    pub model_params: ModelParams,
    #[serde(default)]
    pub remote: RemoteConfig,
}
```

- [ ] **Step 2: 更新 src/grpc/proto/llama.proto (简化，去掉 streaming)**

```protobuf
syntax = "proto3";

package llama;

service LlamaService {
  // CLI 端：接收问题并返回回答
  rpc Chat(Question) returns (Answer);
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
```

- [ ] **Step 3: 创建 src/grpc/client.rs (轮询客户端)**

```rust
use crate::config::RemoteConfig;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Serialize, Deserialize)]
pub struct RemoteQuestion {
    pub id: String,
    pub prompt: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RemoteAnswer {
    pub id: String,
    pub content: String,
}

pub struct PollingClient {
    config: RemoteConfig,
    client: Client,
}

impl PollingClient {
    pub fn new(config: RemoteConfig) -> Self {
        Self {
            config,
            client: Client::new(),
        }
    }

    pub async fn poll_question(&self) -> Result<Option<RemoteQuestion>, Box<dyn std::error::Error>> {
        // 轮询 GET /api/questions
        let resp = self.client
            .get(&self.config.api_url)
            .timeout(Duration::from_millis(self.config.poll_interval_ms))
            .send()
            .await;

        match resp {
            Ok(resp) if resp.status().is_success() => {
                let question: RemoteQuestion = resp.json().await?;
                Ok(Some(question))
            }
            Ok(_) | Err(_) => Ok(None), // 无问题或请求失败
        }
    }

    pub async fn submit_answer(&self, answer: RemoteAnswer) -> Result<(), Box<dyn std::error::Error>> {
        // 提交回答 POST /api/answers
        self.client
            .post(self.config.api_url.replace("/questions", "/answers"))
            .json(&answer)
            .send()
            .await?;
        Ok(())
    }
}
```

- [ ] **Step 4: 更新 src/grpc/server.rs 实现轮询循环**

```rust
use crate::config::Config;
use crate::grpc::client::{PollingClient, RemoteAnswer, RemoteQuestion};
use crate::model::runner::ModelRunner;
use std::sync::Arc;
use tokio::time::{sleep, Duration};
use tonic::{Request, Response, Status};
use crate::grpc::proto::llama::answer_service_server::{AnswerService, AnswerServiceServer};
use crate::grpc::proto::llama::{Answer, Question};

pub struct LlamaServer {
    runner: Arc<ModelRunner>,
    config: Config,
}

impl LlamaServer {
    pub fn new(runner: Arc<ModelRunner>, config: Config) -> Self {
        Self { runner, config }
    }

    pub async fn start(self) -> Result<(), Box<dyn std::error::Error>> {
        let addr = self.config.grpc_addr();
        let polling_client = Arc::new(PollingClient::new(self.config.remote.clone()));
        let runner = self.runner.clone();

        tracing::info!("gRPC server listening on {}", addr);
        tracing::info!("Polling remote server: {}", self.config.remote.api_url);

        // 轮询循环
        tokio::spawn(async move {
            loop {
                // 1. 轮询获取问题
                if let Some(q) = polling_client.poll_question().await.transpose() {
                    tracing::info!("Received question: {}", q.id);

                    // 2. 调用 llama-cli 推理
                    match runner.infer(&q.prompt).await {
                        Ok(response) => {
                            // 3. 提交回答
                            let answer = RemoteAnswer {
                                id: q.id.clone(),
                                content: response,
                            };
                            if let Err(e) = polling_client.submit_answer(answer).await {
                                tracing::error!("Failed to submit answer: {}", e);
                            }
                        }
                        Err(e) => {
                            tracing::error!("Inference failed: {}", e);
                        }
                    }
                }

                // 4. 等待后继续轮询
                sleep(Duration::from_millis(self.config.remote.poll_interval_ms)).await;
            }
        });

        // 保持 server 运行
        // 注意：这里需要用 tonic 的 Server 来绑定端口
        // 实际实现需要整合 gRPC server startup
        Ok(())
    }
}
```

- [ ] **Step 5: 运行 cargo build 验证**

Run: `cargo build`
Expected: 编译成功

---

### Task 9: 测试验证

- [ ] **Step 1: 验证项目编译**

Run: `cargo build --release`
Expected: 编译成功

- [ ] **Step 2: 测试 list 命令**

Run: `./target/release/lcm.exe list`
Expected: 显示已下载模型列表

- [ ] **Step 3: 验证日志输出**

Run 并观察日志是否正常输出到 stderr

---

## 后续优化

- [ ] gRPC 连接认证
- [ ] 模型参数动态调整
- [ ] Windows 安装程序
- [ ] 配置文件热重载
