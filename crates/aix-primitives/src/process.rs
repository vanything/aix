use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};

use aix_core::primitive::{
    Capability, ExecOutput, Primitive, PrimitiveError, PrimitiveOutput, PrimitiveRequest,
    resolve_within,
};
use aix_sandbox::{NoopSandbox, Sandbox};

#[cfg(unix)]
use nix::sys::signal::{Signal, killpg};
#[cfg(unix)]
use nix::unistd::Pid;
#[cfg(unix)]
use std::os::unix::process::CommandExt;

const MAX_OUTPUT_BYTES: usize = 64 * 1024;

pub struct OsExec {
    root: std::path::PathBuf,
    canonical_root: std::path::PathBuf,
    sandbox: Arc<dyn Sandbox>,
}

impl OsExec {
    pub fn new(root: std::path::PathBuf) -> Self {
        Self::with_sandbox(root, Arc::new(NoopSandbox))
    }

    pub fn with_sandbox(root: std::path::PathBuf, sandbox: Arc<dyn Sandbox>) -> Self {
        let canonical_root = std::fs::canonicalize(&root).unwrap_or_else(|_| root.clone());
        Self {
            root,
            canonical_root,
            sandbox,
        }
    }
}

#[async_trait]
impl Primitive for OsExec {
    fn capability(&self) -> Capability {
        Capability::Execute
    }

    async fn invoke(&self, request: PrimitiveRequest) -> Result<PrimitiveOutput, PrimitiveError> {
        let PrimitiveRequest::Execute(mut request) = request else {
            return Err(PrimitiveError::Unsupported(
                "execute primitive received a non-execute request".to_string(),
            ));
        };
        let cancel = request.cancel.clone();
        let stdin_data = request.stdin.take();
        if cancel.is_cancelled() {
            return Err(PrimitiveError::Cancelled);
        }

        let mut command = if cfg!(windows) {
            let mut command = Command::new("cmd");
            command.arg("/C").arg(&request.command);
            command
        } else {
            let mut command = Command::new("sh");
            command.arg("-c").arg(&request.command);
            command
        };

        let canonical_root = &self.canonical_root;
        if let Some(cwd) = &request.cwd {
            let cwd = resolve_within(&self.root, cwd)
                .ok_or_else(|| PrimitiveError::Escaped(cwd.display().to_string()))?;
            let cwd = tokio::fs::canonicalize(&cwd).await?;
            if !cwd.starts_with(canonical_root) {
                return Err(PrimitiveError::Escaped(cwd.display().to_string()));
            }
            command.current_dir(cwd);
        } else {
            command.current_dir(canonical_root);
        }

        self.sandbox
            .apply(&mut command)
            .map_err(|error| PrimitiveError::Failed(error.to_string()))?;

        #[cfg(unix)]
        command.process_group(0);

        let mut command = tokio::process::Command::from(command);
        command
            .stdin(if stdin_data.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let mut child = command.spawn()?;

        if let (Some(mut pipe), Some(data)) = (child.stdin.take(), stdin_data) {
            tokio::spawn(async move {
                let _ = pipe.write_all(&data).await;
                let _ = pipe.shutdown().await;
            });
        }

        #[cfg(unix)]
        let process_group = child.id();
        #[cfg(windows)]
        let process_id = child.id();

        #[cfg(windows)]
        {
            if let Some(handle) = child.raw_handle()
                && let Err(error) = self.sandbox.after_spawn(process_id.unwrap_or(0), handle)
            {
                let _ = child.start_kill();
                return Err(PrimitiveError::Failed(error.to_string()));
            }
        }

        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| PrimitiveError::Failed("missing stdout pipe".to_string()))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| PrimitiveError::Failed("missing stderr pipe".to_string()))?;
        let timeout = Duration::from_secs(request.timeout_secs.max(1));
        let timeout_result = tokio::select! {
            _ = cancel.cancelled() => {
                #[cfg(unix)]
                if let Some(pid) = process_group {
                    let _ = killpg(Pid::from_raw(pid as i32), Signal::SIGKILL);
                }
                #[cfg(windows)]
                if let Some(pid) = process_id {
                    self.sandbox.on_timeout(pid);
                }
                return Err(PrimitiveError::Cancelled);
            }
            result = tokio::time::timeout(timeout, async move {
                tokio::try_join!(
                    read_limited(stdout, MAX_OUTPUT_BYTES),
                    read_limited(stderr, MAX_OUTPUT_BYTES),
                    child.wait()
                )
            }) => result,
        };

        let outcome = match timeout_result {
            Ok(result) => result,
            Err(_) => {
                #[cfg(unix)]
                if let Some(pid) = process_group {
                    let _ = killpg(Pid::from_raw(pid as i32), Signal::SIGKILL);
                }
                #[cfg(windows)]
                if let Some(pid) = process_id {
                    self.sandbox.on_timeout(pid);
                }
                return Err(PrimitiveError::Failed("command timed out".to_string()));
            }
        };

        #[cfg(windows)]
        if let Some(pid) = process_id {
            self.sandbox.after_wait(pid);
        }

        let (stdout_result, stderr_result, status) = outcome?;

        let (stdout_bytes, stdout_truncated) = stdout_result;
        let (stderr_bytes, stderr_truncated) = stderr_result;

        Ok(PrimitiveOutput::Execute(ExecOutput {
            stdout: String::from_utf8_lossy(&stdout_bytes).into_owned(),
            stderr: String::from_utf8_lossy(&stderr_bytes).into_owned(),
            exit_code: status.code(),
            stdout_truncated,
            stderr_truncated,
        }))
    }
}

async fn read_limited<R>(mut reader: R, limit: usize) -> std::io::Result<(Vec<u8>, bool)>
where
    R: AsyncRead + Unpin,
{
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 8192];
    let mut truncated = false;

    loop {
        let read = reader.read(&mut chunk).await?;
        if read == 0 {
            break;
        }
        if buffer.len() < limit {
            let remaining = limit - buffer.len();
            let take = remaining.min(read);
            buffer.extend_from_slice(&chunk[..take]);
            if take < read {
                truncated = true;
            }
        } else {
            truncated = true;
        }
    }

    Ok((buffer, truncated))
}

#[cfg(test)]
mod tests {
    use super::*;
    use aix_core::primitive::ExecRequest;

    async fn exec(runner: &OsExec, request: ExecRequest) -> Result<ExecOutput, PrimitiveError> {
        match runner.invoke(PrimitiveRequest::Execute(request)).await? {
            PrimitiveOutput::Execute(output) => Ok(output),
            _ => panic!("unexpected primitive output"),
        }
    }

    #[tokio::test]
    async fn captures_stdout_and_exit_code() {
        let dir = tempfile::tempdir().unwrap();
        let runner = OsExec::new(dir.path().to_path_buf());
        let output = exec(
            &runner,
            ExecRequest {
                command: "echo hello".to_string(),
                cwd: None,
                timeout_secs: 30,
                ..ExecRequest::default()
            },
        )
        .await
        .unwrap();
        assert!(output.stdout.contains("hello"));
        assert_eq!(output.exit_code, Some(0));
        assert!(!output.stdout_truncated);
    }

    #[tokio::test]
    async fn limits_captured_output() {
        let data = vec![b'a'; MAX_OUTPUT_BYTES + 16];
        let (buffer, truncated) = read_limited(&data[..], MAX_OUTPUT_BYTES).await.unwrap();
        assert_eq!(buffer.len(), MAX_OUTPUT_BYTES);
        assert!(truncated);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn times_out_and_kills_process_group() {
        let dir = tempfile::tempdir().unwrap();
        let runner = OsExec::new(dir.path().to_path_buf());
        let result = exec(
            &runner,
            ExecRequest {
                command: "sleep 5".to_string(),
                cwd: None,
                timeout_secs: 1,
                ..ExecRequest::default()
            },
        )
        .await;
        assert!(matches!(
            result,
            Err(PrimitiveError::Failed(message)) if message.contains("timed out")
        ));
    }

    #[tokio::test]
    async fn cancels_before_spawning() {
        let dir = tempfile::tempdir().unwrap();
        let runner = OsExec::new(dir.path().to_path_buf());
        let cancel = aix_core::cancel::CancelToken::new();
        cancel.cancel();

        let result = exec(
            &runner,
            ExecRequest {
                command: "echo hi".to_string(),
                cwd: None,
                timeout_secs: 30,
                cancel,
                ..ExecRequest::default()
            },
        )
        .await;

        assert!(matches!(result, Err(PrimitiveError::Cancelled)));
    }

    #[tokio::test]
    async fn feeds_standard_input() {
        let dir = tempfile::tempdir().unwrap();
        let runner = OsExec::new(dir.path().to_path_buf());
        let command = if cfg!(windows) { "findstr ." } else { "cat" };
        let output = exec(
            &runner,
            ExecRequest {
                command: command.to_string(),
                cwd: None,
                timeout_secs: 30,
                stdin: Some(b"hello from stdin\n".to_vec()),
                ..ExecRequest::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(output.exit_code, Some(0));
        assert!(output.stdout.contains("hello from stdin"));
    }
}
