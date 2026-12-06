use clap::Parser;

use aix_cli::cli::args::{Cli, Command, SessionsCommand};
use aix_cli::repl::slash::{ProviderAction, SlashResult, handle};

#[test]
fn parses_run_subcommand() {
    let cli = Cli::try_parse_from(["aix", "run", "hello"]).unwrap();
    match cli.command {
        Some(Command::Run { prompt }) => assert_eq!(prompt, "hello"),
        _ => panic!("unexpected command"),
    }
}

#[test]
fn parses_resume_flag() {
    let cli = Cli::try_parse_from(["aix", "run", "hello", "--resume", "abc"]).unwrap();
    assert_eq!(cli.resume.as_deref(), Some("abc"));
    match cli.command {
        Some(Command::Run { prompt }) => assert_eq!(prompt, "hello"),
        _ => panic!("unexpected command"),
    }
}

#[test]
fn parses_sessions_subcommands() {
    let cli = Cli::try_parse_from(["aix", "sessions", "list"]).unwrap();
    match cli.command {
        Some(Command::Sessions {
            command: SessionsCommand::List,
        }) => {}
        _ => panic!("unexpected command"),
    }

    let cli = Cli::try_parse_from(["aix", "sessions", "delete", "abc"]).unwrap();
    match cli.command {
        Some(Command::Sessions {
            command: SessionsCommand::Delete { id },
        }) => assert_eq!(id, "abc"),
        _ => panic!("unexpected command"),
    }

    let cli = Cli::try_parse_from(["aix", "sessions", "rename", "abc", "Title"]).unwrap();
    match cli.command {
        Some(Command::Sessions {
            command: SessionsCommand::Rename { id, title },
        }) => {
            assert_eq!(id, "abc");
            assert_eq!(title, "Title");
        }
        _ => panic!("unexpected command"),
    }
}

#[test]
fn handles_slash_commands() {
    assert!(matches!(handle("/exit"), SlashResult::Exit));
    assert!(matches!(handle("/clear"), SlashResult::Clear));
    assert!(matches!(handle("/help"), SlashResult::Message(_)));
    assert!(matches!(handle("hello"), SlashResult::NotACommand));
}

#[test]
fn provider_command_shows_and_sets() {
    assert_eq!(
        handle("/provider"),
        SlashResult::Provider(ProviderAction::Show)
    );

    let result = handle("/provider model=llama3.1 base-url=http://localhost:11434/v1 api-key=none");
    match result {
        SlashResult::Provider(ProviderAction::Set(update)) => {
            assert_eq!(update.model.as_deref(), Some("llama3.1"));
            assert_eq!(
                update.base_url.as_deref(),
                Some("http://localhost:11434/v1")
            );
            assert_eq!(update.api_key.as_deref(), Some("none"));
        }
        other => panic!("unexpected result: {other:?}"),
    }
}

#[test]
fn provider_command_supports_multiple_providers() {
    assert_eq!(
        handle("/provider list"),
        SlashResult::Provider(ProviderAction::List)
    );
    assert_eq!(
        handle("/provider use ollama"),
        SlashResult::Provider(ProviderAction::Use("ollama".to_string()))
    );
    assert_eq!(
        handle("/provider remove ollama"),
        SlashResult::Provider(ProviderAction::Remove("ollama".to_string()))
    );

    match handle("/provider add ollama model=llama3.1") {
        SlashResult::Provider(ProviderAction::Add { name, update }) => {
            assert_eq!(name, "ollama");
            assert_eq!(update.model.as_deref(), Some("llama3.1"));
        }
        other => panic!("unexpected result: {other:?}"),
    }
}

#[test]
fn provider_usage_uses_kebab_case() {
    match handle("/provider add") {
        SlashResult::Message(message) => {
            assert!(message.contains("base-url="));
            assert!(message.contains("api-key="));
            assert!(!message.contains("base_url="));
            assert!(!message.contains("api_key="));
        }
        other => panic!("unexpected result: {other:?}"),
    }
}

#[test]
fn provider_command_rejects_unknown_fields() {
    assert!(matches!(
        handle("/provider kind=openai"),
        SlashResult::Message(_)
    ));
}
