use std::time::Duration;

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
        let mut builder = reqwest::Client::builder();
        if options.timeout_secs > 0 {
            builder = builder.timeout(Duration::from_secs(options.timeout_secs));
        }
        let client = builder.build().unwrap_or_else(|_| reqwest::Client::new());
        Self { options, client }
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
        let attempts = self.options.max_retries.saturating_add(1);
        let mut last_error = None;

        for attempt in 1..=attempts {
            let mut builder = self.client.post(&url).json(&body);
            if let Some(key) = &self.options.api_key
                && let Some(key) = resolve_secret(key)
            {
                builder = builder.bearer_auth(key);
            }

            match builder.send().await {
                Ok(response) if response.status().is_success() => {
                    return Ok(crate::sse::parse_stream(response));
                }
                Ok(response)
                    if response.status().as_u16() == 429 || response.status().is_server_error() =>
                {
                    let status = response.status();
                    let text = response.text().await.unwrap_or_default();
                    last_error = Some(ProviderError::Request(format!("{status}: {text}")));
                }
                Ok(response) => {
                    let status = response.status();
                    let text = response.text().await.unwrap_or_default();
                    return Err(ProviderError::Request(format!("{status}: {text}")));
                }
                Err(error) => {
                    last_error = Some(ProviderError::Request(error.to_string()));
                }
            }

            if attempt < attempts {
                let backoff = 200u64.saturating_mul(1u64 << (attempt - 1).min(6));
                tokio::time::sleep(Duration::from_millis(backoff)).await;
            }
        }

        Err(last_error.unwrap_or_else(|| ProviderError::Request("request failed".to_string())))
    }
}

fn resolve_secret(value: &str) -> Option<String> {
    match value.strip_prefix("env:") {
        Some(name) => std::env::var(name).ok(),
        None => Some(value.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use futures_util::StreamExt;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use aix_core::provider::StreamEvent;

    use super::*;

    #[tokio::test]
    async fn retries_and_streams_a_response() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let attempts = Arc::new(AtomicUsize::new(0));
        let server_attempts = attempts.clone();

        tokio::spawn(async move {
            for _ in 0..2 {
                let (mut socket, _) = listener.accept().await.unwrap();
                let attempts = server_attempts.clone();
                tokio::spawn(async move {
                    let mut buffer = [0u8; 4096];
                    let _ = socket.read(&mut buffer).await;
                    let index = attempts.fetch_add(1, Ordering::SeqCst);
                    let response = if index == 0 {
                        "HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string()
                    } else {
                        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\ndata: {\"choices\":[{\"delta\":{\"content\":\"hello\"}}]}\n\ndata: [DONE]\n\n".to_string()
                    };
                    let _ = socket.write_all(response.as_bytes()).await;
                    let _ = socket.shutdown().await;
                });
            }
        });

        let options = ProviderOptions {
            base_url: format!("http://{addr}/v1"),
            model: "test-model".to_string(),
            timeout_secs: 5,
            max_retries: 1,
            ..ProviderOptions::default()
        };
        let provider = OpenAiProvider::new(options);
        let mut stream = provider
            .stream(ChatRequest {
                model: "test-model".to_string(),
                messages: vec![],
                tools: vec![],
            })
            .await
            .unwrap();

        let mut text = String::new();
        let mut done = false;
        while let Some(item) = stream.next().await {
            match item.unwrap() {
                StreamEvent::TextDelta { text: delta } => text.push_str(&delta),
                StreamEvent::Done => done = true,
                _ => {}
            }
        }

        assert_eq!(text, "hello");
        assert!(done);
    }
}
