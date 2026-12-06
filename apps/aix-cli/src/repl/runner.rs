use aix_core::agent::AgentState;
use aix_core::message::Message;

use crate::app::{CliApp, build_agent};

pub fn run(app: CliApp) -> anyhow::Result<()> {
    let agent = build_agent(&app);
    let mut state = AgentState::default();
    let runtime = tokio::runtime::Runtime::new()?;
    while let Some(line) = super::input::read_line("aix> ")? {
        if line.is_empty() {
            continue;
        }
        match super::slash::handle(&line) {
            super::slash::SlashResult::Quit => break,
            super::slash::SlashResult::Clear => {
                state.messages.clear();
                continue;
            }
            super::slash::SlashResult::Message(message) => {
                println!("{message}");
                continue;
            }
            super::slash::SlashResult::NotACommand => {}
        }
        state.messages.push(Message::user(line));
        runtime.block_on(agent.run(&mut state))?;
        println!();
    }
    Ok(())
}
