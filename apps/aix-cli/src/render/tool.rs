pub fn started(name: &str) {
    eprintln!("[tool] {name}");
}

pub fn finished(call_id: &str, ok: bool) {
    eprintln!("[tool] {call_id} ok={ok}");
}
