use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SandboxMode {
    Disabled,
    Prefer,
    Required,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NetworkPolicy {
    Deny,
    Proxy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct SandboxProfile {
    pub mode: SandboxMode,
    pub network: NetworkPolicy,
}

impl Default for SandboxProfile {
    fn default() -> Self {
        Self {
            mode: SandboxMode::Disabled,
            network: NetworkPolicy::Deny,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct SandboxOptions {
    pub mode: SandboxMode,
    pub network: NetworkPolicy,
}

impl Default for SandboxOptions {
    fn default() -> Self {
        Self {
            mode: SandboxMode::Disabled,
            network: NetworkPolicy::Deny,
        }
    }
}

impl SandboxOptions {
    pub fn profile(&self) -> SandboxProfile {
        SandboxProfile {
            mode: self.mode,
            network: self.network,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_disabled() {
        let options = SandboxOptions::default();
        assert_eq!(options.mode, SandboxMode::Disabled);
        assert_eq!(options.network, NetworkPolicy::Deny);
        assert_eq!(options.profile().mode, SandboxMode::Disabled);
    }
}
