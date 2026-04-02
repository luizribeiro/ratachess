mod analysis;
mod api;
mod cli;
mod db;
mod engine;
mod models;
mod opening;
mod pgn;
mod phase;
mod report;
mod time;
mod tui;

use chrono::Datelike;
use clap::Parser;
use cli::{Cli, Command, ReportKind};

const DB_PATH: &str = "chess-trainer.db";

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Command::Fetch { username } => cmd_fetch(&username),
        Command::Analyze {
            depth,
            limit,
            time_class,
            workers,
            force,
        } => cmd_analyze(depth, limit, time_class.as_deref(), workers, force),
        Command::Report { kind } => cmd_report(kind),
        Command::Status => cmd_status(),
        Command::Tui => tui::run(DB_PATH),
    }
}

fn cmd_fetch(username: &str) {
    let conn = db::open(DB_PATH).expect("failed to open database");
    let client = api::ChessComClient::new();

    println!("Fetching archives for {username}...");
    let archives = client
        .get_archives(username)
        .expect("failed to fetch archives");
    println!("Found {} monthly archives", archives.len());

    let now = chrono::Utc::now();
    let current_year = now.year();
    let current_month = now.month() as i32;

    let mut total_new = 0;
    for archive_url in &archives {
        let Some((year, month)) = api::parse_archive_url(archive_url) else {
            eprintln!("Skipping unparseable archive URL: {archive_url}");
            continue;
        };

        let is_current_month = year == current_year && month == current_month;

        if !is_current_month && db::is_month_fetched(&conn, year, month).unwrap_or(false) {
            continue;
        }

        print!("  {year}/{month:02}...");
        match client.get_monthly_games(archive_url) {
            Ok(raw_games) => {
                let mut month_new = 0;
                for raw in &raw_games {
                    if let Some(game) = api::convert_raw_game(raw, username) {
                        db::upsert_game(&conn, &game).unwrap();
                        month_new += 1;
                    }
                }
                println!(" {month_new} games");
                total_new += month_new;

                if !is_current_month {
                    db::mark_month_fetched(&conn, year, month).unwrap();
                }
            }
            Err(e) => {
                println!(" ERROR: {e}");
            }
        }
    }

    println!("\nDone! {total_new} games stored.");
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
    let conn = db::open(DB_PATH).expect("failed to open database");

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
    let conn = db::open(DB_PATH).expect("failed to open database");
    match kind {
        ReportKind::Openings(f) => report::print_openings(&conn, f.time_class.as_deref()),
        ReportKind::Blunders(f) => report::print_blunders(&conn, f.time_class.as_deref()),
        ReportKind::Time(f) => report::print_time_blunders(&conn, f.time_class.as_deref()),
        ReportKind::Rating(f) => report::print_rating(&conn, f.time_class.as_deref()),
        ReportKind::Summary(f) => report::print_summary(&conn, f.time_class.as_deref()),
    }
}

fn cmd_status() {
    let conn = db::open(DB_PATH).expect("failed to open database");
    report::print_status(&conn);
}
