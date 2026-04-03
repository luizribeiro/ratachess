use std::collections::HashMap;
use std::sync::LazyLock;

use crate::models::ParsedMove;

struct Opening {
    eco: String,
    name: String,
}

struct OpeningBook {
    map: HashMap<String, Opening>,
    max_half_moves: usize,
}

static BOOK: LazyLock<OpeningBook> = LazyLock::new(|| {
    let mut map = HashMap::new();
    let mut max_half_moves = 0;

    let files: &[&str] = &[
        include_str!("../data/a.tsv"),
        include_str!("../data/b.tsv"),
        include_str!("../data/c.tsv"),
        include_str!("../data/d.tsv"),
        include_str!("../data/e.tsv"),
    ];

    for tsv in files {
        for line in tsv.lines().skip(1) {
            let cols: Vec<&str> = line.splitn(3, '\t').collect();
            if cols.len() < 3 {
                continue;
            }
            let eco = cols[0].to_string();
            let name = cols[1].to_string();
            let key = normalize_pgn(cols[2]);
            let half_moves = key.split_whitespace().count();
            if half_moves > max_half_moves {
                max_half_moves = half_moves;
            }
            map.insert(key, Opening { eco, name });
        }
    }

    OpeningBook {
        map,
        max_half_moves,
    }
});

fn normalize_pgn(pgn: &str) -> String {
    pgn.split_whitespace()
        .filter(|t| !t.contains('.') && *t != "*" && *t != "1-0" && *t != "0-1" && *t != "1/2-1/2")
        .map(|t| t.trim_end_matches('+').trim_end_matches('#'))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn classify(moves: &[ParsedMove]) -> Option<(String, String, usize)> {
    let book = &*BOOK;
    let cap = moves.len().min(book.max_half_moves);

    for len in (1..=cap).rev() {
        let key: String = moves[..len]
            .iter()
            .map(|m| m.san.as_str())
            .collect::<Vec<_>>()
            .join(" ");

        if let Some(opening) = book.map.get(&key) {
            return Some((opening.eco.clone(), opening.name.clone(), len));
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_strips_move_numbers_and_suffixes() {
        assert_eq!(normalize_pgn("1. e4 e5 2. Nf3 Nc6"), "e4 e5 Nf3 Nc6");
        assert_eq!(normalize_pgn("1. f3 e5 2. g4 Qh4#"), "f3 e5 g4 Qh4");
        assert_eq!(normalize_pgn("1. e4 e5 *"), "e4 e5");
        assert_eq!(normalize_pgn("1. d4 Nf6+ 2. c4"), "d4 Nf6 c4");
        assert_eq!(normalize_pgn("1. e4 e5 1-0"), "e4 e5");
        assert_eq!(normalize_pgn("1. e4 e5 0-1"), "e4 e5");
        assert_eq!(normalize_pgn("1. e4 e5 1/2-1/2"), "e4 e5");
    }

    fn make_moves(sans: &[&str]) -> Vec<ParsedMove> {
        sans.iter()
            .enumerate()
            .map(|(i, san)| ParsedMove {
                san: san.to_string(),
                uci: String::new(),
                fen_before: String::new(),
                fen_after: String::new(),
                move_number: (i as i32 / 2) + 1,
                color: if i % 2 == 0 {
                    crate::models::Color::White
                } else {
                    crate::models::Color::Black
                },
                clock_seconds: None,
            })
            .collect()
    }

    #[test]
    fn classify_finds_exact_match() {
        let moves = make_moves(&["e4"]);
        let (eco, name, half_moves) = classify(&moves).expect("e4 should match");
        assert_eq!(eco, "B00");
        assert!(name.contains("King's Pawn"));
        assert_eq!(half_moves, 1);
    }

    #[test]
    fn classify_finds_longest_prefix() {
        let moves = make_moves(&["e4", "e5", "Nf3", "Nc6", "Bb5"]);
        let (eco, name, half_moves) = classify(&moves).unwrap();
        assert_eq!(eco, "C60");
        assert!(name.contains("Ruy Lopez"));
        assert_eq!(half_moves, 5);
    }

    #[test]
    fn classify_returns_none_for_empty() {
        assert!(classify(&[]).is_none());
    }

    #[test]
    fn classify_falls_back_to_shorter_prefix() {
        let moves = make_moves(&["e4", "e5", "Nf3", "Nc6", "Bb5", "a6", "Ba4", "Nf6", "Qe2"]);
        let (eco, name, half_moves) = classify(&moves).unwrap();
        assert!(name.contains("Ruy Lopez"));
        assert!(eco.starts_with('C'));
        assert_eq!(half_moves, 9);
    }

    #[test]
    fn book_loads_all_openings() {
        assert!(BOOK.map.len() > 3000);
        assert!(BOOK.max_half_moves > 10);
    }

    #[test]
    fn classify_from_pgn_string() {
        let parsed = crate::pgn::parse_pgn("1. e4 c5 *");
        let (eco, name, half_moves) = classify(&parsed).unwrap();
        assert_eq!(eco, "B20");
        assert_eq!(name, "Sicilian Defense");
        assert_eq!(half_moves, 2);
    }
}
