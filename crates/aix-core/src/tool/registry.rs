use std::collections::BTreeMap;
use std::sync::Arc;

use super::port::Tool;

#[derive(Clone, Default)]
pub struct ToolRegistry {
    tools: BTreeMap<String, Arc<dyn Tool>>,
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, tool: Arc<dyn Tool>) {
        self.tools.insert(tool.name().to_string(), tool);
    }

    pub fn get(&self, name: &str) -> Option<&Arc<dyn Tool>> {
        self.tools.get(name)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &Arc<dyn Tool>)> {
        self.tools.iter()
    }

    pub fn len(&self) -> usize {
        self.tools.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use async_trait::async_trait;
    use serde_json::{Value, json};

    use crate::error::ToolError;
    use crate::tool::{ToolContext, ToolOutput};

    struct Dummy {
        parameters: Value,
    }

    #[async_trait]
    impl Tool for Dummy {
        fn name(&self) -> &'static str {
            "dummy"
        }

        fn description(&self) -> &'static str {
            "A dummy tool."
        }

        fn parameters(&self) -> &Value {
            &self.parameters
        }

        async fn invoke(&self, _ctx: &ToolContext, _args: Value) -> Result<ToolOutput, ToolError> {
            Ok(ToolOutput::ok("ok"))
        }
    }

    #[test]
    fn registers_and_finds_tools() {
        let mut registry = ToolRegistry::new();
        registry.register(Arc::new(Dummy {
            parameters: json!({"type": "object"}),
        }));
        assert_eq!(registry.len(), 1);
        assert!(!registry.is_empty());
        assert!(registry.get("dummy").is_some());
        assert!(registry.get("missing").is_none());
    }
}
