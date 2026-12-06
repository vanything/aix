use crate::filter::build_filter;
use crate::format::LogFormat;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct LoggingOptions {
    pub level: String,
    pub format: LogFormat,
    pub ansi: bool,
}

impl Default for LoggingOptions {
    fn default() -> Self {
        Self {
            level: "info".to_string(),
            format: LogFormat::Pretty,
            ansi: true,
        }
    }
}

pub fn init(options: &LoggingOptions) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let filter = build_filter(&options.level);
    let builder = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(options.ansi);
    match options.format {
        LogFormat::Pretty => builder.pretty().try_init()?,
        LogFormat::Compact => builder.compact().try_init()?,
        LogFormat::Json => builder.json().try_init()?,
    }
    Ok(())
}
