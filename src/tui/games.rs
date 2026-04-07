use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Cell, Paragraph, Row, Table},
};

use super::filter_panel;
use super::state::App;
use crate::models::GameResult;

pub fn draw(frame: &mut Frame, app: &mut App) {
    if app.filter_panel.is_some() {
        let columns =
            Layout::horizontal([Constraint::Length(42), Constraint::Min(10)]).split(frame.area());
        filter_panel::draw(frame, columns[0], app);
        let right = Layout::vertical([Constraint::Min(5), Constraint::Length(1)]).split(columns[1]);
        draw_games_table(frame, right[0], app);
        draw_footer(frame, right[1], app);
    } else {
        let chunks =
            Layout::vertical([Constraint::Min(5), Constraint::Length(1)]).split(frame.area());
        draw_games_table(frame, chunks[0], app);
        draw_footer(frame, chunks[1], app);
    }
}

fn draw_games_table(frame: &mut Frame, area: Rect, app: &mut App) {
    if app.games_state.games.is_empty() {
        let msg = Paragraph::new("  No games found. Use 'ratachess fetch' to import games.")
            .style(Style::default().fg(Color::DarkGray));
        frame.render_widget(msg, area);
        return;
    }

    let header = Row::new(vec![
        Cell::from(" #"),
        Cell::from("Date"),
        Cell::from("TC"),
        Cell::from("Opening"),
        Cell::from("You"),
        Cell::from("Opp"),
        Cell::from("R"),
    ])
    .style(
        Style::default()
            .add_modifier(Modifier::BOLD)
            .fg(Color::Cyan),
    )
    .height(1);

    let rows: Vec<Row> = app
        .games_state
        .games
        .iter()
        .enumerate()
        .map(|(i, game)| {
            let date = format_date(game.end_time);
            let opening = game
                .opening_name
                .as_deref()
                .unwrap_or(game.eco_code.as_deref().unwrap_or("?"));

            let result_style = match game.user_result {
                GameResult::Win => Style::default().fg(Color::Green),
                GameResult::Loss => Style::default().fg(Color::Red),
                GameResult::Draw => Style::default().fg(Color::Yellow),
            };

            let result_char = match game.user_result {
                GameResult::Win => "W",
                GameResult::Loss => "L",
                GameResult::Draw => "D",
            };

            Row::new(vec![
                Cell::from(format!("{:>3}", i + 1)),
                Cell::from(date),
                Cell::from(game.time_class.as_str().to_string()),
                Cell::from(opening),
                Cell::from(format!("{}", game.user_rating)),
                Cell::from(format!("{}", game.opponent_rating)),
                Cell::from(Span::styled(result_char, result_style)),
            ])
        })
        .collect();

    let widths = [
        Constraint::Length(4),
        Constraint::Length(10),
        Constraint::Length(7),
        Constraint::Min(12),
        Constraint::Length(5),
        Constraint::Length(5),
        Constraint::Length(3),
    ];

    let table = Table::new(rows, widths)
        .header(header)
        .row_highlight_style(Style::default().add_modifier(Modifier::REVERSED));

    frame.render_stateful_widget(table, area, &mut app.games_state.table_state);
}

fn draw_footer(frame: &mut Frame, area: Rect, app: &App) {
    let total = app.games_state.total_count;
    let analyzed = app.games_state.analyzed_count;
    let shown = app.games_state.games.len();
    let filters = &app.games_state.filters;

    let mut spans = vec![Span::raw(format!(
        " {shown} games shown ({total} total, {analyzed} analyzed) "
    ))];
    if !filters.is_empty() {
        spans.push(Span::styled(
            format!("│ Filters: {} active ", filters.active_count()),
            Style::default().fg(Color::Yellow),
        ));
    }
    spans.extend([
        Span::raw("│ "),
        Span::styled("↑↓", Style::default().fg(Color::Cyan)),
        Span::raw(" navigate "),
        Span::styled("gg/G", Style::default().fg(Color::Cyan)),
        Span::raw(" top/bottom "),
        Span::styled("Enter", Style::default().fg(Color::Cyan)),
        Span::raw(" review "),
        Span::styled("/", Style::default().fg(Color::Cyan)),
        Span::raw(" filters "),
        Span::styled("%", Style::default().fg(Color::Cyan)),
        Span::raw(" sync "),
        Span::styled("q", Style::default().fg(Color::Cyan)),
        Span::raw(" quit"),
    ]);
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn format_date(unix_ts: i64) -> String {
    chrono::DateTime::from_timestamp(unix_ts, 0)
        .map(|dt| dt.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "?".to_string())
}
