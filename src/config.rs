use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct Config {
    pub chesscom_username: Option<String>,
    pub lichess_username: Option<String>,
}

pub fn config_dir() -> PathBuf {
    dirs::config_dir()
        .expect("could not determine config directory")
        .join("ratachess")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.toml")
}

pub fn db_path() -> PathBuf {
    config_dir().join("ratachess.db")
}

pub fn ensure_config_dir() {
    std::fs::create_dir_all(config_dir()).expect("failed to create config directory");
}

pub fn load() -> Result<Config, String> {
    load_from(&config_path())
}

pub fn save(config: &Config) -> Result<(), String> {
    save_to(config, &config_dir())
}

fn load_from(path: &Path) -> Result<Config, String> {
    let contents = std::fs::read_to_string(path)
        .map_err(|e| format!("Could not read config at {}: {e}", path.display()))?;
    toml::from_str(&contents).map_err(|e| format!("Invalid config: {e}"))
}

fn save_to(config: &Config, dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Failed to create config dir: {e}"))?;
    let contents =
        toml::to_string(config).map_err(|e| format!("Failed to serialize config: {e}"))?;
    let path = dir.join("config.toml");
    std::fs::write(&path, contents).map_err(|e| format!("Failed to write config: {e}"))
}

pub fn resolve_input(input: &str, current: Option<&str>) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        current.map(String::from)
    } else {
        Some(trimmed.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_then_load_round_trip() {
        let dir = std::env::temp_dir().join("ratachess_test_round_trip");
        let _ = std::fs::remove_dir_all(&dir);

        let config = Config {
            chesscom_username: Some("alice".into()),
            lichess_username: Some("bob".into()),
        };
        save_to(&config, &dir).unwrap();

        let loaded = load_from(&dir.join("config.toml")).unwrap();
        assert_eq!(loaded.chesscom_username.as_deref(), Some("alice"));
        assert_eq!(loaded.lichess_username.as_deref(), Some("bob"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_missing_file_returns_error() {
        let path = std::env::temp_dir().join("ratachess_test_missing/config.toml");
        let result = load_from(&path);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Could not read config"));
    }

    #[test]
    fn resolve_empty_input_keeps_existing() {
        assert_eq!(resolve_input("", Some("alice")), Some("alice".to_string()));
        assert_eq!(
            resolve_input("  \n", Some("alice")),
            Some("alice".to_string())
        );
    }

    #[test]
    fn resolve_empty_input_no_existing_returns_none() {
        assert_eq!(resolve_input("", None), None);
    }

    #[test]
    fn resolve_new_input_replaces_existing() {
        assert_eq!(resolve_input("bob", Some("alice")), Some("bob".to_string()));
    }

    #[test]
    fn resolve_new_input_sets_when_no_existing() {
        assert_eq!(resolve_input("bob", None), Some("bob".to_string()));
    }
}
