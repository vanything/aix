# Security

## Threat model

The agent can read files, write files, and execute processes. The primary risks are unintended
data loss, data exfiltration, and command execution outside the intended workspace.

## Path safety

- All file paths are resolved against the workspace root.
- The root and target are canonicalized before use.
- `..` traversal and symlink escapes are rejected.
- Writes refuse to follow a symlink target.
- Search and discover authorize the request root once, then canonicalize every accessed file and
  refuse anything outside the workspace; `.git` and symlinks are never traversed.
- Full TOCTOU resistance still requires platform-specific safe-open primitives.

## Command execution

- `execute` is configurable with `[permissions] allow-exec`.
- An optional `allowed-commands` allowlist restricts the first program token and rejects shell
  control characters, preventing command chaining when the allowlist is active.
- Network access is an extension: `[extensions.net] enabled` plus `allowed-hosts` gate it.
- Commands run with a timeout, closed stdin, and bounded output.
- The process is killed if the timeout elapses; Unix kills the process group, Windows uses a
  per-command Job Object.
- This is a policy guard, not a full OS sandbox on Windows; Linux uses Landlock + seccomp through a
  helper process, macOS uses Seatbelt.

## Audit

- Every capability decision is recorded through `AuditSink`.
- The CLI writes events to the `audit` table of `~/.aix/aix.db` from a background thread; when the
  queue is full, events are dropped and counted rather than blocking the agent.
- Audit includes capability, action, resource, decision, project, and session.
- `aix audit list` inspects recorded decisions.

## Permissions

`PermissionPolicy` returns a decision before a tool runs:

| Decision | Meaning |
| --- | --- |
| `Allow` | Run without prompting |
| `Deny` | Return an error result to the model |

Policies are synchronous so they can block on a prompt without holding async state.

## Secrets

- Secrets are read from configuration or environment references such as `env:NAME`.
- Secrets are never written to logs, session storage, or tool output.
- Provider request/response logging redacts authorization headers.

## Filesystem writes

- Writes are limited to the workspace by default.
- Overwrites go through a temporary file and rename; permissions are preserved.
- `replace` and `patch` read the file first (bounded and UTF-8 only), apply exact replacements, and
  write once; nothing is written when a replacement does not match.
- `delete` removes files and symlinks (never their targets); directories require `recursive`, and
  the workspace root cannot be deleted.
- `move` confines both source and destination to the workspace and authorizes the destination.
- Writes report byte counts and never echo full file contents into logs.
- Failed writes return error results without partial silent corruption.

## Future hardening

- Optional OS-level sandbox for `exec`.
- Allowlists for commands and network destinations.
- Audit log of every tool invocation.
