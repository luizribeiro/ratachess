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

    pub fn label(&self) -> &'static str {
        match self {
            Self::Opening => "Opening",
            Self::Middlegame => "Middlegame",
            Self::Endgame => "Endgame",
        }
    }
}

impl fmt::Display for GamePhase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultDetail {
    Checkmate,
    Timeout,
    Resignation,
    Abandonment,
    Stalemate,
    Agreement,
    Repetition,
    InsufficientMaterial,
    FiftyMoveRule,
    TimeoutVsInsufficient,
}

impl ResultDetail {
    pub fn from_str_opt(s: &str) -> Option<Self> {
        match s {
            "checkmate" => Some(Self::Checkmate),
            "timeout" => Some(Self::Timeout),
            "resignation" => Some(Self::Resignation),
            "abandonment" => Some(Self::Abandonment),
            "stalemate" => Some(Self::Stalemate),
            "agreement" => Some(Self::Agreement),
            "repetition" => Some(Self::Repetition),
            "insufficient" => Some(Self::InsufficientMaterial),
            "50move" => Some(Self::FiftyMoveRule),
            "timeout_vs_insufficient" => Some(Self::TimeoutVsInsufficient),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Checkmate => "checkmate",
            Self::Timeout => "timeout",
            Self::Resignation => "resignation",
            Self::Abandonment => "abandonment",
            Self::Stalemate => "stalemate",
            Self::Agreement => "agreement",
            Self::Repetition => "repetition",
            Self::InsufficientMaterial => "insufficient",
            Self::FiftyMoveRule => "50move",
            Self::TimeoutVsInsufficient => "timeout_vs_insufficient",
        }
    }
}

impl fmt::Display for ResultDetail {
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
    pub user_result_detail: Option<ResultDetail>,
    pub opponent_result_detail: Option<ResultDetail>,
}

impl Game {
    pub fn result_label(&self) -> &'static str {
        match self.user_result {
            GameResult::Win => match self.opponent_result_detail {
                Some(ResultDetail::Checkmate) => "Won \u{2014} checkmate",
                Some(ResultDetail::Timeout) => "Won \u{2014} timeout",
                Some(ResultDetail::Resignation) => "Won \u{2014} resignation",
                Some(ResultDetail::Abandonment) => "Won \u{2014} abandonment",
                _ => "Won",
            },
            GameResult::Loss => match self.user_result_detail {
                Some(ResultDetail::Checkmate) => "Lost \u{2014} checkmate",
                Some(ResultDetail::Timeout) => "Lost \u{2014} timeout",
                Some(ResultDetail::Resignation) => "Lost \u{2014} resignation",
                Some(ResultDetail::Abandonment) => "Lost \u{2014} abandonment",
                _ => "Lost",
            },
            GameResult::Draw => match self.user_result_detail {
                Some(ResultDetail::Stalemate) => "Draw \u{2014} stalemate",
                Some(ResultDetail::Agreement) => "Draw \u{2014} agreement",
                Some(ResultDetail::Repetition) => "Draw \u{2014} repetition",
                Some(ResultDetail::InsufficientMaterial) => "Draw \u{2014} insufficient material",
                Some(ResultDetail::FiftyMoveRule) => "Draw \u{2014} 50-move rule",
                Some(ResultDetail::TimeoutVsInsufficient) => {
                    "Draw \u{2014} timeout vs insufficient"
                }
                _ => "Draw",
            },
        }
    }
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

    fn game_with_result(
        user_result: GameResult,
        user_result_detail: Option<ResultDetail>,
        opponent_result_detail: Option<ResultDetail>,
    ) -> Game {
        Game {
            uuid: String::new(),
            pgn: String::new(),
            url: String::new(),
            end_time: 0,
            time_class: TimeClass::Blitz,
            time_control: String::new(),
            eco_code: None,
            opening_name: None,
            user_color: Color::White,
            user_rating: 0,
            opponent_rating: 0,
            user_result,
            user_result_detail,
            opponent_result_detail,
        }
    }

    #[test]
    fn result_label_win_variants() {
        use ResultDetail::*;
        let cases: [(Option<ResultDetail>, &str); 5] = [
            (Some(Checkmate), "Won \u{2014} checkmate"),
            (Some(Timeout), "Won \u{2014} timeout"),
            (Some(Resignation), "Won \u{2014} resignation"),
            (Some(Abandonment), "Won \u{2014} abandonment"),
            (None, "Won"),
        ];
        for (opp_detail, expected) in cases {
            let g = game_with_result(GameResult::Win, None, opp_detail);
            assert_eq!(g.result_label(), expected, "opp_detail={opp_detail:?}");
        }
    }

    #[test]
    fn result_label_loss_variants() {
        use ResultDetail::*;
        let cases: [(Option<ResultDetail>, &str); 5] = [
            (Some(Checkmate), "Lost \u{2014} checkmate"),
            (Some(Timeout), "Lost \u{2014} timeout"),
            (Some(Resignation), "Lost \u{2014} resignation"),
            (Some(Abandonment), "Lost \u{2014} abandonment"),
            (None, "Lost"),
        ];
        for (user_detail, expected) in cases {
            let g = game_with_result(GameResult::Loss, user_detail, None);
            assert_eq!(g.result_label(), expected, "user_detail={user_detail:?}");
        }
    }

    #[test]
    fn result_label_draw_variants() {
        use ResultDetail::*;
        let cases: [(Option<ResultDetail>, &str); 7] = [
            (Some(Stalemate), "Draw \u{2014} stalemate"),
            (Some(Agreement), "Draw \u{2014} agreement"),
            (Some(Repetition), "Draw \u{2014} repetition"),
            (
                Some(InsufficientMaterial),
                "Draw \u{2014} insufficient material",
            ),
            (Some(FiftyMoveRule), "Draw \u{2014} 50-move rule"),
            (
                Some(TimeoutVsInsufficient),
                "Draw \u{2014} timeout vs insufficient",
            ),
            (None, "Draw"),
        ];
        for (user_detail, expected) in cases {
            let g = game_with_result(GameResult::Draw, user_detail, None);
            assert_eq!(g.result_label(), expected, "user_detail={user_detail:?}");
        }
    }

    #[test]
    fn result_detail_round_trip() {
        for rd in [
            ResultDetail::Checkmate,
            ResultDetail::Timeout,
            ResultDetail::Resignation,
            ResultDetail::Abandonment,
            ResultDetail::Stalemate,
            ResultDetail::Agreement,
            ResultDetail::Repetition,
            ResultDetail::InsufficientMaterial,
            ResultDetail::FiftyMoveRule,
            ResultDetail::TimeoutVsInsufficient,
        ] {
            assert_eq!(ResultDetail::from_str_opt(rd.as_str()), Some(rd));
        }
        assert_eq!(ResultDetail::from_str_opt("unknown"), None);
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
