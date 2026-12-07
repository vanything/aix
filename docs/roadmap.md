# Roadmap

## Phase 0 — Foundations

- Documentation and workspace conventions.
- Crate skeleton: core, tools, provider, session, config, logging, CLI.
- Shared lints, metadata, and dependency management.

## Phase 1 — Primitive kernel

- `read`, `write`, `exec` atoms with tests.
- Interface actions: `retrieve`, `discover`, `search`, `inspect`, `replace`, `patch`.
- `Tool` trait, `ToolRegistry`, schema generation.
- Path guard and workspace confinement.

## Phase 2 — Provider

- OpenAI-compatible streaming provider.
- SSE parsing and event mapping.
- Provider factory and options.

## Phase 3 — Agent runtime

- Agent loop with tool execution and step limit.
- `AgentEvent` and `EventSink`.
- JSONL session store and resume.

## Phase 4 — Configuration and policy

- Layered `AppConfig` loader.
- Permission policies and interactive approval.
- Logging configuration.

## Phase 5 — CLI

- `aix` interactive REPL.
- `aix run "<prompt>"` headless mode.
- Slash commands: `/help`, `/clear`, `/model`, `/session`.

## Phase 6 — Commands, search, and context

- `read`, `glob`, `grep`, `stat`, `write`, `edit`, `patch`, `exec` commands as projections of
  interface actions.
- Filesystem discover/search engines on `ignore` + ripgrep, with scope filters, context lines,
  per-file caps, and relevance ranking.
- Context compaction and summarization.
- Token accounting.

## Phase 7 — Beyond the core

- Symbol search engine (tree-sitter or LSP).
- Knowledge-graph relation search and semantic search engines.
- TUI surface.
- Sub-agents and task decomposition.
- MCP or other external tool bridges.
- OS sandbox for execution.
