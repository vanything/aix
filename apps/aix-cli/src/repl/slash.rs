#[derive(Debug, PartialEq, Eq)]
pub enum SlashResult {
    Message(String),
    Clear,
    Exit,
    Provider(ProviderAction),
    NotACommand,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ProviderAction {
    Show,
    List,
    Use(String),
    Add {
        name: String,
        update: ProviderUpdate,
    },
    Remove(String),
    Set(ProviderUpdate),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ProviderUpdate {
    pub base_url: Option<String>,
    pub model: Option<String>,
    pub api_key: Option<String>,
}

pub fn handle(input: &str) -> SlashResult {
    let input = input.trim();
    let (command, rest) = match input.split_once(char::is_whitespace) {
        Some((command, rest)) => (command, rest.trim()),
        None => (input, ""),
    };
    match command {
        "/help" => SlashResult::Message("Commands: /help, /clear, /provider, /exit".to_string()),
        "/exit" => SlashResult::Exit,
        "/clear" => SlashResult::Clear,
        "/provider" => parse_provider(rest),
        _ => SlashResult::NotACommand,
    }
}

fn parse_provider(args: &str) -> SlashResult {
    if args.is_empty() {
        return SlashResult::Provider(ProviderAction::Show);
    }

    let mut tokens = args.split_whitespace();
    let Some(head) = tokens.next() else {
        return SlashResult::Provider(ProviderAction::Show);
    };

    match head {
        "list" => SlashResult::Provider(ProviderAction::List),
        "use" => match (tokens.next(), tokens.next()) {
            (Some(name), None) => SlashResult::Provider(ProviderAction::Use(name.to_string())),
            _ => SlashResult::Message(usage()),
        },
        "remove" => match (tokens.next(), tokens.next()) {
            (Some(name), None) => SlashResult::Provider(ProviderAction::Remove(name.to_string())),
            _ => SlashResult::Message(usage()),
        },
        "add" => {
            let Some(name) = tokens.next() else {
                return SlashResult::Message(usage());
            };
            match parse_fields(tokens) {
                Ok(update) => SlashResult::Provider(ProviderAction::Add {
                    name: name.to_string(),
                    update,
                }),
                Err(message) => SlashResult::Message(message),
            }
        }
        _ => match parse_fields(std::iter::once(head).chain(tokens)) {
            Ok(update) => SlashResult::Provider(ProviderAction::Set(update)),
            Err(message) => SlashResult::Message(message),
        },
    }
}

fn parse_fields<'a>(tokens: impl Iterator<Item = &'a str>) -> Result<ProviderUpdate, String> {
    let mut update = ProviderUpdate::default();
    for token in tokens {
        let Some((key, value)) = token.split_once('=') else {
            return Err(usage());
        };
        match key {
            "base_url" | "base-url" => update.base_url = Some(value.to_string()),
            "model" => update.model = Some(value.to_string()),
            "api_key" | "api-key" => update.api_key = Some(value.to_string()),
            _ => {
                return Err(format!("unknown provider field `{key}`.\n{}", usage()));
            }
        }
    }
    Ok(update)
}

fn usage() -> String {
    "Usage:
  /provider
  /provider list
  /provider use <name>
  /provider add <name> [base-url=<url>] [model=<name>] [api-key=<key|env:VAR|none>]
  /provider remove <name>
  /provider [base-url=<url>] [model=<name>] [api-key=<key|env:VAR|none>]"
        .to_string()
}
