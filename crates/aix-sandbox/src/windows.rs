use std::collections::HashMap;
use std::process::Command;
use std::sync::Mutex;

use win32job::{ExtendedLimitInfo, Job};

use crate::error::SandboxError;
use crate::profile::SandboxProfile;
use crate::sandbox::Sandbox;

pub struct WindowsJobSandbox {
    profile: SandboxProfile,
    jobs: Mutex<HashMap<u32, Job>>,
}

impl WindowsJobSandbox {
    pub fn new(profile: SandboxProfile) -> Self {
        Self {
            profile,
            jobs: Mutex::new(HashMap::new()),
        }
    }

    fn create_job() -> Result<Job, SandboxError> {
        let mut info = ExtendedLimitInfo::new();
        info.limit_kill_on_job_close();
        Job::create_with_limit_info(&info).map_err(|error| SandboxError::Failed(error.to_string()))
    }
}

impl Sandbox for WindowsJobSandbox {
    fn apply(&self, _command: &mut Command) -> Result<(), SandboxError> {
        Ok(())
    }

    fn after_spawn(
        &self,
        process_id: u32,
        raw_handle: std::os::windows::io::RawHandle,
    ) -> Result<(), SandboxError> {
        let job = Self::create_job()?;
        job.assign_process(raw_handle as isize)
            .map_err(|error| SandboxError::Failed(error.to_string()))?;
        self.jobs
            .lock()
            .map_err(|_| SandboxError::Failed("job map lock is poisoned".to_string()))?
            .insert(process_id, job);
        Ok(())
    }

    fn on_timeout(&self, process_id: u32) {
        if let Ok(mut jobs) = self.jobs.lock()
            && let Some(job) = jobs.remove(&process_id)
        {
            // Dropping the job closes its handle; kill-on-close terminates the tree.
            drop(job);
        }
    }

    fn after_wait(&self, process_id: u32) {
        if let Ok(mut jobs) = self.jobs.lock() {
            jobs.remove(&process_id);
        }
    }

    fn describe(&self) -> SandboxProfile {
        self.profile.clone()
    }

    fn available(&self) -> bool {
        Job::create().is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::io::AsRawHandle;

    #[test]
    fn assigns_child_to_a_per_command_job() {
        let sandbox = WindowsJobSandbox::new(SandboxProfile::default());
        let mut command = Command::new("cmd");
        command.arg("/C").arg("exit 0");
        sandbox.apply(&mut command).unwrap();

        let mut child = command.spawn().unwrap();
        let pid = child.id();
        sandbox.after_spawn(pid, child.as_raw_handle()).unwrap();
        assert!(child.wait().unwrap().success());
        sandbox.after_wait(pid);
    }
}
