use std::process::Command;

use crate::error::SandboxError;
use crate::profile::{NetworkPolicy, SandboxMode, SandboxProfile};
use crate::sandbox::Sandbox;

#[derive(Debug, Default, Clone, Copy)]
pub struct NoopSandbox;

impl Sandbox for NoopSandbox {
    fn apply(&self, _command: &mut Command) -> Result<(), SandboxError> {
        Ok(())
    }

    fn describe(&self) -> SandboxProfile {
        SandboxProfile {
            mode: SandboxMode::Disabled,
            network: NetworkPolicy::Deny,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_itself_as_disabled() {
        let sandbox = NoopSandbox;
        assert_eq!(sandbox.describe().mode, SandboxMode::Disabled);
    }
}
