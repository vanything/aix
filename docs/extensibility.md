# Extensibility

The agent is extended by implementing a trait and registering it at the composition root. No core
changes are required.

## Extension points

| Trait | Location | Purpose |
| --- | --- | --- |
| `Tool` | `aix_core::tool` | Model-callable capability |
| `Command` / `CommandTool` | `aix_core::tool` | Projection of a command onto one operation |
| `Primitive` | `aix_core::primitive` | Unified read/write/execute backend |
| `SearchEngine` | `aix_core::primitive` | Backend for one family of search kinds |
| `Ranker` | `aix_core::primitive` | Ordering and truncation of search results |
| `Extension` | `aix_extensions` | Unified extension capability |
| `ExtensionPolicy` | `aix_extensions` | Extension authorization |
| `Provider` | `aix_core::provider` | LLM backend |
| `SessionStore` | `aix_core::session` | Conversation persistence |
| `PermissionPolicy` | `aix_core::policy` | Primitive allow/deny decisions |
| `EventSink` | `aix_core::event` | Consume agent events (UI, logging, tests) |
| `ContextStrategy` | `aix_core::context` | Build/compact the message context |

## Adding a command

1. Define an arguments struct:

   ```rust
   #[derive(serde::Deserialize, schemars::JsonSchema)]
   struct Args { path: String }
   ```

2. Write a `bind` function that converts the arguments into exactly one `PrimitiveRequest`.
3. Register a `Command` through `CommandTool`; the schema is derived from the argument struct.
4. The command must not access the operating system. If it needs new behavior, add an interface
   action and implement it in an adapter instead.

## Adding a search engine

1. Implement `SearchEngine` for the kinds it supports (`supports`).
2. Confine every accessed path to the workspace and observe the cancellation token.
3. Register it at the composition root with `ReadRouter::with_engine`.
4. Keep ranking in a `Ranker`; engines only locate matches. The default `RelevanceRanker` is
   deterministic and replaceable.

Symbol, semantic, and knowledge-graph engines follow this path; they are not new primitives.

## Adding an extension capability

1. Add a trait, request/response types, options, and a policy in `aix-extensions`.
2. Keep it out of `aix-core`'s `Capability`, `Resource`, and `Kernel`.
3. Wire the extension at the composition root when a model-facing tool needs it.

## Adding a provider

1. Implement `Provider` in `aix-provider`.
2. Convert the provider wire format into core `Message` / `StreamEvent`.
3. Add an option variant and construct it in the provider factory.

## Adding a session store

Implement `SessionStore` and register it where sessions are constructed. The default
implementation is `SqliteSessionStore`, which builds on the shared `aix-sqlite::Database`.

## Adding a policy

Implement `PermissionPolicy`. Policies are synchronous decisions so they can be used before an
async tool invocation. Policies can prompt the user or enforce workspace rules.

## Adding an event consumer

Implement `EventSink`. The CLI uses one to render text deltas and tool activity; a TUI or a test
harness can supply its own.

## Adding a context strategy

Implement `ContextStrategy` to control truncation or summarization of message history. The default
keeps the most recent messages within a budget.

## Registration discipline

Registration is explicit:

- Tools: build a `ToolRegistry` and call `register`.
- Providers: construct via the provider factory.
- No global registries and no auto-discovery macros.

This keeps wiring visible, testable, and easy to replace in tests.
