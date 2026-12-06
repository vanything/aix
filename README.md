# aix

A minimal Rust AI agent built on three primitive capabilities: read, write, and exec.

Every higher-level tool is a composition of those primitives, and every extension point is a
trait defined once in `aix-core`.

## Structure

| Path | Purpose |
| --- | --- |
| `apps/` | Executable packages (shared `lib.rs` + `src/bin/*.rs`) |
| `crates/` | Libraries (core, primitives, extensions, sandbox, tools, provider, config, session, logging) |
| `docs/` | All documentation |

## Quick start

```sh
cargo build --workspace
cargo run -p aix-cli --bin aix
```

Configure a provider through `aix.toml` (or `AIX_CONFIG`), then run interactively or once:

```sh
aix
aix run "list the files in this directory"
aix --resume <session-id>
aix run "continue the task" --resume <session-id>
```

## Design

- **Primitives first**: `read`, `write`, `exec`; everything else composes them.
- **Ports and adapters**: `aix-core` defines domain types and traits; other crates implement them.
- **Single definition**: shared types and traits exist exactly once in `aix-core`.
- **Explicit registration**: tools and providers are registered at the composition root.

## Documentation

See [docs/README.md](docs/README.md). Development conventions are in [AGENTS.md](AGENTS.md).
