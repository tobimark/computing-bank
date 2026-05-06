# Llama CLI Manager - 设计文档

## 1. 项目概述

- **项目名称**: Llama CLI Manager (简称 LCM)
- **项目类型**: Rust CLI 工具
- **核心功能**: 管理 llama.cpp 模型的下载、启动、运行，提供 gRPC 接口供远程服务器调度问答任务
- **目标平台**: Windows 优先（后续扩展 Linux/macOS）

## 2. 功能需求

### 2.1 命令列表

| 命令 | 功能 | 说明 |
|------|------|------|
| `download <url> [--name <name>]` | 下载模型 | 从 HTTP URL 下载模型文件到 models 目录 |
| `start [--model <name>]` | 启动模型 | 启动 llama-cli 进程 + gRPC server |
| `stop` | 停止模型 | 仅停止 llama-cli 进程，文件保留 |
| `delete <model-name>` | 删除模型 | 删除指定模型文件 |
| `switch <model-name>` | 切换模型 | 停止当前模型，加载新模型 |
| `list` | 列出模型 | 显示已下载的模型列表 |

### 2.2 通信架构（Mode B: CLI 轮询远程服务器）

- **CLI 角色**: 启动 gRPC server 监听端口，同时作为 HTTP 客户端轮询远程服务器
- **轮询机制**: CLI 定时向远程服务器的 `/api/questions` 端点拉取问题
- **回答提交**: 推理完成后通过 `/api/answers` 端点提交回答
- **端口**: 配置文件中指定（默认 50051）
- **轮询间隔**: 配置文件中指定（默认 1000ms）

**消息格式**:
```json
// GET /api/questions (轮询获取)
{"id": "q1", "prompt": "用户问题"}

// POST /api/answers (提交回答)
{"id": "q1", "content": "模型回答"}
```

### 2.3 进程状态管理

- 使用 PID 文件记录运行中的 llama-cli 进程（跨平台）
- Windows: `%LOCALAPPDATA%\llama-cli-manager\runner.pid`
- Linux/macOS: `~/.local/share/llama-cli-manager/runner.pid`
- `stop` 命令通过 PID 文件找到并终止进程
- `switch` 命令先 stop 再 start

### 2.4 llama-cli 调用参数

```bash
./llama-cli -m models/qwen3-0.6b-q8_0.gguf \
  --temp 0.6 --top-k 20 --top-p 0.95 \
  -c 40960 -n 32768 -ngl 99 --log-disable \
  -fa -sm row --jinja --color
```

### 2.5 模型下载

- 支持直接 HTTP URL 下载
- 支持 ModelScope 路径格式: `Qwen/Qwen3-0.6B-GGUF/Qwen3-0.6B-Q8_0.gguf`
- 自动从 URL 提取文件名，保存到 `models_dir`

## 3. 技术方案

### 3.1 依赖

- **tokio**: 异步 runtime
- **tonic**: gRPC 实现
- **reqwest**: HTTP 下载
- **clap**: CLI 参数解析
- **tracing**: 日志输出

### 3.2 llama.cpp 集成方式

- **subprocess 调用预编译二进制**（轻量化）
- llama-cli 作为 tokio 子进程管理
- stdin/stdout 通信

### 3.3 目录结构

```
.
├── src/
│   ├── main.rs           # CLI 入口，命令解析
│   ├── commands/          # 命令实现
│   │   ├── download.rs   # download 命令
│   │   ├── start.rs      # start 命令
│   │   ├── stop.rs       # stop 命令
│   │   ├── delete.rs     # delete 命令
│   │   ├── switch.rs     # switch 命令
│   │   └── list.rs       # list 命令
│   ├── model/
│   │   └── runner.rs     # llama-cli subprocess 管理
│   ├── grpc/
│   │   ├── server.rs     # gRPC server 实现
│   │   └── proto/        # .proto 文件
│   │       └── llama.proto
│   └── config.rs         # 配置文件加载
├── Cargo.toml
├── config.toml           # 配置文件
└── docs/
    └── specs/
```

### 3.4 配置文件

```toml
# config.toml
[model]
models_dir = "./models"          # 模型存放目录
default_model = ""                # 默认模型
llama_cli_path = "./llama-cli.exe" # llama-cli 路径（可执行文件放在同目录或 PATH 中）

[grpc]
host = "0.0.0.0"
port = 50051

[model_params]
# 默认参数，可覆盖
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

### 3.5 目录结构

```
llama-cli-manager/
├── Cargo.toml
├── config.toml
├── src/
│   ├── main.rs           # CLI 入口，命令解析
│   ├── config.rs         # 配置文件加载
│   ├── state.rs          # 全局状态管理（PID 文件）
│   ├── commands/
│   │   ├── mod.rs
│   │   ├── download.rs   # download 命令
│   │   ├── start.rs      # start 命令
│   │   ├── stop.rs       # stop 命令
│   │   ├── delete.rs     # delete 命令
│   │   ├── switch.rs     # switch 命令
│   │   └── list.rs       # list 命令
│   ├── model/
│   │   ├── mod.rs
│   │   └── runner.rs     # llama-cli subprocess 管理
│   └── grpc/
│       ├── mod.rs
│       ├── server.rs     # gRPC server 实现
│       ├── client.rs     # 轮询客户端
│       └── proto/
│           └── llama.proto
```

### 3.6 依赖（Rust Crates）

| Crate | 用途 |
|-------|------|
| tokio | 异步 runtime |
| tonic | gRPC 实现 |
| prost | protobuf 编译 |
| clap | CLI 参数解析 |
| reqwest | HTTP 客户端（轮询 + 下载） |
| tracing | 日志输出 |
| dirs | 跨平台路径（状态目录） |
| parking_lot | 更现代的同步原语 |

## 4. 待确认

1. **模型文件 URL**: 用户传入，支持 ModelScope 路径格式
2. **llama-cli 可执行文件**: 用户自行准备，放置在同目录或配置路径

## 5. 后续扩展

- [ ] 自动下载 llama-cli
- [ ] 模型版本管理
- [ ] 多模型并行（当前版本不支持）
- [ ] gRPC 认证
