use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread::{self, JoinHandle};

use rusqlite::{Connection, params};

use aix_core::audit::{AuditDecision, AuditEvent, AuditSink};
use aix_sqlite::{Database, DbError};

use crate::render::clock;

const QUEUE: usize = 1024;
const BATCH: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditRecord {
    pub id: i64,
    pub time_created: i64,
    pub project: Option<String>,
    pub session_id: Option<String>,
    pub capability: String,
    pub action: String,
    pub resource: String,
    pub decision: String,
    pub reason: Option<String>,
}

pub struct AuditFilter<'a> {
    pub project: Option<&'a str>,
    pub session_id: Option<&'a str>,
    pub limit: usize,
}

pub async fn list(db: &Database, filter: AuditFilter<'_>) -> Result<Vec<AuditRecord>, DbError> {
    let AuditFilter {
        project,
        session_id,
        limit,
    } = filter;
    let (project, session_id) = (project.map(str::to_string), session_id.map(str::to_string));
    db.run(move |conn| {
        query(
            conn,
            project.as_deref(),
            session_id.as_deref(),
            limit as i64,
        )
    })
    .await
}

pub fn row(record: &AuditRecord) -> String {
    let mut line = format!(
        "{}\t{}\t{}\t{}\t{}\t{}\t{}",
        record.id,
        clock::utc(record.time_created),
        record.decision,
        record.capability,
        record.action,
        record.resource,
        record.session_id.as_deref().unwrap_or("-")
    );
    if let Some(reason) = &record.reason {
        line.push('\t');
        line.push_str(reason);
    }
    line
}

fn query(
    conn: &mut Connection,
    project: Option<&str>,
    session_id: Option<&str>,
    limit: i64,
) -> Result<Vec<AuditRecord>, DbError> {
    let mut sql = String::from(
        "SELECT id, time_created, project, session_id, capability, action, resource, decision, reason \
         FROM audit",
    );
    let mut clauses = Vec::new();
    if project.is_some() {
        clauses.push("project = ?1");
    }
    if session_id.is_some() {
        clauses.push("session_id = ?2");
    }
    if !clauses.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&clauses.join(" AND "));
    }
    sql.push_str(" ORDER BY id DESC LIMIT ?3");

    let mut stmt = conn.prepare(&sql)?;
    let records = stmt
        .query_map(params![project, session_id, limit], record_from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(records)
}

fn record_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<AuditRecord> {
    Ok(AuditRecord {
        id: row.get(0)?,
        time_created: row.get(1)?,
        project: row.get(2)?,
        session_id: row.get(3)?,
        capability: row.get(4)?,
        action: row.get(5)?,
        resource: row.get(6)?,
        decision: row.get(7)?,
        reason: row.get(8)?,
    })
}

fn write_batch(conn: &mut Connection, project: &str, batch: &[AuditEvent]) -> Result<(), DbError> {
    let tx = conn.transaction()?;
    let now = clock::now_ms();
    {
        let mut insert = tx.prepare_cached(
            "INSERT INTO audit (time_created, project, session_id, capability, action, resource, decision, reason) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )?;
        for event in batch {
            let (decision, reason) = match &event.decision {
                AuditDecision::Allow => ("allow", None),
                AuditDecision::Deny { reason } => ("deny", Some(reason.as_str())),
            };
            insert.execute(params![
                now,
                project,
                event.session,
                event.capability.to_string(),
                event.action.to_string(),
                serde_json::to_string(&event.resource)
                    .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?,
                decision,
                reason
            ])?;
        }
    }
    Ok(tx.commit()?)
}

pub struct SqliteAuditSink {
    sender: Mutex<Option<SyncSender<AuditEvent>>>,
    worker: Mutex<Option<JoinHandle<()>>>,
    dropped: AtomicU64,
}

impl SqliteAuditSink {
    pub fn new(db: Database, project: String) -> Result<Self, DbError> {
        let (sender, receiver) = sync_channel(QUEUE);
        let worker = thread::Builder::new()
            .name("aix-audit".to_string())
            .spawn(move || {
                let mut batch = Vec::new();
                while let Ok(event) = receiver.recv() {
                    batch.push(event);
                    while batch.len() < BATCH
                        && let Ok(event) = receiver.try_recv()
                    {
                        batch.push(event);
                    }
                    if let Err(error) =
                        db.with_connection(|conn| write_batch(conn, &project, &batch))
                    {
                        tracing::warn!(%error, count = batch.len(), "dropped audit events");
                    }
                    batch.clear();
                }
            })?;
        Ok(Self {
            sender: Mutex::new(Some(sender)),
            worker: Mutex::new(Some(worker)),
            dropped: AtomicU64::new(0),
        })
    }

    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

impl AuditSink for SqliteAuditSink {
    fn record(&self, event: AuditEvent) {
        if let Ok(guard) = self.sender.lock()
            && let Some(sender) = guard.as_ref()
            && sender.try_send(event).is_err()
        {
            let dropped = self.dropped.fetch_add(1, Ordering::Relaxed) + 1;
            if dropped == 1 {
                tracing::warn!("audit queue is full; dropping audit events");
            }
        }
    }
}

impl Drop for SqliteAuditSink {
    fn drop(&mut self) {
        let sender = self.sender.lock().ok().and_then(|mut guard| guard.take());
        drop(sender);
        if let Some(worker) = self.worker.lock().ok().and_then(|mut guard| guard.take()) {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::PathBuf;

    use aix_core::primitive::{Action, Capability, Resource};

    fn event(decision: AuditDecision, session: Option<&str>) -> AuditEvent {
        AuditEvent {
            capability: Capability::Read,
            action: Action::Retrieve,
            resource: Resource::Path(PathBuf::from("x")),
            decision,
            session: session.map(str::to_string),
        }
    }

    #[test]
    fn writes_events_on_a_background_thread() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(dir.path().join("aix.db")).unwrap();
        let sink = SqliteAuditSink::new(db.clone(), "project".to_string()).unwrap();
        sink.record(event(AuditDecision::Allow, Some("s1")));
        sink.record(event(
            AuditDecision::Deny {
                reason: "outside workspace".to_string(),
            },
            None,
        ));
        assert_eq!(sink.dropped(), 0);
        drop(sink);

        let runtime = tokio::runtime::Runtime::new().unwrap();
        let records = runtime
            .block_on(list(
                &db,
                AuditFilter {
                    project: Some("project"),
                    session_id: None,
                    limit: 10,
                },
            ))
            .unwrap();
        assert_eq!(records.len(), 2);
        let deny = records
            .iter()
            .find(|record| record.decision == "deny")
            .unwrap();
        assert_eq!(deny.capability, "read");
        assert_eq!(deny.action, "retrieve");
        assert_eq!(deny.resource, r#"{"Path":"x"}"#);
        assert_eq!(deny.reason.as_deref(), Some("outside workspace"));
        assert_eq!(deny.session_id, None);
        assert_eq!(deny.time_created, records[0].time_created);

        let allow = records
            .iter()
            .find(|record| record.decision == "allow")
            .unwrap();
        assert_eq!(allow.session_id.as_deref(), Some("s1"));
    }

    #[tokio::test]
    async fn filters_by_project_session_and_limit() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(dir.path().join("aix.db")).unwrap();
        for project in ["a", "b"] {
            let sink = SqliteAuditSink::new(db.clone(), project.to_string()).unwrap();
            for session in ["s1", "s2"] {
                sink.record(event(AuditDecision::Allow, Some(session)));
            }
            drop(sink);
        }

        let records = list(
            &db,
            AuditFilter {
                project: Some("a"),
                session_id: Some("s2"),
                limit: 10,
            },
        )
        .await
        .unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].project.as_deref(), Some("a"));
        assert_eq!(records[0].session_id.as_deref(), Some("s2"));

        let records = list(
            &db,
            AuditFilter {
                project: None,
                session_id: None,
                limit: 3,
            },
        )
        .await
        .unwrap();
        assert_eq!(records.len(), 3);
        assert!(records[0].id > records[2].id);

        let records = list(
            &db,
            AuditFilter {
                project: None,
                session_id: Some("s1"),
                limit: 10,
            },
        )
        .await
        .unwrap();
        assert_eq!(records.len(), 2);
    }

    #[test]
    fn rows_are_tab_separated() {
        let record = AuditRecord {
            id: 7,
            time_created: 1_796_748_000_000,
            project: Some("p".to_string()),
            session_id: None,
            capability: "execute".to_string(),
            action: "run".to_string(),
            resource: r#"{"Command":{"command":"cargo test","cwd":null}}"#.to_string(),
            decision: "deny".to_string(),
            reason: Some("not allowed".to_string()),
        };
        assert_eq!(
            row(&record),
            "7\t2026-12-08T16:40:00Z\tdeny\texecute\trun\t{\"Command\":{\"command\":\"cargo test\",\"cwd\":null}}\t-\tnot allowed"
        );
    }
}
