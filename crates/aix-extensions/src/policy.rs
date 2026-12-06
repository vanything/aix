use std::collections::HashSet;

use aix_core::policy::PermissionDecision;

use crate::capability::{ExtensionCapability, ExtensionRequest, ExtensionResource};
use crate::options::ExtensionsOptions;

pub trait ExtensionPolicy: Send + Sync {
    fn check(&self, request: &ExtensionRequest) -> PermissionDecision;
}

#[derive(Debug, Clone)]
pub struct DefaultExtensionPolicy {
    allow_net: bool,
    allowed_hosts: HashSet<String>,
    allow_ui: bool,
}

impl DefaultExtensionPolicy {
    pub fn new(options: &ExtensionsOptions) -> Self {
        Self {
            allow_net: options.net.enabled,
            allowed_hosts: options.net.allowed_hosts.iter().cloned().collect(),
            allow_ui: options.ui.enabled,
        }
    }

    fn host_allowed(&self, host: &str) -> bool {
        self.allowed_hosts.iter().any(|pattern| {
            pattern == "*"
                || pattern == host
                || pattern
                    .strip_prefix("*.")
                    .is_some_and(|suffix| host == suffix || host.ends_with(&format!(".{suffix}")))
        })
    }
}

impl ExtensionPolicy for DefaultExtensionPolicy {
    fn check(&self, request: &ExtensionRequest) -> PermissionDecision {
        match (request.capability, &request.resource) {
            (ExtensionCapability::Net, ExtensionResource::Endpoint { url, .. }) => {
                if !self.allow_net {
                    return PermissionDecision::Deny {
                        reason: "network capability is disabled".to_string(),
                    };
                }
                if self.allowed_hosts.is_empty() {
                    return PermissionDecision::Allow;
                }
                let Some(host) = url::Url::parse(url)
                    .ok()
                    .and_then(|parsed| parsed.host_str().map(str::to_string))
                else {
                    return PermissionDecision::Deny {
                        reason: format!("invalid network URL: {url}"),
                    };
                };
                if self.host_allowed(&host) {
                    PermissionDecision::Allow
                } else {
                    PermissionDecision::Deny {
                        reason: format!("host `{host}` is not allowed"),
                    }
                }
            }
            (ExtensionCapability::Ui, ExtensionResource::Surface { .. }) => {
                if self.allow_ui {
                    PermissionDecision::Allow
                } else {
                    PermissionDecision::Deny {
                        reason: "ui capability is disabled".to_string(),
                    }
                }
            }
            _ => PermissionDecision::Deny {
                reason: "extension capability is not granted".to_string(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(capability: ExtensionCapability, resource: ExtensionResource) -> ExtensionRequest {
        ExtensionRequest {
            capability,
            resource,
            session: None,
        }
    }

    #[test]
    fn allows_only_allowlisted_hosts() {
        let options = ExtensionsOptions {
            net: crate::options::NetOptions {
                enabled: true,
                allowed_hosts: vec!["example.com".to_string(), "*.internal.test".to_string()],
            },
            ..ExtensionsOptions::default()
        };
        let policy = DefaultExtensionPolicy::new(&options);
        let allowed = |url: &str| {
            matches!(
                policy.check(&request(
                    ExtensionCapability::Net,
                    ExtensionResource::Endpoint {
                        method: "GET".to_string(),
                        url: url.to_string(),
                    }
                )),
                PermissionDecision::Allow
            )
        };

        assert!(allowed("https://example.com/v1"));
        assert!(allowed("https://api.internal.test/v1"));
        assert!(allowed("https://internal.test/v1"));
        assert!(!allowed("https://evil.example/v1"));
    }

    #[test]
    fn denies_net_and_ui_by_default() {
        let policy = DefaultExtensionPolicy::new(&ExtensionsOptions::default());
        assert!(matches!(
            policy.check(&request(
                ExtensionCapability::Net,
                ExtensionResource::Endpoint {
                    method: "GET".to_string(),
                    url: "https://example.com".to_string(),
                }
            )),
            PermissionDecision::Deny { .. }
        ));
        assert!(matches!(
            policy.check(&request(
                ExtensionCapability::Ui,
                ExtensionResource::Surface {
                    action: "click".to_string(),
                }
            )),
            PermissionDecision::Deny { .. }
        ));
    }
}
