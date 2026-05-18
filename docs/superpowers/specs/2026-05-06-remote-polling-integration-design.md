# Remote Polling Integration Design

## 1. 概述

- **项目**: llama-cli-manager
- **功能**: `start` 命令集成 remote-server 轮询客户端
- **目标**: `start` 运行后自动连接 remote-server，持续获取任务、推理、提交答案

## 2. 架构

```
start 命令
  ├── Daemon (后台运行)
  │     ├── 本地 gRPC server (监听 50051)
  │     │     └── 接收 Chat 请求 → runner.infer()
  │     └── 轮询循环 (并发运行)
  │           ├── poll_task() → 获取任务
  │           ├── runner.infer() → 推理
  │           └── submit_answer() → 提交答案
  └── 阻塞直到 shutdown 信号
```

## 3. 配置

`config.toml` 新增配置：

```toml
[remote_grpc]
address = "localhost:50052"
poll_interval_ms = 5000
```

## 4. 实现

### 4.1 Daemon 结构体新增字段

```rust
pub struct Daemon {
    config: Config,
    runner: Arc<ModelRunner>,
    shutdown_tx: Arc<Mutex<Option<oneshot::Sender<()>>>>,
    remote_client: Arc<Mutex<Option<RemoteGrpcClient>>>, // 新增
}
```

### 4.2 轮询循环逻辑

1. 启动时尝试连接 remote-server
2. 如果连接失败，每 5 秒重试，打印 "Waiting for remote server..."
3. 连接成功后进入轮询循环：
   - `poll_task()` 获取任务
   - 如果有任务 → `runner.infer()` 推理 → `submit_answer()` 提交
   - 如果 NotFound → 等待 5 秒后继续轮询
   - 如果连接错误 → 重新连接

### 4.3 推理流程

调用 `runner.infer(&task.prompt)`，直接复用已有的 `infer` 实现：

```rust
let result = runner.infer(&task.prompt).await?;
let answer = Answer {
    id: task.id,
    content: result,
    done: true,
};
client.submit_answer(&answer).await?;
```

### 4.4 日志输出

| 场景 | 日志 |
|------|------|
| 等待连接 | `Waiting for remote server at {address}...` |
| 连接失败 | `Connection failed: {error}, retrying...` |
| 获取任务 | `Polled task: {id} - {prompt}` |
| 推理完成 | `Inference completed, {n} chars` |
| 提交答案 | `Answer submitted for task {id}` |
| 无任务 | `No tasks, waiting...` |
| 服务器离线 | `Remote server disconnected, reconnecting...` |

## 5. 文件修改

- `src/daemon.rs` — 添加轮询逻辑
- `src/commands/start.rs` — 传入 remote_grpc 配置
