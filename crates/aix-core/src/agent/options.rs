use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct AgentOptions {
    pub max_steps: usize,
}

impl Default for AgentOptions {
    fn default() -> Self {
        Self { max_steps: 64 }
    }
}
