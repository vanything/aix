# Primitives

The primitive set is closed: `read`, `write`, `execute`. They operate on filesystem paths and
process commands only. Network, UI, credentials, agents, and services are extension capabilities in
`aix-extensions`, not primitives.

Model-facing tools must call the kernel rather than the operating system directly. See
[capability-system.md](capability-system.md).

Each primitive is one interface with named actions. Actions are modes of the same primitive: they
add no capabilities, resources, or kernel methods. `read` acquires information about the world,
`write` changes it, and `execute` drives it.

## read

Observe information resources: retrieve content, discover paths, search contents, and inspect
metadata. The resource is a `Path`.

| Action | Fields | Result |
| --- | --- | --- |
| `retrieve` | `offset`, `limit`, `column` | `Text` or `Directory` |
| `discover` | `pattern`, `max_depth`, `types`, `exclude_types`, `no_ignore`, `follow`, `max_file_size` | `Paths` |
| `search` | `kind`, `pattern`, `case_sensitive`, `smart_case`, `whole_word`, `line_regexp`, `invert`, `only_matching`, `multiline`, `mode`, `encoding`, `scope`, `no_ignore`, `follow`, `max_depth`, `max_file_size`, `context_before`, `context_after`, `max_matches_per_file`, `limit` | `Matches`, `Paths`, or `Counts` |
| `inspect` | none | `Metadata` |

Behavior:

- `retrieve` reads regular files line by line with a buffered reader; the whole file is never
  loaded at once.
- `offset`, `limit`, and `column` select an exact window without reading the remaining content.
- Without an explicit `limit`, at most 4000 lines are returned and the result ends with
  `[truncated]` if more lines exist. An explicit `limit` is honored even when it exceeds 4000, so
  tools can request an uncapped window intentionally.
- `column` applies only to the first selected line; later lines start at column 0.
- Directories return a sorted list of entry names.
- `discover` walks with an `ignore` walker: `.gitignore`/`.ignore` files are honored, symlinks are
  skipped, `.git` is never entered, and other hidden files are included. A pattern without `/`
  matches file names at any depth; a pattern with `/` matches the workspace-relative path. `types`
  and `exclude_types` filter by known file types (`rust`, `python`, `typescript`, `go`, `json`,
  `markdown`, and more), `max_depth` limits descent, `max_file_size` skips large files, and
  `no_ignore`/`follow` bypass ignore rules or follow symlinks. Results are workspace-relative,
  `/`-separated paths, capped at 1000.
- `search` uses the ripgrep search engine. `kind = text` matches literal text; `kind = regex`
  matches a regular expression. `case_sensitive` defaults to true, `smart_case` ignores case only
  when the pattern is all lowercase, `whole_word` requires word boundaries, `line_regexp` requires
  the whole line to match, `invert` reports lines that do not match, and `multiline` allows the
  pattern to span lines. `scope` filters by `include`/`exclude` globs and `types`/`exclude_types`;
  `no_ignore`, `follow`, `max_depth`, and `max_file_size` control traversal. `encoding` decodes
  non-UTF-8 input by label (`utf-16le`, `latin1`, ...). Matches carry a 1-based line and character
  column, a trimmed (or matched-text) preview, and optional context lines. `mode` selects the
  result shape: `matches` (default, ranked and truncated to `limit`), `files` (files with at least
  one match), or `count` (per-file counts). Results are capped at `max_matches_per_file` (default
  100) and 1000 matches overall; binary files are skipped.
- `inspect` reports the kind, size (files only), and modification time of a path.
- All read actions are subject to permission rules. Search and discover authorize the request root
  and confine every accessed file to the workspace.

## write

Create or modify a file. The resource is a `Path`.

| Action | Fields | Result |
| --- | --- | --- |
| `write` | `content`, `append` | bytes written |
| `replace` | `old`, `new` | bytes written, one edit applied |
| `patch` | `edits` (`{old, new}` pairs) | bytes written, edits applied |
| `delete` | `recursive` | nothing |
| `move` | `from` (path is the destination) | nothing |

Behavior:

- Overwrite mode writes to a temporary file in the target directory, copies permissions from the
  existing file when present, then renames it into place.
- Append mode creates the file when missing.
- Parent directories are created automatically.
- `replace` and `patch` read the file first (bounded to 4 MiB of UTF-8), apply the exact string
  replacements in order, and write once. Nothing is written when a replacement does not match.
  Line endings and byte-order marks are preserved.
- `delete` removes a file or symlink; directories require `recursive` for non-empty contents. The
  workspace root cannot be deleted.
- `move` renames a file or directory inside the workspace, falling back to copy-and-remove across
  devices. The request authorizes the destination; the primitive confines both paths.
- Writes never leave the workspace unless policy explicitly allows it.
- `write` is byte-oriented and supports arbitrary binary content; `replace` and `patch` require
  UTF-8 text.
- The result reports the number of bytes written and the number of edits applied.

## execute

Run a subprocess.

| Field | Meaning |
| --- | --- |
| `command` | Shell command string |
| `cwd` | Optional working directory |
| `timeout_secs` | Optional execution timeout (default 60 seconds) |
| `stdin` | Optional text piped to the command's standard input |

Behavior:

- Runs through the platform shell (`cmd /C` on Windows, `sh -c` elsewhere).
- Standard input is closed unless `stdin` is provided, so commands cannot block waiting for input.
- stdout and stderr are captured with an upper bound of 64 KiB each. Overflow is drained and the
  result is marked with `[stdout truncated]` or `[stderr truncated]`.
- The process is killed if the timeout elapses or the future is dropped.
- On Unix the command runs in its own process group and the group is killed on timeout; on Windows
  kill-on-drop covers the direct child, and an enabled sandbox uses a Job Object for tree kill.
- The result includes the exit code, and a non-zero exit marks the call as an error.

## Why these three

- `read` covers discovery, search, inspection, and listing.
- `write` covers creation, editing, and patching.
- `execute` covers build, test, version control, and process-driven actions.

The model-facing commands `read`, `glob`, `grep`, `stat`, `write`, `edit`, `patch`, and `exec` are
projections of these actions. They introduce no new primitive categories; see
[tools.md](tools.md).
