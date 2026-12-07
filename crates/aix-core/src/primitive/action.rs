use std::fmt;

use serde::Serialize;

use super::capability::Capability;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum Action {
    Retrieve,
    Discover,
    Search,
    Inspect,
    Write,
    Replace,
    Patch,
    Delete,
    Move,
    Run,
}

impl Action {
    pub const fn capability(&self) -> Capability {
        match self {
            Action::Retrieve | Action::Discover | Action::Search | Action::Inspect => {
                Capability::Read
            }
            Action::Write | Action::Replace | Action::Patch | Action::Delete | Action::Move => {
                Capability::Write
            }
            Action::Run => Capability::Execute,
        }
    }
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Action::Retrieve => "retrieve",
            Action::Discover => "discover",
            Action::Search => "search",
            Action::Inspect => "inspect",
            Action::Write => "write",
            Action::Replace => "replace",
            Action::Patch => "patch",
            Action::Delete => "delete",
            Action::Move => "move",
            Action::Run => "run",
        };
        f.write_str(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_every_action_to_its_capability() {
        assert_eq!(Action::Retrieve.capability(), Capability::Read);
        assert_eq!(Action::Discover.capability(), Capability::Read);
        assert_eq!(Action::Search.capability(), Capability::Read);
        assert_eq!(Action::Inspect.capability(), Capability::Read);
        assert_eq!(Action::Write.capability(), Capability::Write);
        assert_eq!(Action::Replace.capability(), Capability::Write);
        assert_eq!(Action::Patch.capability(), Capability::Write);
        assert_eq!(Action::Delete.capability(), Capability::Write);
        assert_eq!(Action::Move.capability(), Capability::Write);
        assert_eq!(Action::Run.capability(), Capability::Execute);
    }

    #[test]
    fn serializes_as_kebab_case_names() {
        assert_eq!(Action::Search.to_string(), "search");
        assert_eq!(Action::Delete.to_string(), "delete");
        assert_eq!(
            serde_json::to_string(&Action::Replace).unwrap(),
            "\"replace\""
        );
    }
}
