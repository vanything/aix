use async_trait::async_trait;

use aix_core::error::ProviderError;
use aix_core::provider::{ChatRequest, EventStream, Provider};

use crate::ProviderOptions;

use super::stream::wire_request;

pub struct OpenAiProvider {
    options: ProviderOptions,
    client: reqwest::Client,
}

impl OpenAiProvider {
    pub fn new(options: ProviderOptions) -> Self {
        Self {
            options,
            client: reqwest::Client::new(),
        }
    }
}

#[async_trait]
impl Provider for OpenAiProvider {
    fn name(&self) -> &'static str {
        "openai-compatible"
    }

    async fn stream(&self, request: ChatRequest) -> Result<EventStream, ProviderError> {
        let body = wire_request(&self.options, &request);
        let url = format!(
            "{}/chat/completions",
            self.options.base_url.trim_end_matches('/')
        );
        let mut builder = self.client.post(url).json(&body);
        if let Some(key) = &self.options.api_key {
            if let Some(key) = resolve_secret(key) {
                builder = builder.bearer_auth(key);
            }
        }

        let response = builder
            .send()
            .await
            .map_err(|error| ProviderError::Request(error.to_string()))?;
        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(ProviderError::Request(format!("{status}: {body}")));
        }

        Ok(crate::sse::parse_stream(response))
    }
}

fn resolve_secret(value: &str) -> Option<String> {
    match value.strip_prefix("env:") {
        Some(name) => std::env::var(name).ok(),
        None => Some(value.to_string()),
    }
}
