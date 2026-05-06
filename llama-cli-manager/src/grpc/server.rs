use crate::grpc::proto::llama::{
    llama_service_server::LlamaService,
    Answer, Empty, Question, Task, Stats,
};
use crate::model::runner::ModelRunner;
use std::sync::Arc;
use tokio::sync::{Mutex, oneshot};
use tonic::{Request, Response, Status};

pub struct LlamaServer {
    runner: Arc<ModelRunner>,
    shutdown_tx: Arc<Mutex<Option<oneshot::Sender<()>>>>,
}

impl LlamaServer {
    pub fn new(runner: Arc<ModelRunner>, shutdown_tx: Arc<Mutex<Option<oneshot::Sender<()>>>>) -> Self {
        Self { runner, shutdown_tx }
    }
}

#[tonic::async_trait]
impl LlamaService for LlamaServer {
    async fn chat(
        &self,
        request: Request<Question>,
    ) -> Result<Response<Answer>, Status> {
        let question = request.into_inner();
        tracing::info!("gRPC chat received prompt: {}", question.prompt);
        let content = self.runner.infer(&question.prompt).await
            .map_err(|e| {
                tracing::error!("runner.infer failed: {}", e);
                Status::internal(e.to_string())
            })?;
        tracing::info!("runner.infer returned: {} chars", content.len());
        Ok(Response::new(Answer {
            id: question.id,
            content,
            done: true,
        }))
    }

    async fn shutdown(
        &self,
        _request: Request<Empty>,
    ) -> Result<Response<Empty>, Status> {
        let mut guard = self.shutdown_tx.lock().await;
        if let Some(sender) = guard.take() {
            let _ = sender.send(());
        }
        Ok(Response::new(Empty {}))
    }

    async fn poll_task(
        &self,
        _request: Request<Empty>,
    ) -> Result<Response<Task>, Status> {
        Err(Status::unimplemented("poll_task is not implemented on this server"))
    }

    async fn submit_answer(
        &self,
        _request: Request<Answer>,
    ) -> Result<Response<Empty>, Status> {
        Err(Status::unimplemented("submit_answer is not implemented on this server"))
    }

    async fn get_stats(
        &self,
        _request: Request<Empty>,
    ) -> Result<Response<Stats>, Status> {
        Err(Status::unimplemented("get_stats is not implemented on this server"))
    }
}
