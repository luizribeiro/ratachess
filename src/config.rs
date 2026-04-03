use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BoardRenderer {
    #[default]
    Auto,
    Unicode,
    Image,
}

impl fmt::Display for BoardRenderer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BoardRenderer::Auto => write!(f, "auto"),
            BoardRenderer::Unicode => write!(f, "unicode"),
            BoardRenderer::Image => write!(f, "image"),
        }
    }
}

impl BoardRenderer {
    pub fn from_input(input: &str) -> Option<BoardRenderer> {
        match input.trim().to_lowercase().as_str() {
            "auto" | "a" => Some(BoardRenderer::Auto),
            "unicode" | "u" => Some(BoardRenderer::Unicode),
            "image" | "i" => Some(BoardRenderer::Image),
            _ => None,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct Config {
    pub chesscom_username: Option<String>,
    pub lichess_username: Option<String>,
    #[serde(default)]
    pub board_renderer: BoardRenderer,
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
            board_renderer: BoardRenderer::Unicode,
        };
        save_to(&config, &dir).unwrap();

        let loaded = load_from(&dir.join("config.toml")).unwrap();
        assert_eq!(loaded.chesscom_username.as_deref(), Some("alice"));
        assert_eq!(loaded.lichess_username.as_deref(), Some("bob"));
        assert_eq!(loaded.board_renderer, BoardRenderer::Unicode);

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

    #[test]
    fn board_renderer_display() {
        assert_eq!(BoardRenderer::Auto.to_string(), "auto");
        assert_eq!(BoardRenderer::Unicode.to_string(), "unicode");
        assert_eq!(BoardRenderer::Image.to_string(), "image");
    }

    #[test]
    fn board_renderer_from_input_valid() {
        assert_eq!(BoardRenderer::from_input("auto"), Some(BoardRenderer::Auto));
        assert_eq!(BoardRenderer::from_input("a"), Some(BoardRenderer::Auto));
        assert_eq!(
            BoardRenderer::from_input("unicode"),
            Some(BoardRenderer::Unicode)
        );
        assert_eq!(BoardRenderer::from_input("u"), Some(BoardRenderer::Unicode));
        assert_eq!(
            BoardRenderer::from_input("image"),
            Some(BoardRenderer::Image)
        );
        assert_eq!(BoardRenderer::from_input("i"), Some(BoardRenderer::Image));
        assert_eq!(
            BoardRenderer::from_input("  Auto  "),
            Some(BoardRenderer::Auto)
        );
    }

    #[test]
    fn board_renderer_from_input_invalid() {
        assert_eq!(BoardRenderer::from_input("invalid"), None);
        assert_eq!(BoardRenderer::from_input(""), None);
    }

    #[test]
    fn board_renderer_default_is_auto() {
        assert_eq!(BoardRenderer::default(), BoardRenderer::Auto);
    }

    #[test]
    fn config_without_board_renderer_defaults_to_auto() {
        let toml = r#"
chesscom_username = "alice"
"#;
        let config: Config = toml::from_str(toml).unwrap();
        assert_eq!(config.board_renderer, BoardRenderer::Auto);
    }

    #[test]
    fn config_with_board_renderer_deserializes() {
        let toml = r#"
board_renderer = "unicode"
"#;
        let config: Config = toml::from_str(toml).unwrap();
        assert_eq!(config.board_renderer, BoardRenderer::Unicode);
    }
}
