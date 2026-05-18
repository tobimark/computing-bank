# Remote Polling Integration Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Integrate remote-server polling into the `start` command so it auto-connects, polls tasks, runs inference, and submits answers

**Architecture:** The `Daemon` struct spawns two async tasks: one for the local gRPC server, one for the remote polling loop. The polling loop uses `RemoteGrpcClient` to interact with remote-server while the local gRPC server handles `Chat` requests.

**Tech Stack:** Rust, tokio, tonic, tokio::time::Duration

---

## File Structure

```
llama-cli-manager/src/
├── daemon.rs              # Modify: add polling loop
├── commands/start.rs      # Modify: pass remote_grpc config to Daemon
├── grpc/
│   ├── remote_client.rs  # Already exists: poll_task(), submit_answer()
│   └── mod.rs             # Already exports RemoteGrpcClient
└── config.rs              # Already has RemoteGrpcConfig
```

---

## Task 1: Add polling task to Daemon

**Files:**
- Modify: `llama-cli-manager/src/daemon.rs`

- [ ] **Step 1: Add import for RemoteGrpcClient and tokio::time**

```rust
use crate::grpc::remote_client::RemoteGrpcClient;
use tokio::time::{sleep, Duration};
```

- [ ] **Step 2: Add remote_config field to Daemon struct**

```rust
pub struct Daemon {
    config: Config,
    runner: Arc<ModelRunner>,
    shutdown_tx: Arc<Mutex<Option<oneshot::Sender<()>>>>,
    remote_config: RemoteGrpcConfig, // 新增
}
```

- [ ] **Step 3: Update Daemon::new to accept remote_config**

```rust
impl Daemon {
    pub fn new(config: Config, runner: Arc<ModelRunner>, remote_config: RemoteGrpcConfig) -> Self {
        Self {
            config,
            runner,
            shutdown_tx: Arc::new(Mutex::new(None)),
            remote_config,
        }
    }
}
```

- [ ] **Step 4: Add polling loop method**

```rust
async fn run_polling_loop(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let retry_interval = Duration::from_secs(5);

    loop {
        tracing::info!("Connecting to remote server at {}...", self.remote_config.address);

        match RemoteGrpcClient::connect(&self.remote_config).await {
            Ok(mut client) => {
                tracing::info!("Connected to remote server");
                self.poll_tasks(&mut client).await;
            }
            Err(e) => {
                tracing::warn!("Connection failed: {}, retrying in 5s...", e);
                sleep(retry_interval).await;
            }
        }
    }
}

async fn poll_tasks(&self, client: &mut RemoteGrpcClient) {
    let poll_interval = Duration::from_millis(self.remote_config.poll_interval_ms);

    loop {
        match client.poll_task().await {
            Ok(Some(task)) => {
                tracing::info!("Polled task: {} - {}", task.id, task.prompt);

                match self.runner.infer(&task.prompt).await {
                    Ok(result) => {
                        tracing::info!("Inference completed, {} chars", result.len());

                        let answer = Answer {
                            id: task.id,
                            content: result,
                            done: true,
                        };

                        if let Err(e) = client.submit_answer(&answer).await {
                            tracing::error!("Failed to submit answer: {}", e);
                        } else {
                            tracing::info!("Answer submitted for task {}", task.id);
                        }
                    }
                    Err(e) => {
                        tracing::error!("Inference failed for task {}: {}", task.id, e);
                    }
                }
            }
            Ok(None) => {
                tracing::debug!("No tasks, waiting...");
                sleep(poll_interval).await;
            }
            Err(e) => {
                tracing::warn!("Polling failed: {}, reconnecting...", e);
                break;
            }
        }
    }
}
```

- [ ] **Step 5: Update Daemon::run to spawn polling task**

In the `run` method, after starting the gRPC server task, spawn the polling loop:

```rust
pub async fn run(&mut self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let (shutdown_tx, shutdown_rx) = oneshot::channel();
    *self.shutdown_tx.lock().await = Some(shutdown_tx);

    let addr = format!("{}:{}", self.config.grpc.host, self.config.grpc.port).parse()?;

    let llama_server = LlamaServer::new(self.runner.clone(), self.shutdown_tx.clone());
    let svc = LlamaServiceServer::new(llama_server);

    let server_handle = tokio::spawn(async move {
        Server::builder()
            .add_service(svc)
            .serve(addr)
            .await
    });

    // Spawn polling loop
    let polling_handle = tokio::spawn(async move {
        self.run_polling_loop().await;
    });

    // Wait for either shutdown signal or server error
    tokio::select! {
        _ = shutdown_rx => {
            tracing::info!("Shutdown signal received");
        }
        _ = server_handle => {
            tracing::error!("gRPC server exited unexpectedly");
        }
    }

    Ok(())
}
```

- [ ] **Step 6: Build to verify**

Run: `cd llama-cli-manager && set PROTOC=...\ protoc.exe && cargo build`
Expected: Compiles with no errors

---

## Task 2: Update start.rs to pass remote_config to Daemon

**Files:**
- Modify: `llama-cli-manager/src/commands/start.rs`

- [ ] **Step 1: Update Daemon::new call to pass remote_config**

In `commands/start.rs`, change:
```rust
let mut daemon = Daemon::new(config, runner);
```

To:
```rust
let mut daemon = Daemon::new(config.clone(), runner, config.remote_grpc.clone());
```

- [ ] **Step 2: Build to verify**

Run: `cd llama-cli-manager && set PROTOC=...\ protoc.exe && cargo build`
Expected: Compiles with no errors

---

## Task 3: Test end-to-end

**Test scenario:**
1. Start remote-server in one terminal
2. Start llama-cli-manager in another terminal
3. Verify logs show connection and polling behavior

- [ ] **Step 1: Start remote-server**

Terminal 1:
```bash
cd D:/workspace/computing-bank/remote-server
$env:PROTOC = "D:\workspace\computing-bank\llama-cli-manager\protoc-35.0-rc-1-win64\bin\protoc.exe"
cargo run
```

Expected output: `Remote Llama Server listening on 0.0.0.0:50052`

- [ ] **Step 2: Start llama-cli-manager**

Terminal 2:
```bash
cd D:/workspace/computing-bank/llama-cli-manager
$env:PROTOC = "D:\workspace\computing-bank\llama-cli-manager\protoc-35.0-rc-1-win64\bin\protoc.exe"
$env:RUST_LOG = "info"
cargo run -- start
```

Expected log sequence:
1. `Connecting to remote server at localhost:50052...`
2. `Connected to remote server`
3. `Polled task: 1 - Hello, how are you?`
4. `Inference completed, N chars`
5. `Answer submitted for task 1`
6. Repeat for tasks 2, 3
7. `No tasks, waiting...` (when all tasks exhausted)

- [ ] **Step 3: Commit changes**

```bash
git add -A && git commit -m "feat: integrate remote polling into start command"
```

---

**Plan complete and saved to `docs/superpowers/plans/2026-05-06-remote-polling-integration-plan.md`**

**Two execution options:**

**1. Subagent-Driven (recommended)** - I dispatch a fresh subagent per task, review between tasks, fast iteration

**2. Inline Execution** - Execute tasks in this session using executing-plans, batch execution with checkpoints

**Which approach?**
