# Sandbox Design

Status: standard interface implemented in `aix-sandbox`; Linux (Landlock + seccomp), macOS
(Seatbelt), and Windows (Job Object) adapters are implemented. Linux and macOS are compile-checked
per target; Windows is runtime-tested. The capability kernel already enforces policy in process,
but `execute` can bypass filesystem rules. This document describes the OS-level sandbox layer that
backs the `execute` capability.

## Current implementation

```rust
pub trait Sandbox: Send + Sync {
    fn apply(&self, command: &mut std::process::Command) -> Result<(), SandboxError>;
    fn describe(&self) -> SandboxProfile;
}
```

Adapters:

- `NoopSandbox`: no restrictions; used when `sandbox.mode = "disabled"`.
- `EnvScrubSandbox`: clears the child environment and re-adds an allowlist; removes secrets.
- `FallbackSandbox`: tries the primary sandbox and falls back to `EnvScrubSandbox` for
  `mode = "prefer"`.
- `UnsupportedSandbox`: returns `SandboxError::Unavailable`; used on platforms without an adapter,
  which fails closed for `mode = "required"`.
- `LandlockSandbox` (Linux): applies Landlock + seccomp inside a `pre_exec` closure. Used for
  direct embedding and sandbox tests.
- `HelperSandbox` (Linux): rewrites the command to run through `aix __sandbox-exec`, so the
  ruleset is built and applied in a fresh single-threaded helper process before `exec`.
- `SeatbeltSandbox` (macOS): rewrites the command to run under `sandbox-exec` with a deny-default
  profile.
- `WindowsJobSandbox` (Windows): creates a per-command Job Object with kill-on-close. On timeout the
  job is dropped, terminating the whole process tree.

`OsExec` applies the sandbox to a `std::process::Command` before converting it to a Tokio command
and spawning. `select_sandbox(profile, workspace)` chooses the adapter from configuration.

### Landlock rules (Linux)

- Read-only: `/usr`, `/bin`, `/sbin`, `/lib`, `/lib64`, `/etc`, `/proc`, and common `/dev` files.
- Read/write: workspace and the system temp directory.
- Deny everything else by default.
- When `network = "deny"`, TCP bind/connect are handled with no allowed ports, so Landlock denies
  them on kernels with ABI v4+.

A seccomp filter then blocks dangerous syscalls (`mount`, `ptrace`, `bpf`, `kexec_load`,
`init_module`, `keyctl`, `swapon`, `chroot`, `clock_settime`, and similar). Unmatched syscalls are
allowed.

Known limitations:

- The Linux helper path requires the `aix` binary because it re-executes itself through the hidden
  `__sandbox-exec` mode. `LandlockSandbox` remains available for direct embedding.
- `prefer` cannot recover from helper failures that happen after spawn.
- macOS `sandbox-exec` is deprecated but still the pragmatic local mechanism. The profile is
  deny-default with workspace read/write and network denied.
- Windows Job Object provides per-command process containment and kill-on-close, including tree
  termination on timeout; it does **not** restrict filesystem or network access. Stronger Windows
  isolation needs a restricted token, AppContainer, or a virtual machine.
- Linux and macOS adapters are compile-checked for their targets; runtime confinement tests are
  included in `crates/aix-sandbox/tests/` and run on those platforms.

## Configuration

```toml
[sandbox]
mode = "disabled"        # disabled | prefer | required
network = "deny"         # deny | proxy
```

- `disabled`: no sandbox; default.
- `prefer`: try the platform sandbox, fall back to environment scrubbing.
- `required`: fail closed if the platform sandbox is unavailable.

`network = "proxy"` is reserved for a future proxy integration; until then the sandbox denies
direct network for both `deny` and `proxy`.

## Threat model

- The model can issue arbitrary shell commands through `execute`.
- A path policy checked in the agent process is advisory: `cat`, `sh`, or `curl` can read or write
  anything the host user can.
- The sandbox must enforce the same `read`/`write`/`execute` decision at the OS boundary, with
  default deny and no secrets in the child process.

## Industry approaches

| Approach | Linux | macOS | Windows | Strength | Rust fit |
| --- | --- | --- | --- | --- | --- |
| Landlock | yes | no | no | Filesystem `rwx`, unprivileged | best: pure Rust `landlock` crate |
| seccomp BPF | yes | no | no | Syscall filtering | good: `seccompiler` or `libseccomp` |
| Namespaces / bwrap | yes | no | no | FS, PID, network | external binary, very strong |
| Seatbelt (`sandbox-exec`) | no | yes | no | FS and network profile | external binary |
| Job Object + restricted token | no | no | yes | Resource and integrity limits | weaker, needs unsafe FFI |
| MicroVM / gVisor | yes | no | no | Strongest isolation | heavy, cloud-oriented |
| WASI | yes | yes | yes | Capability-based plugins | not for arbitrary shell |

Codex CLI and Claude Code use Seatbelt on macOS and Landlock/seccomp or bubblewrap on Linux, with
network disabled by default. Cloud agents use microVMs or containers. There is no single
cross-platform standard; the standard pattern is **layered least privilege with a broker/worker
split**.

## Recommended architecture

```text
aix (trusted broker)
  ├── policy: may this command run?
  ├── sandbox: apply OS restrictions
  ├── spawn worker
  │     ├── Landlock rules (Linux)
  │     ├── seccomp filter (Linux)
  │     ├── cgroup limits (Linux)
  │     ├── scrubbed environment, no secrets
  │     ├── cwd inside workspace
  │     └── piped stdio, bounded output, process-group kill
  └── optional network proxy with host allowlist
```

Principles:

1. **Default deny.** Everything not explicitly allowed is blocked.
2. **Broker holds secrets.** The child never receives API keys; approved network requests go through
   a local proxy that injects credentials.
3. **Fail closed.** If the sandbox is required but unavailable, `execute` is denied.
4. **Workspace only.** Read/write access is limited to the workspace and a temp directory; system
   libraries are read-only; network is off unless explicitly enabled.
5. **Resource limits.** CPU, memory, PID, and wall-clock limits are enforced outside the child.

## Linux: Landlock + seccomp

Landlock is the best fit for Rust and for the `rwx` model:

- Unprivileged; no root, no setuid helper.
- Path-based access rights: read file, read dir, write, remove, make, execute, truncate.
- Kernel 5.13+; ABI v4 (6.7+) adds TCP connect/bind restrictions.
- The `landlock` crate exposes a safe Rust API.

Example rules:

```text
allow read/execute: /usr, /bin, /lib, /etc
allow read/write:    <workspace>, <temp>
deny:               everything else (Landlock default)
```

seccomp complements Landlock by blocking dangerous syscalls:

```text
block: mount, umount2, ptrace, reboot, kexec, init_module, bpf,
       perf_event_open, keyctl, add_key, request_key,
       socket/connect/bind/listen (when network is denied)
```

Apply seccomp after `PR_SET_NO_NEW_PRIVS`. Use `seccompiler` (pure Rust) or `libseccomp`.

For stronger isolation, use bubblewrap or unprivileged namespaces:

- New mount namespace with read-only bind mounts.
- New PID and network namespaces.
- tmpfs for `/tmp`.
- `--unshare-net` for default network denial.

Prefer Landlock + seccomp for a lightweight local agent, and bwrap when namespaces are available
and full network isolation is required.

## macOS: Seatbelt

Use `sandbox-exec` with a deny-default profile:

```text
(deny default)
(allow process-exec (subpath "/usr/bin") (subpath "/bin"))
(allow file-read* (subpath "/usr") (subpath "/System"))
(allow file-read* file-write* (subpath "<workspace>"))
(allow file-read* file-write* (subpath "/private/tmp"))
(deny network*)
```

`sandbox-exec` is deprecated but remains the pragmatic local choice and is used by major coding
agents. Treat it as a best-effort layer, not a hard security boundary.

## Windows: Job Object + restricted token

Windows has no Landlock equivalent. The practical layers are:

- Job Object: memory, CPU, active-process limits, kill-on-close.
- Restricted token / low integrity: remove privileges and write access.
- ACLs: deny writes outside the workspace.
- AppContainer or Windows Sandbox for higher assurance, at a usability cost.

This is weaker than Linux/macOS and requires unsafe FFI. Keep it optional and document the
limitations.

## Rust implementation

Create an `aix-sandbox` crate with a small trait:

```rust
pub trait Sandbox: Send + Sync {
    fn apply(&self, command: &mut tokio::process::Command) -> Result<(), SandboxError>;
    fn describe(&self) -> SandboxProfile;
}
```

Adapters:

- `NoopSandbox` for tests and explicit opt-out.
- `LandlockSandbox` on Linux.
- `SeatbeltSandbox` on macOS (wraps `sandbox-exec`).
- `WindowsJobSandbox` on Windows.

`OsExec` holds `Arc<dyn Sandbox>` and applies it before `spawn`. `WorkspacePolicy` decides whether
a command is allowed; the sandbox enforces it.

### Unsafe policy

The workspace currently forbids `unsafe_code`. Platform sandboxing needs:

- `pre_exec` closures that run after fork and before exec.
- FFI for Windows Job Objects and restricted tokens.

Keep this unsafe code in `aix-sandbox` only, with a documented safety argument and focused tests.
Relax the workspace lint from `forbid` to `deny` for that crate, or keep the crate outside the
shared lint set with an explicit `#![allow(unsafe_code)]` and an audit note.

## Configuration

```toml
[sandbox]
mode = "required"        # required | prefer | disabled
network = "deny"         # deny | proxy
allow-read = ["<workspace>"]
allow-write = ["<workspace>"]
```

- `required`: deny `execute` when the sandbox is unavailable.
- `prefer`: warn and run unsandboxed when unavailable.
- `disabled`: no sandbox, explicit opt-out for tests.
- `network = "proxy"`: route allowed hosts through a local proxy; the child still has no direct
  network access.

## Audit

Record the sandbox profile and mode with each `execute` decision. The existing `AuditSink` should
include `sandbox = "landlock+seccomp"` (or equivalent) so incidents can be reconstructed.

## Roadmap

1. **P0 (Linux):** `Sandbox` trait, `NoopSandbox`, Landlock + seccomp, config, audit, fail-closed.
2. **P1 (macOS):** Seatbelt profile and wrapper.
3. **P2 (Windows):** Job Object and restricted token.
4. **P3 (network):** local proxy with host allowlist and credential injection.
5. **P4 (cloud):** microVM or container profile for untrusted workloads.

## Verdict

The best standard design for a local Rust agent is:

- **Linux:** Landlock + seccomp, with bubblewrap when namespaces are available.
- **macOS:** Seatbelt.
- **Windows:** Job Object + restricted token, documented as weaker.
- **Everywhere:** broker/worker, default deny, no secrets in the child, fail closed, audit.

Landlock is the strongest fit for aix because it maps directly to the `read`/`write`/`execute`
capability model, needs no privileges, and has a mature pure-Rust crate.
