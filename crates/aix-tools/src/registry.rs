use std::sync::Arc;

use serde::{Deserialize, Serialize};

use aix_core::primitive::{Action, Kernel};
use aix_core::tool::ToolRegistry;

use crate::command::{self, Entry};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolProfile {
    Minimal,
    #[default]
    Standard,
}

impl ToolProfile {
    pub fn allows(&self, action: Action) -> bool {
        match self {
            ToolProfile::Minimal => {
                matches!(action, Action::Retrieve | Action::Write | Action::Run)
            }
            ToolProfile::Standard => true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ToolsOptions {
    pub profile: ToolProfile,
}

pub fn commands(kernel: &Arc<Kernel>) -> Vec<Entry> {
    let mut entries = command::read::commands(kernel);
    entries.extend(command::write::commands(kernel));
    entries.extend(command::exec::commands(kernel));
    entries
}

pub fn build_registry(profile: ToolProfile, kernel: Arc<Kernel>) -> ToolRegistry {
    let mut registry = ToolRegistry::new();
    for (action, tool) in commands(&kernel) {
        if profile.allows(action) {
            registry.register(tool);
        }
    }
    registry
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support;

    fn names(profile: ToolProfile) -> Vec<String> {
        let dir = tempfile::tempdir().unwrap();
        let registry = build_registry(profile, test_support::kernel(dir.path()));
        registry
            .iter()
            .map(|(name, _)| name.clone())
            .collect::<Vec<_>>()
    }

    #[test]
    fn the_standard_profile_exposes_every_command() {
        assert_eq!(
            names(ToolProfile::Standard),
            [
                "delete", "edit", "exec", "glob", "grep", "move", "patch", "read", "stat", "write"
            ]
        );
    }

    #[test]
    fn the_minimal_profile_exposes_only_the_atoms() {
        assert_eq!(names(ToolProfile::Minimal), ["exec", "read", "write"]);
    }

    #[test]
    fn minimal_rejects_other_actions() {
        let profile = ToolProfile::Minimal;
        assert!(profile.allows(Action::Retrieve));
        assert!(profile.allows(Action::Write));
        assert!(profile.allows(Action::Run));
        assert!(!profile.allows(Action::Search));
        assert!(!profile.allows(Action::Patch));
        assert!(!profile.allows(Action::Delete));
        assert!(!profile.allows(Action::Move));
    }

    #[test]
    fn commands_declare_matching_actions() {
        let dir = tempfile::tempdir().unwrap();
        let kernel = test_support::kernel(dir.path());
        let declared: Vec<(&'static str, Action)> = commands(&kernel)
            .into_iter()
            .map(|(action, tool)| (tool.name(), action))
            .collect();
        assert_eq!(
            declared,
            [
                ("read", Action::Retrieve),
                ("glob", Action::Discover),
                ("grep", Action::Search),
                ("stat", Action::Inspect),
                ("write", Action::Write),
                ("edit", Action::Replace),
                ("patch", Action::Patch),
                ("delete", Action::Delete),
                ("move", Action::Move),
                ("exec", Action::Run),
            ]
        );
    }
}
