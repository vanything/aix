#![forbid(unsafe_code)]
//! Model-facing tools built on the aix primitive kernel.

pub mod atom;
pub mod composite;
pub mod registry;
pub mod search;

pub use registry::{ToolProfile, ToolsOptions, build_registry};

#[cfg(test)]
pub(crate) mod test_support {
    use std::path::Path;
    use std::sync::Arc;

    use aix_core::policy::{AllowAll, WorkspacePolicy};
    use aix_core::primitive::Kernel;
    use aix_primitives::{OsExec, OsRead, OsWrite};

    pub fn kernel(root: &Path) -> Arc<Kernel> {
        Arc::new(Kernel::new(
            Arc::new(OsRead::new(root.to_path_buf())),
            Arc::new(OsWrite::new(root.to_path_buf())),
            Arc::new(OsExec::new(root.to_path_buf())),
            Arc::new(AllowAll),
        ))
    }

    pub fn workspace_kernel(root: &Path) -> Arc<Kernel> {
        Arc::new(Kernel::new(
            Arc::new(OsRead::new(root.to_path_buf())),
            Arc::new(OsWrite::new(root.to_path_buf())),
            Arc::new(OsExec::new(root.to_path_buf())),
            Arc::new(WorkspacePolicy::new(root.to_path_buf(), true)),
        ))
    }
}
