use std::collections::BTreeMap;
use std::time::Duration;

use async_trait::async_trait;

use crate::capability::{ExtensionCall, ExtensionCapability, ExtensionOutput};
use crate::error::ExtensionError;
use crate::extension::Extension;

const DEFAULT_TIMEOUT_SECS: u64 = 60;
const DEFAULT_MAX_BODY_BYTES: usize = 4 * 1024 * 1024;
const DEFAULT_MAX_RETRIES: u32 = 2;

#[derive(Debug, Clone)]
pub struct NetRequest {
    pub method: String,
    pub url: String,
    pub headers: BTreeMap<String, String>,
    pub body: Option<Vec<u8>>,
}

#[derive(Debug, Clone)]
pub struct NetResponse {
    pub status: u16,
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
    pub body_truncated: bool,
}

pub struct HttpNet {
    client: reqwest::Client,
    max_body_bytes: usize,
    max_retries: u32,
}

impl HttpNet {
    pub fn new() -> Self {
        Self::with_options(
            Duration::from_secs(DEFAULT_TIMEOUT_SECS),
            DEFAULT_MAX_BODY_BYTES,
            DEFAULT_MAX_RETRIES,
        )
    }

    pub fn with_limits(timeout: Duration, max_body_bytes: usize) -> Self {
        Self::with_options(timeout, max_body_bytes, DEFAULT_MAX_RETRIES)
    }

    pub fn with_options(timeout: Duration, max_body_bytes: usize, max_retries: u32) -> Self {
        let client = reqwest::Client::builder()
            .timeout(timeout)
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            client,
            max_body_bytes,
            max_retries,
        }
    }

    async fn read_response(
        &self,
        mut response: reqwest::Response,
    ) -> Result<NetResponse, ExtensionError> {
        let status = response.status().as_u16();
        let headers: BTreeMap<String, String> = response
            .headers()
            .iter()
            .filter_map(|(name, value)| {
                value
                    .to_str()
                    .ok()
                    .map(|value| (name.to_string(), value.to_string()))
            })
            .collect();

        let mut body = Vec::new();
        let mut body_truncated = false;
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| ExtensionError::Failed(error.to_string()))?
        {
            let remaining = self.max_body_bytes.saturating_sub(body.len());
            if remaining == 0 {
                body_truncated = true;
                break;
            }
            let take = remaining.min(chunk.len());
            body.extend_from_slice(&chunk[..take]);
            if take < chunk.len() {
                body_truncated = true;
                break;
            }
        }

        Ok(NetResponse {
            status,
            headers,
            body,
            body_truncated,
        })
    }
}

impl Default for HttpNet {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Extension for HttpNet {
    fn capability(&self) -> ExtensionCapability {
        ExtensionCapability::Net
    }

    async fn invoke(&self, call: ExtensionCall) -> Result<ExtensionOutput, ExtensionError> {
        let ExtensionCall::Net(request) = call else {
            return Err(ExtensionError::Unsupported(
                "net extension received a non-net call".to_string(),
            ));
        };

        let method = reqwest::Method::from_bytes(request.method.as_bytes())
            .map_err(|error| ExtensionError::Failed(error.to_string()))?;
        let attempts = self.max_retries.saturating_add(1);
        let mut last_error = None;

        for attempt in 1..=attempts {
            let mut builder = self.client.request(method.clone(), &request.url);
            for (name, value) in &request.headers {
                builder = builder.header(name, value);
            }
            if let Some(body) = &request.body {
                builder = builder.body(body.clone());
            }

            match builder.send().await {
                Ok(response) if response.status().is_success() => {
                    return Ok(ExtensionOutput::Net(self.read_response(response).await?));
                }
                Ok(response)
                    if response.status().as_u16() == 429 || response.status().is_server_error() =>
                {
                    last_error = Some(ExtensionError::Failed(format!(
                        "HTTP {}",
                        response.status()
                    )));
                }
                Ok(response) => {
                    return Err(ExtensionError::Failed(format!(
                        "HTTP {}",
                        response.status()
                    )));
                }
                Err(error) => {
                    last_error = Some(ExtensionError::Failed(error.to_string()));
                }
            }

            if attempt < attempts {
                let backoff = 200u64.saturating_mul(1u64 << (attempt - 1).min(6));
                tokio::time::sleep(Duration::from_millis(backoff)).await;
            }
        }

        Err(last_error.unwrap_or_else(|| ExtensionError::Failed("request failed".to_string())))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    #[tokio::test]
    async fn retries_on_server_errors() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let attempts = Arc::new(AtomicUsize::new(0));
        let server_attempts = attempts.clone();

        tokio::spawn(async move {
            for _ in 0..2 {
                let (mut socket, _) = listener.accept().await.unwrap();
                let attempts = server_attempts.clone();
                tokio::spawn(async move {
                    let mut buffer = [0u8; 1024];
                    let _ = socket.read(&mut buffer).await;
                    let index = attempts.fetch_add(1, Ordering::SeqCst);
                    let response = if index == 0 {
                        "HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    } else {
                        "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok"
                    };
                    let _ = socket.write_all(response.as_bytes()).await;
                    let _ = socket.shutdown().await;
                });
            }
        });

        let net = HttpNet::with_options(Duration::from_secs(5), 1024, 1);
        let output = net
            .invoke(ExtensionCall::Net(NetRequest {
                method: "GET".to_string(),
                url: format!("http://{addr}/"),
                headers: BTreeMap::new(),
                body: None,
            }))
            .await
            .unwrap();
        let response = match output {
            ExtensionOutput::Net(response) => response,
            _ => panic!("unexpected extension output"),
        };

        assert_eq!(response.status, 200);
        assert_eq!(response.body, b"ok");
    }
}
