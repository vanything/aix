use std::collections::BTreeSet;
use std::process::Command;

use crate::error::SandboxError;
use crate::profile::SandboxProfile;
use crate::sandbox::Sandbox;

pub struct EnvScrubSandbox {
    allowed: BTreeSet<String>,
    profile: SandboxProfile,
}

impl EnvScrubSandbox {
    pub fn new(profile: SandboxProfile) -> Self {
        Self {
            allowed: default_allowed_env(),
            profile,
        }
    }

    pub fn with_allowed(
        profile: SandboxProfile,
        allowed: impl IntoIterator<Item = String>,
    ) -> Self {
        Self {
            allowed: allowed.into_iter().collect(),
            profile,
        }
    }
}

impl Sandbox for EnvScrubSandbox {
    fn apply(&self, command: &mut Command) -> Result<(), SandboxError> {
        command.env_clear();
        for key in &self.allowed {
            if let Ok(value) = std::env::var(key) {
                command.env(key, value);
            }
        }
        Ok(())
    }

    fn describe(&self) -> SandboxProfile {
        self.profile.clone()
    }
}

fn default_allowed_env() -> BTreeSet<String> {
    [
        "PATH",
        "HOME",
        "USERPROFILE",
        "HOMEDRIVE",
        "HOMEPATH",
        "TEMP",
        "TMP",
        "APPDATA",
        "LOCALAPPDATA",
        "SystemRoot",
        "WINDIR",
        "COMSPEC",
        "PATHEXT",
        "USERNAME",
        "USERDOMAIN",
        "NUMBER_OF_PROCESSORS",
        "OS",
        "PROCESSOR_ARCHITECTURE",
        "ProgramData",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "SHELL",
        "USER",
        "LOGNAME",
        "LANG",
        "LC_ALL",
        "TERM",
        "COLORTERM",
        "CARGO_HOME",
        "RUSTUP_HOME",
    ]
    .into_iter()
    .map(str::to_string)
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_unlisted_environment_variables() {
        let mut command = Command::new("echo");
        command.env("AIX_SECRET", "secret");
        command.env("PATH", "/usr/bin");

        EnvScrubSandbox::new(SandboxProfile::default())
            .apply(&mut command)
            .unwrap();

        let keys: Vec<String> = command
            .get_envs()
            .map(|(key, _)| key.to_string_lossy().to_string())
            .collect();
        assert!(keys.contains(&"PATH".to_string()));
        assert!(!keys.contains(&"AIX_SECRET".to_string()));

        #[cfg(windows)]
        assert!(keys.contains(&"SystemRoot".to_string()));
    }
}
