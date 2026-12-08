use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(name = "aix", version, about = "Minimal Rust AI agent")]
pub struct Cli {
    #[arg(
        long,
        global = true,
        value_name = "ID",
        conflicts_with = "continue_latest"
    )]
    pub resume: Option<String>,
    #[arg(short = 'c', long = "continue", global = true)]
    pub continue_latest: bool,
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
    Audit {
        #[command(subcommand)]
        command: AuditCommand,
    },
}

#[derive(Debug, Subcommand)]
pub enum SessionsCommand {
    List {
        #[arg(long)]
        all: bool,
    },
    Show {
        id: String,
    },
    Delete {
        id: String,
    },
    Rename {
        id: String,
        title: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum AuditCommand {
    List {
        #[arg(long, value_name = "ID")]
        session: Option<String>,
        #[arg(long)]
        all: bool,
        #[arg(long, value_name = "N", default_value_t = 100)]
        limit: usize,
    },
}
