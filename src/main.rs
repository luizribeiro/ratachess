mod analysis;
mod cli;
mod config;
mod db;
mod engine;
mod models;
mod opening;
mod pgn;
mod phase;
mod providers;
mod report;
mod time;
mod tui;

use clap::Parser;
use cli::{Cli, Command, ReportKind};
use rusqlite::Connection;

fn open_db() -> Connection {
    config::ensure_config_dir();
    migrate_legacy_db();
    let path = config::db_path();
    db::open(path.to_str().expect("non-UTF-8 config path")).expect("failed to open database")
}

fn migrate_legacy_db() {
    let legacy = std::path::Path::new("ratachess.db");
    let target = config::db_path();
    if legacy.exists() && !target.exists() {
        match std::fs::copy(legacy, &target) {
            Ok(_) => println!(
                "Migrated database to {}. You can delete the old ./ratachess.db.",
                target.display()
            ),
            Err(e) => eprintln!("Warning: failed to migrate legacy database: {e}"),
        }
    }
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Command::Init => cmd_init(),
        Command::Sync => cmd_sync(),
        Command::Analyze {
            depth,
            limit,
            time_class,
            workers,
            force,
        } => cmd_analyze(depth, limit, time_class.as_deref(), workers, force),
        Command::Report { kind } => cmd_report(kind),
        Command::Status => cmd_status(),
        Command::Tui { unicode, image } => {
            let cfg = config::load().ok().unwrap_or_default();
            let renderer = if unicode {
                config::BoardRenderer::Unicode
            } else if image {
                config::BoardRenderer::Image
            } else {
                cfg.board_renderer
            };
            let db_path = config::db_path();
            tui::run(db_path.to_str().expect("non-UTF-8 config path"), renderer)
        }
    }
}

fn prompt_line(label: &str, current: Option<&str>) -> Option<String> {
    use std::io::Write;
    if let Some(val) = current {
        print!("{label} [{val}]: ");
    } else {
        print!("{label} (leave empty to skip): ");
    }
    std::io::stdout().flush().expect("failed to flush stdout");

    let mut input = String::new();
    std::io::stdin()
        .read_line(&mut input)
        .expect("failed to read input");
    config::resolve_input(&input, current)
}

fn cmd_init() {
    let existing = config::load().ok().unwrap_or_default();

    let chesscom = prompt_line("Chess.com username", existing.chesscom_username.as_deref());
    let lichess = prompt_line("Lichess username", existing.lichess_username.as_deref());
    let board_renderer = prompt_renderer(existing.board_renderer);

    let cfg = config::Config {
        chesscom_username: chesscom,
        lichess_username: lichess,
        board_renderer,
    };
    config::save(&cfg).expect("failed to save config");
    println!("Config saved to {}", config::config_path().display());
}

fn prompt_renderer(current: config::BoardRenderer) -> config::BoardRenderer {
    use std::io::Write;
    print!("Board renderer (auto/unicode/image) [{current}]: ");
    std::io::stdout().flush().expect("failed to flush stdout");

    let mut input = String::new();
    std::io::stdin()
        .read_line(&mut input)
        .expect("failed to read input");

    let trimmed = input.trim();
    if trimmed.is_empty() {
        return current;
    }
    config::BoardRenderer::from_input(trimmed).unwrap_or_else(|| {
        eprintln!("Unknown renderer '{trimmed}', keeping {current}");
        current
    })
}

fn cmd_sync() {
    let cfg = config::load().unwrap_or_else(|e| {
        eprintln!("Error: {e}");
        std::process::exit(1);
    });

    if cfg.chesscom_username.is_none() && cfg.lichess_username.is_none() {
        eprintln!("Error: no usernames configured. Run `rts init` first.");
        std::process::exit(1);
    }

    let conn = open_db();
    let mut total = 0;

    if let Some(u) = &cfg.chesscom_username {
        total += providers::chesscom::fetch_games(u, &conn).expect("chess.com fetch failed");
    }
    if let Some(u) = &cfg.lichess_username {
        total += providers::lichess::fetch_games(u, &conn).expect("lichess fetch failed");
    }

    println!("\nDone! {total} games stored.");
    let stats = db::get_stats(&conn).unwrap();
    println!(
        "Total in database: {} games ({} analyzed)",
        stats.total_games, stats.analyzed_games
    );
}

struct AnalysisResult {
    uuid: String,
    analyzed_moves: Vec<models::AnalyzedMove>,
    user_move_count: usize,
    user_blunders: usize,
}

fn cmd_analyze(
    depth: u8,
    limit: Option<usize>,
    time_class: Option<&str>,
    workers: usize,
    force: bool,
) {
    let conn = open_db();

    let stockfish_path = std::env::var("STOCKFISH_PATH")
        .expect("STOCKFISH_PATH env var not set (run inside devenv shell)");

    if force {
        let reset = db::reset_analysis(&conn, time_class).expect("failed to reset analysis");
        println!("Reset analysis for {reset} games.");
    }

    let games = db::get_unanalyzed_games(&conn, limit, time_class).expect("failed to query games");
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
            let sf_path = stockfish_path.clone();
            let tx = tx.clone();
            s.spawn(move || {
                let mut engine = engine::Engine::new(&sf_path).expect("failed to start Stockfish");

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
                        match analysis::analyze_game(&mut engine, &parsed_moves, &game.uuid, depth)
                        {
                            Ok(analyzed_moves) => {
                                let user_blunders = analyzed_moves
                                    .iter()
                                    .filter(|m| {
                                        m.color == game.user_color
                                            && m.classification
                                                == models::MoveClassification::Blunder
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
                db::insert_analyzed_moves(&conn, &result.analyzed_moves).unwrap();
            }
            db::mark_game_analyzed(&conn, &result.uuid).unwrap();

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

fn cmd_report(kind: ReportKind) {
    let conn = open_db();
    match kind {
        ReportKind::Openings(f) => report::print_openings(&conn, f.time_class.as_deref()),
        ReportKind::Blunders(f) => report::print_blunders(&conn, f.time_class.as_deref()),
        ReportKind::Time(f) => report::print_time_blunders(&conn, f.time_class.as_deref()),
        ReportKind::Rating(f) => report::print_rating(&conn, f.time_class.as_deref()),
        ReportKind::Summary(f) => report::print_summary(&conn, f.time_class.as_deref()),
    }
}

fn cmd_status() {
    let conn = open_db();
    report::print_status(&conn);
}
