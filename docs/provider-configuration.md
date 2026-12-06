# Provider Configuration

Status: implemented.

## Essential fields

A provider needs only three things:

| Key | Purpose |
| --- | --- |
| `base-url` | API root; requests go to `{base-url}/chat/completions` |
| `api-key` | Optional secret or `env:VAR` reference (omit for local providers) |
| `model` | Default model name |

The provider name is the map key under `[providers.<name>]`, and `default-provider` selects the
active one.

When a provider section omits `base-url` or `model`, the built-in fallback values are
`http://127.0.0.1:1970/v1` and `auto`.

```toml
default-provider = "openai"

[providers.openai]
base-url = "https://api.openai.com/v1"
api-key = "env:OPENAI_API_KEY"
model = "gpt-4o-mini"

[providers.ollama]
base-url = "http://localhost:11434/v1"
model = "llama3.1"
```

## Selection

If no provider is configured, aix writes `~/.aix/config.toml` with a provider named `default`
using `base-url = "http://127.0.0.1:1970/v1"` and `model = "auto"`, then uses it. This bootstrap
happens only when no provider exists; existing providers are never overwritten.

1. Use `default-provider` when set.
2. Otherwise, if exactly one provider exists, use it.
3. Otherwise, fail and require `default-provider`.

The legacy single `[provider]` section is normalized to a provider named `default`.

## Casing

User-facing TOML keys use kebab-case, consistent with Cargo.toml. Rust struct fields stay
`snake_case` and serde maps them. Snake_case config keys are accepted as aliases:

```toml
default_provider = "ollama"

[providers.ollama]
base_url = "http://localhost:11434/v1"
model = "llama3.1"
```

Wire requests keep the provider's native snake_case (`max_tokens`, `tool_choice`); only the config
surface is kebab-case.

## Intentionally not included

Timeouts, retries, generation parameters (`temperature`, `max-tokens`), custom headers, and
provider-specific passthrough fields are deliberately left out of the basic surface. They can be
added later without changing the three essentials above.
