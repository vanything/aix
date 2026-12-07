use std::fs::OpenOptions;
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread::{self, JoinHandle};

use aix_core::audit::{AuditEvent, AuditSink};

pub struct JsonlAuditSink {
    sender: Mutex<Option<SyncSender<AuditEvent>>>,
    worker: Mutex<Option<JoinHandle<()>>>,
    dropped: AtomicU64,
}

impl JsonlAuditSink {
    pub fn new(path: PathBuf) -> std::io::Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        let (sender, receiver) = sync_channel(1024);
        let worker = thread::Builder::new()
            .name("aix-audit".to_string())
            .spawn(move || {
                let mut writer = BufWriter::new(file);
                while let Ok(event) = receiver.recv() {
                    let Ok(line) = serde_json::to_string(&event) else {
                        continue;
                    };
                    if writeln!(writer, "{line}").is_err() {
                        break;
                    }
                    let _ = writer.flush();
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

impl AuditSink for JsonlAuditSink {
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

impl Drop for JsonlAuditSink {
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

    use aix_core::audit::AuditDecision;
    use aix_core::primitive::{Action, Capability, Resource};

    #[test]
    fn writes_events_on_a_background_thread() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("audit.jsonl");
        let sink = JsonlAuditSink::new(path.clone()).unwrap();
        sink.record(AuditEvent {
            capability: Capability::Read,
            action: Action::Retrieve,
            resource: Resource::Path(PathBuf::from("x")),
            decision: AuditDecision::Allow,
            session: None,
        });
        drop(sink);

        let text = std::fs::read_to_string(path).unwrap();
        assert!(text.contains("\"capability\":\"read\""));
        assert!(text.contains("\"action\":\"retrieve\""));
        assert!(text.contains("\"decision\":\"allow\""));
    }
}
