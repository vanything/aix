#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum PermissionDecision {
    Allow,
    Deny { reason: String },
}

#[derive(Debug, Clone)]
pub struct PermissionRequest {
    pub tool: String,
    pub summary: String,
}
