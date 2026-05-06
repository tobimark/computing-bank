mod proto {
    tonic::include_proto!("llama");
}

use std::sync::Arc;
use tokio::sync::Mutex;
use tonic::{Request, Response, Status};
use proto::llama_service_server::{LlamaService, LlamaServiceServer};
use proto::{Task, Answer, Stats, Empty, Question};

#[derive(Default)]
struct TaskState {
    id: String,
    prompt: String,
    status: &'static str,
}

pub struct LlamaServer {
    tasks: Arc<Mutex<Vec<TaskState>>>,
}

impl LlamaServer {
    pub fn new() -> Self {
        let tasks = vec![
            TaskState { id: "1".into(), prompt: "Hello, how are you?".into(), status: "pending" },
            TaskState { id: "2".into(), prompt: "What is the capital of France?".into(), status: "pending" },
            TaskState { id: "3".into(), prompt: "Explain photosynthesis in one sentence.".into(), status: "pending" },
        ];
        Self { tasks: Arc::new(Mutex::new(tasks)) }
    }
}

#[tonic::async_trait]
impl LlamaService for LlamaServer {
    async fn poll_task(
        &self,
        _request: Request<Empty>,
    ) -> Result<Response<Task>, Status> {
        let mut tasks = self.tasks.lock().await;
        if let Some(task) = tasks.iter_mut().find(|t| t.status == "pending") {
            task.status = "processing";
            return Ok(Response::new(Task {
                id: task.id.clone(),
                prompt: task.prompt.clone(),
            }));
        }
        Err(Status::not_found("No pending tasks"))
    }

    async fn submit_answer(
        &self,
        request: Request<Answer>,
    ) -> Result<Response<Empty>, Status> {
        let answer = request.into_inner();
        let mut tasks = self.tasks.lock().await;
        if let Some(task) = tasks.iter_mut().find(|t| t.id == answer.id) {
            task.status = "completed";
            tracing::info!("Task {} completed with response: {}", task.id, answer.content);
        }
        Ok(Response::new(Empty {}))
    }

    async fn get_stats(
        &self,
        _request: Request<Empty>,
    ) -> Result<Response<Stats>, Status> {
        let tasks = self.tasks.lock().await;
        let total = tasks.len();
        let pending = tasks.iter().filter(|t| t.status == "pending").count();
        let completed = tasks.iter().filter(|t| t.status == "completed").count();
        Ok(Response::new(Stats {
            total_tasks: total as i32,
            pending_tasks: pending as i32,
            completed_tasks: completed as i32,
        }))
    }

    async fn chat(
        &self,
        request: Request<Question>,
    ) -> Result<Response<Answer>, Status> {
        Ok(Response::new(Answer {
            id: request.into_inner().id,
            content: "Not implemented in remote server".into(),
            done: true,
        }))
    }

    async fn shutdown(
        &self,
        _request: Request<Empty>,
    ) -> Result<Response<Empty>, Status> {
        Ok(Response::new(Empty {}))
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();
    let addr = "0.0.0.0:50052".parse()?;
    let server = LlamaServer::new();
    tracing::info!("Remote Llama Server listening on {}", addr);
    tonic::transport::Server::builder()
        .add_service(LlamaServiceServer::new(server))
        .serve(addr)
        .await?;
    Ok(())
}