use crate::primitive::{Action, Capability, Resource};

#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum PermissionDecision {
    Allow,
    Deny { reason: String },
}

#[derive(Debug, Clone)]
pub struct PermissionRequest {
    pub capability: Capability,
    pub action: Action,
    pub resource: Resource,
    pub session: Option<String>,
}
