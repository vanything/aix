# aix

A Rust workspace project.

## Structure

| Path | Purpose |
| --- | --- |
| `apps/` | All executables (bin crates) |
| `crates/` | All libraries (lib crates) |
| `docs/` | All documentation |

## Quick start

```sh
cargo build --workspace
cargo run -p aix-cli
```

## Conventions

- Dependencies are defined centrally in the root `Cargo.toml` under `[workspace.dependencies]`.
- Uses `resolver = "3"` and `edition = "2024"`.
- See [AGENTS.md](AGENTS.md) for development conventions and [docs/README.md](docs/README.md) for the documentation index.
