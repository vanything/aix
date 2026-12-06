use aix_logging::LoggingOptions;
use aix_provider::ProviderOptions;
use aix_session::SessionOptions;
use aix_tools::ToolsOptions;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, Default)]
#[serde(deny_unknown_fields, default)]
pub struct AppConfig {
    pub provider: ProviderOptions,
    pub tools: ToolsOptions,
    pub session: SessionOptions,
    pub logging: LoggingOptions,
}
