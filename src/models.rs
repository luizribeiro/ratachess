use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeClass {
    Bullet,
    Blitz,
    Rapid,
    Daily,
}

impl TimeClass {
    pub fn from_str_opt(s: &str) -> Option<Self> {
        match s {
            "bullet" => Some(Self::Bullet),
            "blitz" => Some(Self::Blitz),
            "rapid" => Some(Self::Rapid),
            "daily" => Some(Self::Daily),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Bullet => "bullet",
            Self::Blitz => "blitz",
            Self::Rapid => "rapid",
            Self::Daily => "daily",
        }
    }
}

impl fmt::Display for TimeClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    White,
    Black,
}

impl Color {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::White => "white",
            Self::Black => "black",
        }
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameResult {
    Win,
    Loss,
    Draw,
}

impl GameResult {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Win => "win",
            Self::Loss => "loss",
            Self::Draw => "draw",
        }
    }
}

impl fmt::Display for GameResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GamePhase {
    Opening,
    Middlegame,
    Endgame,
}

impl GamePhase {
    pub fn from_str_opt(s: &str) -> Option<Self> {
        match s {
            "opening" => Some(Self::Opening),
            "middlegame" => Some(Self::Middlegame),
            "endgame" => Some(Self::Endgame),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Opening => "opening",
            Self::Middlegame => "middlegame",
            Self::Endgame => "endgame",
        }
    }
}

impl fmt::Display for GamePhase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveClassification {
    Best,
    Excellent,
    Good,
    Inaccuracy,
    Mistake,
    Blunder,
}

impl MoveClassification {
    pub fn from_str_opt(s: &str) -> Option<Self> {
        match s {
            "best" => Some(Self::Best),
            "excellent" => Some(Self::Excellent),
            "good" => Some(Self::Good),
            "inaccuracy" => Some(Self::Inaccuracy),
            "mistake" => Some(Self::Mistake),
            "blunder" => Some(Self::Blunder),
            _ => None,
        }
    }

    pub fn from_eval_loss(loss_cp: i32) -> Self {
        match loss_cp {
            0..=10 => Self::Best,
            11..=25 => Self::Excellent,
            26..=50 => Self::Good,
            51..=100 => Self::Inaccuracy,
            101..=300 => Self::Mistake,
            _ => Self::Blunder,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Best => "best",
            Self::Excellent => "excellent",
            Self::Good => "good",
            Self::Inaccuracy => "inaccuracy",
            Self::Mistake => "mistake",
            Self::Blunder => "blunder",
        }
    }
}

impl fmt::Display for MoveClassification {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone)]
pub struct Game {
    pub uuid: String,
    pub pgn: String,
    pub url: String,
    pub end_time: i64,
    pub time_class: TimeClass,
    pub time_control: String,
    pub eco_code: Option<String>,
    pub opening_name: Option<String>,
    pub user_color: Color,
    pub user_rating: i32,
    pub opponent_rating: i32,
    pub user_result: GameResult,
}

#[derive(Debug, Clone)]
pub struct AnalyzedMove {
    pub game_uuid: String,
    pub move_number: i32,
    pub color: Color,
    pub san: String,
    pub uci: String,
    pub eval_before_cp: Option<i32>,
    pub eval_before_mate: Option<i32>,
    pub eval_after_cp: Option<i32>,
    pub eval_after_mate: Option<i32>,
    pub best_move_uci: String,
    pub classification: MoveClassification,
    pub eval_loss_cp: i32,
    pub phase: GamePhase,
    pub clock_seconds: Option<f64>,
    pub time_spent: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct ParsedMove {
    pub san: String,
    pub uci: String,
    pub fen_before: String,
    pub fen_after: String,
    pub move_number: i32,
    pub color: Color,
    pub clock_seconds: Option<f64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_classification_thresholds() {
        assert_eq!(
            MoveClassification::from_eval_loss(0),
            MoveClassification::Best
        );
        assert_eq!(
            MoveClassification::from_eval_loss(10),
            MoveClassification::Best
        );
        assert_eq!(
            MoveClassification::from_eval_loss(11),
            MoveClassification::Excellent
        );
        assert_eq!(
            MoveClassification::from_eval_loss(25),
            MoveClassification::Excellent
        );
        assert_eq!(
            MoveClassification::from_eval_loss(50),
            MoveClassification::Good
        );
        assert_eq!(
            MoveClassification::from_eval_loss(51),
            MoveClassification::Inaccuracy
        );
        assert_eq!(
            MoveClassification::from_eval_loss(100),
            MoveClassification::Inaccuracy
        );
        assert_eq!(
            MoveClassification::from_eval_loss(101),
            MoveClassification::Mistake
        );
        assert_eq!(
            MoveClassification::from_eval_loss(300),
            MoveClassification::Mistake
        );
        assert_eq!(
            MoveClassification::from_eval_loss(301),
            MoveClassification::Blunder
        );
        assert_eq!(
            MoveClassification::from_eval_loss(1000),
            MoveClassification::Blunder
        );
    }

    #[test]
    fn time_class_round_trip() {
        for tc in [
            TimeClass::Bullet,
            TimeClass::Blitz,
            TimeClass::Rapid,
            TimeClass::Daily,
        ] {
            assert_eq!(TimeClass::from_str_opt(tc.as_str()), Some(tc));
        }
        assert_eq!(TimeClass::from_str_opt("unknown"), None);
    }

    #[test]
    fn game_phase_round_trip() {
        for phase in [
            GamePhase::Opening,
            GamePhase::Middlegame,
            GamePhase::Endgame,
        ] {
            assert_eq!(GamePhase::from_str_opt(phase.as_str()), Some(phase));
        }
        assert_eq!(GamePhase::from_str_opt("unknown"), None);
    }

    #[test]
    fn move_classification_round_trip() {
        for cls in [
            MoveClassification::Best,
            MoveClassification::Excellent,
            MoveClassification::Good,
            MoveClassification::Inaccuracy,
            MoveClassification::Mistake,
            MoveClassification::Blunder,
        ] {
            assert_eq!(MoveClassification::from_str_opt(cls.as_str()), Some(cls));
        }
        assert_eq!(MoveClassification::from_str_opt("unknown"), None);
    }
}
