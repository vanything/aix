# Architecture

## Layers

```
┌─────────────────────────────────────────────┐
│ Surface    CLI REPL / headless run / TUI     │  user interaction
├─────────────────────────────────────────────┤
│ Agent      loop, context, permissions        │  orchestration
├─────────────────────────────────────────────┤
│ Commands   read / glob / grep / write / ...  │  projections
├─────────────────────────────────────────────┤
│ Interface  read | write | execute (actions)  │  closed primitive set
├─────────────────────────────────────────────┤
│ Adapters   OS filesystem, search engines     │  replaceable backends
└─────────────────────────────────────────────┘
              ↕ Provider (streaming LLM)
```

- **Interface** defines three primitives with named actions; the set is closed.
- **Adapters** are deterministic operating-system wrappers. They contain no model logic.
- **Commands** project one interface action into a model-callable function with JSON Schema input.
- **Agent** runs the model/tool loop, applies permissions, and builds context.
- **Surface** renders events and collects user input.

## Crates

| Crate | Responsibility |
| --- | --- |
| `aix-core` | Domain model, interface actions, capability traits, kernel, policies, agent loop |
| `aix-primitives` | Filesystem read/write/search engines and process execution |
| `aix-extensions` | Extension capabilities (`net`, `ui`, future credential/agent/service) and policies |
| `aix-sandbox` | Standard `Sandbox` interface; Linux Landlock + seccomp, macOS Seatbelt, Windows Job Object |
| `aix-tools` | Model-facing commands projected onto the capability kernel |
| `aix-provider` | OpenAI-compatible provider, SSE parsing, provider registry |
| `aix-session` | SQLite `SessionStore` implementation with project scoping |
| `aix-sqlite` | SQLite connection, pragmas, and schema migrations for the global `~/.aix/aix.db` |
| `aix-config` | Aggregated `AppConfig` and layered loader |
| `aix-logging` | `tracing` subscriber initialization |
| `aix-cli` | Executable package, composition root, REPL and rendering |

## Data flow

1. The composition root loads `AppConfig` and initializes logging.
2. It constructs the OS primitives, the read router with its search engine, a permission policy,
   and the capability `Kernel`.
3. It builds the command registry on top of the kernel, plus a provider, an event sink, and a
   context strategy, then builds an `AgentLoop`.
4. The agent asks the provider for a streamed response.
5. Text deltas are emitted as events; tool calls are invoked.
6. Commands bind their arguments into one operation and call the kernel; the kernel authorizes the
   capability, action, and resource, records the decision, then dispatches to the adapter.
7. Tool results are appended as messages and the loop repeats until the model stops requesting
   tools or the step limit is reached.
8. The composition root persists each turn to `~/.aix/aix.db` through `SessionStore` and records
   capability decisions in the same database through `AuditSink`.

## Single definition

Shared types and traits exist only in `aix-core`. Provider wire formats and tool argument types
are private to their adapters and convert into core types at the boundary.

## Extension

All extension is trait-based and registered explicitly. See [extensibility.md](extensibility.md).
