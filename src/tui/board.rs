use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span},
};

use crate::models::MoveClassification;

const PIECE_SYMBOLS: &[(char, &str)] = &[
    ('K', "♚"),
    ('Q', "♛"),
    ('R', "♜"),
    ('B', "♝"),
    ('N', "♞"),
    ('P', "♟"),
    ('k', "♚"),
    ('q', "♛"),
    ('r', "♜"),
    ('b', "♝"),
    ('n', "♞"),
    ('p', "♟"),
];

pub fn piece_to_symbol(piece: char) -> &'static str {
    PIECE_SYMBOLS
        .iter()
        .find(|(c, _)| *c == piece)
        .map(|(_, s)| *s)
        .unwrap_or(" ")
}

pub(super) const LIGHT_RGB: [u8; 3] = [209, 190, 155];
pub(super) const DARK_RGB: [u8; 3] = [181, 136, 99];
const DEFAULT_HIGHLIGHT: ([u8; 3], [u8; 3]) = ([228, 220, 210], [200, 188, 172]);

pub(super) fn highlight_rgb(cls: Option<MoveClassification>) -> ([u8; 3], [u8; 3]) {
    match cls {
        Some(MoveClassification::Inaccuracy) => ([230, 220, 120], [190, 175, 60]),
        Some(MoveClassification::Mistake) => ([240, 185, 110], [200, 140, 60]),
        Some(MoveClassification::Blunder) => ([230, 130, 130], [190, 80, 80]),
        _ => DEFAULT_HIGHLIGHT,
    }
}

pub(super) fn square_rgb(
    rank: usize,
    file: usize,
    highlight: Option<([u8; 3], [u8; 3])>,
) -> [u8; 3] {
    let (light, dark) = highlight.unwrap_or((LIGHT_RGB, DARK_RGB));
    if (rank + file).is_multiple_of(2) {
        light
    } else {
        dark
    }
}

pub(super) fn resolve_square_bg(
    rank: usize,
    file: usize,
    highlights: &[(usize, usize)],
    highlight_colors: ([u8; 3], [u8; 3]),
) -> [u8; 3] {
    let hl = if highlights.contains(&(rank, file)) {
        Some(highlight_colors)
    } else {
        None
    };
    square_rgb(rank, file, hl)
}

pub(super) fn parse_uci_squares(uci: &str) -> Vec<(usize, usize)> {
    let bytes = uci.as_bytes();
    let mut squares = Vec::new();
    for chunk in [&bytes[..2.min(bytes.len())], &bytes[2..4.min(bytes.len())]] {
        if chunk.len() == 2 {
            let file = (chunk[0].wrapping_sub(b'a')) as usize;
            let rank = (chunk[1].wrapping_sub(b'1')) as usize;
            if file < 8 && rank < 8 {
                squares.push((7 - rank, file));
            }
        }
    }
    squares
}

pub fn parse_fen_board(fen: &str) -> [[char; 8]; 8] {
    let mut board = [[' '; 8]; 8];
    let placement = fen.split_whitespace().next().unwrap_or("");

    for (rank_idx, rank_str) in placement.split('/').enumerate() {
        if rank_idx >= 8 {
            break;
        }
        let mut file = 0usize;
        for ch in rank_str.chars() {
            if file >= 8 {
                break;
            }
            if let Some(skip) = ch.to_digit(10) {
                file += skip as usize;
            } else {
                board[rank_idx][file] = ch;
                file += 1;
            }
        }
    }
    board
}

pub fn render_board(
    fen: &str,
    flipped: bool,
    last_move_uci: Option<&str>,
    highlight_colors: ([u8; 3], [u8; 3]),
) -> Vec<Line<'static>> {
    let board = parse_fen_board(fen);
    let highlights = last_move_uci.map(parse_uci_squares).unwrap_or_default();
    let mut lines: Vec<Line<'static>> = Vec::with_capacity(10);

    let rank_order: Vec<usize> = if flipped {
        (0..8).rev().collect()
    } else {
        (0..8).collect()
    };
    let file_order: Vec<usize> = if flipped {
        (0..8).rev().collect()
    } else {
        (0..8).collect()
    };

    for &rank_idx in &rank_order {
        let display_rank = 8 - rank_idx;
        let mut spans: Vec<Span<'static>> = Vec::with_capacity(17);
        spans.push(Span::styled(
            format!(" {display_rank} "),
            Style::default().fg(Color::DarkGray),
        ));
        for &file_idx in &file_order {
            let [r, g, b] = resolve_square_bg(rank_idx, file_idx, &highlights, highlight_colors);
            let bg = Color::Rgb(r, g, b);
            let piece = board[rank_idx][file_idx];
            let fg = if piece.is_uppercase() {
                Color::Rgb(255, 255, 220)
            } else {
                Color::Rgb(30, 30, 30)
            };
            let symbol = piece_to_symbol(piece);
            spans.push(Span::styled(
                format!(" {symbol} "),
                Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD),
            ));
        }
        lines.push(Line::from(spans));
    }

    let file_labels: Vec<char> = if flipped {
        ('a'..='h').rev().collect()
    } else {
        ('a'..='h').collect()
    };
    let mut file_spans: Vec<Span<'static>> = vec![Span::raw("   ")];
    for label in &file_labels {
        file_spans.push(Span::styled(
            format!(" {label} "),
            Style::default().fg(Color::DarkGray),
        ));
    }
    lines.push(Line::from(file_spans));

    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    const STARTING_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

    #[test]
    fn parse_starting_position() {
        let board = parse_fen_board(STARTING_FEN);
        assert_eq!(board[0][0], 'r');
        assert_eq!(board[0][4], 'k');
        assert_eq!(board[7][4], 'K');
        assert_eq!(board[7][0], 'R');
        assert_eq!(board[4][4], ' ');
    }

    #[test]
    fn parse_midgame_position() {
        let fen = "r1bqkbnr/pppppppp/2n5/4P3/8/8/PPPP1PPP/RNBQKBNR b KQkq - 0 3";
        let board = parse_fen_board(fen);
        assert_eq!(board[2][2], 'n');
        assert_eq!(board[3][4], 'P');
        assert_eq!(board[4][4], ' ');
    }

    #[test]
    fn render_board_produces_9_lines() {
        let lines = render_board(STARTING_FEN, false, None, highlight_rgb(None));
        assert_eq!(lines.len(), 9);
    }

    #[test]
    fn render_board_flipped_reverses_ranks() {
        let hl = highlight_rgb(None);
        let normal = render_board(STARTING_FEN, false, None, hl);
        let flipped = render_board(STARTING_FEN, true, None, hl);
        assert_ne!(format!("{:?}", normal[0]), format!("{:?}", flipped[0]));
    }

    #[test]
    fn parse_uci_squares_e2e4() {
        let squares = parse_uci_squares("e2e4");
        assert_eq!(squares, vec![(6, 4), (4, 4)]);
    }

    #[test]
    fn parse_uci_squares_a7a8q() {
        let squares = parse_uci_squares("a7a8q");
        assert_eq!(squares, vec![(1, 0), (0, 0)]);
    }

    #[test]
    fn parse_empty_ranks() {
        let fen = "8/8/8/8/8/8/8/8 w - - 0 1";
        let board = parse_fen_board(fen);
        for rank in &board {
            for &piece in rank {
                assert_eq!(piece, ' ');
            }
        }
    }

    #[test]
    fn square_rgb_no_highlight_alternates() {
        assert_eq!(square_rgb(0, 0, None), LIGHT_RGB);
        assert_eq!(square_rgb(0, 1, None), DARK_RGB);
        assert_eq!(square_rgb(1, 0, None), DARK_RGB);
        assert_eq!(square_rgb(1, 1, None), LIGHT_RGB);
    }

    #[test]
    fn square_rgb_with_highlight_uses_pair() {
        let hl = ([100, 200, 50], [60, 120, 30]);
        assert_eq!(square_rgb(0, 0, Some(hl)), [100, 200, 50]);
        assert_eq!(square_rgb(0, 1, Some(hl)), [60, 120, 30]);
    }

    #[test]
    fn highlight_rgb_error_classifications_are_distinct() {
        let inaccuracy = highlight_rgb(Some(MoveClassification::Inaccuracy));
        let mistake = highlight_rgb(Some(MoveClassification::Mistake));
        let blunder = highlight_rgb(Some(MoveClassification::Blunder));
        let default = highlight_rgb(None);

        assert_ne!(inaccuracy, mistake);
        assert_ne!(inaccuracy, blunder);
        assert_ne!(mistake, blunder);
        assert_ne!(inaccuracy, default);
        assert_ne!(mistake, default);
        assert_ne!(blunder, default);

        for (light, dark) in [inaccuracy, mistake, blunder, default] {
            assert_ne!(light, dark);
        }
    }

    #[test]
    fn highlight_rgb_good_moves_use_default() {
        let default = highlight_rgb(None);
        assert_eq!(highlight_rgb(Some(MoveClassification::Best)), default);
        assert_eq!(highlight_rgb(Some(MoveClassification::Excellent)), default);
        assert_eq!(highlight_rgb(Some(MoveClassification::Good)), default);
    }
}
