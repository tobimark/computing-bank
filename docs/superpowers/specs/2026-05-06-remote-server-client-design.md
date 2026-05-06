# 远程服务器与客户端交互设计与实现

## 1. 项目概述

- **项目名称**: Remote Llama Server (简称 RLS)
- **项目类型**: 简单 gRPC 服务器
- **核心功能**: 为 llama-cli-manager 客户端提供任务轮询接口，验证 gRPC 连接和交互
- **目标**: 验证客户端与服务器的通信链路，无需复杂任务管理

## 2. 系统架构

```
┌─────────────────┐         gRPC          ┌─────────────────┐
│  llama-cli-     │◄──────────────────►│  Remote Llama   │
│  manager        │                      │  Server         │
│  (Client)       │                      │  (Server)       │
└─────────────────┘                      └─────────────────┘
       │                                          │
       │  poll_task() →  PollTask RPC            │
       │  submit_answer() → SubmitAnswer RPC     │
       │                                          │
       ▼                                          ▼
  ModelRunner                                 In-Memory
  (llama-cli inference)                      Task Queue
```

## 3. 通信协议

使用现有 gRPC 协议 `llama.proto`：

```protobuf
service LlamaService {
  // 轮询获取任务
  rpc PollTask(Empty) returns (Task);
  // 提交答案
  rpc SubmitAnswer(Answer) returns (Empty);
  // 获取统计（调试用）
  rpc GetStats(Empty) returns (Stats);
}

message Task {
  string id = 1;
  string prompt = 2;
}

message Answer {
  string id = 1;
  string content = 2;
  bool done = 3;
}

message Stats {
  int32 total_tasks = 1;
  int32 pending_tasks = 2;
  int32 completed_tasks = 3;
}

message Empty {}
```

## 4. 服务器功能

### 4.1 核心功能

| RPC 方法 | 功能 | 状态码 |
|---------|------|--------|
| `PollTask` | 返回下一个待处理任务，标记为"处理中" | 已实现 |
| `SubmitAnswer` | 接收答案，标记任务为"已完成" | 已实现 |
| `GetStats` | 返回统计信息（待开发） | 可选 |

### 4.2 任务队列

- **存储方式**: 内存向量 `Vec<TaskState>`
- **任务状态**: `Pending` → `Processing` → `Completed`
- **固定任务列表** (测试用):
  - Task #1: "Hello, how are you?"
  - Task #2: "What is the capital of France?"
  - Task #3: "Explain photosynthesis in one sentence."

### 4.3 并发处理

- 每个 `PollTask` 调用独立处理
- 服务器维护任务状态，防止重复分配
- 客户端需在推理完成后调用 `SubmitAnswer`

## 5. 客户端功能

### 5.1 客户端改动

**文件**: `src/grpc/remote_client.rs`

```rust
// RemoteGrpcClient 新增方法
pub async fn poll_task(&mut self) -> Result<Option<Task>, Box<dyn std::error::Error + Send + Sync>> {
    // 调用服务器 PollTask RPC
    // 返回 None 表示无待处理任务
}

pub async fn submit_answer(&mut self, answer: Answer) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // 调用服务器 SubmitAnswer RPC
}
```

### 5.2 轮询循环

```
loop:
    1. client.poll_task() → 获取任务
    2. if task is None:
         sleep(poll_interval_ms)
         continue
    3. runner.infer(task.prompt) → 模型推理
    4. client.submit_answer(answer) → 提交答案
    5. sleep(poll_interval_ms)
```

## 6. 目录结构

```
llama-cli-manager/
├── src/
│   └── grpc/
│       ├── remote_client.rs   # 客户端轮询实现
│       └── server.rs          # gRPC 服务器实现（新增）
├── proto/
│   └── llama.proto            # 协议定义（新增 Task/Stats/Empty）
```

**新增服务器项目**:
```
computing-bank/
├── llama-cli-manager/
└── remote-server/              # 独立项目，放置在父目录
    ├── Cargo.toml
    ├── src/
    │   └── main.rs             # 服务器入口
    └── proto/
        └── llama.proto         # 协议定义（与客户端共享）
```

## 7. 实现步骤

### Step 1: 更新 proto 文件

新增 `Task`、`Stats` 消息类型和 `PollTask`、`SubmitAnswer`、`GetStats` RPC 方法。

### Step 2: 实现服务器

- 创建 `remote-server/` 项目
- 实现 `PollTask`: 返回任务并标记状态
- 实现 `SubmitAnswer`: 接收答案并更新状态
- 实现 `GetStats`: 返回统计信息

### Step 3: 实现客户端轮询

- 实现 `RemoteGrpcClient::poll_task()`
- 实现 `RemoteGrpcClient::submit_answer()`
- 可选: 在 daemon 或 start 命令中集成轮询循环

### Step 4: 测试验证

- 启动服务器 `remote-server`
- 启动客户端 `lcm start`
- 验证任务轮询和答案提交

## 8. 配置项

**客户端 `config.toml`**:
```toml
[remote_grpc]
address = "localhost:50052"    # 服务器地址
poll_interval_ms = 1000        # 轮询间隔
```

**服务器**:
- 监听地址: `0.0.0.0:50052`
- 无需配置文件，任务列表硬编码

## 9. 限制与后续扩展

**当前限制**:
- 任务列表固定，不可动态添加
- 无认证机制
- 服务器重启后任务状态重置

**后续扩展**:
- [ ] 动态任务队列（数据库持久化）
- [ ] gRPC 认证
- [ ] 服务器高可用
- [ ] 客户端重连机制
