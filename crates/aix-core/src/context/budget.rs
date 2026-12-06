#[derive(Debug, Clone, Copy)]
pub struct Budget {
    pub max_messages: usize,
    pub max_chars: usize,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            max_messages: 100,
            max_chars: 200_000,
        }
    }
}
