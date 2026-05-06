use crate::config::Config;
use std::sync::atomic::{AtomicU32, Ordering};
use tokio::process::Command;
use tokio::sync::Mutex;
use tokio::time::Duration;

pub struct ModelRunner {
    config: Config,
    current_model: Mutex<Option<String>>,
    pid: AtomicU32,
}

impl ModelRunner {
    pub fn new(config: Config) -> Self {
        Self {
            config,
            current_model: Mutex::new(None),
            pid: AtomicU32::new(0),
        }
    }

    pub async fn start(&self, model_name: &str) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let model_path = self.config.model.models_dir.join(model_name);

        if !model_path.exists() {
            return Err(format!("Model not found: {:?}", model_path).into());
        }

        let _ = self.stop().await;

        tracing::info!("Model loaded: {:?}", model_path);

        *self.current_model.lock().await = Some(model_name.to_string());

        Ok(())
    }

    /// 直接测试 llama-cli -p 模式的行为：验证进程在处理完 prompt 后是否会退出
    #[cfg(test)]
    async fn test_llama_cli_behavior() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let config = Config::load()?;
        let llama_path = &config.model.llama_cli_path;
        let model_path = config.model.models_dir.join(&config.model.default_model);
        let params = &config.model_params;

        let start = std::time::Instant::now();
        let test_timeout = Duration::from_secs(60);

        // 启动进程，-p 模式传入 prompt，加上 --single-turn 让处理完后退 出
        let mut child = Command::new(llama_path)
            .arg("-m")
            .arg(&model_path)
            .arg("-p")
            .arg("hello")
            .arg("-c")
            .arg(params.context_size.to_string())
            .arg("-n")
            .arg("20")
            .arg("-ngl")
            .arg(params.ngl.to_string())
            .arg("--log-disable")
            .arg("-fa")
            .arg("auto")
            .arg("--temp")
            .arg(params.temp.to_string())
            .arg("--top-k")
            .arg(params.top_k.to_string())
            .arg("--top-p")
            .arg(params.top_p.to_string())
            .arg("--single-turn")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()?;

        // 等待进程退出，最多 60 秒
        let wait_result = timeout(test_timeout, child.wait()).await;

        let elapsed = start.elapsed();
        println!("经过时间: {:?}", elapsed);

        match wait_result {
            Ok(Ok(status)) => {
                println!("进程已退出: {:?}", status);
                // 读取 stdout
                let mut stdout_buf = Vec::new();
                if let Some(stdout) = child.stdout {
                    let mut r = stdout;
                    r.read_to_end(&mut stdout_buf).await?;
                }
                let stdout_str = String::from_utf8_lossy(&stdout_buf);
                println!("stdout 长度: {}", stdout_buf.len());
                println!("stdout 内容:\n{}", stdout_str);
                Ok(())
            }
            Ok(Err(e)) => {
                println!("进程错误: {:?}", e);
                Err(format!("进程错误: {}", e).into())
            }
            Err(_) => {
                println!("60秒超时，进程未退出");
                let _ = child.kill().await;
                let _ = child.wait().await;
                // 读取已有输出
                let mut stdout_buf = Vec::new();
                if let Some(stdout) = child.stdout {
                    let mut r = stdout;
                    let _ = r.read_to_end(&mut stdout_buf).await;
                }
                let stdout_str = String::from_utf8_lossy(&stdout_buf);
                println!("超时时的 stdout ({} bytes):\n{}", stdout_buf.len(), stdout_str);
                Err("进程未在60秒内退出".into())
            }
        }
    }

    pub async fn infer(&self, prompt: &str) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
        let model_name = self.current_model.lock().await.clone()
            .ok_or("Model not started")?;
        let model_path = self.config.model.models_dir.join(&model_name);

        let params = &self.config.model_params;
        let llama_path = &self.config.model.llama_cli_path;

        tracing::info!("Running inference with llama-cli");
        let start = std::time::Instant::now();

        // 使用 --single-turn 让 llama-cli 处理完 prompt 后自动退出
        let output = Command::new(llama_path)
            .arg("-m")
            .arg(&model_path)
            .arg("-p")
            .arg(prompt)
            .arg("-c")
            .arg(params.context_size.to_string())
            .arg("-n")
            .arg(params.max_tokens.to_string())
            .arg("-ngl")
            .arg(params.ngl.to_string())
            .arg("--log-disable")
            .arg("-fa")
            .arg("auto")
            .arg("--temp")
            .arg(params.temp.to_string())
            .arg("--top-k")
            .arg(params.top_k.to_string())
            .arg("--top-p")
            .arg(params.top_p.to_string())
            .arg("--single-turn")
            .output()
            .await?;

        tracing::info!("llama-cli finished in {:?}, exit: {:?}", start.elapsed(), output.status);

        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            tracing::error!("Inference failed: {}", err);
            return Err(err.into());
        }

        let raw_output = String::from_utf8_lossy(&output.stdout).to_string();
        let result = Self::extract_response(&raw_output);
        tracing::info!("Inference completed, raw: {}, extracted: {}, took: {:?}", raw_output.len(), result.len(), start.elapsed());
        Ok(result)
    }

    /// 从 llama-cli 输出中提取纯回复文本
    /// 1. 找到 [End thinking] 位置，定位实际回复起点
    /// 2. 找到 [ Prompt: 位置，定位回复终点
    /// 3. 提取中间内容并清理
    fn extract_response(raw: &str) -> String {
        // 查找回复内容的起止位置
        let start_marker = "[End thinking]";
        let end_marker = "[ Prompt:";

        let start_pos = raw.find(start_marker)
            .map(|p| p + start_marker.len())
            .unwrap_or(0);

        let end_pos = raw.find(end_marker).unwrap_or(raw.len());

        if start_pos >= end_pos {
            // 格式不匹配，返回原始内容
            return raw.trim().to_string();
        }

        // 提取中间内容
        let mut content = raw[start_pos..end_pos].to_string();

        // 清理前后空白和换行
        content = content.trim().to_string();

        // 移除 "> prompt" 回显行（如果开头有的话）
        if content.starts_with('>') {
            if let Some(newline_pos) = content.find('\n') {
                content = content[newline_pos..].trim().to_string();
            }
        }

        content
    }

    pub async fn stop(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        *self.current_model.lock().await = None;
        self.pid.store(0, Ordering::SeqCst);
        Ok(())
    }

    pub async fn is_running(&self) -> bool {
        self.current_model.lock().await.is_some()
    }

    pub async fn get_current_model(&self) -> Option<String> {
        self.current_model.lock().await.clone()
    }

    pub fn get_pid(&self) -> Option<u32> {
        let pid = self.pid.load(Ordering::SeqCst);
        if pid == 0 { None } else { Some(pid) }
    }
}

/// TDD 测试：验证 llama-cli -p 模式在处理完 prompt 后是否会退出
#[tokio::test]
async fn test_llama_cli_prompt_mode_exits() {
    let config = Config::load().expect("Failed to load config");
    let llama_path = &config.model.llama_cli_path;
    let model_path = config.model.models_dir.join(&config.model.default_model);
    let params = &config.model_params;

    let start = std::time::Instant::now();
    let test_timeout = Duration::from_secs(60);

    println!("启动 llama-cli 测试...");
    println!("模型: {:?}", model_path);

    let mut child = Command::new(llama_path)
        .arg("-m")
        .arg(&model_path)
        .arg("-p")
        .arg("hello")
        .arg("-c")
        .arg(params.context_size.to_string())
        .arg("-n")
        .arg("20")
        .arg("-ngl")
        .arg(params.ngl.to_string())
        .arg("--log-disable")
        .arg("-fa")
        .arg("auto")
        .arg("--temp")
        .arg(params.temp.to_string())
        .arg("--top-k")
        .arg(params.top_k.to_string())
        .arg("--top-p")
        .arg(params.top_p.to_string())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("Failed to spawn llama-cli");

    let wait_result = timeout(test_timeout, child.wait()).await;
    let elapsed = start.elapsed();

    println!("经过时间: {:?}", elapsed);

    match wait_result {
        Ok(Ok(status)) => {
            println!("✓ 进程在 {:?} 内正常退出: {:?}", elapsed, status);
            // 读取 stdout
            let mut stdout_buf = Vec::new();
            if let Some(stdout) = child.stdout {
                let mut r = stdout;
                let _ = r.read_to_end(&mut stdout_buf).await;
            }
            let stdout_str = String::from_utf8_lossy(&stdout_buf);
            println!("stdout ({} bytes):\n{}", stdout_buf.len(), stdout_str);

            // 如果进程成功退出，测试通过
            assert!(status.success(), "进程应该成功退出");
        }
        Ok(Err(e)) => {
            panic!("进程错误: {:?}", e);
        }
        Err(_) => {
            // 超时，kill 进程
            let _ = child.kill().await;
            let _ = child.wait().await;

            // 读取已有的 stdout
            let mut stdout_buf = Vec::new();
            if let Some(stdout) = child.stdout {
                let mut r = stdout;
                let _ = r.read_to_end(&mut stdout_buf).await;
            }
            let stdout_str = String::from_utf8_lossy(&stdout_buf);
            println!("超时时的 stdout ({} bytes):\n{}", stdout_buf.len(), stdout_str);

            // BUG 复现：llama-cli -p 模式处理完 prompt 后不退出
            panic!("BUG: llama-cli -p 模式处理完 prompt {} 秒后仍未退出", elapsed.as_secs());
        }
    }
}

/// TDD 测试：验证 ModelRunner.infer() 能正确工作
/// 使用 polling + try_wait 方式读取 stdout，不依赖 wait() 退出
#[tokio::test]
async fn test_model_runner_infer_returns_output() {
    let config = Config::load().expect("Failed to load config");
    let runner = ModelRunner::new(config);

    // 启动模型
    let start_model = std::time::Instant::now();
    runner.start("Qwen3-0.6B-Q8_0.gguf").await.expect("Failed to start model");
    println!("模型启动耗时: {:?}", start_model.elapsed());

    // 调用 infer（新的 polling 实现）
    let infer_start = std::time::Instant::now();
    let result = runner.infer("Hello").await;
    let infer_elapsed = infer_start.elapsed();

    println!("infer 耗时: {:?}", infer_elapsed);
    println!("infer 结果长度: {}", result.as_ref().map(|s| s.len()).unwrap_or(0));

    // 验证结果
    match result {
        Ok(output) => {
            println!("✓ infer 成功，输出长度: {} bytes", output.len());
            println!("输出内容:\n{}", output);
            assert!(!output.is_empty(), "输出不应为空");
        }
        Err(e) => {
            panic!("infer 失败: {}", e);
        }
    }
}