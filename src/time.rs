use regex::Regex;
use std::sync::LazyLock;

static CLK_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[%clk\s+(\d+):(\d+):(\d+(?:\.\d+)?)\]").unwrap());

pub fn parse_clock_comment(comment: &str) -> Option<f64> {
    let caps = CLK_RE.captures(comment)?;
    let hours: f64 = caps[1].parse().ok()?;
    let minutes: f64 = caps[2].parse().ok()?;
    let seconds: f64 = caps[3].parse().ok()?;
    Some(hours * 3600.0 + minutes * 60.0 + seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_standard_clock() {
        assert!((parse_clock_comment("[%clk 0:04:59.3]").unwrap() - 299.3).abs() < 0.01);
    }

    #[test]
    fn parse_clock_hours() {
        assert!((parse_clock_comment("[%clk 1:30:00]").unwrap() - 5400.0).abs() < 0.01);
    }

    #[test]
    fn parse_clock_no_decimal() {
        assert!((parse_clock_comment("[%clk 0:05:00]").unwrap() - 300.0).abs() < 0.01);
    }

    #[test]
    fn no_clock_returns_none() {
        assert!(parse_clock_comment("just a regular comment").is_none());
    }

    #[test]
    fn clock_embedded_in_text() {
        assert!(
            (parse_clock_comment("some text [%clk 0:01:30.5] more text").unwrap() - 90.5).abs()
                < 0.01
        );
    }
}
