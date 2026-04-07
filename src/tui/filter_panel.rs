use ratatui::{
    Frame,
    crossterm::event::KeyCode,
    layout::{Constraint, Layout, Rect},
    style::{Color as TuiColor, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
};

use super::state::App;
use crate::models::{
    AnalyzedFilter, Color, Filters, GameResult, Provider, ResultDetail, TimeClass,
};

pub const ROW_COUNT: usize = 15;

const TIME_CLASSES: [TimeClass; 4] = [
    TimeClass::Bullet,
    TimeClass::Blitz,
    TimeClass::Rapid,
    TimeClass::Daily,
];
const RESULTS: [GameResult; 3] = [GameResult::Win, GameResult::Loss, GameResult::Draw];
const COLORS: [Color; 2] = [Color::White, Color::Black];
const RESULT_DETAILS: [ResultDetail; 10] = [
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
];
const PROVIDERS: [Provider; 2] = [Provider::Chesscom, Provider::Lichess];

#[derive(Default, Debug, Clone)]
pub struct FilterPanelState {
    pub focused_row: usize,
    pub multi_cursor: usize,
    pub editing: bool,
    pub date_from_buf: String,
    pub date_to_buf: String,
    pub user_rating_min_buf: String,
    pub user_rating_max_buf: String,
    pub opp_rating_min_buf: String,
    pub opp_rating_max_buf: String,
    pub min_blunders_buf: String,
}

impl FilterPanelState {
    pub fn from_filters(filters: &Filters) -> Self {
        Self {
            date_from_buf: filters
                .date_from
                .map(format_unix_to_yyyymmdd)
                .unwrap_or_default(),
            date_to_buf: filters
                .date_to
                .map(format_unix_to_yyyymmdd)
                .unwrap_or_default(),
            user_rating_min_buf: filters
                .user_rating_min
                .map(|n| n.to_string())
                .unwrap_or_default(),
            user_rating_max_buf: filters
                .user_rating_max
                .map(|n| n.to_string())
                .unwrap_or_default(),
            opp_rating_min_buf: filters
                .opp_rating_min
                .map(|n| n.to_string())
                .unwrap_or_default(),
            opp_rating_max_buf: filters
                .opp_rating_max
                .map(|n| n.to_string())
                .unwrap_or_default(),
            min_blunders_buf: filters
                .min_blunders
                .map(|n| n.to_string())
                .unwrap_or_default(),
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    MultiSelect,
    Cycle,
    Numeric,
    Text,
    Date,
}

pub fn row_kind(idx: usize) -> RowKind {
    match idx {
        0..=3 | 14 => RowKind::MultiSelect,
        4 => RowKind::Cycle,
        5 | 6 => RowKind::Date,
        7..=10 | 13 => RowKind::Numeric,
        11 | 12 => RowKind::Text,
        _ => RowKind::Text,
    }
}

pub fn row_count() -> usize {
    ROW_COUNT
}

fn row_label(idx: usize) -> &'static str {
    match idx {
        0 => "Time class",
        1 => "Result",
        2 => "Detail",
        3 => "Color",
        4 => "Analyzed",
        5 => "Date from",
        6 => "Date to",
        7 => "My rating min",
        8 => "My rating max",
        9 => "Opp rating min",
        10 => "Opp rating max",
        11 => "Opening",
        12 => "Time control",
        13 => "Min blunders",
        14 => "Website",
        _ => "?",
    }
}

fn time_class_label(tc: TimeClass) -> &'static str {
    match tc {
        TimeClass::Bullet => "Bullet",
        TimeClass::Blitz => "Blitz",
        TimeClass::Rapid => "Rapid",
        TimeClass::Daily => "Daily",
    }
}

fn result_chip_label(r: GameResult) -> &'static str {
    match r {
        GameResult::Win => "Win",
        GameResult::Loss => "Loss",
        GameResult::Draw => "Draw",
    }
}

fn color_label(c: Color) -> &'static str {
    match c {
        Color::White => "White",
        Color::Black => "Black",
    }
}

fn result_detail_label(d: ResultDetail) -> &'static str {
    match d {
        ResultDetail::Checkmate => "Checkmate",
        ResultDetail::Timeout => "Timeout",
        ResultDetail::Resignation => "Resigned",
        ResultDetail::Abandonment => "Abandoned",
        ResultDetail::Stalemate => "Stalemate",
        ResultDetail::Agreement => "Agreement",
        ResultDetail::Repetition => "Repetition",
        ResultDetail::InsufficientMaterial => "Insufficient",
        ResultDetail::FiftyMoveRule => "50-move",
        ResultDetail::TimeoutVsInsufficient => "Timeout/Insuf",
    }
}

fn multi_chip_count(row: usize) -> usize {
    match row {
        0 => TIME_CLASSES.len(),
        1 => RESULTS.len(),
        2 => RESULT_DETAILS.len(),
        3 => COLORS.len(),
        14 => PROVIDERS.len(),
        _ => 0,
    }
}

pub fn parse_date_yyyymmdd(s: &str) -> Option<i64> {
    use chrono::{NaiveDate, TimeZone, Utc};
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    let nd = NaiveDate::parse_from_str(trimmed, "%Y-%m-%d").ok()?;
    let dt = nd.and_hms_opt(0, 0, 0)?;
    Some(Utc.from_utc_datetime(&dt).timestamp())
}

fn format_unix_to_yyyymmdd(ts: i64) -> String {
    chrono::DateTime::from_timestamp(ts, 0)
        .map(|dt| dt.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

fn parse_int(s: &str) -> Option<i32> {
    let s = s.trim();
    if s.is_empty() { None } else { s.parse().ok() }
}

pub fn draw(frame: &mut Frame, area: Rect, app: &App) {
    let panel = match app.filter_panel.as_ref() {
        Some(p) => p,
        None => return,
    };
    let filters = &app.games_state.filters;

    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Filters ")
        .border_style(Style::default().fg(TuiColor::Cyan));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let layout = Layout::vertical([Constraint::Min(1), Constraint::Length(2)]).split(inner);
    let content_width = layout[0].width;

    let mut lines: Vec<Line> = Vec::new();
    for row in 0..row_count() {
        push_row_lines(&mut lines, row, panel, filters, content_width);
    }
    frame.render_widget(Paragraph::new(lines), layout[0]);

    let hints = if panel.editing {
        vec![
            Span::styled("Enter/Esc", Style::default().fg(TuiColor::Cyan)),
            Span::raw(" done editing"),
        ]
    } else {
        vec![
            Span::styled("R", Style::default().fg(TuiColor::Cyan)),
            Span::raw(" reset · "),
            Span::styled("/", Style::default().fg(TuiColor::Cyan)),
            Span::raw(" close · "),
            Span::styled("Enter", Style::default().fg(TuiColor::Cyan)),
            Span::raw(" edit"),
        ]
    };
    let footer = vec![
        Line::from(vec![
            Span::styled("→ ", Style::default().fg(TuiColor::Green)),
            Span::raw(format!("{} games match", app.games_state.games.len())),
        ]),
        Line::from(hints),
    ];
    frame.render_widget(Paragraph::new(footer), layout[1]);
}

fn row_is_empty(row: usize, filters: &Filters) -> bool {
    match row {
        0 => filters.time_classes.is_empty(),
        1 => filters.results.is_empty(),
        2 => filters.result_details.is_empty(),
        3 => filters.colors.is_empty(),
        4 => filters.analyzed == AnalyzedFilter::All,
        5 => filters.date_from.is_none(),
        6 => filters.date_to.is_none(),
        7 => filters.user_rating_min.is_none(),
        8 => filters.user_rating_max.is_none(),
        9 => filters.opp_rating_min.is_none(),
        10 => filters.opp_rating_max.is_none(),
        11 => filters.opening_query.is_empty(),
        12 => filters.time_control_query.is_empty(),
        13 => filters.min_blunders.is_none(),
        14 => filters.providers.is_empty(),
        _ => true,
    }
}

fn push_row_lines(
    lines: &mut Vec<Line<'static>>,
    row: usize,
    panel: &FilterPanelState,
    filters: &Filters,
    width: u16,
) {
    let focused = panel.focused_row == row;
    let empty = row_is_empty(row, filters);
    let prefix = if focused { "▶ " } else { "  " };
    let label_style = if focused {
        Style::default()
            .fg(TuiColor::White)
            .add_modifier(Modifier::BOLD)
    } else if empty {
        Style::default().fg(TuiColor::DarkGray)
    } else {
        Style::default().fg(TuiColor::Gray)
    };

    if empty && !focused {
        lines.push(Line::from(vec![
            Span::raw(prefix),
            Span::styled(row_label(row), label_style),
        ]));
        return;
    }

    match row_kind(row) {
        RowKind::MultiSelect => {
            lines.push(Line::from(vec![
                Span::raw(prefix),
                Span::styled(row_label(row), label_style),
            ]));
            push_multi_chip_lines(lines, row, panel, filters, focused, width);
        }
        RowKind::Cycle => {
            lines.push(Line::from(vec![
                Span::raw(prefix),
                Span::styled(format!("{}: ", row_label(row)), label_style),
                Span::styled(
                    filters.analyzed.label(),
                    Style::default().fg(TuiColor::Yellow),
                ),
            ]));
        }
        _ => {
            let buf = read_buffer(row, panel, filters);
            let editing = focused && panel.editing;
            let display = if buf.is_empty() && !editing {
                "(none)".to_string()
            } else {
                buf.to_string()
            };
            let value_style = if editing {
                Style::default().fg(TuiColor::Black).bg(TuiColor::Yellow)
            } else if focused {
                Style::default().fg(TuiColor::Yellow).bg(TuiColor::DarkGray)
            } else {
                Style::default().fg(TuiColor::Yellow)
            };
            let mut spans = vec![
                Span::raw(prefix),
                Span::styled(format!("{}: ", row_label(row)), label_style),
                Span::styled(display, value_style),
            ];
            if editing {
                spans.push(Span::styled("▋", Style::default().fg(TuiColor::Yellow)));
            }
            lines.push(Line::from(spans));
        }
    }
}

fn push_multi_chip_lines(
    lines: &mut Vec<Line<'static>>,
    row: usize,
    panel: &FilterPanelState,
    filters: &Filters,
    focused: bool,
    width: u16,
) {
    let count = multi_chip_count(row);
    if count == 0 {
        return;
    }
    const INDENT: u16 = 4;
    let max_width = width.saturating_sub(INDENT);
    let mut current: Vec<Span<'static>> = vec![Span::raw("    ")];
    let mut current_width: u16 = 0;

    for i in 0..count {
        let (label, selected) = chip_at(row, i, filters);
        let chip_text = format!(" {label} ");
        let chip_width = chip_text.chars().count() as u16;

        if current_width > 0 && current_width + chip_width > max_width {
            lines.push(Line::from(std::mem::take(&mut current)));
            current.push(Span::raw("    "));
            current_width = 0;
        }

        let mut style = if selected {
            Style::default().fg(TuiColor::Black).bg(TuiColor::Green)
        } else {
            Style::default().fg(TuiColor::DarkGray)
        };
        if focused && panel.multi_cursor == i {
            style = style.add_modifier(Modifier::REVERSED);
        }
        current.push(Span::styled(chip_text, style));
        current_width += chip_width;
    }
    if current_width > 0 {
        lines.push(Line::from(current));
    }
}

fn chip_at(row: usize, idx: usize, filters: &Filters) -> (&'static str, bool) {
    match row {
        0 => {
            let tc = TIME_CLASSES[idx];
            (time_class_label(tc), filters.time_classes.contains(&tc))
        }
        1 => {
            let r = RESULTS[idx];
            (result_chip_label(r), filters.results.contains(&r))
        }
        2 => {
            let d = RESULT_DETAILS[idx];
            (result_detail_label(d), filters.result_details.contains(&d))
        }
        3 => {
            let c = COLORS[idx];
            (color_label(c), filters.colors.contains(&c))
        }
        14 => {
            let p = PROVIDERS[idx];
            (p.label(), filters.providers.contains(&p))
        }
        _ => ("", false),
    }
}

fn read_buffer<'a>(row: usize, panel: &'a FilterPanelState, filters: &'a Filters) -> &'a str {
    match row {
        5 => &panel.date_from_buf,
        6 => &panel.date_to_buf,
        7 => &panel.user_rating_min_buf,
        8 => &panel.user_rating_max_buf,
        9 => &panel.opp_rating_min_buf,
        10 => &panel.opp_rating_max_buf,
        11 => &filters.opening_query,
        12 => &filters.time_control_query,
        13 => &panel.min_blunders_buf,
        _ => "",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Nothing,
    Refilter,
    ClosePanel,
}

pub fn handle_input(app: &mut App, key: KeyCode) {
    let outcome = {
        let Some(panel) = app.filter_panel.as_mut() else {
            return;
        };
        let filters = &mut app.games_state.filters;
        handle_panel_key(panel, filters, key)
    };
    match outcome {
        Outcome::Nothing => {}
        Outcome::Refilter => app.apply_filters(),
        Outcome::ClosePanel => app.filter_panel = None,
    }
}

fn handle_panel_key(panel: &mut FilterPanelState, filters: &mut Filters, key: KeyCode) -> Outcome {
    if panel.editing {
        return handle_edit_mode_key(panel, filters, key);
    }

    match key {
        KeyCode::Esc | KeyCode::Char('/') => return Outcome::ClosePanel,
        KeyCode::Char('R') => {
            *panel = FilterPanelState::default();
            *filters = Filters::default();
            return Outcome::Refilter;
        }
        KeyCode::Enter => {
            if is_editable(panel.focused_row) {
                panel.editing = true;
            }
            return Outcome::Nothing;
        }
        _ => {}
    }

    if handle_inner(panel, filters, key) {
        Outcome::Refilter
    } else {
        Outcome::Nothing
    }
}

fn handle_edit_mode_key(
    panel: &mut FilterPanelState,
    filters: &mut Filters,
    key: KeyCode,
) -> Outcome {
    match key {
        KeyCode::Enter | KeyCode::Esc => {
            panel.editing = false;
            Outcome::Nothing
        }
        _ => {
            let row = panel.focused_row;
            if handle_text_input_event(panel, filters, row, key) {
                Outcome::Refilter
            } else {
                Outcome::Nothing
            }
        }
    }
}

fn is_editable(row: usize) -> bool {
    matches!(
        row_kind(row),
        RowKind::Text | RowKind::Date | RowKind::Numeric
    )
}

fn handle_inner(panel: &mut FilterPanelState, filters: &mut Filters, key: KeyCode) -> bool {
    match key {
        KeyCode::Up | KeyCode::Char('k') => {
            panel.focused_row = panel.focused_row.saturating_sub(1);
            panel.multi_cursor = 0;
            return false;
        }
        KeyCode::Down | KeyCode::Char('j') => {
            if panel.focused_row + 1 < row_count() {
                panel.focused_row += 1;
            }
            panel.multi_cursor = 0;
            return false;
        }
        _ => {}
    }

    let row = panel.focused_row;
    match row_kind(row) {
        RowKind::MultiSelect => handle_multi_input(panel, filters, row, key),
        RowKind::Cycle => handle_cycle_input(filters, key),
        _ => false,
    }
}

fn handle_multi_input(
    panel: &mut FilterPanelState,
    filters: &mut Filters,
    row: usize,
    key: KeyCode,
) -> bool {
    let count = multi_chip_count(row);
    if count == 0 {
        return false;
    }
    match key {
        KeyCode::Left | KeyCode::Char('h') => {
            panel.multi_cursor = if panel.multi_cursor == 0 {
                count - 1
            } else {
                panel.multi_cursor - 1
            };
            false
        }
        KeyCode::Right | KeyCode::Char('l') => {
            panel.multi_cursor = (panel.multi_cursor + 1) % count;
            false
        }
        KeyCode::Char(' ') => {
            toggle_multi(filters, row, panel.multi_cursor);
            true
        }
        _ => false,
    }
}

fn toggle_multi(filters: &mut Filters, row: usize, idx: usize) {
    match row {
        0 => toggle_in_vec(&mut filters.time_classes, TIME_CLASSES[idx]),
        1 => toggle_in_vec(&mut filters.results, RESULTS[idx]),
        2 => toggle_in_vec(&mut filters.result_details, RESULT_DETAILS[idx]),
        3 => toggle_in_vec(&mut filters.colors, COLORS[idx]),
        14 => toggle_in_vec(&mut filters.providers, PROVIDERS[idx]),
        _ => {}
    }
}

fn toggle_in_vec<T: PartialEq + Copy>(vec: &mut Vec<T>, value: T) {
    if let Some(pos) = vec.iter().position(|x| *x == value) {
        vec.remove(pos);
    } else {
        vec.push(value);
    }
}

fn handle_cycle_input(filters: &mut Filters, key: KeyCode) -> bool {
    if matches!(key, KeyCode::Char(' ')) {
        filters.analyzed = filters.analyzed.next();
        true
    } else {
        false
    }
}

fn handle_text_input_event(
    panel: &mut FilterPanelState,
    filters: &mut Filters,
    row: usize,
    key: KeyCode,
) -> bool {
    let kind = row_kind(row);
    let mutated = match row {
        5 => mutate_string(&mut panel.date_from_buf, key, kind),
        6 => mutate_string(&mut panel.date_to_buf, key, kind),
        7 => mutate_string(&mut panel.user_rating_min_buf, key, kind),
        8 => mutate_string(&mut panel.user_rating_max_buf, key, kind),
        9 => mutate_string(&mut panel.opp_rating_min_buf, key, kind),
        10 => mutate_string(&mut panel.opp_rating_max_buf, key, kind),
        11 => mutate_string(&mut filters.opening_query, key, kind),
        12 => mutate_string(&mut filters.time_control_query, key, kind),
        13 => mutate_string(&mut panel.min_blunders_buf, key, kind),
        _ => false,
    };
    if mutated {
        filters.date_from = parse_date_yyyymmdd(&panel.date_from_buf);
        filters.date_to = parse_date_yyyymmdd(&panel.date_to_buf);
        filters.user_rating_min = parse_int(&panel.user_rating_min_buf);
        filters.user_rating_max = parse_int(&panel.user_rating_max_buf);
        filters.opp_rating_min = parse_int(&panel.opp_rating_min_buf);
        filters.opp_rating_max = parse_int(&panel.opp_rating_max_buf);
        filters.min_blunders = parse_int(&panel.min_blunders_buf);
    }
    mutated
}

fn mutate_string(buf: &mut String, key: KeyCode, kind: RowKind) -> bool {
    match key {
        KeyCode::Backspace => buf.pop().is_some(),
        KeyCode::Char(c) => {
            let allowed = match kind {
                RowKind::Numeric => c.is_ascii_digit(),
                RowKind::Date => c.is_ascii_digit() || c == '-',
                RowKind::Text => !c.is_control(),
                _ => false,
            };
            if allowed {
                buf.push(c);
                true
            } else {
                false
            }
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_date_valid() {
        let ts = parse_date_yyyymmdd("2024-03-15").unwrap();
        assert_eq!(ts, 1710460800);
    }

    #[test]
    fn parse_date_invalid_returns_none() {
        assert!(parse_date_yyyymmdd("").is_none());
        assert!(parse_date_yyyymmdd("2024-03").is_none());
        assert!(parse_date_yyyymmdd("not-a-date").is_none());
        assert!(parse_date_yyyymmdd("2024/03/15").is_none());
        assert!(parse_date_yyyymmdd("2024-13-01").is_none());
    }

    #[test]
    fn format_and_parse_date_round_trip() {
        let s = format_unix_to_yyyymmdd(1710460800);
        assert_eq!(s, "2024-03-15");
        assert_eq!(parse_date_yyyymmdd(&s), Some(1710460800));
    }

    #[test]
    fn parse_int_handles_empty_and_invalid() {
        assert_eq!(parse_int(""), None);
        assert_eq!(parse_int("  "), None);
        assert_eq!(parse_int("abc"), None);
        assert_eq!(parse_int("1500"), Some(1500));
    }

    #[test]
    fn row_count_is_fifteen() {
        assert_eq!(row_count(), 15);
    }

    #[test]
    fn row_kind_assigns_correctly() {
        assert_eq!(row_kind(0), RowKind::MultiSelect); // Time class
        assert_eq!(row_kind(1), RowKind::MultiSelect); // Result
        assert_eq!(row_kind(2), RowKind::MultiSelect); // Detail
        assert_eq!(row_kind(3), RowKind::MultiSelect); // Color
        assert_eq!(row_kind(4), RowKind::Cycle); // Analyzed
        assert_eq!(row_kind(5), RowKind::Date); // Date from
        assert_eq!(row_kind(6), RowKind::Date); // Date to
        assert_eq!(row_kind(7), RowKind::Numeric); // My rating min
        assert_eq!(row_kind(10), RowKind::Numeric); // Opp rating max
        assert_eq!(row_kind(11), RowKind::Text); // Opening
        assert_eq!(row_kind(12), RowKind::Text); // Time control
        assert_eq!(row_kind(13), RowKind::Numeric); // Min blunders
        assert_eq!(row_kind(14), RowKind::MultiSelect); // Website
    }

    #[test]
    fn detail_row_is_after_result() {
        // Detail must sit at row 2, immediately after Result.
        assert_eq!(row_label(1), "Result");
        assert_eq!(row_label(2), "Detail");
        assert_eq!(multi_chip_count(2), RESULT_DETAILS.len());
    }

    #[test]
    fn detail_labels_are_full_words() {
        for d in RESULT_DETAILS {
            let label = result_detail_label(d);
            assert!(label.len() >= 7, "label '{label}' is too short");
        }
    }

    #[test]
    fn row_is_empty_for_default_filters() {
        let filters = Filters::default();
        for row in 0..row_count() {
            assert!(row_is_empty(row, &filters), "row {row} should be empty");
        }
    }

    #[test]
    fn row_is_empty_detects_each_dimension() {
        let cases: Vec<(usize, Filters)> = vec![
            (
                0,
                Filters {
                    time_classes: vec![TimeClass::Blitz],
                    ..Default::default()
                },
            ),
            (
                1,
                Filters {
                    results: vec![GameResult::Win],
                    ..Default::default()
                },
            ),
            (
                2,
                Filters {
                    result_details: vec![ResultDetail::Checkmate],
                    ..Default::default()
                },
            ),
            (
                3,
                Filters {
                    colors: vec![Color::White],
                    ..Default::default()
                },
            ),
            (
                4,
                Filters {
                    analyzed: AnalyzedFilter::Analyzed,
                    ..Default::default()
                },
            ),
            (
                5,
                Filters {
                    date_from: Some(0),
                    ..Default::default()
                },
            ),
            (
                7,
                Filters {
                    user_rating_min: Some(1500),
                    ..Default::default()
                },
            ),
            (
                11,
                Filters {
                    opening_query: "sicilian".to_string(),
                    ..Default::default()
                },
            ),
            (
                13,
                Filters {
                    min_blunders: Some(1),
                    ..Default::default()
                },
            ),
            (
                14,
                Filters {
                    providers: vec![Provider::Lichess],
                    ..Default::default()
                },
            ),
        ];
        for (row, filters) in cases {
            assert!(
                !row_is_empty(row, &filters),
                "row {row} should not be empty"
            );
        }
    }

    #[test]
    fn multi_cursor_wraps_right() {
        let mut panel = FilterPanelState::default();
        let mut filters = Filters::default();
        // 4 chips on time class row
        for _ in 0..4 {
            handle_multi_input(&mut panel, &mut filters, 0, KeyCode::Right);
        }
        assert_eq!(panel.multi_cursor, 0);
        handle_multi_input(&mut panel, &mut filters, 0, KeyCode::Right);
        assert_eq!(panel.multi_cursor, 1);
    }

    #[test]
    fn multi_cursor_wraps_left() {
        let mut panel = FilterPanelState::default();
        let mut filters = Filters::default();
        handle_multi_input(&mut panel, &mut filters, 0, KeyCode::Left);
        assert_eq!(panel.multi_cursor, 3);
    }

    #[test]
    fn space_toggles_multi_select() {
        let mut panel = FilterPanelState::default();
        let mut filters = Filters::default();
        // cursor at 0 = Bullet
        let changed = handle_multi_input(&mut panel, &mut filters, 0, KeyCode::Char(' '));
        assert!(changed);
        assert_eq!(filters.time_classes, vec![TimeClass::Bullet]);
        // toggle off
        handle_multi_input(&mut panel, &mut filters, 0, KeyCode::Char(' '));
        assert!(filters.time_classes.is_empty());
    }

    #[test]
    fn cycle_space_advances_analyzed_filter() {
        let mut filters = Filters::default();
        assert_eq!(filters.analyzed, AnalyzedFilter::All);
        handle_cycle_input(&mut filters, KeyCode::Char(' '));
        assert_eq!(filters.analyzed, AnalyzedFilter::Analyzed);
        handle_cycle_input(&mut filters, KeyCode::Char(' '));
        assert_eq!(filters.analyzed, AnalyzedFilter::Unanalyzed);
        handle_cycle_input(&mut filters, KeyCode::Char(' '));
        assert_eq!(filters.analyzed, AnalyzedFilter::All);
    }

    #[test]
    fn numeric_rejects_non_digits() {
        let mut buf = String::new();
        assert!(!mutate_string(
            &mut buf,
            KeyCode::Char('a'),
            RowKind::Numeric
        ));
        assert_eq!(buf, "");
        assert!(!mutate_string(
            &mut buf,
            KeyCode::Char('-'),
            RowKind::Numeric
        ));
        assert_eq!(buf, "");
        assert!(mutate_string(
            &mut buf,
            KeyCode::Char('5'),
            RowKind::Numeric
        ));
        assert_eq!(buf, "5");
        assert!(mutate_string(
            &mut buf,
            KeyCode::Char('0'),
            RowKind::Numeric
        ));
        assert_eq!(buf, "50");
    }

    #[test]
    fn date_accepts_digits_and_dash_only() {
        let mut buf = String::new();
        assert!(mutate_string(&mut buf, KeyCode::Char('2'), RowKind::Date));
        assert!(mutate_string(&mut buf, KeyCode::Char('-'), RowKind::Date));
        assert_eq!(buf, "2-");
        assert!(!mutate_string(&mut buf, KeyCode::Char('a'), RowKind::Date));
        assert_eq!(buf, "2-");
    }

    #[test]
    fn text_accepts_arbitrary_characters() {
        let mut buf = String::new();
        assert!(mutate_string(&mut buf, KeyCode::Char('s'), RowKind::Text));
        assert!(mutate_string(&mut buf, KeyCode::Char('i'), RowKind::Text));
        assert!(mutate_string(&mut buf, KeyCode::Char(' '), RowKind::Text));
        assert_eq!(buf, "si ");
    }

    #[test]
    fn backspace_removes_last_char() {
        let mut buf = "abc".to_string();
        assert!(mutate_string(&mut buf, KeyCode::Backspace, RowKind::Text));
        assert_eq!(buf, "ab");
        let mut empty = String::new();
        assert!(!mutate_string(
            &mut empty,
            KeyCode::Backspace,
            RowKind::Text
        ));
    }

    #[test]
    fn text_input_syncs_numeric_buffer_to_filter() {
        let mut panel = FilterPanelState::default();
        let mut filters = Filters::default();
        // Row 7 = my rating min
        handle_text_input_event(&mut panel, &mut filters, 7, KeyCode::Char('1'));
        handle_text_input_event(&mut panel, &mut filters, 7, KeyCode::Char('5'));
        handle_text_input_event(&mut panel, &mut filters, 7, KeyCode::Char('0'));
        handle_text_input_event(&mut panel, &mut filters, 7, KeyCode::Char('0'));
        assert_eq!(panel.user_rating_min_buf, "1500");
        assert_eq!(filters.user_rating_min, Some(1500));
    }

    #[test]
    fn text_input_partial_date_yields_none() {
        let mut panel = FilterPanelState::default();
        let mut filters = Filters::default();
        // Row 5 = date from
        handle_text_input_event(&mut panel, &mut filters, 5, KeyCode::Char('2'));
        handle_text_input_event(&mut panel, &mut filters, 5, KeyCode::Char('0'));
        handle_text_input_event(&mut panel, &mut filters, 5, KeyCode::Char('2'));
        handle_text_input_event(&mut panel, &mut filters, 5, KeyCode::Char('4'));
        assert_eq!(panel.date_from_buf, "2024");
        assert_eq!(filters.date_from, None);
    }

    #[test]
    fn text_input_writes_directly_to_filter_strings() {
        let mut panel = FilterPanelState::default();
        let mut filters = Filters::default();
        // Row 11 = opening
        for c in "sicilian".chars() {
            handle_text_input_event(&mut panel, &mut filters, 11, KeyCode::Char(c));
        }
        assert_eq!(filters.opening_query, "sicilian");
    }

    #[test]
    fn enter_on_text_row_starts_editing() {
        let mut panel = FilterPanelState {
            focused_row: 11,
            ..Default::default()
        };
        let mut filters = Filters::default();
        let outcome = handle_panel_key(&mut panel, &mut filters, KeyCode::Enter);
        assert_eq!(outcome, Outcome::Nothing);
        assert!(panel.editing);
    }

    #[test]
    fn enter_on_multi_row_does_not_start_editing() {
        let mut panel = FilterPanelState::default();
        let mut filters = Filters::default();
        handle_panel_key(&mut panel, &mut filters, KeyCode::Enter);
        assert!(!panel.editing);
    }

    #[test]
    fn enter_in_edit_mode_exits_editing() {
        let mut panel = FilterPanelState {
            focused_row: 11,
            editing: true,
            ..Default::default()
        };
        let mut filters = Filters::default();
        let outcome = handle_panel_key(&mut panel, &mut filters, KeyCode::Enter);
        assert_eq!(outcome, Outcome::Nothing);
        assert!(!panel.editing);
    }

    #[test]
    fn esc_in_edit_mode_exits_editing_only() {
        let mut panel = FilterPanelState {
            focused_row: 11,
            editing: true,
            ..Default::default()
        };
        let mut filters = Filters::default();
        let outcome = handle_panel_key(&mut panel, &mut filters, KeyCode::Esc);
        assert_eq!(outcome, Outcome::Nothing);
        assert!(!panel.editing);
    }

    #[test]
    fn esc_in_normal_mode_closes_panel() {
        let mut panel = FilterPanelState::default();
        let mut filters = Filters::default();
        let outcome = handle_panel_key(&mut panel, &mut filters, KeyCode::Esc);
        assert_eq!(outcome, Outcome::ClosePanel);
    }

    #[test]
    fn typing_in_edit_mode_writes_to_buffer_not_navigation() {
        let mut panel = FilterPanelState {
            focused_row: 11,
            editing: true,
            ..Default::default()
        };
        let mut filters = Filters::default();
        // 'j' should be typed into the opening query, not move focus
        handle_panel_key(&mut panel, &mut filters, KeyCode::Char('j'));
        assert_eq!(panel.focused_row, 11);
        assert_eq!(filters.opening_query, "j");
    }

    #[test]
    fn slash_in_edit_mode_does_not_close_panel() {
        let mut panel = FilterPanelState {
            focused_row: 11,
            editing: true,
            ..Default::default()
        };
        let mut filters = Filters::default();
        let outcome = handle_panel_key(&mut panel, &mut filters, KeyCode::Char('/'));
        assert_ne!(outcome, Outcome::ClosePanel);
        assert!(panel.editing);
        assert_eq!(filters.opening_query, "/");
    }

    #[test]
    fn typing_in_edit_mode_returns_refilter() {
        let mut panel = FilterPanelState {
            focused_row: 11,
            editing: true,
            ..Default::default()
        };
        let mut filters = Filters::default();
        let outcome = handle_panel_key(&mut panel, &mut filters, KeyCode::Char('a'));
        assert_eq!(outcome, Outcome::Refilter);
    }

    #[test]
    fn r_in_edit_mode_does_not_reset_filters() {
        let mut filters = Filters {
            user_rating_min: Some(1500),
            ..Default::default()
        };
        let mut panel = FilterPanelState::from_filters(&filters);
        panel.focused_row = 11;
        panel.editing = true;
        let _ = handle_panel_key(&mut panel, &mut filters, KeyCode::Char('R'));
        assert_eq!(filters.user_rating_min, Some(1500));
        assert_eq!(filters.opening_query, "R");
    }

    #[test]
    fn navigation_moves_focus_and_resets_multi_cursor() {
        let mut panel = FilterPanelState {
            multi_cursor: 3,
            ..Default::default()
        };
        let mut filters = Filters::default();
        handle_inner(&mut panel, &mut filters, KeyCode::Down);
        assert_eq!(panel.focused_row, 1);
        assert_eq!(panel.multi_cursor, 0);
    }

    #[test]
    fn navigation_clamps_at_top_and_bottom() {
        let mut panel = FilterPanelState::default();
        let mut filters = Filters::default();
        handle_inner(&mut panel, &mut filters, KeyCode::Up);
        assert_eq!(panel.focused_row, 0);
        for _ in 0..30 {
            handle_inner(&mut panel, &mut filters, KeyCode::Down);
        }
        assert_eq!(panel.focused_row, ROW_COUNT - 1);
    }

    #[test]
    fn from_filters_populates_buffers() {
        let filters = Filters {
            date_from: Some(1710460800),
            user_rating_min: Some(1500),
            opp_rating_max: Some(2000),
            min_blunders: Some(3),
            ..Default::default()
        };
        let panel = FilterPanelState::from_filters(&filters);
        assert_eq!(panel.date_from_buf, "2024-03-15");
        assert_eq!(panel.user_rating_min_buf, "1500");
        assert_eq!(panel.opp_rating_max_buf, "2000");
        assert_eq!(panel.min_blunders_buf, "3");
        assert_eq!(panel.date_to_buf, "");
    }

    #[test]
    fn website_row_toggles_providers() {
        let mut filters = Filters::default();
        toggle_multi(&mut filters, 14, 0);
        assert_eq!(filters.providers, vec![Provider::Chesscom]);
        toggle_multi(&mut filters, 14, 1);
        assert_eq!(
            filters.providers,
            vec![Provider::Chesscom, Provider::Lichess]
        );
        toggle_multi(&mut filters, 14, 0);
        assert_eq!(filters.providers, vec![Provider::Lichess]);
    }

    #[test]
    fn website_row_chip_labels_are_brand_names() {
        let filters = Filters::default();
        assert_eq!(chip_at(14, 0, &filters).0, "Chess.com");
        assert_eq!(chip_at(14, 1, &filters).0, "Lichess");
    }

    #[test]
    fn toggle_multi_adds_and_removes() {
        let mut filters = Filters::default();
        toggle_multi(&mut filters, 0, 0);
        assert_eq!(filters.time_classes, vec![TimeClass::Bullet]);
        toggle_multi(&mut filters, 0, 2);
        assert_eq!(
            filters.time_classes,
            vec![TimeClass::Bullet, TimeClass::Rapid]
        );
        toggle_multi(&mut filters, 0, 0);
        assert_eq!(filters.time_classes, vec![TimeClass::Rapid]);
    }
}
