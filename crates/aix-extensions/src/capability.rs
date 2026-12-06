use serde::Serialize;

use crate::net::{NetRequest, NetResponse};
use crate::ui::{UiOutput, UiRequest};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum ExtensionCapability {
    Net,
    Ui,
    Credential,
    Agent,
    Service,
}

#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub enum ExtensionResource {
    Endpoint { method: String, url: String },
    Surface { action: String },
    Credential { name: String },
    Agent { role: String },
    Service { name: String, operation: String },
}

#[derive(Debug, Clone)]
pub struct ExtensionRequest {
    pub capability: ExtensionCapability,
    pub resource: ExtensionResource,
    pub session: Option<String>,
}

#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum ExtensionCall {
    Net(NetRequest),
    Ui(UiRequest),
}

impl ExtensionCall {
    pub fn capability(&self) -> ExtensionCapability {
        match self {
            ExtensionCall::Net(_) => ExtensionCapability::Net,
            ExtensionCall::Ui(_) => ExtensionCapability::Ui,
        }
    }

    pub fn resource(&self) -> ExtensionResource {
        match self {
            ExtensionCall::Net(request) => ExtensionResource::Endpoint {
                method: request.method.clone(),
                url: request.url.clone(),
            },
            ExtensionCall::Ui(request) => ExtensionResource::Surface {
                action: request.action.clone(),
            },
        }
    }
}

#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum ExtensionOutput {
    Net(NetResponse),
    Ui(UiOutput),
}
