# Sessions

## Purpose

Sessions persist conversation history so work can be resumed and inspected.

## Storage

All state lives in one SQLite database, `~/.aix/aix.db` (override with `[storage] path`). The
database is shared by every project; nothing is written to the working directory. `aix-sqlite` opens
the connection (WAL journal, enforced foreign keys, 5s busy timeout, so several aix processes can
share the file) and applies schema migrations tracked by `PRAGMA user_version`.

### Schema

| Table | Columns | Notes |
| --- | --- | --- |
| `session` | `id`, `project`, `directory`, `title`, `time_created`, `time_updated` | One row per session |
| `message` | `session_id`, `seq`, `role`, `data`, `time_created` | `data` is the JSON-encoded core `Message`; `(session_id, seq)` is the primary key |
| `audit` | `id`, `time_created`, `project`, `session_id`, `capability`, `action`, `resource`, `decision`, `reason` | Capability decisions; no foreign key, so audit outlives deleted sessions |

- Timestamps are unix milliseconds.
- `directory` is the working directory where the session was created; `project` is the scoping key
  described below.
- `seq` gives every message an explicit position, so ordering never depends on timestamps.
- The messages of one turn are appended in a single transaction; deleting a session cascades to its
  messages.

### Projects

A session belongs to a project. The project root is the nearest ancestor directory that contains
`.git`, otherwise the working directory itself. Keys are normalized by
`aix_core::session::project_key` (lower-cased on Windows, verbatim `\\?\` prefix removed), so
`D:\Work\Aix` and `d:\work\aix` are the same project.

`aix sessions list` shows the current project only; `--all` lists every project. `--resume <id>`
works across projects because ids are global.

### Session ids

Ids are `<unix-millis>-<pid>`. They are unique within a process (the millisecond part is monotonic)
and sort by creation time.

## CLI behavior

- A new run or REPL session gets an id and prints it to stderr. The session row is created lazily,
  right before the first message is written, so abandoned sessions never appear in listings.
- `--resume <id>` loads the session before the first turn and prints `resuming session: <id>`. A
  unique id prefix is accepted.
- `--continue` (`-c`) resumes the most recently updated session of the current project, or starts a
  new one when the project has none. It conflicts with `--resume`.
- `aix run "<prompt>"` appends the turn and exits. The turn is persisted even when it fails or is
  cancelled, so the session can be resumed.
- `/clear` starts a new session id instead of appending to the old one.
- The title defaults to the first line of the first user message (60 characters at most) until the
  session is renamed; a renamed title is never overwritten.

| Command | Effect |
| --- | --- |
| `aix sessions list [--all]` | `id`, `title`, and last update (UTC); `--all` adds the directory |
| `aix sessions show <id>` | Print the stored transcript without running the agent |
| `aix sessions rename <id> "<title>"` | Set the title |
| `aix sessions delete <id>` | Remove the session and its messages |
| `aix audit list [--session <id>] [--all] [--limit N]` | Capability decisions, newest first; current project by default, 100 rows unless `--limit` says otherwise |

Every `<id>` above accepts a unique prefix.

## Store trait

`SessionStore` is defined in `aix-core`:

```rust
#[async_trait]
pub trait SessionStore: Send + Sync {
    async fn create(&self, session: &NewSession) -> Result<SessionMeta, SessionError>;
    async fn append(&self, id: &str, messages: &[Message]) -> Result<(), SessionError>;
    async fn load(&self, id: &str) -> Result<Session, SessionError>;
    async fn list(&self, scope: SessionScope<'_>) -> Result<Vec<SessionMeta>, SessionError>;
    async fn delete(&self, id: &str) -> Result<(), SessionError>;
    async fn set_title(&self, id: &str, title: &str) -> Result<(), SessionError>;
}
```

`SqliteSessionStore` in `aix-session` is the default adapter. Calls run on the Tokio blocking pool
against a single mutex-guarded connection. Unknown ids return `SessionError::NotFound`; database
failures become `SessionError::Storage`.

## Resume

`--resume <id>` loads a session and continues from its messages. The agent loop is stateless; all
history comes from the session and context strategy. Persistence is handled by the CLI composition
root (`apps/aix-cli/src/session.rs`), not by the agent loop.

## Context compaction

When history exceeds the context budget, a `ContextStrategy` decides what to keep. The default
strategy keeps the newest messages within the token budget and prepends a local summary of the
omitted messages, including the count and the initial user request. Strategies may later replace
this with LLM-based summaries.

## Concurrency

Writes are short transactions. Within a process they are serialized by the connection mutex; across
processes SQLite's WAL mode and busy timeout coordinate access.

## Future work

- Pass the session id into `Kernel` and `ToolContext` so audit rows reference their session.
- Persist each message as it is produced, so a crash cannot lose the turn in progress.
- Revert (drop messages from a given `seq`), sub-agent sessions, and LLM-generated titles.
