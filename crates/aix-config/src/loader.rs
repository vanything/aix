use std::path::Path;

use toml::Value;

use crate::error::ConfigError;
use crate::model::AppConfig;

pub fn load(project: Option<&Path>) -> Result<AppConfig, ConfigError> {
    let mut value = Value::try_from(AppConfig::default())
        .map_err(|error| ConfigError::Parse(error.to_string()))?;

    if let Some(path) = crate::paths::global_config_path()
        && path.exists()
    {
        merge(&mut value, read_value(&path)?);
    }

    if let Some(path) = project
        && path.exists()
    {
        merge(&mut value, read_value(path)?);
    }

    if let Ok(path) = std::env::var("AIX_CONFIG") {
        let path = Path::new(&path);
        if path.exists() {
            merge(&mut value, read_value(path)?);
        }
    }

    let mut config: AppConfig = value
        .try_into()
        .map_err(|error| ConfigError::Parse(format!("{error}")))?;
    config.normalize();
    Ok(config)
}

fn read_value(path: &Path) -> Result<Value, ConfigError> {
    let text = std::fs::read_to_string(path)?;
    toml::from_str(&text).map_err(|error| ConfigError::Parse(error.to_string()))
}

fn merge(base: &mut Value, overlay: Value) {
    match (base, overlay) {
        (Value::Table(base), Value::Table(overlay)) => {
            for (key, value) in overlay {
                match base.get_mut(&key) {
                    Some(existing) => merge(existing, value),
                    None => {
                        base.insert(key, value);
                    }
                }
            }
        }
        (base, overlay) => *base = overlay,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_named_providers_without_dropping_fields() {
        let mut base = Value::try_from(AppConfig::default()).unwrap();
        let overlay: Value = toml::from_str("[providers.ollama]\nmodel = \"custom\"\n").unwrap();
        merge(&mut base, overlay);

        let mut config: AppConfig = base.try_into().unwrap();
        config.normalize();
        assert_eq!(config.providers["ollama"].model, "custom");
        assert_eq!(
            config.providers["ollama"].base_url,
            aix_provider::ProviderOptions::default().base_url
        );
        assert_eq!(config.default_provider.as_deref(), Some("ollama"));
    }

    #[test]
    fn migrates_legacy_provider_section() {
        let config: AppConfig = toml::from_str("[provider]\nmodel = \"legacy\"\n").unwrap();
        let mut config = config;
        config.normalize();
        assert_eq!(config.providers["default"].model, "legacy");
        assert_eq!(config.default_provider.as_deref(), Some("default"));
    }

    #[test]
    fn reads_kebab_case_keys() {
        let mut config: AppConfig =
            toml::from_str("default-provider = \"a\"\n[providers.a]\nmodel = \"m\"\n").unwrap();
        config.normalize();
        assert_eq!(config.default_provider.as_deref(), Some("a"));
        assert_eq!(config.providers["a"].model, "m");
    }

    #[test]
    fn reads_snake_case_aliases() {
        let mut config: AppConfig = toml::from_str(
            "default_provider = \"a\"\n[providers.a]\nbase_url = \"http://x\"\nmodel = \"m\"\n",
        )
        .unwrap();
        config.normalize();
        assert_eq!(config.default_provider.as_deref(), Some("a"));
        assert_eq!(config.providers["a"].base_url, "http://x");
    }

    #[test]
    fn requires_an_explicit_provider() {
        let mut config = AppConfig::default();
        config.normalize();
        assert!(config.providers.is_empty());
        assert!(config.active_provider().is_err());
    }

    #[test]
    fn provider_field_defaults_point_to_local_gateway() {
        let mut config: AppConfig = toml::from_str("[providers.local]\n").unwrap();
        config.normalize();
        let (_, options) = config.active_provider().unwrap();
        assert_eq!(options.base_url, "http://127.0.0.1:1970/v1");
        assert_eq!(options.model, "auto");
        assert!(options.api_key.is_none());
    }

    #[test]
    fn parses_permissions_and_extension_options() {
        let config: AppConfig = toml::from_str(
            "[permissions]\nallow-exec = false\nallowed-commands = [\"cargo\", \"git\"]\n\n[extensions.net]\nenabled = true\nallowed-hosts = [\"example.com\", \"*.internal.test\"]\n\n[extensions.ui]\nenabled = false\n",
        )
        .unwrap();

        assert!(!config.permissions.allow_exec);
        assert_eq!(config.permissions.allowed_commands, vec!["cargo", "git"]);
        assert!(config.extensions.net.enabled);
        assert_eq!(
            config.extensions.net.allowed_hosts,
            vec!["example.com", "*.internal.test"]
        );
        assert!(!config.extensions.ui.enabled);
    }

    #[test]
    fn parses_context_options() {
        let config: AppConfig = toml::from_str("[context]\nmax-tokens = 500\n").unwrap();
        assert_eq!(config.context.max_tokens, 500);
        assert_eq!(config.context.budget().max_tokens, 500);
    }

    #[test]
    fn parses_agent_options() {
        let config: AppConfig = toml::from_str("[agent]\nmax-steps = 128\n").unwrap();
        assert_eq!(config.agent.max_steps, 128);
        assert_eq!(AppConfig::default().agent.max_steps, 64);
    }

    #[test]
    fn parses_storage_options() {
        let config: AppConfig = toml::from_str("[storage]\npath = \"D:/data/aix.db\"\n").unwrap();
        assert_eq!(
            config.storage.path.as_deref(),
            Some(Path::new("D:/data/aix.db"))
        );
    }

    #[test]
    fn rejects_the_removed_session_directory_key() {
        let result: Result<AppConfig, _> = toml::from_str("[session]\ndir = \".aix/sessions\"\n");
        assert!(result.is_err());
    }

    #[test]
    fn rejects_unknown_fields() {
        let result: Result<AppConfig, _> = toml::from_str("[provider]\nunknown = 1\n");
        assert!(result.is_err());
    }
}
