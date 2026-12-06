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

Providers are named, with one explicit default:

```toml
default-provider = "openai"

[providers.openai]
base-url = "https://api.openai.com/v1"
api-key = "env:OPENAI_API_KEY"
model = "gpt-4o-mini"
timeout-secs = 120
max-retries = 2

[providers.ollama]
base-url = "http://localhost:11434/v1"
model = "llama3.1"
```

`timeout-secs` sets the total HTTP timeout. `max-retries` retries network errors, `429`, and
`5xx` responses with exponential backoff.

Each provider needs only `base-url`, optional `api-key`, and `model`. TOML keys use kebab-case;
snake_case keys remain accepted as aliases. If no provider is configured, aix writes
`~/.aix/config.toml` with a `default` provider (`base-url = "http://127.0.0.1:1970/v1"`,
`model = "auto"`) and uses it; existing providers are never overwritten. Missing `base-url` or
`model` in an explicit provider also fall back to those values. The provider options type is
defined once in `aix-provider` and embedded in `AppConfig`. API keys may be supplied directly or
resolved from the environment; secrets are never logged. The legacy single `[provider]` section is
normalized to a provider named `default`.

## Registry

Providers are stored by name in `AppConfig.providers`. `default_provider` selects the active one;
if it is absent and exactly one provider exists, that provider is used. The composition root builds
the active provider explicitly.

## Future work

See [provider-configuration.md](provider-configuration.md) for the proposed per-provider fields,
including `kind`, timeouts, retries, generation parameters, headers, and compatibility options.

- Anthropic Messages API.
- Retry and backoff with jitter.
- Request/response tracing without leaking secrets.
- Token accounting per request.
