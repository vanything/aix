use aix_core::cancel::CancelToken;
use aix_core::error::AgentError;
use aix_core::message::Message;

use crate::app::{CliApp, build_agent};
use crate::session::{append_messages, load_state, new_id};

use super::args::{Cli, Command, SessionsCommand};

pub fn run(app: CliApp, cli: Cli) -> anyhow::Result<()> {
    let Cli { resume, command } = cli;
    match command {
        Some(Command::Run { prompt }) => {
            let runtime = tokio::runtime::Runtime::new()?;
            let session_id = resume.clone().unwrap_or_else(new_id);
            let mut state =
                runtime.block_on(load_state(app.session.as_ref(), resume.as_deref()))?;
            let start = state.messages.len();
            state.messages.push(Message::user(prompt));

            match &resume {
                Some(id) => eprintln!("resuming session: {id}"),
                None => eprintln!("session: {session_id}"),
            }

            let cancel = CancelToken::new();
            let mut agent = build_agent(&app);
            agent.cancel = cancel.clone();
            let cancel_handle = runtime.spawn(async move {
                let _ = tokio::signal::ctrl_c().await;
                cancel.cancel();
            });
            let result = runtime.block_on(agent.run(&mut state));
            cancel_handle.abort();

            if let Err(error) = runtime.block_on(append_messages(
                app.session.as_ref(),
                &session_id,
                &state.messages[start..],
            )) {
                eprintln!("failed to persist session: {error}");
            }

            match result {
                Ok(_) => {
                    println!();
                    Ok(())
                }
                Err(AgentError::Cancelled) => {
                    eprintln!("cancelled");
                    Ok(())
                }
                Err(error) => Err(error.into()),
            }
        }
        Some(Command::Sessions { command }) => run_sessions(&app, command),
        None => crate::repl::run(app, resume),
    }
}

fn run_sessions(app: &CliApp, command: SessionsCommand) -> anyhow::Result<()> {
    let runtime = tokio::runtime::Runtime::new()?;
    match command {
        SessionsCommand::List => {
            let mut metas = runtime.block_on(app.session.list())?;
            metas.sort_by(|left, right| {
                right
                    .created_at
                    .cmp(&left.created_at)
                    .then_with(|| left.id.cmp(&right.id))
            });
            if metas.is_empty() {
                println!("no sessions");
                return Ok(());
            }
            for meta in metas {
                println!(
                    "{}\t{}",
                    meta.id,
                    meta.title.as_deref().unwrap_or("(untitled)")
                );
            }
        }
        SessionsCommand::Delete { id } => {
            runtime.block_on(app.session.delete(&id))?;
            println!("deleted session {id}");
        }
        SessionsCommand::Rename { id, title } => {
            runtime.block_on(app.session.set_title(&id, &title))?;
            println!("renamed session {id}");
        }
    }
    Ok(())
}
