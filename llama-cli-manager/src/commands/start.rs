use crate::config::Config;
use crate::daemon::Daemon;
use crate::model::runner::ModelRunner;
use std::sync::Arc;

pub async fn run(model: Option<&str>) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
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

    let mut daemon = Daemon::new(config.clone(), runner, config.remote_grpc.clone());
    daemon.run().await?;

    Ok(())
}