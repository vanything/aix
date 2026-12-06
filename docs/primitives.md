# Primitives

The primitive set is closed: `read`, `write`, and `exec`. Higher-level behavior is composed from
them.

## read

Observe a file or directory.

| Field | Meaning |
| --- | --- |
| `path` | File or directory, resolved against the workspace |
| `offset` | Optional starting line for files |
| `limit` | Optional maximum number of lines |

Behavior:

- Regular files return text content, optionally sliced by line.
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

- Overwrite mode creates or truncates the file.
- Append mode creates the file when missing.
- Parent directories must exist or be created by policy.
- Writes never leave the workspace unless policy explicitly allows it.

## exec

Run a subprocess.

| Field | Meaning |
| --- | --- |
| `command` | Shell command string |
| `cwd` | Optional working directory |
| `timeout_secs` | Optional execution timeout |

Behavior:

- Runs through the platform shell.
- Captures stdout, stderr, and exit code.
- Output is truncated to a maximum size before returning to the model.
- Execution is always permission-checked; dangerous commands are denied by default policy.

## Why these three

- `read` covers inspection, listing, and search inputs.
- `write` covers creation, editing, and patching outputs.
- `exec` covers build, test, version control, and any other process-driven action.

Composites (`edit`, `list`, `glob`, `grep`) are implemented on top of these primitives so the
kernel remains small.
