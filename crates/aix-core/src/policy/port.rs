use super::decision::{PermissionDecision, PermissionRequest};

pub trait PermissionPolicy: Send + Sync {
    fn check(&self, request: &PermissionRequest) -> PermissionDecision;
}
