use aix_core::cancel::CancelToken;
use aix_core::error::AgentError;
use aix_core::message::Message;
use aix_core::session::{SessionScope, project_key};

use crate::app::{CliApp, build_agent};
use crate::audit;
use crate::render;
use crate::session::{self, Selection};

use super::args::{AuditCommand, Cli, Command, SessionsCommand};

pub fn run(app: CliApp, cli: Cli) -> anyhow::Result<()> {
    let Cli {
        resume,
        continue_latest,
        command,
    } = cli;
    let selection = match (resume, continue_latest) {
        (Some(id), _) => Selection::Resume(id),
        (None, true) => Selection::Continue,
        (None, false) => Selection::Fresh,
    };
    match command {
        Some(Command::Run { prompt }) => run_prompt(&app, selection, prompt),
        Some(Command::Sessions { command }) => run_sessions(&app, command),
        Some(Command::Audit { command }) => run_audit(&app, command),
        None => crate::repl::run(app, selection),
    }
}

fn run_prompt(app: &CliApp, selection: Selection, prompt: String) -> anyhow::Result<()> {
    let runtime = tokio::runtime::Runtime::new()?;
    let opened = runtime.block_on(session::open(app.session.as_ref(), selection, &app.project))?;
    let mut recorder = session::start_recording(
        app.session.clone(),
        &opened,
        app.root.clone(),
        app.project.clone(),
    );
    let mut state = opened.state;
    let start = state.messages.len();
    state.messages.push(Message::user(prompt));

    let cancel = CancelToken::new();
    let mut agent = build_agent(app);
    agent.cancel = cancel.clone();
    let cancel_handle = runtime.spawn(async move {
        let _ = tokio::signal::ctrl_c().await;
        cancel.cancel();
    });
    let result = runtime.block_on(agent.run(&mut state));
    cancel_handle.abort();

    if let Err(error) = runtime.block_on(recorder.record(&state.messages[start..])) {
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

fn run_sessions(app: &CliApp, command: SessionsCommand) -> anyhow::Result<()> {
    let runtime = tokio::runtime::Runtime::new()?;
    match command {
        SessionsCommand::List { all } => {
            let scope = if all {
                SessionScope::All
            } else {
                SessionScope::Project(&app.project)
            };
            let mut metas = runtime.block_on(app.session.list(scope))?;
            metas.sort_by(|left, right| {
                right
                    .updated_at
                    .cmp(&left.updated_at)
                    .then_with(|| left.id.cmp(&right.id))
            });
            if metas.is_empty() {
                println!("no sessions");
                return Ok(());
            }
            for meta in &metas {
                println!("{}", render::session::row(meta, all));
            }
        }
        SessionsCommand::Show { id } => {
            let meta = runtime.block_on(session::resolve(app.session.as_ref(), &id))?;
            let stored = runtime.block_on(app.session.load(&meta.id))?;
            print!("{}", render::session::transcript(&stored));
        }
        SessionsCommand::Delete { id } => {
            let meta = runtime.block_on(session::resolve(app.session.as_ref(), &id))?;
            runtime.block_on(app.session.delete(&meta.id))?;
            println!("deleted session {}", meta.id);
        }
        SessionsCommand::Rename { id, title } => {
            let meta = runtime.block_on(session::resolve(app.session.as_ref(), &id))?;
            runtime.block_on(app.session.set_title(&meta.id, &title))?;
            println!("renamed session {}", meta.id);
        }
    }
    Ok(())
}

fn run_audit(app: &CliApp, command: AuditCommand) -> anyhow::Result<()> {
    let runtime = tokio::runtime::Runtime::new()?;
    let AuditCommand::List {
        session: session_filter,
        all,
        limit,
    } = command;
    let session_id = match session_filter {
        Some(id) => Some(
            runtime
                .block_on(session::resolve(app.session.as_ref(), &id))?
                .id,
        ),
        None => None,
    };
    let project = (!all).then(|| project_key(&app.project));
    let records = runtime.block_on(audit::list(
        &app.db,
        audit::AuditFilter {
            project: project.as_deref(),
            session_id: session_id.as_deref(),
            limit,
        },
    ))?;
    if records.is_empty() {
        println!("no audit events");
        return Ok(());
    }
    for record in &records {
        println!("{}", audit::row(record));
    }
    Ok(())
}
