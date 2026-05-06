use crate::grpc::proto::llama::{llama_service_client::LlamaServiceClient, Question};
use tonic::transport::Channel;

pub struct LocalClient {
    client: LlamaServiceClient<Channel>,
}

impl LocalClient {
    pub async fn connect(addr: &str) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let client = LlamaServiceClient::connect(addr.to_string()).await?;
        Ok(Self { client })
    }

    pub async fn chat(&mut self, prompt: &str) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
        let request = Question {
            id: "cli".to_string(),
            prompt: prompt.to_string(),
        };
        let response = self.client.chat(request).await?;
        Ok(response.into_inner().content)
    }

    pub async fn shutdown(&mut self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        use crate::grpc::proto::llama::Empty;
        self.client.shutdown(Empty {}).await?;
        Ok(())
    }
}