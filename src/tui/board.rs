use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span},
};

const PIECE_SYMBOLS: &[(char, &str)] = &[
    ('K', "♔"), ('Q', "♕"), ('R', "♖"), ('B', "♗"), ('N', "♘"), ('P', "♙"),
    ('k', "♚"), ('q', "♛"), ('r', "♜"), ('b', "♝"), ('n', "♞"), ('p', "♟"),
];

fn piece_to_symbol(piece: char) -> &'static str {
    PIECE_SYMBOLS.iter()
        .find(|(c, _)| *c == piece)
        .map(|(_, s)| *s)
        .unwrap_or(" ")
}

const LIGHT_SQUARE: Color = Color::Rgb(181, 136, 99);
const DARK_SQUARE: Color = Color::Rgb(240, 217, 181);

fn square_bg(rank: usize, file: usize) -> Color {
    if (rank + file) % 2 == 0 { DARK_SQUARE } else { LIGHT_SQUARE }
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

pub fn render_board(fen: &str, flipped: bool) -> Vec<Line<'static>> {
    let board = parse_fen_board(fen);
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
            let bg = square_bg(rank_idx, file_idx);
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
        let lines = render_board(STARTING_FEN, false);
        assert_eq!(lines.len(), 9);
    }

    #[test]
    fn render_board_flipped_reverses_ranks() {
        let normal = render_board(STARTING_FEN, false);
        let flipped = render_board(STARTING_FEN, true);
        assert_ne!(format!("{:?}", normal[0]), format!("{:?}", flipped[0]));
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
}
