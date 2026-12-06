# Testing

## Layout

- **Unit tests** live next to the code in `#[cfg(test)] mod tests` blocks. They may access private
  functions and are used for parsers, path guards, and small helpers.
- **Integration tests** live in a crate's `tests/` directory and exercise only the public API, the
  same way another crate would use it.

## What is covered

| Area | Tests |
| --- | --- |
| `aix-core` | Message helpers, context trimming (messages/chars/tokens), tool registry, kernel authorization, policies (paths, commands, hosts), agent loop cancellation, mock agent loop |
| `aix-primitives` | Filesystem read (line/column ranges, CRLF, EOF), atomic write and arbitrary bytes, process execution and timeouts |
| `aix-extensions` | HTTP retries and body limits, host policy, UI stub, extension registry |
| `aix-sandbox` | Sandbox profile defaults, environment scrubbing, fallback behavior, Windows per-command Job assignment, Linux/macOS read confinement tests |
| `aix-provider` | SSE chunk parsing, fragmented tool-call accumulation, request wire format, retry and streaming |
| `aix-tools` | Path guard, read/write/edit/apply_patch/exec, ignore-aware nested glob/grep, external command execution, registry workflow |
| `aix-session` | JSONL append/load/list, titles, deletion, persistence across instances, missing-session errors |
| `aix-config` | Layered merge and unknown-field rejection |
| `aix-logging` | Log format defaults |
| `aix-cli` | Argument parsing, slash commands, session persistence and resume, background audit writing |

The agent loop is tested with a scripted `Provider` and in-memory tools, so the tests are
deterministic and require no network access.

## Cross-platform checks

The sandbox, tools, session, core, and logging crates are compiled for Linux and macOS targets:

```sh
rustup target add x86_64-unknown-linux-gnu x86_64-apple-darwin

cargo check --target x86_64-unknown-linux-gnu -p aix-core --all-targets
cargo check --target x86_64-unknown-linux-gnu -p aix-tools
cargo check --target x86_64-unknown-linux-gnu -p aix-session --all-targets
cargo check --target x86_64-unknown-linux-gnu -p aix-sandbox --all-targets
cargo check --target x86_64-unknown-linux-gnu -p aix-logging --all-targets
```

Repeat with `x86_64-apple-darwin`. A full workspace cross-check also needs a target C toolchain and
SDK because `reqwest`/`ring` are used by the provider.

Platform-specific tests:

- `crates/aix-sandbox/tests/linux_sandbox.rs` runs on Linux when Landlock is available.
- `crates/aix-sandbox/tests/macos_sandbox.rs` runs on macOS when `sandbox-exec` is available.
- Windows Job Object assignment is tested on Windows.
- Symlink escape tests run on Unix; the Windows variants skip when symlink creation is not
  permitted.

## Commands

```sh
cargo test --workspace
cargo test -p aix-core
cargo test -p aix-tools
cargo clippy --workspace --all-targets
```

## Adding tests

- Prefer public-API integration tests for behavior that other crates depend on.
- Use `tempfile::tempdir()` for filesystem tests and always resolve paths against that directory.
- Use a scripted `Provider` instead of a real model for anything touching the agent loop.
- Keep tests independent and parallel-safe; avoid mutating process-wide environment variables.
