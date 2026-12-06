# Capability System

The agent is split into a closed primitive kernel and an extension layer. Extensions never modify
the three primitives.

## Primitive capabilities

There are exactly three atomic capabilities, matching Unix `rwx`:

| Capability | Meaning | Resource |
| --- | --- | --- |
| `read` | Observe a resource | `Path` |
| `write` | Mutate a resource | `Path` |
| `execute` | Run a process | `Command` |

`aix_core::primitive::Kernel` exposes exactly three methods:

```rust
pub async fn read(&self, request: ReadRequest) -> Result<ReadOutput, PrimitiveError>;
pub async fn write(&self, request: WriteRequest) -> Result<WriteOutput, PrimitiveError>;
pub async fn execute(&self, request: ExecRequest) -> Result<ExecOutput, PrimitiveError>;
```

All primitive backends implement one unified trait:

```rust
#[async_trait]
pub trait Primitive: Send + Sync {
    fn capability(&self) -> Capability;
    async fn invoke(&self, request: PrimitiveRequest) -> Result<PrimitiveOutput, PrimitiveError>;
}
```

`PrimitiveRequest` and `PrimitiveOutput` are the common envelopes for `Read`, `Write`, and
`Execute`.

Authorization happens at this boundary:

```text
Tool -> Kernel.read/write/execute -> PermissionPolicy -> OS primitive
```

The primitive `Capability` enum has only `Read`, `Write`, and `Execute`, and `Resource` has only
`Path` and `Command`.

## Extension capabilities

Everything beyond files and processes is an extension, implemented outside the kernel:

| Extension | Purpose |
| --- | --- |
| `net` | HTTP and other network access |
| `ui` | Screenshots, clicks, desktop automation |
| `credential` | Secret access and rotation |
| `agent` | Sub-agents and delegation |
| `service` | MCP and external service calls |

These live in `aix-extensions`:

- `ExtensionCapability` and `ExtensionResource` describe extension requests.
- `ExtensionCall` and `ExtensionOutput` are the unified invocation envelope.
- `ExtensionPolicy` authorizes extension requests.
- `Extension` is the unified extension trait.
- `ExtensionRegistry` maps a capability to its extension.
- `HttpNet` and `NoopUi` are reference adapters.
- `DefaultExtensionPolicy` enforces `enabled` flags and host allowlists.

They are **not** part of `Kernel` and cannot add variants to the primitive `Capability` or
`Resource` enums.

## Layers

| Layer | Crate | Responsibility |
| --- | --- | --- |
| Primitive kernel | `aix-core` | `read`/`write`/`execute`, primitive traits, policies, agent loop |
| Primitive adapters | `aix-primitives` | Filesystem and process implementations |
| Extension capabilities | `aix-extensions` | `net`, `ui`, and future extension ports/policies |
| Model-facing tools | `aix-tools` | `read`, `write`, `exec`, `edit`, `apply_patch`, `list`, `glob`, `grep` |
| Composition root | `aix-cli` | Builds primitives, policy, kernel, tools, provider |

## Policies

Primitive policy (`WorkspacePolicy`):

- paths must stay inside the workspace;
- `execute` is configurable;
- optional command allowlist rejects shell control characters.

Extension policy (`DefaultExtensionPolicy`):

- `net` is disabled by default; when enabled, host allowlists apply;
- `ui` is disabled by default;
- `credential`, `agent`, and `service` are denied until their adapters and policies exist.

Deny takes precedence over allow. Policies are synchronous so an implementation can prompt the user
before returning.

## Security notes

`execute` is the strongest primitive. It can read and write anything the host process can, so path
rules for `read`/`write` are not a hard boundary while `execute` is enabled. Linux uses Landlock +
seccomp through a helper process, macOS uses Seatbelt, and Windows uses a per-command Job Object.
Windows filesystem and network isolation still needs a restricted token, AppContainer, or a VM.

## Extending

- New primitive backend: implement `ReadPrimitive`, `WritePrimitive`, or `ExecPrimitive` in
  `aix-primitives`.
- New model-facing primitive tool: implement `Tool` in `aix-tools` and call `Kernel`.
- New extension capability: add it to `aix-extensions` with its own trait, policy, and options.
  Do not add it to `Capability`, `Resource`, or `Kernel`.
