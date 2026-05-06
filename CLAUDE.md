# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## 项目概述

本仓库包含两个 Rust 项目：
- `llama-cli-manager/` - 管理 llama.cpp CLI 工具的客户端 CLI 应用
- `remote-server/` - 用于测试 gRPC 通信的简单远程服务器

## 构建命令

### 前置条件
需要安装 `protoc` (Protocol Buffers 编译器)。项目使用 `D:/workspace/computing-bank/llama-cli-manager/protoc-35.0-rc-1-win64/bin/protoc.exe`

### 编译
```bash
# 编译 llama-cli-manager
cd D:/workspace/computing-bank/llama-cli-manager
set PROTOC=D:\workspace\computing-bank\llama-cli-manager\protoc-35.0-rc-1-win64\bin\protoc.exe
cargo build

# 编译 remote-server
cd D:/workspace/computing-bank/remote-server
set PROTOC=D:\workspace\computing-bank\llama-cli-manager\protoc-35.0-rc-1-win64\bin\protoc.exe
cargo build
```

### 运行测试
```bash
cd D:/workspace/computing-bank/llama-cli-manager
cargo test
```

## 分支说明

- `master` - 主分支，稳定版本
- `dev` - 开发分支，包含新功能

## 架构说明

### llama-cli-manager 核心组件

```
main.rs           # CLI 入口，命令解析 (download/start/stop/delete/switch/list/infer)
├── config.rs     # 配置加载 (config.toml)
├── state.rs      # 全局状态管理 (PID 文件)
├── daemon.rs     # 守护进程模式
├── commands/     # 各命令实现
│   ├── download.rs # 下载模型
│   ├── start.rs   # 启动模型 + gRPC server
│   ├── infer.rs   # 直接调用推理
│   └── ...
├── model/
│   └── runner.rs # llama-cli 子进程管理、推理
└── grpc/
    ├── server.rs       # gRPC server (接收 chat 请求，调用 ModelRunner)
    ├── client.rs       # 本地 gRPC 客户端 (用于测试)
    └── remote_client.rs # 远程轮询客户端
```

### 通信协议 (llama.proto)

gRPC 服务定义在 `llama-cli-manager/src/grpc/proto/llama.proto`：

```protobuf
service LlamaService {
  rpc Chat(Question) returns (Answer);       // 推理
  rpc Shutdown(Empty) returns (Empty);       // 关闭
  rpc PollTask(Empty) returns (Task);       // 轮询任务 (remote-server 用)
  rpc SubmitAnswer(Answer) returns (Empty); // 提交答案
  rpc GetStats(Empty) returns (Stats);       // 统计
}
```

### 推理流程

1. `commands/start.rs` 启动 `ModelRunner` 加载模型
2. 启动 `LlamaServer` gRPC server 监听端口
3. 客户端通过 gRPC `Chat` 调用发送 prompt
4. `ModelRunner.infer()` 启动 `llama-cli -p <prompt>` 子进程
5. 解析子进程 stdout 输出，返回推理结果

### remote-server 项目

独立的 gRPC 服务器，用于测试客户端-服务器通信：
- 监听 `0.0.0.0:50052`
- 实现 `PollTask`、`SubmitAnswer`、`GetStats` RPC
- 内存中维护固定任务列表
- 用于验证 `RemoteGrpcClient` 的轮询逻辑

### 配置文件 (config.toml)

```toml
[model]
models_dir = "./models"
default_model = "Qwen3-0.6B-Q8_0.gguf"
default_model_url = "https://www.modelscope.cn/models/Qwen/Qwen3-0.6B-GGUF/file/view/master/Qwen3-0.6B-Q8_0.gguf"
llama_cli_path = "./llama-b9037-bin-win-cpu-x64/llama-cli.exe"

[grpc]
host = "127.0.0.1"
port = 38427

[model_params]
ngl = 0
temp = 0.6
top_k = 20
top_p = 0.95
context_size = 2048
max_tokens = 512

[remote_grpc]
address = "localhost:50052"
poll_interval_ms = 1000
```
