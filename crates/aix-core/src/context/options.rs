use serde::{Deserialize, Serialize};

use super::budget::Budget;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct ContextOptions {
    pub max_tokens: usize,
}

impl Default for ContextOptions {
    fn default() -> Self {
        Self { max_tokens: 32_000 }
    }
}

impl ContextOptions {
    pub fn budget(&self) -> Budget {
        Budget {
            max_tokens: self.max_tokens,
        }
    }
}
