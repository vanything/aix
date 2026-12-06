use std::sync::Arc;

use serde::{Deserialize, Serialize};

use aix_core::provider::Provider;

use crate::openai::OpenAiProvider;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct ProviderOptions {
    #[serde(alias = "base_url")]
    pub base_url: String,
    #[serde(alias = "api_key", skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    pub model: String,
    #[serde(alias = "timeout_secs")]
    pub timeout_secs: u64,
    #[serde(alias = "max_retries")]
    pub max_retries: u32,
}

impl Default for ProviderOptions {
    fn default() -> Self {
        Self {
            base_url: "http://127.0.0.1:1970/v1".to_string(),
            api_key: None,
            model: "auto".to_string(),
            timeout_secs: 120,
            max_retries: 2,
        }
    }
}

pub fn build_provider(options: &ProviderOptions) -> Arc<dyn Provider> {
    Arc::new(OpenAiProvider::new(options.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_kebab_case_keys() {
        let options: ProviderOptions = serde_json::from_str(
            r#"{
                "base-url": "http://localhost:11434/v1",
                "api-key": "env:OLLAMA",
                "model": "llama3.1",
                "timeout-secs": 30,
                "max-retries": 1
            }"#,
        )
        .unwrap();

        assert_eq!(options.base_url, "http://localhost:11434/v1");
        assert_eq!(options.api_key.as_deref(), Some("env:OLLAMA"));
        assert_eq!(options.model, "llama3.1");
        assert_eq!(options.timeout_secs, 30);
        assert_eq!(options.max_retries, 1);
    }

    #[test]
    fn parses_snake_case_aliases() {
        let options: ProviderOptions = serde_json::from_str(
            r#"{
                "base_url": "http://localhost:11434/v1",
                "api_key": "env:OLLAMA",
                "model": "llama3.1",
                "timeout_secs": 30,
                "max_retries": 1
            }"#,
        )
        .unwrap();

        assert_eq!(options.base_url, "http://localhost:11434/v1");
        assert_eq!(options.api_key.as_deref(), Some("env:OLLAMA"));
        assert_eq!(options.timeout_secs, 30);
        assert_eq!(options.max_retries, 1);
    }

    #[test]
    fn defaults_to_local_gateway() {
        let options = ProviderOptions::default();
        assert_eq!(options.base_url, "http://127.0.0.1:1970/v1");
        assert_eq!(options.model, "auto");
        assert!(options.api_key.is_none());
    }

    #[test]
    fn rejects_unknown_keys() {
        let result: Result<ProviderOptions, _> =
            serde_json::from_str(r#"{"base-url":"http://x","unknown":1}"#);
        assert!(result.is_err());
    }
}
