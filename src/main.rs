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

    match cli.command.unwrap_or(Command::Tui) {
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
        Command::Tui => {
            let db_path = config::db_path();
            tui::run(db_path.to_str().expect("non-UTF-8 config path"))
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
    let cfg = config::Config {
        chesscom_username: chesscom,
        lichess_username: lichess,
    };
    config::save(&cfg).expect("failed to save config");
    println!("Config saved to {}", config::config_path().display());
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
        total += providers::Provider::Chesscom
            .fetch_games(u, &conn)
            .expect("chess.com fetch failed");
    }
    if let Some(u) = &cfg.lichess_username {
        total += providers::Provider::Lichess
            .fetch_games(u, &conn)
            .expect("lichess fetch failed");
    }

    println!("\nDone! {total} games stored.");
    let stats = db::get_stats(&conn).unwrap();
    println!(
        "Total in database: {} games ({} analyzed)",
        stats.total_games, stats.analyzed_games
    );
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
    analysis::run_analyze(
        &conn,
        &stockfish_path,
        depth,
        limit,
        time_class,
        workers,
        force,
    );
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
