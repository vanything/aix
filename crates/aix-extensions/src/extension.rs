use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;

use crate::capability::{ExtensionCall, ExtensionCapability, ExtensionOutput};
use crate::error::ExtensionError;

#[async_trait]
pub trait Extension: Send + Sync {
    fn capability(&self) -> ExtensionCapability;
    async fn invoke(&self, call: ExtensionCall) -> Result<ExtensionOutput, ExtensionError>;
}

#[derive(Default)]
pub struct ExtensionRegistry {
    extensions: HashMap<ExtensionCapability, Arc<dyn Extension>>,
}

impl ExtensionRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, extension: Arc<dyn Extension>) {
        self.extensions.insert(extension.capability(), extension);
    }

    pub fn get(&self, capability: ExtensionCapability) -> Option<&Arc<dyn Extension>> {
        self.extensions.get(&capability)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&ExtensionCapability, &Arc<dyn Extension>)> {
        self.extensions.iter()
    }

    pub fn len(&self) -> usize {
        self.extensions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.extensions.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::ui::NoopUi;

    #[test]
    fn registers_and_finds_extensions() {
        let mut registry = ExtensionRegistry::new();
        registry.register(Arc::new(NoopUi));
        assert_eq!(registry.len(), 1);
        assert!(!registry.is_empty());
        assert!(registry.get(ExtensionCapability::Ui).is_some());
        assert!(registry.get(ExtensionCapability::Net).is_none());
    }
}
