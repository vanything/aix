# Tools

Tools are the model-facing projection of the primitive layer.

## Trait

```rust
#[async_trait]
pub trait Tool: Send + Sync {
    fn name(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn parameters(&self) -> &serde_json::Value;
    async fn invoke(&self, ctx: &ToolContext, args: serde_json::Value)
        -> Result<ToolOutput, ToolError>;
}
```

- `parameters` returns a JSON Schema generated from a Rust struct via `schemars`, so the schema and
  the deserialization target are one definition.
- `ToolContext` carries the working directory and session identity.
- `ToolOutput` carries text plus an error flag.

## Profiles

| Profile | Tools |
| --- | --- |
| Minimal | `read`, `write`, `exec` |
| Standard | `read`, `write`, `edit`, `exec` |

The standard profile adds `edit`, a composite implemented with `read` and `write` that performs an
exact string replacement and avoids rewriting an entire file.

Future composites:

| Tool | Composition |
| --- | --- |
| `list` | `read` on a directory |
| `glob` | `read` plus path matching |
| `grep` | `read` plus content matching |

## Registry

`ToolRegistry` maps a tool name to `Arc<dyn Tool>`. Registration is explicit:

```rust
let mut registry = ToolRegistry::new();
registry.register(Arc::new(ReadTool::new()));
```

The registry is immutable after construction and cheap to share through an `Arc`.

## Schema generation

Tools define an arguments struct and derive `serde::Deserialize` and `schemars::JsonSchema`.
`schema_of::<Args>()` produces the JSON Schema. This enforces the single-definition principle and
makes tool inputs type-safe at the boundary.

## Errors

Each tool returns `ToolError`. Errors are converted into a `ToolResult` with `ok = false` so the
model can observe failures instead of aborting the loop.
