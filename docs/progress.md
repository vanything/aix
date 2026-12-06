# Progress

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
3. `grep` regex/include filters, multi-file or unified-diff patches, parallel read-only tools.
4. Anthropic/Gemini providers and MCP.
5. Subagents and LSP diagnostics.

Known pending items: Windows restricted-token/AppContainer sandbox, model-facing `net`/`ui` tools,
credential/service ports, and full workspace cross-compilation (blocked by the missing C toolchain
for `reqwest`/`ring`).

## Resume

```sh
cargo test --workspace
cargo build -p aix-cli
cargo clippy --workspace --all-targets -- -D warnings
```
