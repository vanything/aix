#[cfg(target_os = "linux")]
pub fn run_from_env() -> anyhow::Result<bool> {
    use std::ffi::OsString;
    use std::os::unix::process::CommandExt;
    use std::path::PathBuf;
    use std::process::Command;

    use aix_sandbox::NetworkPolicy;

    let mut args = std::env::args_os();
    let _executable = args.next();
    match args.next() {
        Some(command) if command.to_str() == Some("__sandbox-exec") => {}
        _ => return Ok(false),
    }

    let mut workspace = None;
    let mut network = NetworkPolicy::Deny;
    let mut program = None;
    let mut program_args = Vec::<OsString>::new();

    while let Some(argument) = args.next() {
        match argument.to_str() {
            Some("--workspace") => {
                let value = args
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("missing --workspace value"))?;
                workspace = Some(PathBuf::from(value));
            }
            Some("--network") => {
                let value = args
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("missing --network value"))?;
                network = match value.to_str() {
                    Some("deny") => NetworkPolicy::Deny,
                    Some("proxy") => NetworkPolicy::Proxy,
                    _ => anyhow::bail!("invalid --network value"),
                };
            }
            Some("--") => {
                program = args.next();
                program_args = args.collect();
                break;
            }
            _ => anyhow::bail!("unexpected sandbox-exec argument"),
        }
    }

    let workspace = workspace.ok_or_else(|| anyhow::anyhow!("missing --workspace"))?;
    let program = program.ok_or_else(|| anyhow::anyhow!("missing program after --"))?;

    aix_sandbox::linux::apply_current_process(&workspace, network)?;

    let error = Command::new(program).args(program_args).exec();
    Err(anyhow::anyhow!("failed to exec sandboxed command: {error}"))
}

#[cfg(not(target_os = "linux"))]
pub fn run_from_env() -> anyhow::Result<bool> {
    Ok(false)
}
