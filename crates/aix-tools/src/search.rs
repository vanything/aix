use std::path::{Path, PathBuf};

use aix_core::primitive::{Kernel, resolve_within};
use aix_core::tool::{ToolContext, ToolError};

pub const MAX_RESULTS: usize = 1000;

pub fn authorize_root(
    kernel: &Kernel,
    ctx: &ToolContext,
    path: &str,
) -> Result<PathBuf, ToolError> {
    let resolved = resolve_within(&ctx.cwd, Path::new(path)).ok_or_else(|| {
        ToolError::Failed(format!(
            "path escapes workspace: {}",
            Path::new(path).display()
        ))
    })?;
    let canonical_root = std::fs::canonicalize(&ctx.cwd).unwrap_or_else(|_| ctx.cwd.clone());
    let canonical = std::fs::canonicalize(&resolved)
        .map_err(|error| ToolError::Failed(format!("cannot access path: {error}")))?;
    if !canonical.starts_with(&canonical_root) {
        return Err(ToolError::Failed(format!(
            "path escapes workspace: {}",
            resolved.display()
        )));
    }
    kernel.authorize_read(resolved.clone())?;
    Ok(canonical)
}
