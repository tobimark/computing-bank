use crate::config::{Config, RemoteGrpcConfig};
use crate::grpc::proto::llama::Answer;
use crate::grpc::proto::llama::llama_service_server::LlamaServiceServer;
use crate::grpc::remote_client::RemoteGrpcClient;
use crate::grpc::server::LlamaServer;
use crate::model::runner::ModelRunner;
use std::sync::Arc;
use tokio::sync::{oneshot, Mutex};
use tokio::time::{sleep, Duration};
use tonic::transport::Server;

pub struct Daemon {
    config: Config,
    runner: Arc<ModelRunner>,
    shutdown_tx: Arc<Mutex<Option<oneshot::Sender<()>>>>,
    remote_config: RemoteGrpcConfig,
}

impl Daemon {
    pub fn new(config: Config, runner: Arc<ModelRunner>, remote_config: RemoteGrpcConfig) -> Self {
        Self {
            config,
            runner,
            shutdown_tx: Arc::new(Mutex::new(None)),
            remote_config,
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

        let server_handle = tokio::spawn(async move {
            Server::builder()
                .add_service(svc)
                .serve(addr)
                .await
        });

        // Spawn polling loop
        let remote_config = self.remote_config.clone();
        let runner = self.runner.clone();
        let config = self.config.clone();
        let _polling_handle = tokio::spawn(async move {
            let polling_daemon = Daemon {
                config,
                runner,
                shutdown_tx: Arc::new(Mutex::new(None)),
                remote_config,
            };
            let _ = polling_daemon.run_polling_loop().await;
        });

        // Wait for either shutdown signal or server error
        tokio::select! {
            _ = shutdown_rx => {
                tracing::info!("Shutdown signal received");
            }
            _ = server_handle => {
                tracing::error!("gRPC server exited unexpectedly");
            }
        }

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

    async fn run_polling_loop(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let retry_interval = Duration::from_secs(5);

        loop {
            tracing::info!("Connecting to remote server at {}...", self.remote_config.address);

            match RemoteGrpcClient::connect(&self.remote_config).await {
                Ok(mut client) => {
                    tracing::info!("Connected to remote server");
                    self.poll_tasks(&mut client).await;
                }
                Err(e) => {
                    tracing::warn!("Connection failed: {}, retrying in 5s...", e);
                    sleep(retry_interval).await;
                }
            }
        }
    }

    async fn poll_tasks(&self, client: &mut RemoteGrpcClient) {
        let poll_interval = Duration::from_millis(self.remote_config.poll_interval_ms);

        loop {
            match client.poll_task().await {
                Ok(Some(task)) => {
                    let task_id = task.id.clone();
                    tracing::info!("Polled task: {} - {}", task_id, task.prompt);

                    match self.runner.infer(&task.prompt).await {
                        Ok(result) => {
                            tracing::info!("Inference completed, {} chars", result.len());

                            let answer = Answer {
                                id: task_id.clone(),
                                content: result,
                                done: true,
                            };

                            if let Err(e) = client.submit_answer(&answer).await {
                                tracing::error!("Failed to submit answer: {}", e);
                            } else {
                                tracing::info!("Answer submitted for task {}", task_id);
                            }
                        }
                        Err(e) => {
                            tracing::error!("Inference failed for task {}: {}", task_id, e);
                        }
                    }
                }
                Ok(None) => {
                    tracing::debug!("No tasks, waiting...");
                    sleep(poll_interval).await;
                }
                Err(e) => {
                    tracing::warn!("Polling failed: {}, reconnecting...", e);
                    break;
                }
            }
        }
    }
}
