use std::collections::HashSet;
use std::path::PathBuf;

use crate::primitive::{Capability, Resource, resolve_within};

use super::decision::{PermissionDecision, PermissionRequest};
use super::port::PermissionPolicy;

#[derive(Debug, Clone)]
pub struct WorkspacePolicy {
    root: PathBuf,
    allow_exec: bool,
    allowed_commands: HashSet<String>,
}

impl WorkspacePolicy {
    pub fn new(root: PathBuf, allow_exec: bool) -> Self {
        Self {
            root,
            allow_exec,
            allowed_commands: HashSet::new(),
        }
    }

    pub fn with_allowed_commands(mut self, commands: impl IntoIterator<Item = String>) -> Self {
        self.allowed_commands = commands.into_iter().collect();
        self
    }
}

impl PermissionPolicy for WorkspacePolicy {
    fn check(&self, request: &PermissionRequest) -> PermissionDecision {
        match (request.capability, &request.resource) {
            (Capability::Read | Capability::Write, Resource::Path(path)) => {
                if resolve_within(&self.root, path).is_some() {
                    PermissionDecision::Allow
                } else {
                    PermissionDecision::Deny {
                        reason: format!("path outside workspace: {}", path.display()),
                    }
                }
            }
            (Capability::Execute, Resource::Command { command, .. }) => {
                if !self.allow_exec {
                    return PermissionDecision::Deny {
                        reason: "execute capability is disabled".to_string(),
                    };
                }
                if self.allowed_commands.is_empty() {
                    return PermissionDecision::Allow;
                }
                if command.chars().any(|character| {
                    matches!(
                        character,
                        ';' | '|' | '&' | '`' | '$' | '>' | '<' | '\n' | '\r'
                    )
                }) {
                    return PermissionDecision::Deny {
                        reason: "shell control characters are not allowed with a command allowlist"
                            .to_string(),
                    };
                }
                let program = command.split_whitespace().next().unwrap_or("");
                if self.allowed_commands.contains(program) {
                    PermissionDecision::Allow
                } else {
                    PermissionDecision::Deny {
                        reason: format!("command `{program}` is not allowed"),
                    }
                }
            }
            _ => PermissionDecision::Deny {
                reason: "capability/resource mismatch".to_string(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitive::{Action, Capability, Resource};

    fn request(capability: Capability, resource: Resource) -> PermissionRequest {
        let action = match capability {
            Capability::Read => Action::Retrieve,
            Capability::Write => Action::Write,
            Capability::Execute => Action::Run,
        };
        PermissionRequest {
            capability,
            action,
            resource,
            session: None,
        }
    }

    #[test]
    fn treats_every_action_of_a_capability_alike() {
        let root = std::env::temp_dir().join("aix-workspace-policy");
        let policy = WorkspacePolicy::new(root.clone(), false);
        for action in [
            Action::Retrieve,
            Action::Discover,
            Action::Search,
            Action::Inspect,
        ] {
            assert!(matches!(
                policy.check(&PermissionRequest {
                    capability: Capability::Read,
                    action,
                    resource: Resource::Path(root.join("file.txt")),
                    session: None,
                }),
                PermissionDecision::Allow
            ));
        }
        assert!(matches!(
            policy.check(&PermissionRequest {
                capability: Capability::Write,
                action: Action::Patch,
                resource: Resource::Path(root.join("file.txt")),
                session: None,
            }),
            PermissionDecision::Allow
        ));
    }

    #[test]
    fn allows_paths_inside_workspace_and_exec() {
        let root = std::env::temp_dir().join("aix-workspace-policy");
        let policy = WorkspacePolicy::new(root.clone(), true);

        assert!(matches!(
            policy.check(&request(
                Capability::Read,
                Resource::Path(root.join("file.txt"))
            )),
            PermissionDecision::Allow
        ));
        assert!(matches!(
            policy.check(&request(
                Capability::Write,
                Resource::Path(root.join("nested/file.txt"))
            )),
            PermissionDecision::Allow
        ));
        assert!(matches!(
            policy.check(&request(
                Capability::Execute,
                Resource::Command {
                    command: "echo hi".to_string(),
                    cwd: None,
                }
            )),
            PermissionDecision::Allow
        ));
    }

    #[test]
    fn denies_escapes_and_disabled_exec() {
        let root = std::env::temp_dir().join("aix-workspace-policy");
        let policy = WorkspacePolicy::new(root.clone(), false);

        assert!(matches!(
            policy.check(&request(
                Capability::Read,
                Resource::Path(root.join("../outside.txt"))
            )),
            PermissionDecision::Deny { .. }
        ));
        assert!(matches!(
            policy.check(&request(
                Capability::Execute,
                Resource::Command {
                    command: "echo hi".to_string(),
                    cwd: None,
                }
            )),
            PermissionDecision::Deny { .. }
        ));
    }

    #[test]
    fn allows_only_allowlisted_commands() {
        let root = std::env::temp_dir().join("aix-workspace-policy");
        let policy = WorkspacePolicy::new(root, true)
            .with_allowed_commands(["cargo".to_string(), "git".to_string()]);

        assert!(matches!(
            policy.check(&request(
                Capability::Execute,
                Resource::Command {
                    command: "cargo test".to_string(),
                    cwd: None,
                }
            )),
            PermissionDecision::Allow
        ));
        assert!(matches!(
            policy.check(&request(
                Capability::Execute,
                Resource::Command {
                    command: "rm -rf /".to_string(),
                    cwd: None,
                }
            )),
            PermissionDecision::Deny { .. }
        ));
    }

    #[test]
    fn rejects_shell_control_characters_with_allowlist() {
        let root = std::env::temp_dir().join("aix-workspace-policy");
        let policy = WorkspacePolicy::new(root, true).with_allowed_commands(["cargo".to_string()]);

        let check = |command: &str| {
            policy.check(&request(
                Capability::Execute,
                Resource::Command {
                    command: command.to_string(),
                    cwd: None,
                },
            ))
        };

        assert!(matches!(check("cargo test"), PermissionDecision::Allow));
        assert!(matches!(
            check("cargo test; rm -rf /"),
            PermissionDecision::Deny { .. }
        ));
        assert!(matches!(
            check("cargo test && rm -rf /"),
            PermissionDecision::Deny { .. }
        ));
        assert!(matches!(
            check("cargo test > output.txt"),
            PermissionDecision::Deny { .. }
        ));
    }
}
