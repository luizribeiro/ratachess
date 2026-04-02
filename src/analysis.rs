use crate::engine::{Engine, Eval};
use crate::models::{AnalyzedMove, Color, MoveClassification, ParsedMove};
use crate::phase::detect_phase;

const MATE_CP_EQUIVALENT: i32 = 10000;

pub fn analyze_game(
    engine: &mut Engine,
    moves: &[ParsedMove],
    game_uuid: &str,
    depth: u8,
) -> Result<Vec<AnalyzedMove>, String> {
    if moves.is_empty() {
        return Ok(Vec::new());
    }

    let positions_needed = collect_positions_to_evaluate(moves);
    let mut eval_cache: std::collections::HashMap<String, Eval> = std::collections::HashMap::new();

    for fen in &positions_needed {
        if !eval_cache.contains_key(fen) {
            eval_cache.insert(fen.clone(), engine.evaluate(fen, depth)?);
        }
    }

    let mut analyzed = Vec::with_capacity(moves.len());
    let mut prev_clock: Option<f64> = None;

    for pm in moves {
        let eb = eval_cache.get(&pm.fen_before).unwrap();
        let ea = eval_cache.get(&pm.fen_after).unwrap();

        let other_color = match pm.color {
            Color::White => Color::Black,
            Color::Black => Color::White,
        };
        let norm_before = normalize_eval(&eb.cp, &eb.mate, pm.color);
        let norm_after = normalize_eval(&ea.cp, &ea.mate, other_color);
        let loss = (norm_before - norm_after).max(0);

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
            eval_before_cp: eb.cp,
            eval_before_mate: eb.mate,
            eval_after_cp: ea.cp,
            eval_after_mate: ea.mate,
            best_move_uci: eb.best_move.clone(),
            classification: MoveClassification::from_eval_loss(loss),
            eval_loss_cp: loss,
            phase: detect_phase(&pm.fen_before),
            clock_seconds: pm.clock_seconds,
            time_spent,
        });

        prev_clock = pm.clock_seconds;
    }

    Ok(analyzed)
}

fn collect_positions_to_evaluate(moves: &[ParsedMove]) -> Vec<String> {
    let mut fens = Vec::new();
    for pm in moves {
        fens.push(pm.fen_before.clone());
        fens.push(pm.fen_after.clone());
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
    fn eval_loss_zero_when_position_unchanged() {
        let before_cp = Some(30);
        let after_cp = Some(-30);

        let norm_before = normalize_eval(&before_cp, &None, Color::White);
        let norm_after = normalize_eval(&after_cp, &None, Color::Black);
        let loss = (norm_before - norm_after).max(0);
        assert_eq!(loss, 0);
    }

    #[test]
    fn eval_loss_positive_when_blunder() {
        let before_cp = Some(30);
        let after_cp = Some(200);

        let norm_before = normalize_eval(&before_cp, &None, Color::White);
        let norm_after = normalize_eval(&after_cp, &None, Color::Black);
        let loss = (norm_before - norm_after).max(0);
        assert_eq!(loss, 230);
    }

    #[test]
    fn collect_all_positions() {
        let moves = vec![
            ParsedMove {
                san: "e4".into(),
                uci: "e2e4".into(),
                fen_before: "start".into(),
                fen_after: "after_e4".into(),
                move_number: 1,
                color: Color::White,
                clock_seconds: None,
            },
            ParsedMove {
                san: "e5".into(),
                uci: "e7e5".into(),
                fen_before: "after_e4".into(),
                fen_after: "after_e5".into(),
                move_number: 1,
                color: Color::Black,
                clock_seconds: None,
            },
            ParsedMove {
                san: "Nf3".into(),
                uci: "g1f3".into(),
                fen_before: "after_e5".into(),
                fen_after: "after_nf3".into(),
                move_number: 2,
                color: Color::White,
                clock_seconds: None,
            },
        ];

        let fens = collect_positions_to_evaluate(&moves);
        assert_eq!(
            fens,
            vec![
                "start",
                "after_e4",
                "after_e4",
                "after_e5",
                "after_e5",
                "after_nf3",
            ]
        );
    }
}
