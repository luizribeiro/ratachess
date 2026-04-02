use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::Span,
    widgets::{Block, Borders, Gauge},
};

use crate::models::{Color as ChessColor, MoveClassification};

pub fn classification_color(cls: MoveClassification) -> Color {
    match cls {
        MoveClassification::Best => Color::Green,
        MoveClassification::Excellent => Color::Cyan,
        MoveClassification::Good => Color::Blue,
        MoveClassification::Inaccuracy => Color::Yellow,
        MoveClassification::Mistake => Color::Rgb(255, 165, 0),
        MoveClassification::Blunder => Color::Red,
    }
}

pub fn classification_annotation(cls: MoveClassification) -> &'static str {
    match cls {
        MoveClassification::Mistake => "?",
        MoveClassification::Blunder => "?!",
        _ => "",
    }
}

pub fn format_eval(cp: Option<i32>, mate: Option<i32>) -> String {
    if let Some(m) = mate {
        format!("M{m}")
    } else if let Some(c) = cp {
        let sign = if c >= 0 { "+" } else { "" };
        format!("{sign}{:.2}", c as f64 / 100.0)
    } else {
        "?".to_string()
    }
}

pub fn format_clock(seconds: Option<f64>) -> String {
    match seconds {
        Some(s) => {
            let mins = (s / 60.0) as u32;
            let secs = (s % 60.0) as u32;
            format!("{mins}:{secs:02}")
        }
        None => "-".to_string(),
    }
}

pub fn parse_initial_clock(time_control: &str) -> Option<f64> {
    time_control
        .split('+')
        .next()?
        .split('/')
        .next_back()?
        .parse::<f64>()
        .ok()
}

pub fn parse_increment(time_control: &str) -> f64 {
    time_control
        .split('+')
        .nth(1)
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0)
}

pub fn draw_eval_bar(frame: &mut Frame, area: Rect, cp: Option<i32>, mate: Option<i32>) {
    let ratio = eval_to_ratio(cp, mate);
    let label = format_eval(cp, mate);

    let gauge = Gauge::default()
        .block(Block::default().borders(Borders::NONE))
        .gauge_style(Style::default().fg(Color::White).bg(Color::DarkGray))
        .ratio(ratio)
        .label(Span::styled(label, Style::default().fg(Color::Black)));

    frame.render_widget(gauge, area);
}

pub fn normalize_display_eval(
    cp: Option<i32>,
    mate: Option<i32>,
    mover: ChessColor,
) -> (Option<i32>, Option<i32>) {
    let flip = mover == ChessColor::White;
    let norm_cp = cp.map(|c| if flip { -c } else { c });
    let norm_mate = mate.map(|m| if flip { -m } else { m });
    (norm_cp, norm_mate)
}

fn eval_to_ratio(cp: Option<i32>, mate: Option<i32>) -> f64 {
    if let Some(m) = mate {
        if m > 0 { 0.95 } else { 0.05 }
    } else if let Some(c) = cp {
        let clamped = (c as f64).clamp(-500.0, 500.0);
        0.5 + clamped / 1000.0
    } else {
        0.5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eval_bar_ratios() {
        assert!((eval_to_ratio(Some(0), None) - 0.5).abs() < 0.001);
        assert!(eval_to_ratio(Some(500), None) > 0.9);
        assert!(eval_to_ratio(Some(-500), None) < 0.1);
        assert!((eval_to_ratio(None, Some(3)) - 0.95).abs() < 0.001);
        assert!((eval_to_ratio(None, Some(-3)) - 0.05).abs() < 0.001);
        assert!((eval_to_ratio(None, None) - 0.5).abs() < 0.001);
    }

    #[test]
    fn format_eval_display() {
        assert_eq!(format_eval(Some(30), None), "+0.30");
        assert_eq!(format_eval(Some(-150), None), "-1.50");
        assert_eq!(format_eval(None, Some(3)), "M3");
        assert_eq!(format_eval(None, Some(-2)), "M-2");
        assert_eq!(format_eval(None, None), "?");
    }

    #[test]
    fn format_clock_display() {
        assert_eq!(format_clock(Some(299.3)), "4:59");
        assert_eq!(format_clock(Some(5.0)), "0:05");
        assert_eq!(format_clock(None), "-");
    }

    #[test]
    fn normalize_display_eval_after_white_move() {
        let (cp, mate) = normalize_display_eval(Some(50), None, ChessColor::White);
        assert_eq!(cp, Some(-50));
        assert_eq!(mate, None);
    }

    #[test]
    fn normalize_display_eval_after_black_move() {
        let (cp, mate) = normalize_display_eval(Some(50), None, ChessColor::Black);
        assert_eq!(cp, Some(50));
        assert_eq!(mate, None);
    }

    #[test]
    fn normalize_display_eval_negative_after_white_move() {
        let (cp, mate) = normalize_display_eval(Some(-50), None, ChessColor::White);
        assert_eq!(cp, Some(50));
        assert_eq!(mate, None);
    }

    #[test]
    fn normalize_display_eval_mate_after_white() {
        let (cp, mate) = normalize_display_eval(None, Some(3), ChessColor::White);
        assert_eq!(cp, None);
        assert_eq!(mate, Some(-3));
    }

    #[test]
    fn normalize_display_eval_mate_after_black() {
        let (cp, mate) = normalize_display_eval(None, Some(3), ChessColor::Black);
        assert_eq!(cp, None);
        assert_eq!(mate, Some(3));
    }

    #[test]
    fn parse_initial_clock_simple() {
        assert_eq!(parse_initial_clock("300"), Some(300.0));
    }

    #[test]
    fn parse_initial_clock_with_increment() {
        assert_eq!(parse_initial_clock("600+5"), Some(600.0));
    }

    #[test]
    fn parse_initial_clock_daily_format() {
        assert_eq!(parse_initial_clock("1/259200"), Some(259200.0));
    }

    #[test]
    fn parse_initial_clock_empty() {
        assert_eq!(parse_initial_clock(""), None);
    }

    #[test]
    fn parse_initial_clock_invalid() {
        assert_eq!(parse_initial_clock("abc"), None);
    }

    #[test]
    fn parse_increment_present() {
        assert_eq!(parse_increment("180+2"), 2.0);
    }

    #[test]
    fn parse_increment_absent() {
        assert_eq!(parse_increment("300"), 0.0);
    }

    #[test]
    fn parse_increment_ten() {
        assert_eq!(parse_increment("900+10"), 10.0);
    }

    #[test]
    fn classification_annotations() {
        assert_eq!(classification_annotation(MoveClassification::Best), "");
        assert_eq!(classification_annotation(MoveClassification::Excellent), "");
        assert_eq!(classification_annotation(MoveClassification::Good), "");
        assert_eq!(
            classification_annotation(MoveClassification::Inaccuracy),
            ""
        );
        assert_eq!(classification_annotation(MoveClassification::Mistake), "?");
        assert_eq!(classification_annotation(MoveClassification::Blunder), "?!");
    }
}
