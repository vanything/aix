use std::path::PathBuf;

use directories::BaseDirs;

pub fn data_dir() -> Option<PathBuf> {
    BaseDirs::new().map(|dirs| dirs.home_dir().join(".aix"))
}

pub fn global_config_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("config.toml"))
}

pub fn database_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("aix.db"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_config_path_is_under_home() {
        let path = global_config_path().expect("home directory");
        assert!(path.ends_with(".aix/config.toml"));
    }

    #[test]
    fn database_path_is_in_the_data_dir() {
        let path = database_path().expect("home directory");
        assert!(path.ends_with(".aix/aix.db"));
        assert_eq!(path.parent(), data_dir().as_deref());
    }
}
