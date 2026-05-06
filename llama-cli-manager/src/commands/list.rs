use crate::config::Config;

pub async fn run() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let config = Config::load()?;
    let models_dir = &config.model.models_dir;

    if !models_dir.exists() {
        println!("No models directory found");
        return Ok(());
    }

    let mut entries = std::fs::read_dir(models_dir)?
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.path().extension()
                .map(|ext| ext == "gguf" || ext == "bin")
                .unwrap_or(false)
        })
        .collect::<Vec<_>>();

    entries.sort_by_key(|e| e.file_name());

    if entries.is_empty() {
        println!("No models found");
        return Ok(());
    }

    println!("Available models:");
    for entry in entries {
        let name = entry.file_name();
        println!("  - {}", name.to_string_lossy());
    }

    Ok(())
}
