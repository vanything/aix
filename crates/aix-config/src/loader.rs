use std::path::Path;

use toml::Value;

use crate::error::ConfigError;
use crate::model::AppConfig;

pub fn load(project: Option<&Path>) -> Result<AppConfig, ConfigError> {
    let mut value = Value::try_from(AppConfig::default())
        .map_err(|error| ConfigError::Parse(error.to_string()))?;

    if let Some(path) = crate::paths::global_config_path() {
        if path.exists() {
            merge(&mut value, read_value(&path)?);
        }
    }

    if let Some(path) = project {
        if path.exists() {
            merge(&mut value, read_value(path)?);
        }
    }

    if let Ok(path) = std::env::var("AIX_CONFIG") {
        let path = Path::new(&path);
        if path.exists() {
            merge(&mut value, read_value(path)?);
        }
    }

    let config: AppConfig = value
        .try_into()
        .map_err(|error| ConfigError::Parse(format!("{error}")))?;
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
