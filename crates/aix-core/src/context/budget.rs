#[derive(Debug, Clone, Copy)]
pub struct Budget {
    pub max_tokens: usize,
}

impl Default for Budget {
    fn default() -> Self {
        Self { max_tokens: 32_000 }
    }
}
