pub(crate) mod chesscom;
pub(crate) mod lichess;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

pub(super) const USER_AGENT: &str = "ratachess/0.1 (github.com/l0033z)";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Chesscom,
    Lichess,
}

impl Provider {
    pub const ALL: &'static [Provider] = &[Provider::Chesscom, Provider::Lichess];

    pub fn url_prefix(&self) -> &'static str {
        match self {
            Self::Chesscom => "https://www.chess.com/",
            Self::Lichess => "https://lichess.org/",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Chesscom => "Chess.com",
            Self::Lichess => "Lichess",
        }
    }

    pub fn fetch_games(&self, username: &str, conn: &Connection) -> Result<usize, String> {
        match self {
            Self::Chesscom => chesscom::fetch_games(username, conn),
            Self::Lichess => lichess::fetch_games(username, conn),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_url_prefix_matches_known_hosts() {
        assert_eq!(Provider::Chesscom.url_prefix(), "https://www.chess.com/");
        assert_eq!(Provider::Lichess.url_prefix(), "https://lichess.org/");
    }

    #[test]
    fn provider_label_returns_brand_name() {
        assert_eq!(Provider::Chesscom.label(), "Chess.com");
        assert_eq!(Provider::Lichess.label(), "Lichess");
    }

    #[test]
    fn provider_all_lists_every_variant() {
        assert_eq!(Provider::ALL.len(), 2);
        assert!(Provider::ALL.contains(&Provider::Chesscom));
        assert!(Provider::ALL.contains(&Provider::Lichess));
    }
}
