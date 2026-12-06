use std::process::Command;

use crate::error::SandboxError;
use crate::profile::SandboxProfile;

pub trait Sandbox: Send + Sync {
    fn apply(&self, command: &mut Command) -> Result<(), SandboxError>;

    fn available(&self) -> bool {
        true
    }

    #[cfg(windows)]
    fn after_spawn(
        &self,
        process_id: u32,
        raw_handle: std::os::windows::io::RawHandle,
    ) -> Result<(), SandboxError> {
        let _ = (process_id, raw_handle);
        Ok(())
    }

    #[cfg(windows)]
    fn on_timeout(&self, process_id: u32) {
        let _ = process_id;
    }

    #[cfg(windows)]
    fn after_wait(&self, process_id: u32) {
        let _ = process_id;
    }

    fn describe(&self) -> SandboxProfile;
}
