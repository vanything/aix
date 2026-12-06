use clap::Parser;

use crate::app::{CliApp, build_agent};

use super::args::{Cli, Command};

pub fn run(app: CliApp) -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Some(Command::Run { prompt }) => {
            let agent = build_agent(&app);
            let mut state = aix_core::agent::AgentState::default();
            state
                .messages
                .push(aix_core::message::Message::user(prompt));
            let runtime = tokio::runtime::Runtime::new()?;
            runtime.block_on(agent.run(&mut state))?;
            println!();
            Ok(())
        }
        None => crate::repl::run(app),
    }
}
