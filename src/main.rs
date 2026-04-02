mod analysis;
mod api;
mod cli;
mod db;
mod engine;
mod models;
mod pgn;
mod phase;
mod report;
mod time;

use chrono::Datelike;
use clap::Parser;
use cli::{Cli, Command, ReportKind};

const DB_PATH: &str = "chess-trainer.db";

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Command::Fetch { username } => cmd_fetch(&username),
        Command::Analyze { depth, limit, time_class } => {
            cmd_analyze(depth, limit, time_class.as_deref())
        }
        Command::Report { kind } => cmd_report(kind),
        Command::Status => cmd_status(),
    }
}

fn cmd_fetch(username: &str) {
    let conn = db::open(DB_PATH).expect("failed to open database");
    let client = api::ChessComClient::new();

    println!("Fetching archives for {username}...");
    let archives = client.get_archives(username).expect("failed to fetch archives");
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
    println!("Total in database: {} games ({} analyzed)", stats.total_games, stats.analyzed_games);
}

fn cmd_analyze(depth: u8, limit: Option<usize>, time_class: Option<&str>) {
    let conn = db::open(DB_PATH).expect("failed to open database");

    let stockfish_path =
        std::env::var("STOCKFISH_PATH").expect("STOCKFISH_PATH env var not set (run inside devenv shell)");

    let games = db::get_unanalyzed_games(&conn, limit, time_class).expect("failed to query games");
    if games.is_empty() {
        println!("No unanalyzed games found.");
        return;
    }

    println!(
        "Analyzing {} games at depth {depth}...",
        games.len()
    );

    let mut engine = engine::Engine::new(&stockfish_path).expect("failed to start Stockfish");

    for (i, game) in games.iter().enumerate() {
        print!(
            "[{}/{}] {} ({} as {})... ",
            i + 1,
            games.len(),
            game.url,
            game.time_class,
            game.user_color,
        );

        let parsed_moves = pgn::parse_pgn(&game.pgn);
        if parsed_moves.is_empty() {
            println!("no moves, skipping");
            db::mark_game_analyzed(&conn, &game.uuid).unwrap();
            continue;
        }

        match analysis::analyze_game(&mut engine, &parsed_moves, &game.uuid, game.user_color, depth) {
            Ok(analyzed_moves) => {
                let user_blunders = analyzed_moves
                    .iter()
                    .filter(|m| {
                        m.color == game.user_color
                            && m.classification == models::MoveClassification::Blunder
                    })
                    .count();

                db::insert_analyzed_moves(&conn, &analyzed_moves).unwrap();
                db::mark_game_analyzed(&conn, &game.uuid).unwrap();
                println!(
                    "{} moves, {} blunders",
                    analyzed_moves.iter().filter(|m| m.color == game.user_color).count(),
                    user_blunders
                );
            }
            Err(e) => {
                println!("ERROR: {e}");
            }
        }
    }

    engine.quit();
    println!("\nDone!");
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
