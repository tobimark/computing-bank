use crate::state::get_state;

pub async fn run(model_name: &str) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let state = get_state().ok_or("State not initialized")?;

    let runner = state.runner.lock().clone()
        .ok_or("No model running. Use 'start' command first.")?;

    let previous_model = runner.get_current_model().await;

    if state.read_pid()?.is_some() {
        state.clear_pid()?;
        crate::commands::stop::run().await?;
    }

    if let Err(e) = runner.start(model_name).await {
        if let Some(prev) = previous_model {
            tracing::warn!("Failed to start new model, rolling back to previous: {}", prev);
            let _ = runner.start(&prev).await;
            if let Some(pid) = runner.get_pid() {
                let _ = state.write_pid(pid);
            }
        }
        return Err(e);
    }

    *state.runner.lock() = Some(runner.clone());

    if let Some(pid) = runner.get_pid() {
        state.write_pid(pid)?;
    }

    Ok(())
}