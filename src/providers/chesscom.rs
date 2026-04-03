use chrono::Datelike;
use rusqlite::Connection;
use serde::Deserialize;

use crate::models::{Color, Game, GameResult, ResultDetail, TimeClass};
use crate::{db, opening, pgn};

#[derive(Debug, Deserialize)]
struct ArchiveList {
    archives: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct GamesResponse {
    games: Vec<RawGame>,
}

#[derive(Debug, Clone, Deserialize)]
struct RawGame {
    url: String,
    pgn: Option<String>,
    time_control: Option<String>,
    time_class: Option<String>,
    end_time: Option<i64>,
    white: PlayerInfo,
    black: PlayerInfo,
    #[serde(default)]
    uuid: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct PlayerInfo {
    username: String,
    rating: Option<i32>,
    result: Option<String>,
}

struct ChessComClient {
    client: reqwest::blocking::Client,
}

impl ChessComClient {
    fn new() -> Self {
        let client = reqwest::blocking::Client::builder()
            .user_agent(super::USER_AGENT)
            .build()
            .expect("failed to build HTTP client");
        Self { client }
    }

    fn get_archives(&self, username: &str) -> Result<Vec<String>, String> {
        let url = format!("https://api.chess.com/pub/player/{username}/games/archives");
        let resp = self
            .client
            .get(&url)
            .send()
            .map_err(|e| format!("request failed: {e}"))?;

        if !resp.status().is_success() {
            return Err(format!("HTTP {}: {url}", resp.status()));
        }

        let list: ArchiveList = resp.json().map_err(|e| format!("JSON parse error: {e}"))?;
        Ok(list.archives)
    }

    fn get_monthly_games(&self, archive_url: &str) -> Result<Vec<RawGame>, String> {
        let resp = self
            .client
            .get(archive_url)
            .send()
            .map_err(|e| format!("request failed: {e}"))?;

        if !resp.status().is_success() {
            return Err(format!("HTTP {}: {archive_url}", resp.status()));
        }

        let data: GamesResponse = resp.json().map_err(|e| format!("JSON parse error: {e}"))?;
        Ok(data.games)
    }
}

pub fn fetch_games(username: &str, conn: &Connection) -> Result<usize, String> {
    let client = ChessComClient::new();

    println!("Fetching archives for {username}...");
    let archives = client.get_archives(username)?;
    println!("Found {} monthly archives", archives.len());

    let now = chrono::Utc::now();
    let current_year = now.year();
    let current_month = now.month() as i32;

    let mut total_new = 0;
    for archive_url in &archives {
        let Some((year, month)) = parse_archive_url(archive_url) else {
            eprintln!("Skipping unparseable archive URL: {archive_url}");
            continue;
        };

        let is_current_month = year == current_year && month == current_month;

        if !is_current_month && db::is_month_fetched(conn, year, month).unwrap_or(false) {
            continue;
        }

        print!("  {year}/{month:02}...");
        match client.get_monthly_games(archive_url) {
            Ok(raw_games) => {
                let mut month_new = 0;
                for raw in &raw_games {
                    if let Some(game) = convert_raw_game(raw, username) {
                        db::upsert_game(conn, &game)
                            .map_err(|e| format!("db write failed: {e}"))?;
                        month_new += 1;
                    }
                }
                println!(" {month_new} games");
                total_new += month_new;

                if !is_current_month {
                    db::mark_month_fetched(conn, year, month)
                        .map_err(|e| format!("db mark failed: {e}"))?;
                }
            }
            Err(e) => {
                println!(" ERROR: {e}");
            }
        }
    }

    println!("Chess.com: {total_new} new games");
    Ok(total_new)
}

fn parse_archive_url(url: &str) -> Option<(i32, i32)> {
    let parts: Vec<&str> = url.trim_end_matches('/').rsplit('/').collect();
    if parts.len() < 2 {
        return None;
    }
    let month: i32 = parts[0].parse().ok()?;
    let year: i32 = parts[1].parse().ok()?;
    Some((year, month))
}

fn extract_uuid_from_url(url: &str) -> String {
    url.rsplit('/').next().unwrap_or(url).to_string()
}

fn convert_raw_game(raw: &RawGame, username: &str) -> Option<Game> {
    let pgn = raw.pgn.as_ref()?;
    let time_class_str = raw.time_class.as_ref()?;
    let time_class = TimeClass::from_str_opt(time_class_str)?;

    let is_white = raw.white.username.eq_ignore_ascii_case(username);
    let user_color = if is_white { Color::White } else { Color::Black };

    let (user_info, opp_info) = if is_white {
        (&raw.white, &raw.black)
    } else {
        (&raw.black, &raw.white)
    };

    let user_result = match user_info.result.as_deref() {
        Some("win") => GameResult::Win,
        Some(
            "checkmated"
            | "timeout"
            | "resigned"
            | "lose"
            | "abandoned"
            | "threecheck"
            | "kingofthehill"
            | "bughousepartnerlose",
        ) => GameResult::Loss,
        Some(
            "stalemate" | "agreed" | "repetition" | "insufficient" | "50move"
            | "timevsinsufficient" | "draw",
        ) => GameResult::Draw,
        _ => GameResult::Loss,
    };

    let parsed = pgn::parse_pgn(pgn);
    let (eco_code, opening_name, opening_half_moves) = match opening::classify(&parsed) {
        Some((eco, name, half_moves)) => (Some(eco), Some(name), Some(half_moves as i32)),
        None => (None, None, None),
    };

    let uuid = raw
        .uuid
        .clone()
        .unwrap_or_else(|| extract_uuid_from_url(&raw.url));

    Some(Game {
        uuid,
        pgn: pgn.clone(),
        url: raw.url.clone(),
        end_time: raw.end_time.unwrap_or(0),
        time_class,
        time_control: raw.time_control.clone().unwrap_or_default(),
        eco_code,
        opening_name,
        opening_half_moves,
        user_color,
        user_rating: user_info.rating.unwrap_or(0),
        opponent_rating: opp_info.rating.unwrap_or(0),
        user_result,
        user_result_detail: user_info
            .result
            .as_deref()
            .and_then(result_detail_from_chess_com),
        opponent_result_detail: opp_info
            .result
            .as_deref()
            .and_then(result_detail_from_chess_com),
    })
}

fn result_detail_from_chess_com(s: &str) -> Option<ResultDetail> {
    match s {
        "checkmated" => Some(ResultDetail::Checkmate),
        "timeout" => Some(ResultDetail::Timeout),
        "resigned" => Some(ResultDetail::Resignation),
        "abandoned" => Some(ResultDetail::Abandonment),
        "stalemate" => Some(ResultDetail::Stalemate),
        "agreed" => Some(ResultDetail::Agreement),
        "repetition" => Some(ResultDetail::Repetition),
        "insufficient" => Some(ResultDetail::InsufficientMaterial),
        "50move" => Some(ResultDetail::FiftyMoveRule),
        "timevsinsufficient" => Some(ResultDetail::TimeoutVsInsufficient),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_archive_url_valid() {
        let url = "https://api.chess.com/pub/player/l0033z/games/2024/02";
        assert_eq!(parse_archive_url(url), Some((2024, 2)));
    }

    #[test]
    fn parse_archive_url_trailing_slash() {
        let url = "https://api.chess.com/pub/player/l0033z/games/2024/02/";
        assert_eq!(parse_archive_url(url), Some((2024, 2)));
    }

    #[test]
    fn extract_uuid_from_game_url() {
        let url = "https://www.chess.com/game/live/12345678";
        assert_eq!(extract_uuid_from_url(url), "12345678");
    }

    #[test]
    fn convert_raw_game_white() {
        let raw = RawGame {
            url: "https://www.chess.com/game/live/abc123".to_string(),
            pgn: Some("[ECO \"B00\"]\n[ECOUrl \"https://www.chess.com/openings/Kings-Pawn-Opening\"]\n\n1. e4 e5 *".to_string()),
            time_control: Some("180".to_string()),
            time_class: Some("blitz".to_string()),
            end_time: Some(1700000000),
            white: PlayerInfo {
                username: "l0033z".to_string(),
                rating: Some(500),
                result: Some("win".to_string()),
            },
            black: PlayerInfo {
                username: "opponent".to_string(),
                rating: Some(520),
                result: Some("checkmated".to_string()),
            },
            uuid: Some("uuid-abc".to_string()),
        };

        let game = convert_raw_game(&raw, "l0033z").unwrap();
        assert_eq!(game.user_color, Color::White);
        assert_eq!(game.user_result, GameResult::Win);
        assert_eq!(game.eco_code.as_deref(), Some("C20"));
        assert_eq!(game.opening_name.as_deref(), Some("King's Pawn Game"));
        assert_eq!(game.user_rating, 500);
        assert_eq!(game.opponent_rating, 520);
        assert_eq!(game.user_result_detail, None);
        assert_eq!(game.opponent_result_detail, Some(ResultDetail::Checkmate));
    }

    #[test]
    fn convert_raw_game_black_loss() {
        let raw = RawGame {
            url: "https://www.chess.com/game/live/xyz789".to_string(),
            pgn: Some("1. e4 e5 *".to_string()),
            time_control: Some("600".to_string()),
            time_class: Some("rapid".to_string()),
            end_time: Some(1700000000),
            white: PlayerInfo {
                username: "opponent".to_string(),
                rating: Some(600),
                result: Some("win".to_string()),
            },
            black: PlayerInfo {
                username: "L0033Z".to_string(),
                rating: Some(400),
                result: Some("timeout".to_string()),
            },
            uuid: None,
        };

        let game = convert_raw_game(&raw, "l0033z").unwrap();
        assert_eq!(game.user_color, Color::Black);
        assert_eq!(game.user_result, GameResult::Loss);
        assert_eq!(game.uuid, "xyz789");
        assert_eq!(game.user_result_detail, Some(ResultDetail::Timeout));
        assert_eq!(game.opponent_result_detail, None);
    }

    #[test]
    fn convert_raw_game_draw() {
        let raw = RawGame {
            url: "https://www.chess.com/game/live/draw1".to_string(),
            pgn: Some("1. e4 e5 *".to_string()),
            time_control: Some("600".to_string()),
            time_class: Some("rapid".to_string()),
            end_time: Some(1700000000),
            white: PlayerInfo {
                username: "l0033z".to_string(),
                rating: Some(500),
                result: Some("agreed".to_string()),
            },
            black: PlayerInfo {
                username: "opponent".to_string(),
                rating: Some(510),
                result: Some("agreed".to_string()),
            },
            uuid: Some("draw-uuid".to_string()),
        };

        let game = convert_raw_game(&raw, "l0033z").unwrap();
        assert_eq!(game.user_result, GameResult::Draw);
        assert_eq!(game.user_result_detail, Some(ResultDetail::Agreement));
    }

    #[test]
    fn convert_skips_missing_pgn() {
        let raw = RawGame {
            url: "https://www.chess.com/game/live/nopgn".to_string(),
            pgn: None,
            time_control: Some("60".to_string()),
            time_class: Some("bullet".to_string()),
            end_time: Some(1700000000),
            white: PlayerInfo {
                username: "l0033z".to_string(),
                rating: Some(300),
                result: Some("win".to_string()),
            },
            black: PlayerInfo {
                username: "opp".to_string(),
                rating: Some(300),
                result: Some("checkmated".to_string()),
            },
            uuid: None,
        };
        assert!(convert_raw_game(&raw, "l0033z").is_none());
    }
}
