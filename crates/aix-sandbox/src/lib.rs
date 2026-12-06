#![deny(unsafe_code)]
//! Standard sandbox interface for the `execute` capability.

pub mod env;
pub mod error;
pub mod fallback;
pub mod noop;
pub mod profile;
pub mod sandbox;
pub mod unsupported;

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(windows)]
pub mod windows;

use std::path::PathBuf;
use std::sync::Arc;

pub use env::EnvScrubSandbox;
pub use error::SandboxError;
pub use fallback::FallbackSandbox;
pub use noop::NoopSandbox;
pub use profile::{NetworkPolicy, SandboxMode, SandboxOptions, SandboxProfile};
pub use sandbox::Sandbox;
pub use unsupported::UnsupportedSandbox;

#[cfg(target_os = "linux")]
pub use linux::{HelperSandbox, LandlockSandbox};
#[cfg(target_os = "macos")]
pub use macos::SeatbeltSandbox;
#[cfg(windows)]
pub use windows::WindowsJobSandbox;

pub fn select_sandbox(profile: SandboxProfile, workspace: PathBuf) -> Arc<dyn Sandbox> {
    match profile.mode {
        SandboxMode::Disabled => Arc::new(NoopSandbox),
        SandboxMode::Prefer => {
            let primary = platform_sandbox(profile.clone(), workspace);
            if primary.available() {
                Arc::new(FallbackSandbox::new(
                    primary,
                    Arc::new(EnvScrubSandbox::new(profile)),
                ))
            } else {
                Arc::new(EnvScrubSandbox::new(profile))
            }
        }
        SandboxMode::Required => {
            let primary = platform_sandbox(profile.clone(), workspace);
            if primary.available() {
                primary
            } else {
                Arc::new(UnsupportedSandbox::new(
                    profile,
                    "sandbox is not available on this platform",
                ))
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn platform_sandbox(profile: SandboxProfile, workspace: PathBuf) -> Arc<dyn Sandbox> {
    Arc::new(HelperSandbox::new(profile, workspace))
}

#[cfg(target_os = "macos")]
fn platform_sandbox(profile: SandboxProfile, workspace: PathBuf) -> Arc<dyn Sandbox> {
    Arc::new(SeatbeltSandbox::new(profile, workspace))
}

#[cfg(windows)]
fn platform_sandbox(profile: SandboxProfile, _workspace: PathBuf) -> Arc<dyn Sandbox> {
    Arc::new(WindowsJobSandbox::new(profile))
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn platform_sandbox(profile: SandboxProfile, _workspace: PathBuf) -> Arc<dyn Sandbox> {
    Arc::new(UnsupportedSandbox::new(
        profile,
        "platform sandbox adapter is not implemented yet",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_selects_noop() {
        let profile = SandboxProfile {
            mode: SandboxMode::Disabled,
            ..SandboxProfile::default()
        };
        let sandbox = select_sandbox(profile, PathBuf::from("."));
        assert_eq!(sandbox.describe().mode, SandboxMode::Disabled);
    }

    #[cfg(windows)]
    #[test]
    fn required_selects_windows_job() {
        let profile = SandboxProfile {
            mode: SandboxMode::Required,
            ..SandboxProfile::default()
        };
        let sandbox = select_sandbox(profile, PathBuf::from("."));
        assert_eq!(sandbox.describe().mode, SandboxMode::Required);
    }
}
