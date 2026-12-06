# Configuration

## Sources and precedence

Configuration is layered, from lowest to highest priority:

1. Built-in defaults.
2. Global file: `~/.aix/config.toml`.
3. Project file: `./aix.toml`.
4. Environment override: `AIX_CONFIG=/path/to/config.toml`.
5. Environment variables for secrets and selected settings.

Later sources override earlier ones.

## Model

`AppConfig` is defined in `aix-config` and embeds the option types from each adapter, giving a
single definition of configuration. Multiple named providers are supported, with an explicit
default:

```toml
default-provider = "openai"

[providers.openai]
base-url = "https://api.openai.com/v1"
api-key = "env:OPENAI_API_KEY"
model = "gpt-4o-mini"

[providers.ollama]
base-url = "http://localhost:11434/v1"
model = "llama3.1"

[tools]
profile = "standard"

[session]
dir = ".aix/sessions"

[logging]
level = "info"
format = "pretty"
ansi = true
```

Each provider needs only `base-url`, optional `api-key`, and `model`. TOML keys use kebab-case;
snake_case names (`default_provider`, `base_url`, `api_key`) are accepted as aliases.

If no provider is configured, aix writes `~/.aix/config.toml` with a `default` provider
(`base-url = "http://127.0.0.1:1970/v1"`, `model = "auto"`) and uses it. Existing providers are
never overwritten. If a provider section omits `base-url` or `model`, the same fallback values
apply.

Selection rules:

1. Use `default_provider` when set.
2. Otherwise, if exactly one provider exists, use it.
3. Otherwise, fail and require `default_provider`.

The legacy single `[provider]` section is still accepted and is normalized to a provider named
`default`.

See [provider-configuration.md](provider-configuration.md) for the full per-provider field design
and casing rules.

## Validation

- Configuration structs use `#[serde(deny_unknown_fields)]` so typos fail fast.
- Values are validated when constructing adapters, not silently ignored.
- Missing optional values fall back to documented defaults.

## Secrets

- Prefer `env:VAR_NAME` references over inline secrets.
- Never log API keys or authorization headers.
- Keep global config readable only by the current user.

## Runtime provider updates

In the REPL, `/provider` shows the active provider and `/provider list` shows all configured
providers. Updates are applied immediately, then all providers and `default_provider` are written
to `~/.aix/config.toml`; other sections in that file are preserved.

```text
/provider
/provider list
/provider use ollama
/provider add ollama base-url=http://localhost:11434/v1 model=llama3.1
/provider remove ollama
/provider model=llama3.1 base-url=http://localhost:11434/v1
/provider api-key=none
```

`/provider add` activates the new provider. `/provider remove` refuses to remove the last provider.
Note that a project `aix.toml` or an `AIX_CONFIG` override takes precedence over the global file on
the next start, so those sources still win over a saved global update.


## Environment variables

| Variable | Purpose |
| --- | --- |
| `AIX_CONFIG` | Path to an override config file |
| `AIX_LOG` | Log filter, overrides `logging.level` |
| `OPENAI_API_KEY` | Provider key when referenced by `env:OPENAI_API_KEY` |
