use std::path::PathBuf;

use directories::BaseDirs;

pub fn global_config_path() -> Option<PathBuf> {
    BaseDirs::new().map(|dirs| dirs.home_dir().join(".aix").join("config.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_config_path_is_under_home() {
        let path = global_config_path().expect("home directory");
        assert!(path.ends_with(".aix/config.toml"));
    }
}
