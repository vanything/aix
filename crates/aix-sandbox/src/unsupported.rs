use std::process::Command;

use crate::error::SandboxError;
use crate::profile::SandboxProfile;
use crate::sandbox::Sandbox;

pub struct UnsupportedSandbox {
    reason: String,
    profile: SandboxProfile,
}

impl UnsupportedSandbox {
    pub fn new(profile: SandboxProfile, reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
            profile,
        }
    }
}

impl Sandbox for UnsupportedSandbox {
    fn apply(&self, _command: &mut Command) -> Result<(), SandboxError> {
        Err(SandboxError::Unavailable(self.reason.clone()))
    }

    fn describe(&self) -> SandboxProfile {
        self.profile.clone()
    }

    fn available(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_unavailable() {
        let sandbox = UnsupportedSandbox::new(SandboxProfile::default(), "not implemented");
        let mut command = Command::new("echo");
        assert!(matches!(
            sandbox.apply(&mut command),
            Err(SandboxError::Unavailable(_))
        ));
    }
}
