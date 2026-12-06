# Tools

Tools are the model-facing projection of the capability layer. They parse model arguments and call
`Kernel`; they must not access the operating system directly.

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
- `ToolContext` carries the working directory, session identity, and cancellation token.
- `ToolOutput` carries text, an error flag, and structured metadata.
- Metadata is copied into `ToolResult` so sessions, UI, and audit can inspect it without parsing
  text. Examples: `bytes_written` for `write`, `exit_code` and truncation flags for `exec`,
  `kind`/`truncated` for `read`.

## Profiles

| Profile | Tools |
| --- | --- |
| Minimal | `read`, `write`, `exec` |
| Standard | `read`, `write`, `exec`, `edit`, `apply_patch`, `list`, `glob`, `grep` |

The standard profile adds model-facing conveniences. Every tool calls `Kernel`, so capability
checks apply to composites as well as atoms.

- `apply_patch` applies an ordered list of exact `{old, new}` replacements to one text file and
  writes the result only after every replacement succeeds.
- `glob` and `grep` walk in parallel, honor `.gitignore`/`.ignore`, skip symlinks, stop at 1000
  results, and observe cancellation.

## Registry

`ToolRegistry` maps a tool name to `Arc<dyn Tool>`. Registration is explicit:

```rust
let kernel = Arc::new(Kernel::new(read, write, exec, net, ui, policy));
let mut registry = ToolRegistry::new();
registry.register(Arc::new(ReadTool::new(kernel.clone())));
```

The registry is immutable after construction and cheap to share through an `Arc`.

## Schema generation

Tools define an arguments struct and derive `serde::Deserialize` and `schemars::JsonSchema`.
`schema_of::<Args>()` produces the JSON Schema. This enforces the single-definition principle and
makes tool inputs type-safe at the boundary.

## Errors

Each tool returns `ToolError`. Errors are converted into a `ToolResult` with `ok = false` so the
model can observe failures instead of aborting the loop.
