# Tools

Model-facing commands are projections of the capability interface. Each command binds a small
argument schema to exactly one primitive operation and calls `Kernel`; commands never access the
operating system directly.

## The projection invariant

Every command must be expressible as `bind(args) -> PrimitiveRequest`. If a command cannot be
expressed that way, the interface is missing an action: extend the interface instead of adding I/O
logic to the command. This is why `grep` is `read.search` and `edit` is `write.replace`; both used
to carry their own file access.

## Machinery

```rust
pub struct Command<A> {
    pub name: &'static str,
    pub description: &'static str,
    pub action: Action,
    pub bind: fn(&ToolContext, A) -> Result<PrimitiveRequest, ToolError>,
}

pub struct CommandTool<A> { /* command, kernel, schema, render */ }
```

- `bind` converts concrete arguments into the unified request; it is a pure function with no I/O.
- `CommandTool` parses arguments, binds the request, verifies in debug builds that the bound action
  matches the declared `action`, invokes the kernel, and renders the output.
- Output rendering is shared per interface action, so the output vocabulary comes from the
  interface: `retrieve` returns text or directory entries, `discover` returns paths, `search`
  returns ranked `path:line:column: preview` matches, `inspect` returns `type`/`size`/`modified`,
  write actions return a one-line summary, and `execute` returns stdout/stderr with an exit line.
- `parameters` returns a JSON Schema generated from the argument struct via `schemars`, so the
  schema and the deserialization target are one definition.
- `ToolContext` carries the working directory, session identity, and cancellation token.
- `ToolOutput` carries text, an error flag, and structured metadata. Metadata examples:
  `bytes_written` for writes, `exit_code` for `exec`, `kind`/`matches`/`total` for reads.

## Commands

| Command | Action | Arguments |
| --- | --- | --- |
| `read` | `read.retrieve` | `path`, `offset?`, `limit?`, `column?` (a directory path lists entries) |
| `glob` | `read.discover` | `pattern?` (default `*`), `path?`, `max_depth?`, `types?`, `exclude_types?`, `no_ignore?`, `follow?`, `max_file_size?` |
| `grep` | `read.search` | `pattern`, `path?`, `regex?`, `case_sensitive?`, `smart_case?`, `whole_word?`, `line_regexp?`, `invert?`, `only_matching?`, `multiline?`, `files_only?`, `count?`, `encoding?`, `types?`, `exclude_types?`, `no_ignore?`, `follow?`, `max_depth?`, `max_file_size?`, `include?`, `exclude?`, `before?`, `after?`, `max_per_file?`, `limit?` |
| `stat` | `read.inspect` | `path` |
| `write` | `write.write` | `path`, `content`, `append?` |
| `edit` | `write.replace` | `path`, `old`, `new` |
| `patch` | `write.patch` | `path`, `edits` (`[{old, new}]`) |
| `delete` | `write.delete` | `path`, `recursive?` |
| `move` | `write.move` | `from`, `to` |
| `exec` | `execute` | `command`, `cwd?`, `stdin?`, `timeout_secs?` |

Names are deliberately classic and single-word: `read`, `write`, and `exec` match the primitives
themselves; `grep`, `stat`, `patch`, `delete`, and `move` are the Unix commands with the same
meaning; `glob` and `edit` are the established coding-agent terms.

## Search parity with ripgrep

`grep` walks like `rg` and covers the matching and output modes:

- recursive, `ignore`-aware walking (`.gitignore`, `.ignore`, global gitignore), never entering
  `.git`;
- literal and regex patterns, case sensitivity, smart case (`-S`), whole-word (`-w`), whole-line
  (`-x`), inverted (`-v`), multiline (`-U`);
- output modes: ranked matches, only-matching (`-o`), files-with-matches (`-l`), per-file counts
  (`-c`), before/after context;
- file-type include/exclude (`-t`/`-T`), `include`/`exclude` globs, depth limits, ignore-rule
  bypass, symlink following confined to the workspace, max file size;
- line/column positions, per-file match caps, global caps, cancellation, binary-file skipping,
  BOM sniffing and forced encodings (`-E`).

Not implemented: PCRE2 (`-P`), in-place replace (`-r`), JSON/stats output, passthru, compressed
input, custom ignore-file paths, preprocessors, and `--type-add`. Those can be delegated to a real
`rg` through `exec` when installed. Two behavioral differences: `grep` includes hidden files by
default (except `.git`), and literal search is the default instead of regex.

## Writing and execution beyond rg

`rg` is read-only, so the write and execute primitives go further:

- `write`/`edit`/`patch` write atomically, preserve CRLF and BOM bytes, and leave the file
  untouched when a replacement does not match;
- `delete` and `move` complete the write interface; the workspace root cannot be deleted and both
  paths are confined to the workspace;
- `exec` feeds optional stdin, runs in its own process group, enforces timeouts, bounds output, and
  supports the OS sandbox.

Search output is compact and traceable. Each match is one self-contained line and the surrounding
code is fetched with `read`:

```text
src/lib.rs:12:8: pub fn vision() {}
```

With context requested, context lines use `path-line- text` and non-contiguous groups are separated
by `--`. When results are truncated the output ends with
`[showing N of M matches; narrow the pattern or scope, or raise limit]`.

## Profiles

| Profile | Commands |
| --- | --- |
| Minimal | `read`, `write`, `exec` |
| Standard | all ten commands |

Profiles filter commands by their declared action; the minimal profile allows `retrieve`, `write`,
and `run`. Registration is explicit through `CommandTool`, so capability checks and audit apply to
every command.

## Registry

`ToolRegistry` maps a tool name to `Arc<dyn Tool>`. Registration is explicit:

```rust
let registry = build_registry(ToolProfile::Standard, kernel.clone());
```

The registry is immutable after construction and cheap to share through an `Arc`.

## Schema generation

Commands define an arguments struct and derive `serde::Deserialize` and `schemars::JsonSchema`.
`schema_of::<Args>()` produces the JSON Schema. This enforces the single-definition principle and
makes tool inputs type-safe at the boundary.

## Errors

Each tool returns `ToolError`. Errors are converted into a `ToolResult` with `ok = false` so the
model can observe failures instead of aborting the loop. An unknown tool name returns an error that
lists the available commands, so a model recovers after a rename.
