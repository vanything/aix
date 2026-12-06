pub enum SlashResult {
    Message(String),
    Clear,
    Quit,
    NotACommand,
}

pub fn handle(input: &str) -> SlashResult {
    match input {
        "/help" => SlashResult::Message("Commands: /help, /clear, /quit".to_string()),
        "/quit" | "/exit" => SlashResult::Quit,
        "/clear" => SlashResult::Clear,
        _ => SlashResult::NotACommand,
    }
}
