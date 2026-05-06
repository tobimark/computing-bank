use crate::config::Config;
use indicatif::{ProgressBar, ProgressStyle};
use std::path::PathBuf;

pub async fn run(url: &str, name: Option<&str>) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let config = Config::load()?;
    let models_dir = config.model.models_dir.clone();
    let default_model = config.model.default_model.clone();

    std::fs::create_dir_all(&models_dir)?;

    let download_url = if url.is_empty() {
        if config.model.default_model_url.is_empty() {
            return Err("No download URL provided. Usage: lcm download <url>".into());
        }
        config.model.default_model_url.clone()
    } else {
        url.to_string()
    };

    let output_name = if url.is_empty() {
        let name_from_url = download_url.split('/').last().unwrap_or("model.gguf");
        name.map(PathBuf::from).unwrap_or_else(|| PathBuf::from(name_from_url))
    } else if url.ends_with(".gguf") || url.ends_with(".bin") {
        let name_from_url = url.split('/').last().unwrap_or("model.gguf");
        name.map(PathBuf::from).unwrap_or_else(|| PathBuf::from(name_from_url))
    } else {
        let file_name = name.map(|n| n.to_string())
            .unwrap_or_else(|| url.split('/').last().unwrap_or("model.gguf").to_string());
        PathBuf::from(file_name)
    };

    let output_path = models_dir.join(&output_name);

    let client = reqwest::Client::new();
    let response = client.get(&download_url)
        .header("User-Agent", "Mozilla/5.0")
        .send().await?;

    if !response.status().is_success() {
        return Err(format!("Download failed: {} - {}", response.status(), download_url).into());
    }

    let total_size = response.content_length().unwrap_or(0);

    let pb = ProgressBar::new(total_size);
    pb.set_style(ProgressStyle::default_bar()
        .template("{spinner:.green} [{elapsed_precise}] [{bar:40.green/dim}] {bytes}/{total_bytes} ({bytes_per_sec}, ETA: {eta}) - {msg}")?
        .progress_chars("██░"));
    pb.set_message(output_name.to_string_lossy().to_string());

    use tokio::io::AsyncWriteExt;
    if output_path.exists() {
        println!("File already exists: {}", output_path.display());
        return Ok(());
    }
    let mut file = tokio::fs::File::create(&output_path).await?;
    let mut stream = response.bytes_stream();

    while let Some(chunk) = futures::StreamExt::next(&mut stream).await {
        let chunk = chunk?;
        file.write_all(&chunk).await?;
        pb.inc(chunk.len() as u64);
    }

    pb.finish_with_message("Done!");
    Ok(())
}