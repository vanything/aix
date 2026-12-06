use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::SandboxError;
use crate::profile::{NetworkPolicy, SandboxProfile};
use crate::sandbox::Sandbox;

pub struct SeatbeltSandbox {
    profile: SandboxProfile,
    workspace: PathBuf,
}

impl SeatbeltSandbox {
    pub fn new(profile: SandboxProfile, workspace: PathBuf) -> Self {
        Self { profile, workspace }
    }

    fn profile_text(&self) -> String {
        let workspace = sbpl_quote(&self.workspace);
        let network = match self.profile.network {
            NetworkPolicy::Deny | NetworkPolicy::Proxy => "(deny network*)",
        };
        format!(
            "(version 1)\n\
             (deny default)\n\
             (allow process-exec (subpath \"/usr/bin\") (subpath \"/bin\") (subpath \"/usr/local/bin\") (subpath \"/opt/homebrew/bin\"))\n\
             (allow file-read* (subpath \"/usr\") (subpath \"/System\") (subpath \"/Library\") (subpath \"/private/var\") (literal \"/dev/null\") (literal \"/dev/urandom\") (literal \"/dev/zero\"))\n\
             (allow file-read* file-write* (subpath {workspace}) (subpath \"/private/tmp\") (subpath \"/tmp\"))\n\
             (allow sysctl-read)\n\
             {network}\n"
        )
    }
}

impl Sandbox for SeatbeltSandbox {
    fn apply(&self, command: &mut Command) -> Result<(), SandboxError> {
        if !Path::new("/usr/bin/sandbox-exec").exists() {
            return Err(SandboxError::Unavailable(
                "sandbox-exec is not available".to_string(),
            ));
        }

        let program = command.get_program().to_os_string();
        let args: Vec<OsString> = command.get_args().map(|arg| arg.to_os_string()).collect();
        let envs: Vec<(OsString, Option<OsString>)> = command
            .get_envs()
            .map(|(key, value)| (key.to_os_string(), value.map(|value| value.to_os_string())))
            .collect();
        let cwd = command.get_current_dir().map(Path::to_path_buf);

        let mut wrapped = Command::new("/usr/bin/sandbox-exec");
        wrapped
            .arg("-p")
            .arg(self.profile_text())
            .arg(program)
            .args(args);
        for (key, value) in envs {
            match value {
                Some(value) => {
                    wrapped.env(key, value);
                }
                None => {
                    wrapped.env_remove(key);
                }
            }
        }
        if let Some(cwd) = cwd {
            wrapped.current_dir(cwd);
        }

        *command = wrapped;
        Ok(())
    }

    fn describe(&self) -> SandboxProfile {
        self.profile.clone()
    }

    fn available(&self) -> bool {
        Path::new("/usr/bin/sandbox-exec").exists()
    }
}

fn sbpl_quote(path: &Path) -> String {
    let text = path
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    format!("\"{text}\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_denies_by_default_and_allows_workspace() {
        let profile = SandboxProfile::default();
        let sandbox = SeatbeltSandbox::new(profile, PathBuf::from("/tmp/workspace"));
        let text = sandbox.profile_text();
        assert!(text.contains("(deny default)"));
        assert!(text.contains("/tmp/workspace"));
        assert!(text.contains("(deny network*)"));
    }
}
