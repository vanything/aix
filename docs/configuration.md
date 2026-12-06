# Configuration

## Sources and precedence

Configuration is layered, from lowest to highest priority:

1. Built-in defaults.
2. Global file: `~/.config/aix/config.toml`.
3. Project file: `./aix.toml`.
4. Environment override: `AIX_CONFIG=/path/to/config.toml`.
5. Environment variables for secrets and selected settings.

Later sources override earlier ones.

## Model

`AppConfig` is defined in `aix-config` and embeds the option types from each adapter, giving a
single definition of configuration:

```toml
[provider]
base_url = "https://api.openai.com/v1"
api_key = "env:OPENAI_API_KEY"
model = "gpt-4o-mini"

[tools]
profile = "standard"

[session]
dir = ".aix/sessions"

[logging]
level = "info"
format = "pretty"
ansi = true
```

## Validation

- Configuration structs use `#[serde(deny_unknown_fields)]` so typos fail fast.
- Values are validated when constructing adapters, not silently ignored.
- Missing optional values fall back to documented defaults.

## Secrets

- Prefer `env:VAR_NAME` references over inline secrets.
- Never log API keys or authorization headers.
- Keep global config readable only by the current user.

## Environment variables

| Variable | Purpose |
| --- | --- |
| `AIX_CONFIG` | Path to an override config file |
| `AIX_LOG` | Log filter, overrides `logging.level` |
| `OPENAI_API_KEY` | Provider key when referenced by `env:OPENAI_API_KEY` |
