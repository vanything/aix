# Primitives

The primitive set is closed: `read`, `write`, `execute`. They operate on filesystem paths and
process commands only. Network, UI, credentials, agents, and services are extension capabilities in
`aix-extensions`, not primitives.

Model-facing tools must call the kernel rather than the operating system directly. See
[capability-system.md](capability-system.md).

## read

Observe a file or directory.

| Field | Meaning |
| --- | --- |
| `path` | File or directory, resolved against the workspace |
| `offset` | Starting line for files |
| `limit` | Maximum number of lines |
| `column` | Starting character column on the first selected line |

Behavior:

- Regular files are read line by line with a buffered reader; the whole file is never loaded at
  once.
- `offset`, `limit`, and `column` select an exact window without reading the remaining content.
- Without an explicit `limit`, at most 4000 lines are returned and the result ends with
  `[truncated]` if more lines exist. An explicit `limit` is honored even when it exceeds 4000, so
  tools can request an uncapped window intentionally.
- `column` applies only to the first selected line; later lines start at column 0.
- Directories return a sorted list of entry names.
- Reads are subject to path permission rules.

## write

Create or modify a file.

| Field | Meaning |
| --- | --- |
| `path` | Target path, resolved against the workspace |
| `content` | Bytes to write |
| `append` | When true, append instead of overwrite |

Behavior:

- Overwrite mode writes to a temporary file in the target directory, copies permissions from the
  existing file when present, then renames it into place.
- Append mode creates the file when missing.
- Parent directories are created automatically.
- Writes never leave the workspace unless policy explicitly allows it.
- Content is byte-oriented; arbitrary binary content is supported.
- The result reports the number of bytes written.

## execute

Run a subprocess.

| Field | Meaning |
| --- | --- |
| `command` | Shell command string |
| `cwd` | Optional working directory |
| `timeout_secs` | Optional execution timeout (default 60 seconds) |

Behavior:

- Runs through the platform shell (`cmd /C` on Windows, `sh -c` elsewhere).
- Standard input is closed, so commands cannot block waiting for input.
- stdout and stderr are captured with an upper bound of 64 KiB each. Overflow is drained and the
  result is marked with `[stdout truncated]` or `[stderr truncated]`.
- The process is killed if the timeout elapses or the future is dropped.
- On Unix the command runs in its own process group and the group is killed on timeout; on Windows
  kill-on-drop covers the direct child, and an enabled sandbox uses a Job Object for tree kill.
- The result includes the exit code, and a non-zero exit marks the call as an error.

## Why these three

- `read` covers inspection, listing, and search inputs.
- `write` covers creation, editing, and patching outputs.
- `execute` covers build, test, version control, and process-driven actions.

Composites (`edit`, `apply_patch`, `list`, `glob`, `grep`) are model-facing conveniences built on
the kernel; they do not introduce new primitive categories.
