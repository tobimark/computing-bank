use crate::grpc::client::LocalClient;
use crate::config::Config;

pub async fn run(prompt: &str) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let config = Config::load()?;
    let addr = format!("http://{}:{}",
        config.grpc.host,
        config.grpc.port
    );

    let mut client = LocalClient::connect(&addr).await?;

    println!("Prompt: {}", prompt);
    print!("Response: ");

    let response = client.chat(prompt).await?;
    println!("{}", response);

    Ok(())
}