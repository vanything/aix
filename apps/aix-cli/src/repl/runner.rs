use aix_core::agent::AgentLoop;
use aix_core::cancel::CancelToken;
use aix_core::error::AgentError;
use aix_core::message::Message;
use aix_provider::ProviderOptions;

use crate::app::{CliApp, build_agent};
use crate::repl::slash::{ProviderAction, ProviderUpdate, SlashResult};
use crate::session::{append_messages, load_state, new_id};

pub fn run(mut app: CliApp, resume: Option<String>) -> anyhow::Result<()> {
    let mut agent = build_agent(&app);
    let runtime = tokio::runtime::Runtime::new()?;
    let mut session_id = resume.clone().unwrap_or_else(new_id);
    let mut state = runtime.block_on(load_state(app.session.as_ref(), resume.as_deref()))?;

    match &resume {
        Some(id) => eprintln!("resuming session: {id}"),
        None => eprintln!("session: {session_id}"),
    }

    while let Some(line) = super::input::read_line("aix> ")? {
        if line.is_empty() {
            continue;
        }
        match super::slash::handle(&line) {
            SlashResult::Exit => break,
            SlashResult::Clear => {
                state.messages.clear();
                session_id = new_id();
                println!("conversation cleared; new session: {session_id}");
                continue;
            }
            SlashResult::Message(message) => {
                println!("{message}");
                continue;
            }
            SlashResult::Provider(action) => {
                handle_provider(&mut app, &mut agent, action);
                continue;
            }
            SlashResult::NotACommand => {
                if line.starts_with('/') {
                    println!("unknown command: {line}");
                    continue;
                }
            }
        }

        let start = state.messages.len();
        state.messages.push(Message::user(line));

        let cancel = CancelToken::new();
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
            Ok(_) => println!(),
            Err(AgentError::Cancelled) => eprintln!("cancelled"),
            Err(error) => eprintln!("agent error: {error}"),
        }
    }
    Ok(())
}

fn handle_provider(app: &mut CliApp, agent: &mut AgentLoop, action: ProviderAction) {
    match action {
        ProviderAction::Show => println!("{}", provider_summary(app)),
        ProviderAction::List => println!("{}", provider_list(app)),
        ProviderAction::Use(name) => {
            if let Err(error) = app.activate_provider(&name) {
                eprintln!("provider error: {error}");
            } else {
                persist(app, agent);
            }
        }
        ProviderAction::Add { name, update } => {
            let mut options = ProviderOptions::default();
            apply_update(&mut options, &update);
            app.config.providers.insert(name.clone(), options);
            app.config.default_provider = Some(name.clone());
            if let Err(error) = app.reload_provider() {
                eprintln!("provider error: {error}");
            } else {
                println!("provider `{name}` added and activated");
                persist(app, agent);
            }
        }
        ProviderAction::Remove(name) => {
            if let Err(error) = app.remove_provider(&name) {
                eprintln!("provider error: {error}");
            } else {
                println!("provider `{name}` removed");
                persist(app, agent);
            }
        }
        ProviderAction::Set(update) => {
            let name = app.active_provider.clone();
            if let Some(options) = app.config.providers.get_mut(&name) {
                apply_update(options, &update);
            }
            if let Err(error) = app.reload_provider() {
                eprintln!("provider error: {error}");
            } else {
                persist(app, agent);
            }
        }
    }
}

fn persist(app: &CliApp, agent: &mut AgentLoop) {
    match aix_config::save_global_providers(&app.config) {
        Ok(path) => println!("provider config saved to {}", path.display()),
        Err(error) => eprintln!("failed to save provider config: {error}"),
    }
    *agent = build_agent(app);
    println!("{}", provider_summary(app));
}

fn apply_update(options: &mut ProviderOptions, update: &ProviderUpdate) {
    if let Some(value) = &update.base_url {
        options.base_url = value.clone();
    }
    if let Some(value) = &update.model {
        options.model = value.clone();
    }
    if let Some(value) = &update.api_key {
        options.api_key = if value.is_empty() || value == "none" {
            None
        } else {
            Some(value.clone())
        };
    }
}

fn provider_summary(app: &CliApp) -> String {
    match app.active_options() {
        Some(options) => format!(
            "active provider: {}\n  {}",
            app.active_provider,
            describe(options)
        ),
        None => format!(
            "active provider `{}` is not configured",
            app.active_provider
        ),
    }
}

fn provider_list(app: &CliApp) -> String {
    let mut lines = vec!["providers:".to_string()];
    for (name, options) in &app.config.providers {
        let marker = if name == &app.active_provider {
            "*"
        } else {
            " "
        };
        lines.push(format!("{marker} {name}: {}", describe(options)));
    }
    lines.join("\n")
}

fn describe(options: &ProviderOptions) -> String {
    let api_key = match &options.api_key {
        None => "unset".to_string(),
        Some(value) if value.starts_with("env:") => value.clone(),
        Some(_) => "<set>".to_string(),
    };
    format!(
        "model={} base-url={} api-key={}",
        options.model, options.base_url, api_key
    )
}
