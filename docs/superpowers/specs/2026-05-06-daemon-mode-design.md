# Llama CLI Manager - Daemon 模式设计

## 背景

当前 `start` 和 `infer` 命令各自运行在不同进程，共享状态丢失。需要引入守护进程模式。

## 架构

```
                    本地 (Windows)
┌──────────────────────────────────────────────┐
│                   Daemon                      │
│                                              │
│  CLI ──gRPC──▶ Server (:38427)               │
│                    │                          │
│                    ▼                          │
│               ModelRunner                    │
│                    │                          │
│                    ▼                          │
│  Client ──gRPC──▶ 远程服务器 (未部署)          │
│                                              │
└──────────────────────────────────────────────┘
```

## 组件职责

### gRPC Server (本地)
- 端口: `127.0.0.1:38427`
- 接收 CLI 命令
- 服务定义见 `proto/llama.proto`

### gRPC Client (远程)
- 连接远程 gRPC 服务器
- 配置项: `remote_grpc.address`
- 轮询间隔: `remote_grpc.poll_interval_ms`

### ModelRunner
- 管理 llama-cli 进程
- 处理推理请求

### PollingLoop
- 定期从远程获取任务
- 将任务交给 ModelRunner 处理

## 配置项 (config.toml)

```toml
[model]
models_dir = ".\\models"
default_model = "Qwen3-0.6B-Q8_0.gguf"
llama_cli_path = ".\\llama-b9037-bin-win-cpu-x64\\llama-cli.exe"

[grpc]
host = "127.0.0.1"
port = 38427

[remote_grpc]
address = "localhost:50051"  # TODO: 替换为实际远程地址
poll_interval_ms = 1000

[model_params]
ngl = 99
temp = 0.6
top_k = 20
top_p = 0.95
context_size = 40960
max_tokens = 32768
```

## Proto 定义

```protobuf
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

## 服务接口

| 方法 | 方向 | 用途 |
|------|------|------|
| `Chat(Question) -> Answer` | CLI → Daemon | 发送 prompt 获取推理结果 |
| `Shutdown()` | CLI → Daemon | 停止守护进程 |
| 远程任务获取 | Daemon → Remote | 轮询远程 gRPC 服务 |

## 实现计划

1. 新增 `daemon.rs` - 管理守护进程生命周期
2. 修改 `start.rs` - 启动守护进程而非前台运行
3. 修改 `grpc/server.rs` - 实现 gRPC Server 处理 Chat/Shutdown
4. 新增 `grpc/remote_client.rs` - 连接远程 gRPC 服务
5. 修改 `infer.rs` - 通过 gRPC 调用 Daemon
6. 修改 `stop.rs` - 通过 gRPC 调用 Shutdown

## 数据流

### CLI infer 流程
```
infer "你好" → gRPC Chat → Daemon Server → ModelRunner → Response
```

### 远程任务流程
```
PollingLoop → Remote gRPC → 获取任务 → ModelRunner → 提交答案 → Remote gRPC
```

## 注意事项

- gRPC Server 使用 `127.0.0.1` 绑定，仅接受本地连接
- 远程 gRPC 地址配置化，便于环境切换
- PID 文件用于守护进程唯一性检测