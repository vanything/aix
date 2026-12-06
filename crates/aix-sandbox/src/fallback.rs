use std::process::Command;
use std::sync::Arc;

use crate::error::SandboxError;
use crate::profile::SandboxProfile;
use crate::sandbox::Sandbox;

pub struct FallbackSandbox {
    primary: Arc<dyn Sandbox>,
    fallback: Arc<dyn Sandbox>,
}

impl FallbackSandbox {
    pub fn new(primary: Arc<dyn Sandbox>, fallback: Arc<dyn Sandbox>) -> Self {
        Self { primary, fallback }
    }
}

impl Sandbox for FallbackSandbox {
    fn apply(&self, command: &mut Command) -> Result<(), SandboxError> {
        match self.primary.apply(command) {
            Ok(()) => Ok(()),
            Err(error) => {
                tracing::warn!(%error, "primary sandbox unavailable; using fallback");
                self.fallback.apply(command)
            }
        }
    }

    fn describe(&self) -> SandboxProfile {
        self.fallback.describe()
    }

    fn available(&self) -> bool {
        self.primary.available() || self.fallback.available()
    }

    #[cfg(windows)]
    fn after_spawn(
        &self,
        process_id: u32,
        raw_handle: std::os::windows::io::RawHandle,
    ) -> Result<(), SandboxError> {
        self.primary
            .after_spawn(process_id, raw_handle)
            .or_else(|_| self.fallback.after_spawn(process_id, raw_handle))
    }

    #[cfg(windows)]
    fn on_timeout(&self, process_id: u32) {
        self.primary.on_timeout(process_id);
        self.fallback.on_timeout(process_id);
    }

    #[cfg(windows)]
    fn after_wait(&self, process_id: u32) {
        self.primary.after_wait(process_id);
        self.fallback.after_wait(process_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EnvScrubSandbox, NoopSandbox, UnsupportedSandbox};

    #[test]
    fn falls_back_when_primary_is_unavailable() {
        let primary = Arc::new(UnsupportedSandbox::new(
            SandboxProfile::default(),
            "not implemented",
        ));
        let fallback = Arc::new(EnvScrubSandbox::new(SandboxProfile::default()));
        let sandbox = FallbackSandbox::new(primary, fallback);

        let mut command = Command::new("echo");
        assert!(sandbox.apply(&mut command).is_ok());
        assert_eq!(sandbox.describe().mode, SandboxProfile::default().mode);
    }

    #[test]
    fn uses_primary_when_it_succeeds() {
        let primary = Arc::new(NoopSandbox);
        let fallback = Arc::new(EnvScrubSandbox::new(SandboxProfile::default()));
        let sandbox = FallbackSandbox::new(primary, fallback);
        let mut command = Command::new("echo");
        assert!(sandbox.apply(&mut command).is_ok());
    }
}
