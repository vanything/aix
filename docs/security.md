# Security

## Threat model

The agent can read files, write files, and execute processes. The primary risks are unintended
data loss, data exfiltration, and command execution outside the intended workspace.

## Path safety

- All file paths are resolved against the workspace root.
- After normalization, a path must remain inside the workspace.
- `..` traversal and absolute escapes are rejected unless a policy explicitly allows them.
- Symlink-aware checks are applied when resolving real paths.

## Command execution

- Every `exec` call is permission-checked.
- Default policy denies obviously destructive commands.
- Interactive mode can prompt for approval per command.
- Non-interactive mode must use an explicit policy; it cannot silently allow everything.
- Commands run with a timeout and bounded output.

## Permissions

`PermissionPolicy` returns a decision before a tool runs:

| Decision | Meaning |
| --- | --- |
| `Allow` | Run without prompting |
| `Deny` | Return an error result to the model |

Policies are synchronous so they can block on a prompt without holding async state.

## Secrets

- Secrets are read from configuration or environment references such as `env:NAME`.
- Secrets are never written to logs, session files, or tool output.
- Provider request/response logging redacts authorization headers.

## Filesystem writes

- Writes are limited to the workspace by default.
- Writes report byte counts and never echo full file contents into logs.
- Failed writes return error results without partial silent corruption.

## Future hardening

- Optional OS-level sandbox for `exec`.
- Allowlists for commands and network destinations.
- Audit log of every tool invocation.
