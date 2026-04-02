use crate::engine::{Engine, Eval};
use crate::models::{AnalyzedMove, Color, MoveClassification, ParsedMove};
use crate::phase::detect_phase;

const MATE_CP_EQUIVALENT: i32 = 10000;

pub fn analyze_game(
    engine: &mut Engine,
    moves: &[ParsedMove],
    game_uuid: &str,
    user_color: Color,
    depth: u8,
) -> Result<Vec<AnalyzedMove>, String> {
    if moves.is_empty() {
        return Ok(Vec::new());
    }

    let positions_needed = collect_positions_to_evaluate(moves, user_color);
    let mut eval_cache: std::collections::HashMap<String, Eval> = std::collections::HashMap::new();

    for fen in &positions_needed {
        if !eval_cache.contains_key(fen) {
            eval_cache.insert(fen.clone(), engine.evaluate(fen, depth)?);
        }
    }

    let mut analyzed = Vec::with_capacity(moves.len());
    let mut prev_clock: Option<f64> = None;

    for pm in moves {
        let is_user_move = pm.color == user_color;

        let (classification, eval_loss, eval_before_cp, eval_before_mate, eval_after_cp, eval_after_mate, best_move_uci) =
            if is_user_move {
                let eb = eval_cache.get(&pm.fen_before).unwrap();
                let ea = eval_cache.get(&pm.fen_after).unwrap();

                let norm_before = normalize_eval(&eb.cp, &eb.mate, pm.color);
                let norm_after = normalize_eval(&ea.cp, &ea.mate, pm.color);
                let loss = (norm_before - norm_after).max(0);

                (
                    MoveClassification::from_eval_loss(loss),
                    loss,
                    eb.cp, eb.mate,
                    ea.cp, ea.mate,
                    eb.best_move.clone(),
                )
            } else {
                (MoveClassification::Best, 0, None, None, None, None, String::new())
            };

        let time_spent = match (prev_clock, pm.clock_seconds) {
            (Some(prev), Some(curr)) if prev > curr => Some(prev - curr),
            _ => None,
        };

        analyzed.push(AnalyzedMove {
            game_uuid: game_uuid.to_string(),
            move_number: pm.move_number,
            color: pm.color,
            san: pm.san.clone(),
            uci: pm.uci.clone(),
            eval_before_cp,
            eval_before_mate,
            eval_after_cp,
            eval_after_mate,
            best_move_uci,
            classification,
            eval_loss_cp: eval_loss,
            phase: detect_phase(&pm.fen_before),
            clock_seconds: pm.clock_seconds,
            time_spent,
        });

        if is_user_move {
            prev_clock = pm.clock_seconds;
        }
    }

    Ok(analyzed)
}

fn collect_positions_to_evaluate(moves: &[ParsedMove], user_color: Color) -> Vec<String> {
    let mut fens = Vec::new();
    for pm in moves {
        if pm.color == user_color {
            fens.push(pm.fen_before.clone());
            fens.push(pm.fen_after.clone());
        }
    }
    fens
}

fn normalize_eval(cp: &Option<i32>, mate: &Option<i32>, color: Color) -> i32 {
    let sign = match color {
        Color::White => 1,
        Color::Black => -1,
    };

    if let Some(m) = mate {
        let mate_score = if *m > 0 {
            MATE_CP_EQUIVALENT - m.abs() * 10
        } else {
            -(MATE_CP_EQUIVALENT - m.abs() * 10)
        };
        return mate_score * sign;
    }

    cp.unwrap_or(0) * sign
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_eval_white_positive() {
        assert_eq!(normalize_eval(&Some(50), &None, Color::White), 50);
    }

    #[test]
    fn normalize_eval_black_positive() {
        assert_eq!(normalize_eval(&Some(50), &None, Color::Black), -50);
    }

    #[test]
    fn normalize_eval_mate_white() {
        let result = normalize_eval(&None, &Some(3), Color::White);
        assert!(result > 0);
    }

    #[test]
    fn normalize_eval_mate_black() {
        let result = normalize_eval(&None, &Some(-2), Color::Black);
        assert!(result > 0);
    }

    #[test]
    fn normalize_eval_none() {
        assert_eq!(normalize_eval(&None, &None, Color::White), 0);
    }

    #[test]
    fn collect_only_user_positions() {
        let moves = vec![
            ParsedMove {
                san: "e4".into(), uci: "e2e4".into(),
                fen_before: "start".into(), fen_after: "after_e4".into(),
                move_number: 1, color: Color::White, clock_seconds: None,
            },
            ParsedMove {
                san: "e5".into(), uci: "e7e5".into(),
                fen_before: "after_e4".into(), fen_after: "after_e5".into(),
                move_number: 1, color: Color::Black, clock_seconds: None,
            },
            ParsedMove {
                san: "Nf3".into(), uci: "g1f3".into(),
                fen_before: "after_e5".into(), fen_after: "after_nf3".into(),
                move_number: 2, color: Color::White, clock_seconds: None,
            },
        ];

        let fens = collect_positions_to_evaluate(&moves, Color::White);
        assert_eq!(fens, vec!["start", "after_e4", "after_e5", "after_nf3"]);

        let fens_black = collect_positions_to_evaluate(&moves, Color::Black);
        assert_eq!(fens_black, vec!["after_e4", "after_e5"]);
    }
}
