# Providers

## Port

```rust
pub type EventStream =
    Pin<Box<dyn Stream<Item = Result<StreamEvent, ProviderError>> + Send>>;

#[async_trait]
pub trait Provider: Send + Sync {
    fn name(&self) -> &'static str;
    async fn stream(&self, request: ChatRequest) -> Result<EventStream, ProviderError>;
}
```

The provider owns transport details. The core only sees `ChatRequest` and `StreamEvent`.

## OpenAI-compatible

The first implementation targets the OpenAI Chat Completions API with streaming, which is also
served by DeepSeek, Ollama, vLLM, and many gateways.

- Request: `POST {base_url}/chat/completions` with `stream = true`.
- Auth: `Authorization: Bearer <api_key>` when a key is configured.
- Streaming: Server-Sent Events, `data: [DONE]` terminates the stream.
- Deltas: `choices[0].delta.content` becomes `TextDelta`.
- Tool calls: `choices[0].delta.tool_calls` become `ToolCall` events.

## Options

```toml
[provider]
base_url = "https://api.openai.com/v1"
api_key = "env:OPENAI_API_KEY"
model = "gpt-4o-mini"
```

The provider options type is defined once in `aix-provider` and embedded in `AppConfig`. API keys
may be supplied directly or resolved from the environment; secrets are never logged.

## Registry

Providers are constructed through a factory keyed by kind. Registration is explicit and lives at
the composition root.

## Future work

- Anthropic Messages API.
- Retry and backoff with jitter.
- Request/response tracing without leaking secrets.
- Token accounting per request.
