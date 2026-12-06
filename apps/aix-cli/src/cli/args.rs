use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(name = "aix", version, about = "Minimal Rust AI agent")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    Run { prompt: String },
}
