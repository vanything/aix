use std::path::PathBuf;

use serde::Serialize;

use super::capability::Capability;
use crate::cancel::CancelToken;

#[derive(Debug, Clone)]
pub struct ReadRequest {
    pub path: PathBuf,
    pub offset: usize,
    pub limit: Option<usize>,
    pub column: usize,
}

#[derive(Debug, Clone)]
pub struct WriteRequest {
    pub path: PathBuf,
    pub content: Vec<u8>,
    pub append: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ExecRequest {
    pub command: String,
    pub cwd: Option<PathBuf>,
    pub timeout_secs: u64,
    pub cancel: CancelToken,
}

#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum PrimitiveRequest {
    Read(ReadRequest),
    Write(WriteRequest),
    Execute(ExecRequest),
}

impl PrimitiveRequest {
    pub fn capability(&self) -> Capability {
        match self {
            PrimitiveRequest::Read(_) => Capability::Read,
            PrimitiveRequest::Write(_) => Capability::Write,
            PrimitiveRequest::Execute(_) => Capability::Execute,
        }
    }

    pub fn resource(&self) -> Resource {
        match self {
            PrimitiveRequest::Read(request) => Resource::Path(request.path.clone()),
            PrimitiveRequest::Write(request) => Resource::Path(request.path.clone()),
            PrimitiveRequest::Execute(request) => Resource::Command {
                command: request.command.clone(),
                cwd: request.cwd.clone(),
            },
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub enum Resource {
    Path(PathBuf),
    Command {
        command: String,
        cwd: Option<PathBuf>,
    },
}
