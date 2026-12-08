# Testing

## Layout

- **Unit tests** live next to the code in `#[cfg(test)] mod tests` blocks. They may access private
  functions and are used for parsers, path guards, and small helpers.
- **Integration tests** live in a crate's `tests/` directory and exercise only the public API, the
  same way another crate would use it.

## What is covered

| Area | Tests |
| --- | --- |
| `aix-core` | Message helpers, context trimming (messages/chars/tokens), tool registry, command projection, kernel authorization, search routing and ranking, policies (paths, commands, hosts), session project keys, agent loop cancellation, mock agent loop |
| `aix-primitives` | Filesystem read (line/column ranges, CRLF, EOF), discover/search (literal with metacharacters, regex, smart case, whole-word, whole-line, invert, only-matching, multiline, encodings, type include/exclude, scope, context, columns, binary skip, caps, depth, size limit, ignore toggles, symlink confinement, files/count modes, cancellation), inspect, atomic write and arbitrary bytes, replace/patch atomicity with CRLF/BOM preservation, delete and move confinement, process execution, timeouts, and stdin |
| `aix-extensions` | HTTP retries and body limits, host policy, UI stub, extension registry |
| `aix-sandbox` | Sandbox profile defaults, environment scrubbing, fallback behavior, Windows per-command Job assignment, Linux/macOS read confinement tests |
| `aix-provider` | SSE chunk parsing, fragmented tool-call accumulation, request wire format, retry and streaming |
| `aix-tools` | Path guard, command projections (read/glob/grep/stat/write/edit/patch/delete/move/exec), ignore-aware nested discovery and search, ripgrep-style search modes, ranking and truncation, delete/move summaries, external command execution with stdin, profile filtering |
| `aix-sqlite` | Database open with pragmas and schema migrations, reopen idempotence, execution on the blocking pool |
| `aix-session` | SQLite create/append/load round trips, explicit message ordering, project scoping and `--all`, activity ordering, derived and renamed titles, cascading deletion, duplicate ids, persistence across instances, missing-session errors |
| `aix-config` | Layered merge, storage options, unknown-field rejection |
| `aix-logging` | Log format defaults |
| `aix-cli` | Argument parsing, slash commands, lazy session creation, resume by id or unique prefix, `--continue` selection, project roots, UTC rendering, session rows and transcripts, SQLite audit sink and filters |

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
SDK: `reqwest`/`ring` are used by the provider, and the bundled SQLite of `libsqlite3-sys` (pulled
in by `aix-sqlite` and therefore `aix-session`) compiles C code as well.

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
