#![allow(unsafe_code)]

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use landlock::{
    ABI, Access, AccessFs, AccessNet, CompatLevel, Compatible, PathBeneath, PathFd, Ruleset,
    RulesetAttr, RulesetCreatedAttr, RulesetError, RulesetStatus,
};
use seccompiler::{
    BackendError, BpfProgram, SeccompAction, SeccompFilter, SeccompRule, TargetArch, apply_filter,
};

use crate::error::SandboxError;
use crate::profile::{NetworkPolicy, SandboxProfile};
use crate::sandbox::Sandbox;

pub struct LandlockSandbox {
    profile: SandboxProfile,
    read_only: Vec<PathBuf>,
    read_write: Vec<PathBuf>,
    available: OnceLock<bool>,
}

pub struct HelperSandbox {
    profile: SandboxProfile,
    workspace: PathBuf,
}

impl LandlockSandbox {
    pub fn new(profile: SandboxProfile, workspace: PathBuf) -> Self {
        let (read_only, read_write) = default_paths(&workspace);
        Self {
            profile,
            read_only,
            read_write,
            available: OnceLock::new(),
        }
    }
}

impl HelperSandbox {
    pub fn new(profile: SandboxProfile, workspace: PathBuf) -> Self {
        Self { profile, workspace }
    }
}

impl Sandbox for LandlockSandbox {
    fn apply(&self, command: &mut Command) -> Result<(), SandboxError> {
        let read_only = self.read_only.clone();
        let read_write = self.read_write.clone();
        let deny_network = matches!(
            self.profile.network,
            NetworkPolicy::Deny | NetworkPolicy::Proxy
        );

        // SAFETY: pre_exec runs in the child after fork and before exec.
        unsafe {
            command.pre_exec(move || {
                apply_rules(&read_only, &read_write, deny_network)
                    .map_err(|error| io::Error::other(error.to_string()))
            });
        }

        Ok(())
    }

    fn describe(&self) -> SandboxProfile {
        self.profile.clone()
    }

    fn available(&self) -> bool {
        *self.available.get_or_init(|| {
            let Some(true_bin) = ["/bin/true", "/usr/bin/true"]
                .into_iter()
                .map(PathBuf::from)
                .find(|path| path.exists())
            else {
                return false;
            };

            let mut command = Command::new(true_bin);
            if self.apply(&mut command).is_err() {
                return false;
            }
            command
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            command
                .status()
                .map(|status| status.success())
                .unwrap_or(false)
        })
    }
}

impl Sandbox for HelperSandbox {
    fn apply(&self, command: &mut Command) -> Result<(), SandboxError> {
        let executable =
            std::env::current_exe().map_err(|error| SandboxError::Failed(error.to_string()))?;
        let program = command.get_program().to_os_string();
        let args: Vec<OsString> = command.get_args().map(|arg| arg.to_os_string()).collect();
        let envs: Vec<(OsString, Option<OsString>)> = command
            .get_envs()
            .map(|(key, value)| (key.to_os_string(), value.map(|value| value.to_os_string())))
            .collect();
        let cwd = command.get_current_dir().map(Path::to_path_buf);
        let network = match self.profile.network {
            NetworkPolicy::Deny => "deny",
            NetworkPolicy::Proxy => "proxy",
        };

        let mut wrapped = Command::new(executable);
        wrapped
            .arg("__sandbox-exec")
            .arg("--workspace")
            .arg(&self.workspace)
            .arg("--network")
            .arg(network)
            .arg("--")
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
        std::env::current_exe().is_ok()
    }
}

pub fn apply_current_process(workspace: &Path, network: NetworkPolicy) -> Result<(), SandboxError> {
    let (read_only, read_write) = default_paths(workspace);
    let deny_network = matches!(network, NetworkPolicy::Deny | NetworkPolicy::Proxy);
    apply_rules(&read_only, &read_write, deny_network)
}

fn default_paths(workspace: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let read_only = [
        "/usr",
        "/bin",
        "/sbin",
        "/lib",
        "/lib64",
        "/etc",
        "/proc",
        "/dev/null",
        "/dev/urandom",
        "/dev/zero",
        "/dev/full",
    ]
    .iter()
    .map(PathBuf::from)
    .filter(|path| path.exists())
    .collect();

    let read_write = vec![workspace.to_path_buf(), std::env::temp_dir()];
    (read_only, read_write)
}

fn apply_rules(
    read_only: &[PathBuf],
    read_write: &[PathBuf],
    deny_network: bool,
) -> Result<(), SandboxError> {
    let abi = ABI::V10;
    let mut ruleset = Ruleset::default()
        .set_compatibility(CompatLevel::BestEffort)
        .handle_access(AccessFs::from_all(abi))
        .map_err(sandbox_error)?;

    if deny_network {
        ruleset = ruleset
            .handle_access(AccessNet::BindTcp | AccessNet::ConnectTcp)
            .map_err(sandbox_error)?;
    }

    let mut created = ruleset.create().map_err(sandbox_error)?;

    for path in read_only {
        if let Ok(fd) = PathFd::new(path) {
            created = created
                .add_rules([Ok::<_, RulesetError>(PathBeneath::new(
                    fd,
                    AccessFs::from_read(abi),
                ))])
                .map_err(sandbox_error)?;
        }
    }

    for path in read_write {
        if let Ok(fd) = PathFd::new(path) {
            created = created
                .add_rules([Ok::<_, RulesetError>(PathBeneath::new(
                    fd,
                    AccessFs::from_all(abi),
                ))])
                .map_err(sandbox_error)?;
        }
    }

    let status = created.restrict_self().map_err(sandbox_error)?;
    if status.ruleset == RulesetStatus::NotEnforced {
        return Err(SandboxError::Failed(
            "Landlock ruleset was not enforced".to_string(),
        ));
    }

    apply_seccomp().map_err(|error| SandboxError::Failed(error.to_string()))
}

fn sandbox_error(error: RulesetError) -> SandboxError {
    SandboxError::Failed(error.to_string())
}

fn apply_seccomp() -> io::Result<()> {
    let blocked = [
        libc::SYS_mount,
        libc::SYS_umount2,
        libc::SYS_ptrace,
        libc::SYS_reboot,
        libc::SYS_kexec_load,
        libc::SYS_init_module,
        libc::SYS_finit_module,
        libc::SYS_delete_module,
        libc::SYS_bpf,
        libc::SYS_perf_event_open,
        libc::SYS_keyctl,
        libc::SYS_add_key,
        libc::SYS_request_key,
        libc::SYS_swapon,
        libc::SYS_swapoff,
        libc::SYS_acct,
        libc::SYS_quotactl,
        libc::SYS_pivot_root,
        libc::SYS_chroot,
        libc::SYS_settimeofday,
        libc::SYS_clock_settime,
    ];

    let rules: BTreeMap<i64, Vec<SeccompRule>> = blocked
        .into_iter()
        .map(|syscall| (syscall, Vec::new()))
        .collect();
    let arch = TargetArch::try_from(std::env::consts::ARCH)
        .map_err(|error| io::Error::other(error.to_string()))?;
    let filter = SeccompFilter::new(
        rules,
        SeccompAction::Allow,
        SeccompAction::Errno(libc::EPERM as u32),
        arch,
    )
    .map_err(|error| io::Error::other(error.to_string()))?;
    let program: BpfProgram = filter
        .try_into()
        .map_err(|error: BackendError| io::Error::other(error.to_string()))?;
    apply_filter(&program).map_err(|error| io::Error::other(error.to_string()))
}
