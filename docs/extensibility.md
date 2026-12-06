# Extensibility

The agent is extended by implementing a trait and registering it at the composition root. No core
changes are required.

## Extension points

| Trait | Location | Purpose |
| --- | --- | --- |
| `Tool` | `aix_core::tool` | Model-callable capability |
| `Primitive` | `aix_core::primitive` | Unified read/write/execute backend |
| `Extension` | `aix_extensions` | Unified extension capability |
| `ExtensionPolicy` | `aix_extensions` | Extension authorization |
| `Provider` | `aix_core::provider` | LLM backend |
| `SessionStore` | `aix_core::session` | Conversation persistence |
| `PermissionPolicy` | `aix_core::policy` | Primitive allow/deny decisions |
| `EventSink` | `aix_core::event` | Consume agent events (UI, logging, tests) |
| `ContextStrategy` | `aix_core::context` | Build/compact the message context |

## Adding a tool

1. Define an arguments struct:

   ```rust
   #[derive(serde::Deserialize, schemars::JsonSchema)]
   struct Args { path: String }
   ```

2. Implement `Tool`, deriving the schema with `schema_of::<Args>()`.
3. Call `Kernel` for any read, write, or execute work.
4. Use `aix-extensions` for network or UI capabilities; do not add them to `Kernel`.
5. Register it in the tool builder at the composition root.

Tools should compose `read`, `write`, and `exec` wherever possible instead of adding new I/O
primitives.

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
implementation is `JsonlSessionStore`.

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
