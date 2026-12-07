#![forbid(unsafe_code)]
//! Model-facing commands projected onto the aix capability kernel.

pub mod command;
pub mod registry;
pub mod render;

pub use registry::{ToolProfile, ToolsOptions, build_registry};

#[cfg(test)]
pub(crate) mod test_support {
    use std::path::Path;
    use std::sync::Arc;

    use aix_core::policy::{AllowAll, WorkspacePolicy};
    use aix_core::primitive::{Kernel, Primitive, ReadRouter};
    use aix_primitives::{FsSearch, OsExec, OsRead, OsWrite};

    pub fn kernel(root: &Path) -> Arc<Kernel> {
        Arc::new(Kernel::new(
            reader(root),
            Arc::new(OsWrite::new(root.to_path_buf())),
            Arc::new(OsExec::new(root.to_path_buf())),
            Arc::new(AllowAll),
        ))
    }

    pub fn workspace_kernel(root: &Path) -> Arc<Kernel> {
        Arc::new(Kernel::new(
            reader(root),
            Arc::new(OsWrite::new(root.to_path_buf())),
            Arc::new(OsExec::new(root.to_path_buf())),
            Arc::new(WorkspacePolicy::new(root.to_path_buf(), true)),
        ))
    }

    fn reader(root: &Path) -> Arc<dyn Primitive> {
        Arc::new(
            ReadRouter::new(Arc::new(OsRead::new(root.to_path_buf())))
                .with_engine(Arc::new(FsSearch::new(root.to_path_buf()))),
        )
    }
}
