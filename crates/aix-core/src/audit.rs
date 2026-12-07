use serde::Serialize;

use crate::primitive::{Action, Capability, Resource};

#[derive(Debug, Clone, Serialize)]
pub struct AuditEvent {
    pub capability: Capability,
    pub action: Action,
    pub resource: Resource,
    pub decision: AuditDecision,
    pub session: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AuditDecision {
    Allow,
    Deny { reason: String },
}

pub trait AuditSink: Send + Sync {
    fn record(&self, event: AuditEvent);
}
