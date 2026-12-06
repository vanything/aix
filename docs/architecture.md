# Architecture

## Workspace layout

- `crates/`: library crates. Each library has a single responsibility and is named with the `aix-` prefix.
- `apps/`: executable crates. They contain only entry points and orchestration; business logic belongs in `crates/`.
- `docs/`: design, decision, and usage documentation.

## Dependency management

The root `Cargo.toml` is the single source of truth for dependency versions:

- `[workspace.package]`: shared metadata (version, edition, rust-version, license).
- `[workspace.dependencies]`: shared dependencies and versions; child crates reference them with `dep = { workspace = true }`.

## Toolchain

- `resolver = "3"`
- `edition = "2024"`
- The stable toolchain is pinned via `rust-toolchain.toml`.
