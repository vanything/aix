use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use aix_provider::ProviderOptions;
use toml::Value;

use crate::error::ConfigError;
use crate::model::AppConfig;

pub fn save_global_providers(config: &AppConfig) -> Result<PathBuf, ConfigError> {
    let path = crate::paths::global_config_path()
        .ok_or_else(|| ConfigError::Parse("cannot determine home directory".to_string()))?;
    save_providers_to(&path, &config.providers, config.default_provider.as_deref())?;
    Ok(path)
}

pub fn save_providers_to(
    path: &Path,
    providers: &BTreeMap<String, ProviderOptions>,
    default_provider: Option<&str>,
) -> Result<(), ConfigError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let mut root = if path.exists() {
        let text = std::fs::read_to_string(path)?;
        if text.trim().is_empty() {
            Value::Table(Default::default())
        } else {
            toml::from_str(&text).map_err(|error| ConfigError::Parse(error.to_string()))?
        }
    } else {
        Value::Table(Default::default())
    };

    let root_table = root
        .as_table_mut()
        .ok_or_else(|| ConfigError::Parse("config root is not a table".to_string()))?;
    root_table.remove("provider");
    root_table.remove("default_provider");
    root_table.remove("default-provider");
    if let Some(name) = default_provider {
        root_table.insert(
            "default-provider".to_string(),
            Value::String(name.to_string()),
        );
    }

    let mut provider_tables = toml::map::Map::new();
    for (name, provider) in providers {
        let value =
            Value::try_from(provider).map_err(|error| ConfigError::Parse(error.to_string()))?;
        provider_tables.insert(name.clone(), value);
    }
    root_table.insert("providers".to_string(), Value::Table(provider_tables));

    let text =
        toml::to_string_pretty(&root).map_err(|error| ConfigError::Parse(error.to_string()))?;
    std::fs::write(path, text)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn provider(model: &str, api_key: Option<&str>) -> ProviderOptions {
        ProviderOptions {
            base_url: "http://localhost:11434/v1".to_string(),
            api_key: api_key.map(str::to_string),
            model: model.to_string(),
            ..ProviderOptions::default()
        }
    }

    #[test]
    fn creates_named_providers_section() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let mut providers = BTreeMap::new();
        providers.insert(
            "ollama".to_string(),
            provider("llama3.1", Some("env:OLLAMA")),
        );
        save_providers_to(&path, &providers, Some("ollama")).unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        let value: Value = toml::from_str(&text).unwrap();
        assert_eq!(value["default-provider"].as_str(), Some("ollama"));
        assert_eq!(
            value["providers"]["ollama"]["model"].as_str(),
            Some("llama3.1")
        );
        assert_eq!(
            value["providers"]["ollama"]["base-url"].as_str(),
            Some("http://localhost:11434/v1")
        );
        assert_eq!(
            value["providers"]["ollama"]["api-key"].as_str(),
            Some("env:OLLAMA")
        );
    }

    #[test]
    fn preserves_other_sections_and_migrates_legacy_provider() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(
            &path,
            "[provider]\nmodel = \"old\"\napi_key = \"secret\"\n\n[logging]\nlevel = \"debug\"\n",
        )
        .unwrap();

        let mut providers = BTreeMap::new();
        providers.insert("ollama".to_string(), provider("new", None));
        save_providers_to(&path, &providers, Some("ollama")).unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        let value: Value = toml::from_str(&text).unwrap();
        assert!(value.get("provider").is_none());
        assert_eq!(value["providers"]["ollama"]["model"].as_str(), Some("new"));
        assert!(value["providers"]["ollama"].get("api-key").is_none());
        assert_eq!(value["logging"]["level"].as_str(), Some("debug"));
    }
}
