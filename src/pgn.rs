use pgn_reader::{BufferedReader, RawComment, RawTag, SanPlus, Skip, Visitor};
use shakmaty::{Chess, Position};

use crate::models::{Color, ParsedMove};
use crate::time::parse_clock_comment;

struct GameVisitor {
    pos: Chess,
    moves: Vec<ParsedMove>,
    half_move: i32,
}

impl GameVisitor {
    fn new() -> Self {
        Self {
            pos: Chess::default(),
            moves: Vec::new(),
            half_move: 0,
        }
    }
}

impl Visitor for GameVisitor {
    type Result = Vec<ParsedMove>;

    fn begin_game(&mut self) {
        self.pos = Chess::default();
        self.moves.clear();
        self.half_move = 0;
    }

    fn tag(&mut self, key: &[u8], value: RawTag<'_>) {
        if key == b"FEN" {
            let fen_str = String::from_utf8_lossy(value.as_bytes());
            if let Ok(fen) = fen_str.parse::<shakmaty::fen::Fen>()
                && let Ok(pos) = fen.into_position::<Chess>(shakmaty::CastlingMode::Standard)
            {
                if pos.turn() == shakmaty::Color::Black {
                    self.half_move = 1;
                }
                self.pos = pos;
            }
        }
    }

    fn san(&mut self, san_plus: SanPlus) {
        let fen_before = format_fen(&self.pos);
        let color = if self.half_move % 2 == 0 {
            Color::White
        } else {
            Color::Black
        };
        let move_number = self.half_move / 2 + 1;

        let san_str = san_plus.san.to_string();

        if let Ok(m) = san_plus.san.to_move(&self.pos) {
            let uci = format_uci(&m);
            self.pos.play_unchecked(m);
            let fen_after = format_fen(&self.pos);

            self.moves.push(ParsedMove {
                san: san_str,
                uci,
                fen_before,
                fen_after,
                move_number,
                color,
                clock_seconds: None,
            });
        }

        self.half_move += 1;
    }

    fn comment(&mut self, comment: RawComment<'_>) {
        let text = String::from_utf8_lossy(comment.as_bytes());
        if let Some(clock) = parse_clock_comment(&text)
            && let Some(last_move) = self.moves.last_mut()
            && last_move.clock_seconds.is_none()
        {
            last_move.clock_seconds = Some(clock);
        }
    }

    fn begin_variation(&mut self) -> Skip {
        Skip(true)
    }

    fn end_game(&mut self) -> Vec<ParsedMove> {
        std::mem::take(&mut self.moves)
    }
}

fn format_fen(pos: &Chess) -> String {
    let fen = shakmaty::fen::Fen::from_position(pos, shakmaty::EnPassantMode::Legal);
    fen.to_string()
}

fn format_uci(m: &shakmaty::Move) -> String {
    match m {
        shakmaty::Move::Normal {
            from,
            to,
            promotion,
            ..
        } => {
            let mut s = format!("{}{}", from, to);
            if let Some(role) = promotion {
                s.push(match role {
                    shakmaty::Role::Queen => 'q',
                    shakmaty::Role::Rook => 'r',
                    shakmaty::Role::Bishop => 'b',
                    shakmaty::Role::Knight => 'n',
                    _ => 'q',
                });
            }
            s
        }
        shakmaty::Move::Castle { king, rook } => {
            let king_to = if rook.file() > king.file() {
                shakmaty::Square::from_coords(shakmaty::File::G, king.rank())
            } else {
                shakmaty::Square::from_coords(shakmaty::File::C, king.rank())
            };
            format!("{}{}", king, king_to)
        }
        shakmaty::Move::EnPassant { from, to } => format!("{}{}", from, to),
        shakmaty::Move::Put { .. } => String::new(),
    }
}

pub fn parse_pgn(pgn: &str) -> Vec<ParsedMove> {
    let mut reader = BufferedReader::new_cursor(pgn.as_bytes());
    let mut visitor = GameVisitor::new();
    let result = reader.read_game(&mut visitor);
    match result {
        Ok(Some(moves)) => moves,
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_simple_game() {
        let pgn = "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 *";
        let moves = parse_pgn(pgn);
        assert_eq!(moves.len(), 6);
        assert_eq!(moves[0].san, "e4");
        assert_eq!(moves[0].uci, "e2e4");
        assert_eq!(moves[0].move_number, 1);
        assert_eq!(moves[0].color, Color::White);
        assert_eq!(moves[1].san, "e5");
        assert_eq!(moves[1].uci, "e7e5");
        assert_eq!(moves[1].color, Color::Black);
        assert_eq!(moves[5].san, "a6");
        assert_eq!(moves[5].move_number, 3);
    }

    #[test]
    fn parse_game_with_clocks() {
        let pgn = "1. e4 {[%clk 0:04:59.3]} 1... e5 {[%clk 0:04:58.1]} 2. Nf3 {[%clk 0:04:55.0]} *";
        let moves = parse_pgn(pgn);
        assert_eq!(moves.len(), 3);
        assert!((moves[0].clock_seconds.unwrap() - 299.3).abs() < 0.1);
        assert!((moves[1].clock_seconds.unwrap() - 298.1).abs() < 0.1);
        assert!((moves[2].clock_seconds.unwrap() - 295.0).abs() < 0.1);
    }

    #[test]
    fn parse_game_with_promotion() {
        let pgn = "[FEN \"8/P7/8/8/8/8/8/4K2k w - - 0 1\"]

1. a8=Q *";
        let moves = parse_pgn(pgn);
        assert_eq!(moves.len(), 1);
        assert_eq!(moves[0].uci, "a7a8q");
    }

    #[test]
    fn parse_game_with_castling() {
        let pgn = "1. e4 e5 2. Nf3 Nc6 3. Bc4 Nf6 4. d3 Bc5 5. O-O O-O *";
        let moves = parse_pgn(pgn);
        let white_castle = moves
            .iter()
            .find(|m| m.san == "O-O" && m.color == Color::White)
            .unwrap();
        assert_eq!(white_castle.uci, "e1g1");
    }

    #[test]
    fn parse_empty_pgn() {
        assert!(parse_pgn("").is_empty());
        assert!(parse_pgn("*").is_empty());
    }

    #[test]
    fn fen_before_after_are_different() {
        let moves = parse_pgn("1. e4 e5 *");
        assert_ne!(moves[0].fen_before, moves[0].fen_after);
        assert_eq!(moves[0].fen_after, moves[1].fen_before);
    }
}
