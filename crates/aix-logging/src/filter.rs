use tracing_subscriber::EnvFilter;

pub fn build_filter(level: &str) -> EnvFilter {
    if let Ok(filter) = std::env::var("AIX_LOG") {
        return EnvFilter::new(filter);
    }
    EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(level))
}
