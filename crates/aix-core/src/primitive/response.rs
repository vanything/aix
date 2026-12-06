#[derive(Debug, Clone)]
pub struct DirEntry {
    pub name: String,
    pub is_dir: bool,
}

#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum ReadOutput {
    Text { content: String, truncated: bool },
    Directory { entries: Vec<DirEntry> },
}

#[derive(Debug, Clone)]
pub struct WriteOutput {
    pub bytes_written: usize,
}

#[derive(Debug, Clone)]
pub struct ExecOutput {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
    pub stdout_truncated: bool,
    pub stderr_truncated: bool,
}

#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum PrimitiveOutput {
    Read(ReadOutput),
    Write(WriteOutput),
    Execute(ExecOutput),
}
