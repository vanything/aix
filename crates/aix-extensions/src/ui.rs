use async_trait::async_trait;

use crate::capability::{ExtensionCall, ExtensionCapability, ExtensionOutput};
use crate::error::ExtensionError;
use crate::extension::Extension;

#[derive(Debug, Clone)]
pub struct UiRequest {
    pub action: String,
    pub payload: serde_json::Value,
}

#[derive(Debug, Clone)]
pub struct UiOutput {
    pub message: String,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct NoopUi;

#[async_trait]
impl Extension for NoopUi {
    fn capability(&self) -> ExtensionCapability {
        ExtensionCapability::Ui
    }

    async fn invoke(&self, call: ExtensionCall) -> Result<ExtensionOutput, ExtensionError> {
        let ExtensionCall::Ui(_request) = call else {
            return Err(ExtensionError::Unsupported(
                "ui extension received a non-ui call".to_string(),
            ));
        };
        Err(ExtensionError::Unsupported(
            "ui capability is not implemented".to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn reports_unsupported() {
        let result = NoopUi
            .invoke(ExtensionCall::Ui(UiRequest {
                action: "click".to_string(),
                payload: serde_json::json!({}),
            }))
            .await;
        assert!(matches!(result, Err(ExtensionError::Unsupported(_))));
    }
}
