use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Deserialize, Clone)]
pub struct Config {
    pub model: ModelConfig,
    pub grpc: GrpcConfig,
    #[serde(default)]
    pub model_params: ModelParams,
    #[serde(default)]
    pub remote: RemoteConfig,
    #[serde(default)]
    pub remote_grpc: RemoteGrpcConfig,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ModelConfig {
    pub models_dir: PathBuf,
    pub default_model: String,
    pub default_model_url: String,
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

#[derive(Debug, Deserialize, Clone)]
pub struct RemoteConfig {
    pub api_url: String,
    pub poll_interval_ms: u64,
}

#[derive(Debug, Deserialize, Clone)]
pub struct RemoteGrpcConfig {
    pub address: String,
    #[serde(default = "default_poll_interval")]
    pub poll_interval_ms: u64,
}

impl Default for RemoteGrpcConfig {
    fn default() -> Self {
        Self {
            address: "localhost:50051".to_string(),
            poll_interval_ms: default_poll_interval(),
        }
    }
}

fn default_poll_interval() -> u64 { 1000 }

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

impl Default for RemoteConfig {
    fn default() -> Self {
        Self {
            api_url: "http://localhost:8080/api/questions".to_string(),
            poll_interval_ms: 1000,
        }
    }
}

impl Config {
    pub fn load() -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let content = std::fs::read_to_string("config.toml")?;
        let config: Config = toml::from_str(&content)?;
        Ok(config)
    }

    pub fn grpc_addr(&self) -> String {
        format!("{}:{}", self.grpc.host, self.grpc.port)
    }
}
