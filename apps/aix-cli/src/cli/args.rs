use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(name = "aix", version, about = "Minimal Rust AI agent")]
pub struct Cli {
    #[arg(long, global = true, value_name = "ID")]
    pub resume: Option<String>,
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    Run {
        prompt: String,
    },
    Sessions {
        #[command(subcommand)]
        command: SessionsCommand,
    },
}

#[derive(Debug, Subcommand)]
pub enum SessionsCommand {
    List,
    Delete { id: String },
    Rename { id: String, title: String },
}
