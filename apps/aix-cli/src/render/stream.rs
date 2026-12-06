use std::io::Write;

pub fn text_delta(text: &str) {
    print!("{text}");
    let _ = std::io::stdout().flush();
}
