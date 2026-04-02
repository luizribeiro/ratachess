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

    let mut evals: Vec<Eval> = Vec::with_capacity(moves.len() + 1);
    for pm in moves {
        evals.push(engine.evaluate(&pm.fen_before, depth)?);
    }
    evals.push(engine.evaluate(&moves.last().unwrap().fen_after, depth)?);

    let mut analyzed = Vec::with_capacity(moves.len());
    let mut prev_clock: Option<f64> = None;

    for (i, pm) in moves.iter().enumerate() {
        let eval_before = &evals[i];
        let eval_after = &evals[i + 1];

        let norm_before = normalize_eval(&eval_before.cp, &eval_before.mate, pm.color);
        let norm_after = normalize_eval(&eval_after.cp, &eval_after.mate, pm.color);
        let eval_loss = (norm_before - norm_after).max(0);

        let classification = if pm.color == user_color {
            MoveClassification::from_eval_loss(eval_loss)
        } else {
            MoveClassification::Best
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
            eval_before_cp: eval_before.cp,
            eval_before_mate: eval_before.mate,
            eval_after_cp: eval_after.cp,
            eval_after_mate: eval_after.mate,
            best_move_uci: eval_before.best_move.clone(),
            classification,
            eval_loss_cp: eval_loss,
            phase: detect_phase(&pm.fen_before),
            clock_seconds: pm.clock_seconds,
            time_spent,
        });

        if pm.color == user_color {
            prev_clock = pm.clock_seconds;
        }
    }

    Ok(analyzed)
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
}
