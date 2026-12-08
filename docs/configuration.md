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
timeout-secs = 120
max-retries = 2

[providers.ollama]
base-url = "http://localhost:11434/v1"
model = "llama3.1"

[tools]
profile = "standard"

[agent]
max-steps = 64

[permissions]
allow-exec = true
allowed-commands = []          # empty means all commands are allowed

[extensions.net]
enabled = false
allowed-hosts = []             # empty means all hosts are allowed when enabled

[extensions.ui]
enabled = false

[sandbox]
mode = "disabled"              # disabled | prefer | required
network = "deny"               # deny | proxy

[context]
max-tokens = 32000

[storage]
path = "C:/Users/me/.aix/aix.db"   # default: ~/.aix/aix.db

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

## Permissions

```toml
[permissions]
allow-exec = true
allowed-commands = ["cargo", "git"]
```

| Key | Default | Meaning |
| --- | --- | --- |
| `allow-exec` | `true` | Permit `execute` on `Command` resources |
| `allowed-commands` | `[]` | When non-empty, only these program names may be executed |

The command allowlist uses the first token of the command. When the allowlist is non-empty, shell
control characters (`;`, `|`, `&`, backticks, `$`, `>`, `<`, newlines) are rejected, so a permitted
program cannot be chained with another command. This is a policy guard, not an OS sandbox. See
[security.md](security.md).

## Tools

```toml
[tools]
profile = "standard"   # minimal | standard
```

`minimal` exposes only `read`, `write`, and `exec`. `standard` also exposes `glob`, `grep`, `stat`,
`edit`, and `patch`. Profiles filter commands by their interface action (`retrieve`, `write`, and
`run` are the minimal actions). See [tools.md](tools.md).

## Extensions

```toml
[extensions.net]
enabled = false
allowed-hosts = ["example.com", "*.internal.test"]

[extensions.ui]
enabled = false
```

Network and UI are extension capabilities in `aix-extensions`; they are not part of the primitive
kernel. `allowed-hosts` applies when `net.enabled = true`. Exact hosts and `*.suffix` wildcards are
supported; `*` allows all hosts.

## Sandbox

```toml
[sandbox]
mode = "disabled"        # disabled | prefer | required
network = "deny"         # deny | proxy
```

- `disabled`: no sandbox; default.
- `prefer`: try the platform sandbox and fall back to environment scrubbing.
- `required`: fail closed when no platform sandbox is available.

The standard interface and platform roadmap are in [sandbox.md](sandbox.md).

## Agent

```toml
[agent]
max-steps = 64
```

`max-steps` caps model turns per request. On startup the CLI also builds a system prompt from
`AGENTS.md` (or `README.md` when absent) plus a bounded project tree, and passes it to the agent
loop. The prompt's estimated tokens are reserved from the context budget.

## Context budget

```toml
[context]
max-tokens = 32000
```

The context strategy keeps the newest messages within the estimated token budget. Token usage is
estimated as `chars / 4`; there are no separate message-count or character-budget options.

## Data directory

`~/.aix/` is the global data directory. It holds `config.toml` and `aix.db`, the SQLite database
with sessions and the audit log (see [sessions.md](sessions.md)). Override the database location
with `[storage] path`; aix creates the file and its parent directory on demand. The directory is
resolved through `directories`, so `~` is not expanded inside `path`.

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
