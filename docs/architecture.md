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
| `aix-core` | Domain model, capability traits, kernel, policies, agent loop |
| `aix-primitives` | Operating-system adapters for read/write/execute |
| `aix-extensions` | Extension capabilities (`net`, `ui`, future credential/agent/service) and policies |
| `aix-sandbox` | Standard `Sandbox` interface; Linux Landlock + seccomp, macOS Seatbelt, Windows Job Object |
| `aix-tools` | Model-facing tools built on the capability kernel |
| `aix-provider` | OpenAI-compatible provider, SSE parsing, provider registry |
| `aix-session` | JSONL `SessionStore` implementation |
| `aix-config` | Aggregated `AppConfig` and layered loader |
| `aix-logging` | `tracing` subscriber initialization |
| `aix-cli` | Executable package, composition root, REPL and rendering |

## Data flow

1. The composition root loads `AppConfig` and initializes logging.
2. It constructs the OS primitives, a permission policy, and the capability `Kernel`.
3. It builds the tool registry on top of the kernel, plus a provider, an event sink, and a context
   strategy, then builds an `AgentLoop`.
4. The agent asks the provider for a streamed response.
5. Text deltas are emitted as events; tool calls are invoked.
6. Tools call the kernel's `read`, `write`, or `execute` operation; the kernel authorizes the
   concrete resource target before touching the operating system.
7. Tool results are appended as messages and the loop repeats until the model stops requesting
   tools or the step limit is reached.

## Single definition

Shared types and traits exist only in `aix-core`. Provider wire formats and tool argument types
are private to their adapters and convert into core types at the boundary.

## Extension

All extension is trait-based and registered explicitly. See [extensibility.md](extensibility.md).
