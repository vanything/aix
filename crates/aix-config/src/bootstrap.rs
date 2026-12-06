use std::path::{Path, PathBuf};

use crate::error::ConfigError;
use crate::model::AppConfig;
use crate::save::save_providers_to;
use aix_provider::ProviderOptions;

pub fn ensure_defaults(mut config: AppConfig) -> Result<(AppConfig, Option<PathBuf>), ConfigError> {
    config.normalize();
    if !config.providers.is_empty() {
        return Ok((config, None));
    }

    let path = crate::paths::global_config_path()
        .ok_or_else(|| ConfigError::Parse("cannot determine home directory".to_string()))?;
    let (config, written) = ensure_defaults_at(config, &path)?;
    Ok((config, written.then_some(path)))
}

pub fn ensure_defaults_at(
    mut config: AppConfig,
    path: &Path,
) -> Result<(AppConfig, bool), ConfigError> {
    config.normalize();
    if !config.providers.is_empty() {
        return Ok((config, false));
    }

    config
        .providers
        .insert("default".to_string(), ProviderOptions::default());
    config.default_provider = Some("default".to_string());
    save_providers_to(path, &config.providers, config.default_provider.as_deref())?;
    Ok((config, true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_default_provider_when_missing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let (config, written) = ensure_defaults_at(AppConfig::default(), &path).unwrap();

        assert!(written);
        assert_eq!(config.default_provider.as_deref(), Some("default"));
        let (name, options) = config.active_provider().unwrap();
        assert_eq!(name, "default");
        assert_eq!(options.base_url, "http://127.0.0.1:1970/v1");
        assert_eq!(options.model, "auto");

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("default-provider"));
        assert!(text.contains("[providers.default]"));
        assert!(text.contains("http://127.0.0.1:1970/v1"));
        assert!(text.contains("auto"));
    }

    #[test]
    fn leaves_existing_providers_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "[providers.ollama]\nmodel = \"llama3.1\"\n").unwrap();

        let mut config = AppConfig::default();
        config.providers.insert(
            "ollama".to_string(),
            ProviderOptions {
                base_url: "http://localhost:11434/v1".to_string(),
                api_key: None,
                model: "llama3.1".to_string(),
                ..ProviderOptions::default()
            },
        );

        let (config, written) = ensure_defaults_at(config, &path).unwrap();
        assert!(!written);
        assert_eq!(config.default_provider.as_deref(), Some("ollama"));
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "[providers.ollama]\nmodel = \"llama3.1\"\n"
        );
    }
}
