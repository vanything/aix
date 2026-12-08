# Principles

These principles are architectural constraints, not suggestions.

## Single definition (SSOT)

- Domain types (`Message`, `Content`, `ToolCall`, `ToolResult`, `AgentEvent`) and all port traits
  are defined exactly once, in `aix-core`.
- Adapters define private wire types and convert them into core types. They must not redefine
  shared types.
- Tool argument structs derive both `serde::Deserialize` and `schemars::JsonSchema`, so the JSON
  Schema and the Rust type come from one definition.

## Ports and adapters

`aix-core` contains the domain model and the traits (ports). Concrete crates are adapters:

| Port | Adapter |
| --- | --- |
| `Tool` | `aix-tools` |
| `Command` / `CommandTool` | `aix-tools` (registration), `aix-core` (machinery) |
| `Primitive` | `aix-primitives` |
| `SearchEngine` | `aix-primitives` (filesystem), future adapter crates |
| `Ranker` | `aix-core` default, replaceable at the composition root |
| `Extension` / `ExtensionPolicy` | `aix-extensions` |
| `Sandbox` | `aix-sandbox` |
| `Provider` | `aix-provider` |
| `SessionStore` | `aix-session` (SQLite through `aix-sqlite`) |
| `PermissionPolicy` | composition root or future policy crate |
| `EventSink` | CLI, TUI, or tests |
| `ContextStrategy` | composition root or future context crate |

## Projection invariant

Model-facing commands are projections of the capability interface. Every command binds its
arguments into exactly one `PrimitiveRequest` and calls `Kernel`; commands contain no I/O and no
business logic. A command that cannot be expressed that way means the interface is missing an
action, so extend the interface instead of adding logic to the command.

## Dependency direction

```
aix-core
  ↑        ↑           ↑          ↑
primitives extensions sandbox  provider/session/sqlite/logging
  ↑        ↑           ↑          ↑
  └────────┴───────────┴──────────┴── aix-config
                         ↑
                      aix-cli (composition root)
```

- `aix-core` never depends on another `aix-*` crate.
- Adapters depend on `aix-core`.
- `aix-config` depends on adapter option types so configuration has a single definition.
- `aix-cli` wires everything and is the only place that knows all crates.

## Object-safe traits

- Extension boundaries use `Arc<dyn Trait>`.
- Async traits use `async-trait` so they remain object-safe.
- Traits are `Send + Sync`.

## Errors

- Each library uses `thiserror` and exposes typed errors.
- Only `aix-cli` uses `anyhow` to aggregate errors at the process boundary.
- Public error and event enums are `#[non_exhaustive]` so variants can be added without breaking
  downstream code.

## Standardization

- All crates opt into `[workspace.lints]`; every crate keeps `#![forbid(unsafe_code)]` except
  `aix-sandbox`, which contains narrowly scoped `unsafe` code for `pre_exec` and platform
  sandboxing.
- Serialization uses `serde`; JSON Schema uses `schemars`.
- Instrumentation uses `tracing`; subscriber setup is centralized in `aix-logging`.
- Configuration structs use `#[serde(deny_unknown_fields)]` to fail fast on typos.
