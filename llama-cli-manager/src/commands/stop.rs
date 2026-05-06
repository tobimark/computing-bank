use crate::grpc::client::LocalClient;
use crate::config::Config;

pub async fn run() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let config = Config::load()?;
    let addr = format!("http://{}:{}",
        config.grpc.host,
        config.grpc.port
    );

    let mut client = LocalClient::connect(&addr).await?;
    client.shutdown().await?;

    println!("Daemon stopped");
    Ok(())
}
