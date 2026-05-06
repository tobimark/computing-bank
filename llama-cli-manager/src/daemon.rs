use crate::config::Config;
use crate::grpc::proto::llama::llama_service_server::LlamaServiceServer;
// use crate::grpc::remote_client::RemoteGrpcClient;
use crate::grpc::server::LlamaServer;
use crate::model::runner::ModelRunner;
use std::sync::Arc;
use tokio::sync::{oneshot, Mutex};
use tonic::transport::Server;

pub struct Daemon {
    config: Config,
    runner: Arc<ModelRunner>,
    shutdown_tx: Arc<Mutex<Option<oneshot::Sender<()>>>>,
}

impl Daemon {
    pub fn new(config: Config, runner: Arc<ModelRunner>) -> Self {
        Self {
            config,
            runner,
            shutdown_tx: Arc::new(Mutex::new(None)),
        }
    }

    pub async fn run(&mut self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let (shutdown_tx, shutdown_rx) = oneshot::channel();
        *self.shutdown_tx.lock().await = Some(shutdown_tx);

        let addr = format!(
            "{}:{}",
            self.config.grpc.host,
            self.config.grpc.port
        ).parse()?;

        let llama_server = LlamaServer::new(self.runner.clone(), self.shutdown_tx.clone());
        let svc = LlamaServiceServer::new(llama_server);

        let handle = tokio::spawn(async move {
            Server::builder()
                .add_service(svc)
                .serve(addr)
                .await
        });

        // 等待 shutdown 信号
        let _ = shutdown_rx.await;
        let _ = handle.await;

        Ok(())
    }

    pub fn shutdown(&self) {
        let tx = self.shutdown_tx.clone();
        tokio::spawn(async move {
            let mut guard = tx.lock().await;
            if let Some(sender) = guard.take() {
                let _ = sender.send(());
            }
        });
    }
}
