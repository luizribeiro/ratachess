use crate::cli::{TreeArgs, TreeSort};
use crate::db::{self, OpeningColorRecord};
use crate::models::Color;
use rusqlite::Connection;
use std::collections::BTreeMap;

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

const WEAK_WIN_RATE: f64 = 35.0;

#[derive(Debug, Default)]
pub(crate) struct OpeningTreeNode {
    pub label: String,
    pub games: i32,
    pub wins: i32,
    pub draws: i32,
    pub losses: i32,
    pub children: BTreeMap<String, OpeningTreeNode>,
}

impl OpeningTreeNode {
    fn new(label: String) -> Self {
        Self {
            label,
            ..Self::default()
        }
    }

    fn add(&mut self, wins: i32, draws: i32, losses: i32) {
        self.games += wins + draws + losses;
        self.wins += wins;
        self.draws += draws;
        self.losses += losses;
    }

    fn win_rate(&self) -> f64 {
        if self.games > 0 {
            self.wins as f64 / self.games as f64 * 100.0
        } else {
            0.0
        }
    }

    fn weakness_score(&self) -> f64 {
        self.losses as f64 * (1.0 - self.wins as f64 / self.games.max(1) as f64)
    }
}

fn opening_path(opening_name: &str) -> Vec<String> {
    let trimmed = opening_name.trim();
    if trimmed.is_empty() || trimmed == "Unknown" {
        return vec!["Unknown".to_string()];
    }

    let (family, rest) = match trimmed.split_once(": ") {
        Some((f, r)) => (f.trim().to_string(), Some(r)),
        None => (trimmed.to_string(), None),
    };

    let mut path = vec![family];
    if let Some(rest) = rest {
        for variation in rest.split(", ") {
            let v = variation.trim();
            if !v.is_empty() {
                path.push(v.to_string());
            }
        }
    }
    path
}

pub(crate) fn build_tree(records: &[OpeningColorRecord], color: Color) -> OpeningTreeNode {
    let mut root = OpeningTreeNode::new(color.to_string());
    for r in records.iter().filter(|r| r.user_color == color) {
        root.add(r.wins, r.draws, r.losses);
        let path = opening_path(&r.opening_name);
        let mut node = &mut root;
        for segment in path {
            node = node
                .children
                .entry(segment.clone())
                .or_insert_with(|| OpeningTreeNode::new(segment));
            node.add(r.wins, r.draws, r.losses);
        }
    }
    root
}

#[derive(Clone, Copy)]
pub(crate) struct RenderOpts {
    pub sort: TreeSort,
    pub min_games: i32,
    pub max_depth: usize,
}

fn sorted_visible_children(node: &OpeningTreeNode, opts: RenderOpts) -> Vec<&OpeningTreeNode> {
    let mut children: Vec<&OpeningTreeNode> = node
        .children
        .values()
        .filter(|c| c.games >= opts.min_games)
        .collect();
    match opts.sort {
        TreeSort::Frequency => {
            children.sort_by(|a, b| b.games.cmp(&a.games).then_with(|| a.label.cmp(&b.label)))
        }
        TreeSort::WinRate => children.sort_by(|a, b| {
            a.win_rate()
                .partial_cmp(&b.win_rate())
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.label.cmp(&b.label))
        }),
        TreeSort::Weakness => children.sort_by(|a, b| {
            b.weakness_score()
                .partial_cmp(&a.weakness_score())
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.label.cmp(&b.label))
        }),
    }
    children
}

fn format_label_line(prefix: &str, marker: &str, label: &str) -> String {
    format!("{prefix}{marker}{label}")
}

fn collect_label_widths(
    node: &OpeningTreeNode,
    prefix: &str,
    depth: usize,
    opts: RenderOpts,
    widths: &mut Vec<usize>,
) {
    let children = sorted_visible_children(node, opts);
    let last_idx = children.len().saturating_sub(1);
    for (i, child) in children.iter().enumerate() {
        let is_last = i == last_idx;
        let branch = if is_last { "└── " } else { "├── " };
        let marker = if child.win_rate() < WEAK_WIN_RATE && child.games >= opts.min_games {
            "! "
        } else {
            "  "
        };
        let line = format_label_line(prefix, &format!("{branch}{marker}"), &child.label);
        widths.push(line.chars().count());
        if opts.max_depth == 0 || depth + 1 < opts.max_depth {
            let next_prefix = format!("{prefix}{}", if is_last { "    " } else { "│   " });
            collect_label_widths(child, &next_prefix, depth + 1, opts, widths);
        }
    }
}

fn write_node_line(out: &mut String, label_field: &str, node: &OpeningTreeNode) {
    use std::fmt::Write;
    let _ = writeln!(
        out,
        "{label_field}  {games:>5}g  {win:>5.1}%  ({w}-{d}-{l})",
        games = node.games,
        win = node.win_rate(),
        w = node.wins,
        d = node.draws,
        l = node.losses,
    );
}

fn render_subtree(
    out: &mut String,
    node: &OpeningTreeNode,
    prefix: &str,
    depth: usize,
    opts: RenderOpts,
    label_width: usize,
) {
    let children = sorted_visible_children(node, opts);
    let last_idx = children.len().saturating_sub(1);
    for (i, child) in children.iter().enumerate() {
        let is_last = i == last_idx;
        let branch = if is_last { "└── " } else { "├── " };
        let marker = if child.win_rate() < WEAK_WIN_RATE && child.games >= opts.min_games {
            "! "
        } else {
            "  "
        };
        let line = format_label_line(prefix, &format!("{branch}{marker}"), &child.label);
        let pad = label_width.saturating_sub(line.chars().count());
        let label_field = format!("{line}{}", " ".repeat(pad));
        write_node_line(out, &label_field, child);

        if opts.max_depth == 0 || depth + 1 < opts.max_depth {
            let next_prefix = format!("{prefix}{}", if is_last { "    " } else { "│   " });
            render_subtree(out, child, &next_prefix, depth + 1, opts, label_width);
        }
    }
}

pub(crate) fn render_tree_to_string(root: &OpeningTreeNode, opts: RenderOpts) -> String {
    let mut widths = Vec::new();
    let header_width = root.label.chars().count();
    widths.push(header_width);
    collect_label_widths(root, "", 0, opts, &mut widths);
    let label_width = widths.into_iter().max().unwrap_or(header_width);

    let mut out = String::new();
    let header_pad = label_width.saturating_sub(header_width);
    let header_field = format!("{}{}", root.label, " ".repeat(header_pad));
    write_node_line(&mut out, &header_field, root);
    render_subtree(&mut out, root, "", 0, opts, label_width);
    out
}

pub fn print_tree(conn: &Connection, args: TreeArgs) {
    let records = db::report_openings_by_color(conn, args.filter.time_class.as_deref()).unwrap();
    if records.is_empty() {
        println!("No games found.");
        return;
    }

    let opts = RenderOpts {
        sort: args.sort,
        min_games: args.min_games,
        max_depth: args.max_depth,
    };

    let colors: &[Color] = match args.color.as_deref() {
        Some("white") => &[Color::White],
        Some("black") => &[Color::Black],
        _ => &[Color::White, Color::Black],
    };

    for (i, color) in colors.iter().enumerate() {
        if i > 0 {
            println!();
        }
        let root = build_tree(&records, *color);
        if root.games == 0 {
            println!("{}: no games", color.to_string().to_uppercase());
            continue;
        }
        println!("=== {} ===", color.to_string().to_uppercase());
        print!("{}", render_tree_to_string(&root, opts));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(color: Color, name: &str, w: i32, d: i32, l: i32) -> OpeningColorRecord {
        OpeningColorRecord {
            user_color: color,
            opening_name: name.to_string(),
            wins: w,
            draws: d,
            losses: l,
        }
    }

    fn default_opts() -> RenderOpts {
        RenderOpts {
            sort: TreeSort::Frequency,
            min_games: 1,
            max_depth: 0,
        }
    }

    #[test]
    fn opening_path_splits_family_variation_subvariation() {
        let path = opening_path("French Defense: King's Indian Attack, Franco-Hiva Gambit");
        assert_eq!(
            path,
            vec![
                "French Defense".to_string(),
                "King's Indian Attack".to_string(),
                "Franco-Hiva Gambit".to_string(),
            ]
        );
    }

    #[test]
    fn opening_path_family_only() {
        let path = opening_path("French Defense");
        assert_eq!(path, vec!["French Defense".to_string()]);
    }

    #[test]
    fn opening_path_unknown_and_empty_go_to_unknown() {
        assert_eq!(opening_path("Unknown"), vec!["Unknown".to_string()]);
        assert_eq!(opening_path(""), vec!["Unknown".to_string()]);
        assert_eq!(opening_path("   "), vec!["Unknown".to_string()]);
    }

    #[test]
    fn build_tree_aggregates_up_the_tree() {
        let records = vec![
            rec(Color::White, "Sicilian Defense: Najdorf", 2, 0, 1),
            rec(Color::White, "Sicilian Defense: Dragon", 1, 1, 0),
            rec(
                Color::White,
                "Sicilian Defense: Najdorf, English Attack",
                0,
                0,
                3,
            ),
        ];
        let tree = build_tree(&records, Color::White);
        assert_eq!(tree.games, 8);
        assert_eq!(tree.wins, 3);
        assert_eq!(tree.draws, 1);
        assert_eq!(tree.losses, 4);

        let sicilian = tree.children.get("Sicilian Defense").expect("family");
        assert_eq!(sicilian.games, 8);
        assert_eq!(sicilian.children.len(), 2);

        let najdorf = sicilian.children.get("Najdorf").expect("najdorf");
        assert_eq!(najdorf.games, 6);
        assert_eq!(najdorf.wins, 2);
        assert_eq!(najdorf.losses, 4);
        assert_eq!(najdorf.children.len(), 1);
        let english = najdorf.children.get("English Attack").expect("english");
        assert_eq!(english.games, 3);
        assert_eq!(english.losses, 3);
    }

    #[test]
    fn build_tree_groups_unknown_separately() {
        let records = vec![
            rec(Color::White, "", 1, 0, 0),
            rec(Color::White, "Unknown", 0, 0, 1),
            rec(Color::White, "French Defense", 1, 0, 0),
        ];
        let tree = build_tree(&records, Color::White);
        let unknown = tree.children.get("Unknown").expect("unknown");
        assert_eq!(unknown.games, 2);
        let french = tree.children.get("French Defense").expect("french");
        assert_eq!(french.games, 1);
    }

    #[test]
    fn build_tree_color_split_root() {
        let records = vec![
            rec(Color::White, "French Defense", 2, 0, 0),
            rec(Color::Black, "Sicilian Defense", 0, 0, 3),
        ];
        let white = build_tree(&records, Color::White);
        assert_eq!(white.games, 2);
        assert!(white.children.contains_key("French Defense"));
        assert!(!white.children.contains_key("Sicilian Defense"));

        let black = build_tree(&records, Color::Black);
        assert_eq!(black.games, 3);
        assert!(black.children.contains_key("Sicilian Defense"));
        assert!(!black.children.contains_key("French Defense"));
    }

    fn names_in_order(rendered: &str) -> Vec<String> {
        rendered
            .lines()
            .skip(1)
            .filter_map(|line| {
                let after_branch = line
                    .rfind("── ")
                    .map(|i| &line[i + "── ".len()..])
                    .unwrap_or(line);
                let trimmed = after_branch
                    .trim_start_matches("! ")
                    .trim_start_matches("  ");
                let label_end = trimmed.find("  ")?;
                Some(trimmed[..label_end].trim().to_string())
            })
            .collect()
    }

    #[test]
    fn render_sort_by_frequency() {
        let records = vec![
            rec(Color::White, "French Defense", 1, 0, 0),
            rec(Color::White, "Sicilian Defense", 5, 0, 0),
            rec(Color::White, "Caro-Kann", 3, 0, 0),
        ];
        let tree = build_tree(&records, Color::White);
        let opts = RenderOpts {
            sort: TreeSort::Frequency,
            min_games: 1,
            max_depth: 1,
        };
        let out = render_tree_to_string(&tree, opts);
        let labels = names_in_order(&out);
        assert_eq!(
            labels,
            vec![
                "Sicilian Defense".to_string(),
                "Caro-Kann".to_string(),
                "French Defense".to_string(),
            ]
        );
    }

    #[test]
    fn render_sort_by_win_rate() {
        let records = vec![
            rec(Color::White, "Strong Opening", 9, 0, 1),
            rec(Color::White, "Weak Opening", 1, 0, 9),
            rec(Color::White, "Mid Opening", 5, 0, 5),
        ];
        let tree = build_tree(&records, Color::White);
        let opts = RenderOpts {
            sort: TreeSort::WinRate,
            min_games: 1,
            max_depth: 1,
        };
        let out = render_tree_to_string(&tree, opts);
        let labels = names_in_order(&out);
        assert_eq!(
            labels,
            vec![
                "Weak Opening".to_string(),
                "Mid Opening".to_string(),
                "Strong Opening".to_string(),
            ]
        );
    }

    #[test]
    fn render_sort_by_weakness_prefers_high_volume_loser() {
        let records = vec![
            rec(Color::White, "Big Loser", 0, 0, 20),
            rec(Color::White, "Tiny Loser", 0, 0, 1),
        ];
        let tree = build_tree(&records, Color::White);
        let opts = RenderOpts {
            sort: TreeSort::Weakness,
            min_games: 1,
            max_depth: 1,
        };
        let out = render_tree_to_string(&tree, opts);
        let labels = names_in_order(&out);
        assert_eq!(labels[0], "Big Loser");
        assert_eq!(labels[1], "Tiny Loser");
    }

    #[test]
    fn render_min_games_filter_hides_small_branches() {
        let records = vec![
            rec(Color::White, "Big Family", 5, 0, 5),
            rec(Color::White, "Small Family", 1, 0, 0),
        ];
        let tree = build_tree(&records, Color::White);
        let opts = RenderOpts {
            sort: TreeSort::Frequency,
            min_games: 3,
            max_depth: 1,
        };
        let out = render_tree_to_string(&tree, opts);
        assert!(out.contains("Big Family"));
        assert!(!out.contains("Small Family"));
    }

    #[test]
    fn render_max_depth_truncates_deep_variations() {
        let records = vec![rec(
            Color::White,
            "Sicilian Defense: Najdorf, English Attack",
            1,
            0,
            0,
        )];
        let tree = build_tree(&records, Color::White);
        let opts = RenderOpts {
            sort: TreeSort::Frequency,
            min_games: 1,
            max_depth: 2,
        };
        let out = render_tree_to_string(&tree, opts);
        assert!(out.contains("Sicilian Defense"));
        assert!(out.contains("Najdorf"));
        assert!(!out.contains("English Attack"));
    }

    #[test]
    fn render_marks_weak_branches_with_bang() {
        let records = vec![
            rec(Color::White, "Disaster", 1, 0, 9),
            rec(Color::White, "Solid", 9, 0, 1),
        ];
        let tree = build_tree(&records, Color::White);
        let out = render_tree_to_string(&tree, default_opts());
        let disaster_line = out
            .lines()
            .find(|l| l.contains("Disaster"))
            .expect("disaster line");
        assert!(
            disaster_line.contains("! Disaster"),
            "expected weak marker on Disaster line: {disaster_line}"
        );
        let solid_line = out
            .lines()
            .find(|l| l.contains("Solid"))
            .expect("solid line");
        assert!(
            !solid_line.contains("! Solid"),
            "did not expect weak marker on Solid line: {solid_line}"
        );
    }

    #[test]
    fn render_root_includes_aggregate_totals() {
        let records = vec![
            rec(Color::White, "Sicilian Defense: Najdorf", 2, 0, 1),
            rec(Color::White, "French Defense", 1, 1, 0),
        ];
        let tree = build_tree(&records, Color::White);
        let out = render_tree_to_string(&tree, default_opts());
        let header_line = out.lines().next().expect("header");
        assert!(header_line.contains("white"));
        assert!(header_line.contains("5g"));
        assert!(header_line.contains("(3-1-1)"));
    }
}
