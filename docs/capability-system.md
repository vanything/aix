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

Each capability is one interface with named actions. Actions make the finest-grained intent
explicit without adding capabilities:

| Action | Capability | Purpose |
| --- | --- | --- |
| `retrieve` | read | Read a file window or list a directory |
| `discover` | read | Find paths by glob pattern |
| `search` | read | Search file contents |
| `inspect` | read | Report path metadata |
| `write` | write | Create, overwrite, or append a file |
| `replace` | write | Replace one exact string |
| `patch` | write | Apply ordered exact replacements atomically |
| `delete` | write | Delete a file, symlink, or directory |
| `move` | write | Move or rename a path inside the workspace |
| `run` | execute | Run a command |

`aix_core::primitive::Kernel` exposes three typed methods plus one envelope entry point:

```rust
pub async fn read(&self, request: ReadRequest) -> Result<ReadOutput, PrimitiveError>;
pub async fn write(&self, request: WriteRequest) -> Result<WriteOutput, PrimitiveError>;
pub async fn execute(&self, request: ExecRequest) -> Result<ExecOutput, PrimitiveError>;
pub async fn invoke(&self, request: PrimitiveRequest) -> Result<PrimitiveOutput, PrimitiveError>;
```

`ReadRequest` and `WriteRequest` carry an action; `ExecRequest` is flat because `execute` has a
single action today.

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

Authorization happens at this boundary and includes the action:

```text
Command -> Kernel.invoke -> PermissionPolicy (capability, action, resource) -> Audit -> Primitive
```

The primitive `Capability` enum has only `Read`, `Write`, and `Execute`, and `Resource` has only
`Path` and `Command`.

## Search engines

`read.search` is resolved by registered search engines. The kernel-level `ReadRouter` implements the
read primitive and dispatches:

- `retrieve`, `discover`, and `inspect` go to the filesystem reader;
- `search` goes to the first registered `SearchEngine` that supports the requested `SearchKind`
  (`text` and `regex` are served by the filesystem engine);
- results are ordered, ranked by `Ranker`, and truncated before they leave the kernel.

Engines and rankers are ports. `aix-primitives` ships the filesystem engine built on the ripgrep
crates; additional engines (symbols, semantics, knowledge graphs) register at the composition root
without kernel changes.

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
| Primitive kernel | `aix-core` | Interfaces, actions, kernel, policies, agent loop |
| Primitive adapters | `aix-primitives` | Filesystem read/write/search engines and processes |
| Extension capabilities | `aix-extensions` | `net`, `ui`, and future extension ports/policies |
| Model-facing commands | `aix-tools` | `read`, `glob`, `grep`, `stat`, `write`, `edit`, `patch`, `exec` |
| Composition root | `aix-cli` | Builds primitives, router, policy, kernel, commands, provider |

## Policies

Primitive policy (`WorkspacePolicy`):

- paths must stay inside the workspace;
- `execute` is configurable;
- optional command allowlist rejects shell control characters.

The policy sees the capability, action, and resource, so it can distinguish a search root from a
single file retrieval. Extension policy (`DefaultExtensionPolicy`):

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

- New primitive backend: implement `Primitive` in `aix-primitives`.
- New search engine: implement `SearchEngine` and register it with `ReadRouter` at the composition
  root.
- New model-facing command: implement `Command` + `bind` in `aix-tools` and register it; the
  command must call `Kernel`.
- New extension capability: add it to `aix-extensions` with its own trait, policy, and options.
  Do not add it to `Capability`, `Resource`, or `Kernel`.
