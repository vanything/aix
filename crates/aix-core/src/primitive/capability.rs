use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum Capability {
    Read,
    Write,
    Execute,
}

impl fmt::Display for Capability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Capability::Read => "read",
            Capability::Write => "write",
            Capability::Execute => "execute",
        };
        f.write_str(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn displays_as_kebab_case_names() {
        assert_eq!(Capability::Read.to_string(), "read");
        assert_eq!(Capability::Execute.to_string(), "execute");
        assert_eq!(
            serde_json::to_string(&Capability::Write).unwrap(),
            "\"write\""
        );
    }
}
