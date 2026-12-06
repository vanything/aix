use std::collections::BTreeMap;

use aix_core::agent::AgentOptions;
use aix_core::context::ContextOptions;
use aix_extensions::ExtensionsOptions;
use aix_logging::LoggingOptions;
use aix_provider::ProviderOptions;
use aix_sandbox::SandboxOptions;
use aix_session::SessionOptions;
use aix_tools::ToolsOptions;

use crate::error::ConfigError;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct PermissionsOptions {
    pub allow_exec: bool,
    pub allowed_commands: Vec<String>,
}

impl Default for PermissionsOptions {
    fn default() -> Self {
        Self {
            allow_exec: true,
            allowed_commands: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct AppConfig {
    #[serde(alias = "default_provider", skip_serializing_if = "Option::is_none")]
    pub default_provider: Option<String>,
    #[serde(default)]
    pub providers: BTreeMap<String, ProviderOptions>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<ProviderOptions>,
    pub tools: ToolsOptions,
    pub agent: AgentOptions,
    pub permissions: PermissionsOptions,
    pub extensions: ExtensionsOptions,
    pub sandbox: SandboxOptions,
    pub context: ContextOptions,
    pub session: SessionOptions,
    pub logging: LoggingOptions,
}

impl AppConfig {
    pub fn normalize(&mut self) {
        if let Some(legacy) = self.provider.take() {
            self.providers
                .entry("default".to_string())
                .or_insert(legacy);
        }
        if self.default_provider.is_none() {
            if self.providers.len() == 1 {
                self.default_provider = self.providers.keys().next().cloned();
            } else if self.providers.contains_key("default") {
                self.default_provider = Some("default".to_string());
            }
        }
    }

    pub fn active_provider(&self) -> Result<(String, ProviderOptions), ConfigError> {
        let name = match (&self.default_provider, self.providers.len()) {
            (Some(name), _) => name.clone(),
            (None, 0) => {
                return Err(ConfigError::Parse(
                    "no providers configured; add a [providers.<name>] section".to_string(),
                ));
            }
            (None, 1) => self
                .providers
                .keys()
                .next()
                .cloned()
                .ok_or_else(|| ConfigError::Parse("no providers configured".to_string()))?,
            (None, _) => {
                return Err(ConfigError::Parse(
                    "multiple providers configured but default-provider is not set".to_string(),
                ));
            }
        };
        let options = self.providers.get(&name).cloned().ok_or_else(|| {
            ConfigError::Parse(format!("default provider `{name}` is not configured"))
        })?;
        Ok((name, options))
    }
}
