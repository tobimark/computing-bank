use crate::config::Config;
use std::path::PathBuf;

pub async fn run(model_name: &str) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let config = Config::load()?;
    let model_path: PathBuf = config.model.models_dir.join(model_name);

    if !model_path.exists() {
        return Err(format!("Model not found: {:?}", model_path).into());
    }

    tracing::info!("Deleting model: {:?}", model_path);
    std::fs::remove_file(&model_path)?;
    tracing::info!("Model deleted");

    Ok(())
}
