# Sessions

## Purpose

Sessions persist conversation history so work can be resumed and inspected.

## Format

Sessions are append-only JSONL files. Each line is a serialized `SessionEvent`:

```json
{"type":"message","role":"user","content":[{"type":"text","text":"hello"}]}
```

- One file per session, named `<session-id>.jsonl`.
- Message events carry full `Message` values from `aix-core`.
- Title events are appended when a session is renamed.
- The session id is the file stem.

## Storage location

The default directory is `.aix/sessions` relative to the working directory. Override it with
`[session] dir = "..."`. The CLI creates the directory on demand.

## CLI behavior

- A new run or REPL session gets an id of the form `<unix-millis>-<pid>` and prints it to stderr.
- `--resume <id>` loads the session before the first turn and prints `resuming session: <id>`.
- `aix run "<prompt>" --resume <id>` appends the new turn and exits.
- `aix --resume <id>` enters the REPL with the loaded history.
- `/clear` starts a new session id instead of appending to the old log.
- After each successful turn, new messages are appended as `SessionEvent::Message` records.
- `aix sessions list` lists sessions with their titles.
- `aix sessions rename <id> "<title>"` appends a title event.
- `aix sessions delete <id>` removes the session file.

## Store trait

`SessionStore` is defined in `aix-core`:

```rust
#[async_trait]
pub trait SessionStore: Send + Sync {
    async fn append(&self, id: &SessionId, event: SessionEvent) -> Result<(), SessionError>;
    async fn load(&self, id: &SessionId) -> Result<Session, SessionError>;
    async fn list(&self) -> Result<Vec<SessionMeta>, SessionError>;
}
```

`JsonlSessionStore` in `aix-session` is the default adapter.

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

Appends are serialized per session file. The store creates directories on demand and tolerates an
empty directory when listing.
