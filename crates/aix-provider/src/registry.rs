use std::sync::Arc;

use serde::Deserialize;

use aix_core::provider::Provider;

use crate::openai::OpenAiProvider;

#[derive(Debug, Clone, serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ProviderOptions {
    pub base_url: String,
    pub api_key: Option<String>,
    pub model: String,
}

impl Default for ProviderOptions {
    fn default() -> Self {
        Self {
            base_url: "https://api.openai.com/v1".to_string(),
            api_key: None,
            model: "gpt-4o-mini".to_string(),
        }
    }
}

pub fn build_provider(options: &ProviderOptions) -> Arc<dyn Provider> {
    Arc::new(OpenAiProvider::new(options.clone()))
}
