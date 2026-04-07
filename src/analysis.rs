use rusqlite::Connection;

use crate::db;
use crate::engine::{Engine, Eval};
use crate::models::{self, AnalyzedMove, Color, MoveClassification, ParsedMove};
use crate::pgn;
use crate::phase::detect_phase;

const MATE_CP_EQUIVALENT: i32 = 10000;

struct AnalysisResult {
    uuid: String,
    analyzed_moves: Vec<AnalyzedMove>,
    user_move_count: usize,
    user_blunders: usize,
}

pub fn run_analyze(
    conn: &Connection,
    stockfish_path: &str,
    depth: u8,
    limit: Option<usize>,
    time_class: Option<&str>,
    workers: usize,
    force: bool,
) {
    if force {
        let reset = db::reset_analysis(conn, time_class).expect("failed to reset analysis");
        println!("Reset analysis for {reset} games.");
    }

    let games = db::get_unanalyzed_games(conn, limit, time_class).expect("failed to query games");
    if games.is_empty() {
        println!("No unanalyzed games found.");
        return;
    }

    let workers = workers.max(1);
    println!(
        "Analyzing {} games at depth {} with {} worker{}...",
        games.len(),
        depth,
        workers,
        if workers == 1 { "" } else { "s" }
    );

    let start = std::time::Instant::now();
    let completed = std::sync::atomic::AtomicUsize::new(0);
    let total = games.len();

    let chunks: Vec<Vec<models::Game>> = {
        let mut chunks: Vec<Vec<models::Game>> = (0..workers).map(|_| Vec::new()).collect();
        for (i, game) in games.into_iter().enumerate() {
            chunks[i % workers].push(game);
        }
        chunks
    };

    let completed_ref = &completed;
    let start_ref = &start;

    let (tx, rx) = std::sync::mpsc::channel::<AnalysisResult>();

    std::thread::scope(|s| {
        for chunk in chunks {
            if chunk.is_empty() {
                continue;
            }
            let sf_path = stockfish_path.to_string();
            let tx = tx.clone();
            s.spawn(move || {
                let mut engine = Engine::new(&sf_path).expect("failed to start Stockfish");

                for game in &chunk {
                    let parsed_moves = pgn::parse_pgn(&game.pgn);
                    let result = if parsed_moves.is_empty() {
                        AnalysisResult {
                            uuid: game.uuid.clone(),
                            analyzed_moves: Vec::new(),
                            user_move_count: 0,
                            user_blunders: 0,
                        }
                    } else {
                        match analyze_game(&mut engine, &parsed_moves, &game.uuid, depth) {
                            Ok(analyzed_moves) => {
                                let user_blunders = analyzed_moves
                                    .iter()
                                    .filter(|m| {
                                        m.color == game.user_color
                                            && m.classification == MoveClassification::Blunder
                                    })
                                    .count();
                                let user_move_count = analyzed_moves
                                    .iter()
                                    .filter(|m| m.color == game.user_color)
                                    .count();

                                AnalysisResult {
                                    uuid: game.uuid.clone(),
                                    analyzed_moves,
                                    user_move_count,
                                    user_blunders,
                                }
                            }
                            Err(e) => {
                                eprintln!("ERROR analyzing {}: {e}", game.url);
                                continue;
                            }
                        }
                    };

                    let _ = tx.send(result);

                    let done = completed_ref.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                    let elapsed = start_ref.elapsed().as_secs_f64();
                    let per_game = elapsed / done as f64;
                    let remaining = (total - done) as f64 * per_game;
                    let eta_min = remaining / 60.0;

                    eprint!(
                        "\r[{done}/{total}] {:.1} games/min, ETA: {:.0}m   ",
                        60.0 / per_game,
                        eta_min
                    );
                }

                engine.quit();
            });
        }

        drop(tx);

        let mut total_games = 0usize;
        let mut total_moves = 0usize;
        let mut total_blunders = 0usize;

        for result in rx {
            if !result.analyzed_moves.is_empty() {
                db::insert_analyzed_moves(conn, &result.analyzed_moves).unwrap();
            }
            db::mark_game_analyzed(conn, &result.uuid).unwrap();

            total_games += 1;
            total_moves += result.user_move_count;
            total_blunders += result.user_blunders;
        }

        eprintln!();

        let elapsed = start.elapsed();
        println!(
            "Done! {} games, {} moves analyzed, {} blunders found in {:.0}s ({:.1} games/min)",
            total_games,
            total_moves,
            total_blunders,
            elapsed.as_secs_f64(),
            total_games as f64 / elapsed.as_secs_f64() * 60.0,
        );
    });
}

pub fn analyze_game(
    engine: &mut Engine,
    moves: &[ParsedMove],
    game_uuid: &str,
    depth: u8,
) -> Result<Vec<AnalyzedMove>, String> {
    if moves.is_empty() {
        return Ok(Vec::new());
    }

    let positions_needed = collect_positions_to_evaluate(moves);
    let mut eval_cache: std::collections::HashMap<String, Eval> = std::collections::HashMap::new();

    for fen in &positions_needed {
        if !eval_cache.contains_key(fen) {
            eval_cache.insert(fen.clone(), engine.evaluate(fen, depth)?);
        }
    }

    let mut analyzed = Vec::with_capacity(moves.len());
    let mut prev_clock: Option<f64> = None;

    for pm in moves {
        let eb = eval_cache.get(&pm.fen_before).unwrap();
        let ea = eval_cache.get(&pm.fen_after).unwrap();

        let loss = eval_loss(eb, ea, pm.color);

        let time_spent = match (prev_clock, pm.clock_seconds) {
            (Some(prev), Some(curr)) if prev > curr => Some(prev - curr),
            _ => None,
        };

        analyzed.push(AnalyzedMove {
            game_uuid: game_uuid.to_string(),
            move_number: pm.move_number,
            color: pm.color,
            san: pm.san.clone(),
            uci: pm.uci.clone(),
            eval_before_cp: eb.cp,
            eval_before_mate: eb.mate,
            eval_after_cp: ea.cp,
            eval_after_mate: ea.mate,
            best_move_uci: eb.best_move.clone(),
            classification: classify_move(&pm.uci, &eb.best_move, loss),
            eval_loss_cp: loss,
            phase: detect_phase(&pm.fen_before),
            clock_seconds: pm.clock_seconds,
            time_spent,
        });

        prev_clock = pm.clock_seconds;
    }

    Ok(analyzed)
}

fn collect_positions_to_evaluate(moves: &[ParsedMove]) -> Vec<String> {
    let mut fens = Vec::new();
    for pm in moves {
        fens.push(pm.fen_before.clone());
        fens.push(pm.fen_after.clone());
    }
    fens
}

fn normalize_eval(cp: &Option<i32>, mate: &Option<i32>, color: Color) -> i32 {
    let sign = color_sign(color);

    if let Some(m) = mate {
        let mate_score = if *m > 0 {
            MATE_CP_EQUIVALENT - m.abs() * 10
        } else {
            -(MATE_CP_EQUIVALENT - m.abs() * 10)
        };
        return mate_score * sign;
    }

    cp.unwrap_or(0) * sign
}

fn color_sign(color: Color) -> i32 {
    match color {
        Color::White => 1,
        Color::Black => -1,
    }
}

fn eval_loss(before: &Eval, after: &Eval, color: Color) -> i32 {
    let other = match color {
        Color::White => Color::Black,
        Color::Black => Color::White,
    };
    let norm_before = normalize_eval(&before.cp, &before.mate, color);
    let norm_after = normalize_eval(&after.cp, &after.mate, other);
    (color_sign(color) * (norm_before - norm_after)).max(0)
}

fn classify_move(played_uci: &str, best_move_uci: &str, loss: i32) -> MoveClassification {
    if played_uci == best_move_uci {
        MoveClassification::Best
    } else {
        MoveClassification::from_eval_loss(loss)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_eval_white_positive() {
        assert_eq!(normalize_eval(&Some(50), &None, Color::White), 50);
    }

    #[test]
    fn normalize_eval_black_positive() {
        assert_eq!(normalize_eval(&Some(50), &None, Color::Black), -50);
    }

    #[test]
    fn normalize_eval_mate_white() {
        let result = normalize_eval(&None, &Some(3), Color::White);
        assert!(result > 0);
    }

    #[test]
    fn normalize_eval_mate_black() {
        let result = normalize_eval(&None, &Some(-2), Color::Black);
        assert!(result > 0);
    }

    #[test]
    fn normalize_eval_none() {
        assert_eq!(normalize_eval(&None, &None, Color::White), 0);
    }

    fn make_eval(cp: i32) -> Eval {
        Eval {
            cp: Some(cp),
            mate: None,
            best_move: String::new(),
        }
    }

    #[test]
    fn eval_loss_zero_for_white_unchanged() {
        assert_eq!(eval_loss(&make_eval(30), &make_eval(-30), Color::White), 0);
    }

    #[test]
    fn eval_loss_zero_for_black_unchanged() {
        assert_eq!(eval_loss(&make_eval(-30), &make_eval(30), Color::Black), 0);
    }

    #[test]
    fn eval_loss_positive_when_white_blunder() {
        assert_eq!(
            eval_loss(&make_eval(30), &make_eval(200), Color::White),
            230
        );
    }

    #[test]
    fn eval_loss_positive_for_black_blunder() {
        assert_eq!(
            eval_loss(&make_eval(-50), &make_eval(300), Color::Black),
            250
        );
    }

    #[test]
    fn eval_loss_zero_for_black_good_move() {
        assert_eq!(eval_loss(&make_eval(-50), &make_eval(-50), Color::Black), 0);
    }

    #[test]
    fn best_move_always_classified_best() {
        assert_eq!(classify_move("e2e4", "e2e4", 60), MoveClassification::Best,);
    }

    #[test]
    fn non_best_move_classified_by_eval_loss() {
        assert_eq!(
            classify_move("e2e4", "d2d4", 60),
            MoveClassification::Inaccuracy,
        );
    }

    #[test]
    fn collect_all_positions() {
        let moves = vec![
            ParsedMove {
                san: "e4".into(),
                uci: "e2e4".into(),
                fen_before: "start".into(),
                fen_after: "after_e4".into(),
                move_number: 1,
                color: Color::White,
                clock_seconds: None,
            },
            ParsedMove {
                san: "e5".into(),
                uci: "e7e5".into(),
                fen_before: "after_e4".into(),
                fen_after: "after_e5".into(),
                move_number: 1,
                color: Color::Black,
                clock_seconds: None,
            },
            ParsedMove {
                san: "Nf3".into(),
                uci: "g1f3".into(),
                fen_before: "after_e5".into(),
                fen_after: "after_nf3".into(),
                move_number: 2,
                color: Color::White,
                clock_seconds: None,
            },
        ];

        let fens = collect_positions_to_evaluate(&moves);
        assert_eq!(
            fens,
            vec![
                "start",
                "after_e4",
                "after_e4",
                "after_e5",
                "after_e5",
                "after_nf3",
            ]
        );
    }
}
