# Architecture

## Layers

```
┌─────────────────────────────────────────────┐
│ Surface    CLI REPL / headless run / TUI     │  user interaction
├─────────────────────────────────────────────┤
│ Agent      loop, context, permissions        │  orchestration
├─────────────────────────────────────────────┤
│ Tools      read / write / edit / exec / ...  │  composition
├─────────────────────────────────────────────┤
│ Atoms      Read | Write | Exec               │  closed primitive set
└─────────────────────────────────────────────┘
              ↕ Provider (streaming LLM)
```

- **Atoms** are deterministic operating-system wrappers. They contain no model logic.
- **Tools** turn atoms and compositions into model-callable functions with JSON Schema input.
- **Agent** runs the model/tool loop, applies permissions, and builds context.
- **Surface** renders events and collects user input.

## Crates

| Crate | Responsibility |
| --- | --- |
| `aix-core` | Domain model, all port traits, agent loop, context strategy |
| `aix-tools` | `read`, `write`, `exec` atoms; `edit`, `list`, `glob`, `grep` composites |
| `aix-provider` | OpenAI-compatible provider, SSE parsing, provider registry |
| `aix-session` | JSONL `SessionStore` implementation |
| `aix-config` | Aggregated `AppConfig` and layered loader |
| `aix-logging` | `tracing` subscriber initialization |
| `aix-cli` | Executable package, composition root, REPL and rendering |

## Data flow

1. The composition root loads `AppConfig` and initializes logging.
2. It constructs a provider, a tool registry, a permission policy, an event sink, and a context
   strategy, then builds an `AgentLoop`.
3. The agent asks the provider for a streamed response.
4. Text deltas are emitted as events; tool calls are permission-checked and invoked.
5. Tool results are appended as messages and the loop repeats until the model stops requesting
   tools or the step limit is reached.

## Single definition

Shared types and traits exist only in `aix-core`. Provider wire formats and tool argument types
are private to their adapters and convert into core types at the boundary.

## Extension

All extension is trait-based and registered explicitly. See [extensibility.md](extensibility.md).
