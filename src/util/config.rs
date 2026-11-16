use std::path::PathBuf;

use crate::util::env::env_var;

pub fn path(config: Option<&str>) -> PathBuf {
    config.map(PathBuf::from).unwrap_or_else(default_path)
}

pub fn default_path() -> PathBuf {
    let base = env_var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| env_var("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from(".config"));

    base.join("gareth").join("config.json")
}
