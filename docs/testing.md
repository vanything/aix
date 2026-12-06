# Testing

## Layout

- **Unit tests** live next to the code in `#[cfg(test)] mod tests` blocks. They may access private
  functions and are used for parsers, path guards, and small helpers.
- **Integration tests** live in a crate's `tests/` directory and exercise only the public API, the
  same way another crate would use it.

## What is covered

| Area | Tests |
| --- | --- |
| `aix-core` | Message helpers, context truncation, tool registry, full agent loop with a mock provider |
| `aix-provider` | SSE chunk parsing, fragmented tool-call accumulation, request wire format |
| `aix-tools` | Path guard, read/write/edit/exec, registry workflow |
| `aix-session` | JSONL append/load/list and persistence across instances |
| `aix-config` | Layered merge and unknown-field rejection |
| `aix-logging` | Log format defaults |
| `aix-cli` | Argument parsing and slash commands |

The agent loop is tested with a scripted `Provider` and in-memory tools, so the tests are
deterministic and require no network access.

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
