# Sessions

## Purpose

Sessions persist conversation history so work can be resumed and inspected.

## Format

Sessions are append-only JSONL files. Each line is a serialized `SessionEvent`:

```json
{"type":"message","role":"user","content":[{"type":"text","text":"hello"}]}
```

- One file per session, named `<session-id>.jsonl`.
- The header event carries metadata such as title and creation time.
- Message events carry full `Message` values from `aix-core`.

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
history comes from the session and context strategy.

## Context compaction

When history exceeds the context budget, a `ContextStrategy` decides what to keep. Strategies may:

- keep the most recent messages within a count or character budget;
- preserve system messages and the original task;
- summarize older turns into a synthetic message (future work).

## Concurrency

Appends are serialized per session file. The store creates directories on demand and tolerates an
empty directory when listing.
