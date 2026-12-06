# AGENTS

This repository is a Rust workspace with unified directory and dependency conventions.

## Directory structure

```
.
├─ apps/      # All executables (bin crates)
├─ crates/    # All libraries (lib crates)
├─ docs/      # All project documentation
├─ Cargo.toml # Workspace root manifest
└─ AGENTS.md
```

## Conventions

- Libraries live in `crates/` and are named with the `aix-` prefix.
- Executables live in `apps/` and declare their artifact name via `[[bin]]`.
- All documentation lives in `docs/`. Do not scatter Markdown elsewhere (except `README.md` and `AGENTS.md`).
- All dependencies are defined in the root `Cargo.toml` under `[workspace.dependencies]`. Child crates reference them with `dep = { workspace = true }`. Never hard-code versions in child crates.
- Shared metadata (`version`, `edition`, `rust-version`, `license`, etc.) uses `[workspace.package]`; child crates inherit with `.workspace = true`.
- Use `resolver = "3"` and `edition = "2024"`.
- New members are picked up by the glob in `members = ["crates/*", "apps/*"]`; the directory itself is the member.
- All output documents, code comments, and command-line arguments/output must be written in English.

## Common commands

```sh
cargo check --workspace
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all
```

## Development workflow

- New library: create a crate under `crates/<name>` and register it in the root `Cargo.toml` under `[workspace.dependencies]`.
- New executable: create a crate under `apps/<name>` and reference required libraries via workspace dependencies.
- Run formatting, clippy, and tests before committing.
