use std::io::BufRead;

use rusqlite::Connection;
use serde::Deserialize;

use crate::models::{Color, Game, GameResult, ResultDetail, TimeClass};
use crate::{db, opening, pgn};

#[derive(Debug, Deserialize)]
struct LichessGame {
    id: String,
    variant: Option<String>,
    speed: String,
    #[serde(rename = "lastMoveAt")]
    last_move_at: i64,
    status: String,
    players: Players,
    winner: Option<String>,
    pgn: Option<String>,
    clock: Option<Clock>,
    #[serde(rename = "daysPerTurn")]
    days_per_turn: Option<i32>,
}

#[derive(Debug, Deserialize)]
struct Players {
    white: Player,
    black: Player,
}

#[derive(Debug, Deserialize)]
struct Player {
    user: Option<User>,
    rating: Option<i32>,
}

#[derive(Debug, Deserialize)]
struct User {
    id: String,
}

#[derive(Debug, Deserialize)]
struct Clock {
    initial: i32,
    increment: i32,
}

const LICHESS_URL_PREFIX: &str = "https://lichess.org/";

pub fn fetch_games(username: &str, conn: &Connection) -> Result<usize, String> {
    let since = db::latest_game_time(conn, LICHESS_URL_PREFIX)
        .map_err(|e| format!("db query failed: {e}"))?
        .map(|t| t * 1000);

    let mut url = format!(
        "https://lichess.org/api/games/user/{username}?pgnInJson=true&clocks=true&sort=dateAsc"
    );
    if let Some(ms) = since {
        url.push_str(&format!("&since={}", ms + 1));
    }

    println!("Fetching Lichess games for {username}...");

    let client = reqwest::blocking::Client::builder()
        .user_agent(super::USER_AGENT)
        .build()
        .map_err(|e| format!("failed to build HTTP client: {e}"))?;

    let resp = client
        .get(&url)
        .header("Accept", "application/x-ndjson")
        .send()
        .map_err(|e| format!("request failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("HTTP {}: {url}", resp.status()));
    }

    let reader = std::io::BufReader::new(resp);
    let mut total_new = 0;

    for line in reader.lines() {
        let line = line.map_err(|e| format!("read error: {e}"))?;
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        let lg: LichessGame =
            serde_json::from_str(line).map_err(|e| format!("JSON parse error: {e}"))?;

        if let Some(game) = convert_game(&lg, username) {
            db::upsert_game(conn, &game).map_err(|e| format!("db write failed: {e}"))?;
            total_new += 1;

            if total_new % 100 == 0 {
                println!("  {total_new} games...");
            }
        }
    }

    println!("Lichess: {total_new} new games");
    Ok(total_new)
}

fn should_skip(lg: &LichessGame) -> bool {
    let is_non_standard = lg.variant.as_deref().is_some_and(|v| v != "standard");
    is_non_standard || matches!(lg.status.as_str(), "aborted" | "noStart")
}

fn speed_to_time_class(speed: &str) -> Option<TimeClass> {
    match speed {
        "ultraBullet" | "bullet" => Some(TimeClass::Bullet),
        "blitz" => Some(TimeClass::Blitz),
        "rapid" | "classical" => Some(TimeClass::Rapid),
        "correspondence" => Some(TimeClass::Daily),
        _ => None,
    }
}

fn time_control_string(lg: &LichessGame) -> String {
    if let Some(ref clock) = lg.clock {
        if clock.increment > 0 {
            format!("{}+{}", clock.initial, clock.increment)
        } else {
            format!("{}", clock.initial)
        }
    } else if let Some(days) = lg.days_per_turn {
        format!("{days}d")
    } else {
        String::new()
    }
}

fn decisive_result_detail(status: &str) -> Option<ResultDetail> {
    match status {
        "mate" => Some(ResultDetail::Checkmate),
        "resign" => Some(ResultDetail::Resignation),
        "outoftime" => Some(ResultDetail::Timeout),
        // Lichess "timeout" = player never made their first move (not clock loss, that's "outoftime")
        "timeout" => Some(ResultDetail::Abandonment),
        _ => None,
    }
}

fn draw_result_detail(status: &str) -> Option<ResultDetail> {
    match status {
        "stalemate" => Some(ResultDetail::Stalemate),
        "draw" => Some(ResultDetail::Agreement),
        "insufficientMaterial" => Some(ResultDetail::InsufficientMaterial),
        "fiftyMoves" => Some(ResultDetail::FiftyMoveRule),
        _ => None,
    }
}

fn convert_game(lg: &LichessGame, username: &str) -> Option<Game> {
    if should_skip(lg) {
        return None;
    }

    let pgn_text = lg.pgn.as_ref()?;
    let time_class = speed_to_time_class(&lg.speed)?;

    let white_id = lg
        .players
        .white
        .user
        .as_ref()
        .map(|u| u.id.as_str())
        .unwrap_or("");
    let is_white = white_id.eq_ignore_ascii_case(username);
    let user_color = if is_white { Color::White } else { Color::Black };

    let (user_player, opp_player) = if is_white {
        (&lg.players.white, &lg.players.black)
    } else {
        (&lg.players.black, &lg.players.white)
    };

    let user_result = match &lg.winner {
        Some(w) if w == "white" && is_white => GameResult::Win,
        Some(w) if w == "black" && !is_white => GameResult::Win,
        Some(_) => GameResult::Loss,
        None => GameResult::Draw,
    };

    let (user_result_detail, opponent_result_detail) = match user_result {
        GameResult::Win => (None, decisive_result_detail(&lg.status)),
        GameResult::Loss => (decisive_result_detail(&lg.status), None),
        GameResult::Draw => {
            let d = draw_result_detail(&lg.status);
            (d, d)
        }
    };

    let parsed = pgn::parse_pgn(pgn_text);
    let (eco_code, opening_name, opening_half_moves) = match opening::classify(&parsed) {
        Some((eco, name, half_moves)) => (Some(eco), Some(name), Some(half_moves as i32)),
        None => (None, None, None),
    };

    Some(Game {
        uuid: lg.id.clone(),
        pgn: pgn_text.clone(),
        url: format!("{LICHESS_URL_PREFIX}{}", lg.id),
        end_time: lg.last_move_at / 1000,
        time_class,
        time_control: time_control_string(lg),
        eco_code,
        opening_name,
        opening_half_moves,
        user_color,
        user_rating: user_player.rating.unwrap_or(0),
        opponent_rating: opp_player.rating.unwrap_or(0),
        user_result,
        user_result_detail,
        opponent_result_detail,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_lichess_game() -> LichessGame {
        LichessGame {
            id: "abc12345".to_string(),
            variant: Some("standard".to_string()),
            speed: "blitz".to_string(),
            last_move_at: 1700000000_000,
            status: "mate".to_string(),
            players: Players {
                white: Player {
                    user: Some(User {
                        id: "luiz1024".to_string(),
                    }),
                    rating: Some(1500),
                },
                black: Player {
                    user: Some(User {
                        id: "opponent1".to_string(),
                    }),
                    rating: Some(1480),
                },
            },
            winner: Some("white".to_string()),
            pgn: Some("1. e4 e5 2. Qh5 Nc6 3. Bc4 Nf6 4. Qxf7# 1-0".to_string()),
            clock: Some(Clock {
                initial: 300,
                increment: 3,
            }),
            days_per_turn: None,
        }
    }

    #[test]
    fn convert_game_white_win() {
        let lg = sample_lichess_game();
        let game = convert_game(&lg, "luiz1024").unwrap();

        assert_eq!(game.uuid, "abc12345");
        assert_eq!(game.url, "https://lichess.org/abc12345");
        assert_eq!(game.user_color, Color::White);
        assert_eq!(game.user_result, GameResult::Win);
        assert_eq!(game.user_rating, 1500);
        assert_eq!(game.opponent_rating, 1480);
        assert_eq!(game.time_class, TimeClass::Blitz);
        assert_eq!(game.time_control, "300+3");
        assert_eq!(game.end_time, 1700000000);
        assert_eq!(game.user_result_detail, None);
        assert_eq!(game.opponent_result_detail, Some(ResultDetail::Checkmate));
    }

    #[test]
    fn convert_game_black_loss_timeout() {
        let mut lg = sample_lichess_game();
        lg.players.white.user = Some(User {
            id: "opponent1".to_string(),
        });
        lg.players.black.user = Some(User {
            id: "luiz1024".to_string(),
        });
        lg.players.black.rating = Some(1500);
        lg.players.white.rating = Some(1520);
        lg.winner = Some("white".to_string());
        lg.status = "outoftime".to_string();

        let game = convert_game(&lg, "luiz1024").unwrap();

        assert_eq!(game.user_color, Color::Black);
        assert_eq!(game.user_result, GameResult::Loss);
        assert_eq!(game.user_result_detail, Some(ResultDetail::Timeout));
        assert_eq!(game.opponent_result_detail, None);
    }

    #[test]
    fn convert_game_draw_stalemate() {
        let mut lg = sample_lichess_game();
        lg.winner = None;
        lg.status = "stalemate".to_string();

        let game = convert_game(&lg, "luiz1024").unwrap();

        assert_eq!(game.user_result, GameResult::Draw);
        assert_eq!(game.user_result_detail, Some(ResultDetail::Stalemate));
        assert_eq!(game.opponent_result_detail, Some(ResultDetail::Stalemate));
    }

    #[test]
    fn convert_skips_non_standard_variant() {
        let mut lg = sample_lichess_game();
        lg.variant = Some("chess960".to_string());

        assert!(convert_game(&lg, "luiz1024").is_none());
    }

    #[test]
    fn convert_skips_aborted() {
        let mut lg = sample_lichess_game();
        lg.status = "aborted".to_string();

        assert!(convert_game(&lg, "luiz1024").is_none());
    }

    #[test]
    fn convert_skips_no_start() {
        let mut lg = sample_lichess_game();
        lg.status = "noStart".to_string();

        assert!(convert_game(&lg, "luiz1024").is_none());
    }

    #[test]
    fn convert_game_draw_insufficient_material() {
        let mut lg = sample_lichess_game();
        lg.winner = None;
        lg.status = "insufficientMaterial".to_string();

        let game = convert_game(&lg, "luiz1024").unwrap();

        assert_eq!(game.user_result, GameResult::Draw);
        assert_eq!(
            game.user_result_detail,
            Some(ResultDetail::InsufficientMaterial)
        );
        assert_eq!(
            game.opponent_result_detail,
            Some(ResultDetail::InsufficientMaterial)
        );
    }

    #[test]
    fn convert_game_win_by_resignation() {
        let mut lg = sample_lichess_game();
        lg.status = "resign".to_string();

        let game = convert_game(&lg, "luiz1024").unwrap();

        assert_eq!(game.user_result, GameResult::Win);
        assert_eq!(game.user_result_detail, None);
        assert_eq!(game.opponent_result_detail, Some(ResultDetail::Resignation));
    }

    #[test]
    fn convert_classical_maps_to_rapid() {
        let mut lg = sample_lichess_game();
        lg.speed = "classical".to_string();
        lg.clock = Some(Clock {
            initial: 1800,
            increment: 0,
        });

        let game = convert_game(&lg, "luiz1024").unwrap();
        assert_eq!(game.time_class, TimeClass::Rapid);
        assert_eq!(game.time_control, "1800");
    }

    #[test]
    fn convert_correspondence_maps_to_daily() {
        let mut lg = sample_lichess_game();
        lg.speed = "correspondence".to_string();
        lg.clock = None;
        lg.days_per_turn = Some(3);

        let game = convert_game(&lg, "luiz1024").unwrap();
        assert_eq!(game.time_class, TimeClass::Daily);
        assert_eq!(game.time_control, "3d");
    }
}
