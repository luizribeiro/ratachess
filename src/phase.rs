use crate::models::GamePhase;

pub fn detect_phase(fen: &str) -> GamePhase {
    let piece_placement = fen.split_whitespace().next().unwrap_or("");
    let material = count_material(piece_placement);

    if material >= 62 {
        GamePhase::Opening
    } else if material <= 26 {
        GamePhase::Endgame
    } else {
        GamePhase::Middlegame
    }
}

fn count_material(placement: &str) -> i32 {
    let mut total = 0;
    for ch in placement.chars() {
        total += match ch {
            'Q' | 'q' => 9,
            'R' | 'r' => 5,
            'B' | 'b' => 3,
            'N' | 'n' => 3,
            'P' | 'p' => 1,
            _ => 0,
        };
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starting_position_is_opening() {
        let fen = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1";
        assert_eq!(detect_phase(fen), GamePhase::Opening);
    }

    #[test]
    fn endgame_with_few_pieces() {
        let fen = "8/5k2/8/8/8/8/5K2/4R3 w - - 0 1";
        assert_eq!(detect_phase(fen), GamePhase::Endgame);
    }

    #[test]
    fn middlegame_with_moderate_material() {
        let fen = "r3k3/pppp4/8/8/8/8/PPPP4/R3K2Q w Qq - 0 1";
        assert_eq!(detect_phase(fen), GamePhase::Middlegame);
    }

    #[test]
    fn material_count_starting() {
        let placement = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR";
        // 2Q(18) + 4R(20) + 4B(12) + 4N(12) + 16P(16) = 78
        assert_eq!(count_material(placement), 78);
    }

    #[test]
    fn empty_board() {
        assert_eq!(
            detect_phase("4k3/8/8/8/8/8/8/4K3 w - - 0 1"),
            GamePhase::Endgame
        );
    }
}
