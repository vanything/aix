# AGENTS

This repository is a Rust workspace implementing a minimal AI agent built on three primitive
capabilities: read, write, and exec.

## Directory structure

```
.
├─ apps/      # Executable packages (lib + src/bin/<name>.rs)
├─ crates/    # All libraries (lib crates)
├─ docs/      # All project documentation
├─ Cargo.toml # Workspace root manifest
└─ AGENTS.md
```

## Conventions

- Libraries live in `crates/` and are named with the `aix-` prefix.
- Executable packages live in `apps/`. Shared logic goes in `src/lib.rs`; each executable entry
  point lives in `src/bin/<name>.rs`, so a single package can host multiple binaries. Declare
  artifact names explicitly via `[[bin]]`.
- All documentation lives in `docs/`. Do not scatter Markdown elsewhere (except `README.md` and
  `AGENTS.md`).
- All dependencies are defined in the root `Cargo.toml` under `[workspace.dependencies]`. Child
  crates reference them with `dep = { workspace = true }`. Never hard-code versions in child
  crates.
- Shared metadata (`version`, `edition`, etc.) uses
  `[workspace.package]`; child crates inherit with `.workspace = true`.
- All crates opt into the shared lint configuration with `[lints] workspace = true`.
- Use `resolver = "3"` and `edition = "2024"`.
- New members are picked up by the glob in `members = ["crates/*", "apps/*"]`; the directory
  itself is the member.
- All output documents, code comments, and command-line arguments/output must be written in
  English.

## Module organization

- Organize code by feature using directories; do not flatten every module into one level.
- Use the `foo.rs` + `foo/` layout (submodules in a sibling `foo/` directory) instead of
  `mod.rs` entry files.
- Unit tests live beside the code in `#[cfg(test)]` modules; integration tests live in each
  crate's `tests/` directory and use only the public API.
- Keep domain types and port traits in `aix-core`; adapters (tools, provider, session) only
  implement them and must not redefine shared types.

## Architecture rules

- Dependency direction is one-way: `aix-core` has no dependency on other `aix-*` crates;
  adapters depend on `aix-core`; `aix-config` composes adapters' options; `aix-cli` is the only
  composition root.
- Core capabilities are closed: `read`, `write`, `execute` over `Path` and `Command`. Higher-level
  capabilities (`net`, `ui`, `credential`, `agent`, `service`) live in `aix-extensions` and must
  not be added to `Kernel` or to the primitive `Capability`/`Resource` enums.
- `aix-primitives` implements only the primitive and search-engine traits; `aix-tools` implements model-facing
  `Tool` types on top of `Kernel`; `aix-extensions` implements extension ports and policies.
- `aix-sandbox` is the only crate allowed to contain narrowly scoped `unsafe` code, for `pre_exec`
  and platform sandbox syscalls. Every other crate keeps `#![forbid(unsafe_code)]`.
- Single definition: message/content/tool/event/capability types and every port trait live only in
  `aix-core`. Adapter wire types are private and convert into core types.
- Extension is trait-based: implement `Tool`, `Provider`, `SessionStore`, `PermissionPolicy`,
  `EventSink`, `ContextStrategy`, or a primitive trait, then register explicitly at the composition
  root.
- Prefer `Arc<dyn Trait>` at extension boundaries and keep those traits object-safe.
- All persistent state lives in `~/.aix/` (`config.toml` and the SQLite database `aix.db`); never
  write runtime data into the working directory. `aix-sqlite` owns the connection and the schema
  migrations (`src/migrations/`, applied in order and tracked by `PRAGMA user_version`); adapters
  and the CLI build on `aix_sqlite::Database` instead of opening their own connections.

## Logging and errors

- Libraries emit `tracing` spans/events and do not initialize a subscriber.
- Only `aix-logging` initializes tracing (format, filter, output target). Logs go to stderr;
  user-facing output goes to stdout.
- Library errors use `thiserror`; only `aix-cli` uses `anyhow` to aggregate at the boundary.

## Common commands

```sh
cargo check --workspace
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all
```

## Development workflow

- New library: create a crate under `crates/<name>` and register it in the root `Cargo.toml`
  under `[workspace.dependencies]`.
- New executable: add `src/bin/<name>.rs` under the relevant `apps/` package and declare it via
  `[[bin]]`.
- Run formatting, clippy, and tests before committing.
