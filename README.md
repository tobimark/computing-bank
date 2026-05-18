# Computing Bank

管理 llama.cpp CLI 工具的客户端 CLI 应用，以及用于测试 gRPC 通信的简单远程服务器。

## 项目结构

```
computing-bank/
├── llama-cli-manager/  # 管理 llama.cpp CLI 工具的客户端 CLI 应用
└── remote-server/      # 用于测试 gRPC 通信的简单远程服务器
```

## 前置条件

- Rust 1.70+
- [protoc](https://github.com/protocolbuffers/protobuf/releases) (Protocol Buffers 编译器)

## 下载和配置 protoc

1. 从 [protobuf releases](https://github.com/protocolbuffers/protobuf/releases) 下载 `protoc-*.zip`
2. 解压到项目目录（如 `llama-cli-manager/protoc-35.0-rc-1-win64/`）
3. 设置环境变量：

```bash
# Windows
set PROTOC=<protoc路径>

# Linux/macOS
export PROTOC=/path/to/protoc
```

## 下载和配置 llama.cpp

### 方式一：使用项目提供的压缩包

从 [llama.cpp releases](https://github.com/ggerganov/llama.cpp/releases) 下载预编译的二进制文件，解压到 `llama-cli-manager/` 目录下。

项目已提供的版本（需解压）：
- `llama-b9037-bin-win-cpu-x64.zip` - CPU 版本
- `llama-b9037-bin-win-cuda-12.4-x64.zip` - CUDA 版本
- `llama-b9037-bin-win-vulkan-x64.zip` - Vulkan 版本

解压后将得到 `llama-b9037-bin-win-cpu-x64/` 目录。

### 方式二：手动下载

1. 从 [llama.cpp releases](https://github.com/ggerganov/llama.cpp/releases) 下载对应版本
2. 解压到 `llama-cli-manager/` 目录
3. 修改 `config.toml` 中的 `llama_cli_path` 为实际路径

## 配置 config.toml

```toml
[model]
models_dir = "./models"                          # 模型存放目录
default_model = "Qwen3-0.6B-Q8_0.gguf"           # 默认模型
llama_cli_path = "./llama-b9037-bin-win-cpu-x64/llama-cli.exe"  # llama-cli 路径

[grpc]
host = "0.0.0.0"
port = 50051

[model_params]
ngl = 99          # GPU 层数 (0 = 仅 CPU)
temp = 0.6         # 温度参数
max_tokens = 512   # 最大输出 token 数
# ...

[remote_grpc]
address = "localhost:50052"
poll_interval_ms = 1000
```

## 构建

### 前置配置

设置 `PROTOC` 环境变量，指向 protoc 可执行文件路径：

```bash
# Windows
set PROTOC=<protoc路径>

# Linux/macOS
export PROTOC=/path/to/protoc
```

### llama-cli-manager

```bash
cd llama-cli-manager
set PROTOC=<protoc路径>
cargo build
```

### remote-server

```bash
cd remote-server
set PROTOC=<protoc路径>
cargo build
```

## 运行测试

```bash
cd llama-cli-manager
cargo test
```