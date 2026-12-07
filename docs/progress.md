# Progress

## 2026-12-07 — Full ripgrep search modes, delete/move, and stdin

Completed:

- `read.search` now covers ripgrep's matching and output modes: smart case (`-S`), whole-line
  (`-x`), only-matching (`-o`), multiline (`-U`), files-with-matches (`-l`), per-file counts
  (`-c`), forced encodings (`-E`), type exclusion (`-T`), and max file size. `SearchMode` selects
  matches, paths, or counts; the engine returns a `SearchReport` and the router shapes the output.
- `read.discover` gained `exclude_types`, `follow`, and `max_file_size`.
- The write interface is complete: `delete` (files, symlinks, directories with `recursive`) and
  `move` (renaming with a cross-device fallback) join `write`/`replace`/`patch`; the workspace root
  cannot be deleted or moved, both paths are confined, and `move` authorizes its destination.
  CRLF and BOM bytes are preserved by edits.
- `exec` accepts `stdin`; the output renderer is action-aware so write summaries distinguish
  writes, edits, patches, deletes, and moves.
- Ten model-facing commands: `read`, `glob`, `grep`, `stat`, `write`, `edit`, `patch`, `delete`,
  `move`, `exec`.

Validation:

- `cargo test --workspace`: 235 tests passed.
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.
- `cargo fmt --all -- --check`: clean.

## 2026-12-07 — ripgrep-style search options

Completed:

- `read.discover` and `read.search` gained ripgrep-style options: file-type filters (`types`),
  ignore-rule bypass (`no_ignore`), depth limits (`max_depth`), symlink following confined to the
  workspace (`follow`), whole-word matching, inverted matching, and a per-file match cap.
- A curated file-type table maps `rust`, `python`, `typescript`, `go`, `java`, `json`, `yaml`,
  `markdown`, `docker`, and others to glob patterns; unknown types fail with a hint listing the
  known ones.
- `glob` accepts a bare `types` filter (pattern defaults to `*`); `grep` searches a single file
  when `path` points at one.
- Literal search now has explicit regression coverage for regex metacharacters.

Validation:

- `cargo test --workspace`: 210 tests passed.
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.
- `cargo fmt --all -- --check`: clean.

## 2026-12-07 — Interface actions and command projections

Completed:

- `read` became a full information interface with `retrieve`, `discover`, `search`, and `inspect`
  actions on `ReadRequest`.
- `write` gained `replace` and `patch` actions; the atomic read-modify-write now lives in
  `OsWrite`, so `edit` and `patch` carry no I/O.
- New ports: `SearchEngine` (filesystem engine on `ignore` + `grep-searcher`/`grep-regex`) and
  `Ranker` (deterministic `RelevanceRanker`: definition lines outrank usages, test and deeply
  nested paths are demoted). `ReadRouter` sends non-search actions to the filesystem reader, routes
  search by kind, then ranks and truncates.
- Search results are compact and traceable (`path:line:column: preview`, `path-line- text` context,
  `--` gaps) and report `total`/`truncated`. Discover and search honor `.gitignore`/`.ignore`, skip
  `.git` and symlinks, include other hidden files, and stop at the caps or on cancellation.
- New projection machinery: `Command<A>` + `CommandTool<A>`, with a debug assertion that a command
  binds the action it declares. `aix-tools` is now a pure adapter: eight single-word commands
  (`read`, `glob`, `grep`, `stat`, `write`, `edit`, `patch`, `exec`) with rendering shared per
  interface action. No filesystem access remains in `aix-tools`.
- Permissions and audit carry the action alongside capability and resource. The minimal profile
  filters by action; unknown tool calls return an error that lists registered commands.

Validation:

- `cargo test --workspace`: 188 tests passed.
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.
- `cargo fmt --all -- --check`: clean.

## 2026-12-06 — P0 large-project improvements

Completed:

- `glob`/`grep` rewritten on `ignore::WalkBuilder` (parallel walk, `.gitignore`/`.ignore`
  filtering, symlink skip, 1000-result cap, cancellation). Added a workspace-policy regression test
  after E2E exposed a canonical-path authorization bug.
- `read` explicit `limit` can exceed the 4000-line default cap; the cap now applies only when the
  limit is omitted.
- New `apply_patch` tool: ordered exact `{old, new}` replacements in one text file, written only
  after all edits succeed.
- Startup system prompt built from `AGENTS.md` (or `README.md` fallback) plus a bounded project
  tree; its estimated tokens are reserved from the context budget.
- `[agent] max-steps` configuration (default 64) wired through `AppConfig` into `AgentLoop`.

Validation:

- `cargo test --workspace`: 112 tests passed.
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.
- Linux and macOS target checks pass for `aix-core`, `aix-primitives`, `aix-tools`, `aix-session`,
  `aix-sandbox`, `aix-logging`.
- Live E2E with deepseek flash: ignore-aware `grep` and `apply_patch` both confirmed.

Working tree: changes are staged but not committed. No commit was created.

## Environment

- Workspace: `D:\work\rs\aix` (`CARGO_TARGET_DIR=D:\tmp\target`)
- Binary: `D:\tmp\target\debug\aix.exe`
- Global config: `C:\Users\c\.aix\config.toml`
- Active provider: `http://127.0.0.1:1970/v1`, model `auto`

## Next steps

1. Interactive permission approval, diff preview, undo/checkpoint.
2. Real token counting, LLM-based compaction, hierarchical `AGENTS.md`/rules.
3. Multi-file or unified-diff patches, parallel read-only commands.
4. Anthropic/Gemini providers and MCP.
5. Symbol search (tree-sitter or LSP) and knowledge-graph relation search.

Known pending items: Windows restricted-token/AppContainer sandbox, model-facing `net`/`ui` tools,
credential/service ports, and full workspace cross-compilation (blocked by the missing C toolchain
for `reqwest`/`ring`).

## Resume

```sh
cargo test --workspace
cargo build -p aix-cli
cargo clippy --workspace --all-targets -- -D warnings
```
