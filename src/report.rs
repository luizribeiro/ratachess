use crate::db;
use rusqlite::Connection;

pub fn print_status(conn: &Connection) {
    let stats = db::get_stats(conn).unwrap();
    println!("=== Chess Trainer Database ===");
    println!("Total games:    {}", stats.total_games);
    println!("Analyzed:       {}", stats.analyzed_games);
    println!(
        "Pending:        {}",
        stats.total_games - stats.analyzed_games
    );
    println!("Total moves:    {}", stats.total_moves);
    println!();
    if !stats.games_by_time_class.is_empty() {
        println!("Games by time control:");
        for (tc, count) in &stats.games_by_time_class {
            println!("  {tc:<10} {count}");
        }
    }
}

pub fn print_openings(conn: &Connection, time_class: Option<&str>) {
    let records = db::report_openings(conn, time_class).unwrap();
    if records.is_empty() {
        println!("No games found.");
        return;
    }

    println!(
        "{:<6} {:<35} {:>5} {:>4} {:>4} {:>4} {:>7}",
        "ECO", "Opening", "Games", "W", "D", "L", "Win%"
    );
    println!("{}", "-".repeat(75));
    for r in &records {
        println!(
            "{:<6} {:<35} {:>5} {:>4} {:>4} {:>4} {:>6.1}%",
            r.eco_code,
            truncate(&r.opening_name, 35),
            r.games,
            r.wins,
            r.draws,
            r.losses,
            r.win_rate
        );
    }
}

pub fn print_blunders(conn: &Connection, time_class: Option<&str>) {
    let records = db::report_blunders(conn, time_class).unwrap();
    if records.is_empty() {
        println!("No analyzed moves found.");
        return;
    }

    println!(
        "{:<12} {:>6} {:>8} {:>8} {:>8} {:>9}",
        "Phase", "Moves", "Blunders", "Mistakes", "Inacc.", "Blunder%"
    );
    println!("{}", "-".repeat(60));
    for r in &records {
        println!(
            "{:<12} {:>6} {:>8} {:>8} {:>8} {:>8.1}%",
            r.phase, r.total_moves, r.blunders, r.mistakes, r.inaccuracies, r.blunder_rate
        );
    }
}

pub fn print_time_blunders(conn: &Connection, time_class: Option<&str>) {
    let records = db::report_time_blunders(conn, time_class).unwrap();
    if records.is_empty() {
        println!("No analyzed moves found.");
        return;
    }

    println!(
        "{:<10} {:>6} {:>8} {:>9}",
        "Clock", "Moves", "Blunders", "Blunder%"
    );
    println!("{}", "-".repeat(40));
    for r in &records {
        println!(
            "{:<10} {:>6} {:>8} {:>8.1}%",
            r.time_bucket, r.total_moves, r.blunders, r.blunder_rate
        );
    }
}

pub fn print_rating(conn: &Connection, time_class: Option<&str>) {
    let records = db::report_rating(conn, time_class).unwrap();
    if records.is_empty() {
        println!("No games found.");
        return;
    }

    println!(
        "{:<8} {:<8} {:>7} {:>5} {:>7}",
        "Month", "Format", "Rating", "Games", "Win%"
    );
    println!("{}", "-".repeat(42));
    for r in &records {
        println!(
            "{:<8} {:<8} {:>7.0} {:>5} {:>6.1}%",
            r.month, r.time_class, r.avg_rating, r.games, r.win_rate
        );
    }
}

pub fn print_summary(conn: &Connection, time_class: Option<&str>) {
    let stats = db::report_summary(conn, time_class).unwrap();

    println!("=== Chess Trainer Summary ===\n");
    println!("Analyzed games: {}", stats.total_analyzed_games);
    println!("Your moves analyzed: {}", stats.total_user_moves);
    println!("Overall blunder rate: {:.1}%\n", stats.avg_blunder_rate);

    if !stats.blunder_rate_by_phase.is_empty() {
        println!("Blunder rate by phase:");
        for (phase, rate) in &stats.blunder_rate_by_phase {
            println!("  {phase:<12} {rate:.1}%");
        }
        println!();
    }

    if let Some((name, rate, games)) = &stats.best_opening {
        println!("Best opening: {name} ({rate:.0}% win rate, {games} games)");
    }
    if let Some((name, rate, games)) = &stats.worst_opening {
        println!("Worst opening: {name} ({rate:.0}% win rate, {games} games)");
    }
    println!();

    println!("--- Insights ---\n");

    let phase_rates: std::collections::HashMap<&str, f64> = stats
        .blunder_rate_by_phase
        .iter()
        .map(|(p, r)| (p.as_str(), *r))
        .collect();

    let opening_rate = phase_rates.get("opening").copied().unwrap_or(0.0);
    let middlegame_rate = phase_rates.get("middlegame").copied().unwrap_or(0.0);
    let endgame_rate = phase_rates.get("endgame").copied().unwrap_or(0.0);

    if endgame_rate > opening_rate * 2.0 && endgame_rate > 3.0 {
        println!(
            "* Your endgame blunder rate ({endgame_rate:.1}%) is {:.1}x your opening rate ({opening_rate:.1}%). \
             Focus on endgame technique.",
            endgame_rate / opening_rate.max(0.1)
        );
    }

    if middlegame_rate > opening_rate * 2.0 && middlegame_rate > 3.0 {
        println!(
            "* Your middlegame blunder rate ({middlegame_rate:.1}%) is {:.1}x your opening rate ({opening_rate:.1}%). \
             Work on tactical calculation in complex positions.",
            middlegame_rate / opening_rate.max(0.1)
        );
    }

    if stats.time_pressure_blunder_rate > stats.normal_blunder_rate * 1.5
        && stats.time_pressure_blunder_rate > 5.0
    {
        println!(
            "* Under time pressure (<30s), your blunder rate jumps to {:.1}% (vs {:.1}% normally). \
             Practice faster pattern recognition or play longer time controls.",
            stats.time_pressure_blunder_rate, stats.normal_blunder_rate
        );
    }

    if let Some((name, rate, _)) = &stats.worst_opening
        && *rate < 30.0
    {
        println!("* Consider dropping {name} (only {rate:.0}% win rate). Study an alternative.");
    }

    if stats.avg_blunder_rate > 10.0 {
        println!(
            "* Your overall blunder rate ({:.1}%) is high. Before learning openings, \
             focus on basic tactical patterns (forks, pins, skewers).",
            stats.avg_blunder_rate
        );
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}...", &s[..max - 3])
    }
}
