use std::sync::Arc;

use serde::Deserialize;

use aix_core::primitive::Kernel;
use aix_core::tool::ToolRegistry;

use crate::atom::{ExecTool, ReadTool, WriteTool};
use crate::composite::{ApplyPatchTool, EditTool, GlobTool, GrepTool, ListTool};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolProfile {
    Minimal,
    #[default]
    Standard,
}

#[derive(Debug, Clone, Default, serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ToolsOptions {
    pub profile: ToolProfile,
}

pub fn build_registry(profile: ToolProfile, kernel: Arc<Kernel>) -> ToolRegistry {
    let mut registry = ToolRegistry::new();
    registry.register(Arc::new(ReadTool::new(kernel.clone())));
    registry.register(Arc::new(WriteTool::new(kernel.clone())));
    registry.register(Arc::new(ExecTool::new(kernel.clone())));
    if profile == ToolProfile::Standard {
        registry.register(Arc::new(EditTool::new(kernel.clone())));
        registry.register(Arc::new(ApplyPatchTool::new(kernel.clone())));
        registry.register(Arc::new(ListTool::new(kernel.clone())));
        registry.register(Arc::new(GlobTool::new(kernel.clone())));
        registry.register(Arc::new(GrepTool::new(kernel)));
    }
    registry
}
