mod config;
mod commands;
mod daemon;
mod model;
mod grpc;
mod state;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "lcm")]
#[command(about = "Llama CLI Manager", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Download {
        #[arg(default_value = "")]
        url: String,
        #[arg(long)]
        name: Option<String>,
    },
    Start {
        #[arg(long)]
        model: Option<String>,
    },
    Stop,
    Delete {
        model_name: String,
    },
    Switch {
        model_name: String,
    },
    List,
    Infer {
        prompt: String,
    },
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    tracing_subscriber::fmt::init();
    state::init_state()?;
    let cli = Cli::parse();

    match cli.command {
        Commands::Download { url, name } => commands::download::run(&url, name.as_deref()).await?,
        Commands::Start { model } => commands::start::run(model.as_deref()).await?,
        Commands::Stop => commands::stop::run().await?,
        Commands::Delete { model_name } => commands::delete::run(&model_name).await?,
        Commands::Switch { model_name } => commands::switch::run(&model_name).await?,
        Commands::List => commands::list::run().await?,
        Commands::Infer { prompt } => commands::infer::run(&prompt).await?,
    }

    Ok(())
}
