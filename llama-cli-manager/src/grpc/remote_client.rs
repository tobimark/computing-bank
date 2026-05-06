use crate::config::RemoteGrpcConfig;
use crate::grpc::proto::llama::{llama_service_client::LlamaServiceClient, Answer, Empty, Task};
use tonic::transport::Channel;

pub struct RemoteGrpcClient {
    client: LlamaServiceClient<Channel>,
    poll_interval_ms: u64,
}

impl RemoteGrpcClient {
    pub async fn connect(config: &RemoteGrpcConfig) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let client = LlamaServiceClient::connect(format!("http://{}", config.address)).await?;
        Ok(Self {
            client,
            poll_interval_ms: config.poll_interval_ms,
        })
    }

    pub async fn poll_task(&mut self) -> Result<Option<Task>, Box<dyn std::error::Error + Send + Sync>> {
        let request = Empty {};
        match self.client.poll_task(request).await {
            Ok(response) => Ok(Some(response.into_inner())),
            Err(status) if status.code() == tonic::Code::NotFound => Ok(None),
            Err(e) => Err(Box::new(e)),
        }
    }

    pub async fn submit_answer(&mut self, answer: &Answer) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        self.client.submit_answer(answer.clone()).await?;
        Ok(())
    }
}