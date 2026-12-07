use std::sync::Arc;

use schemars::JsonSchema;
use serde::de::DeserializeOwned;

use aix_core::primitive::{Action, Kernel};
use aix_core::tool::{Command, CommandTool, Render, Tool};

pub mod exec;
pub mod read;
pub mod write;

pub type Entry = (Action, Arc<dyn Tool>);

pub fn entry<A>(command: Command<A>, kernel: &Arc<Kernel>, render: Render) -> Entry
where
    A: DeserializeOwned + JsonSchema + Send + Sync + 'static,
{
    let action = command.action;
    (
        action,
        Arc::new(CommandTool::new(command, kernel.clone(), render)),
    )
}
