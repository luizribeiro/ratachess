use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Paragraph, Row, Table},
};

use super::state::App;
use crate::models::{GameResult, TimeClass};

pub fn draw(frame: &mut Frame, app: &mut App) {
    let chunks = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Min(5),
        Constraint::Length(1),
    ])
    .split(frame.area());

    draw_header(frame, chunks[0]);
    draw_filter_bar(frame, chunks[1], app);
    draw_games_table(frame, chunks[2], app);
    draw_footer(frame, chunks[3], app);
}

fn draw_header(frame: &mut Frame, area: Rect) {
    let block = Block::default()
        .borders(Borders::BOTTOM)
        .title(" Chess Trainer ")
        .title_alignment(ratatui::layout::Alignment::Center);
    let text = Paragraph::new("").block(block);
    frame.render_widget(text, area);
}

fn draw_filter_bar(frame: &mut Frame, area: Rect, app: &App) {
    let tc = app.games_state.filter_time_class;
    let result = app.games_state.filter_result;
    let analyzed = app.games_state.filter_analyzed_only;

    let mut spans = vec![Span::raw(" Filters: ")];

    for (label, value) in [
        ("all", None),
        ("bullet", Some(TimeClass::Bullet)),
        ("blitz", Some(TimeClass::Blitz)),
        ("rapid", Some(TimeClass::Rapid)),
        ("daily", Some(TimeClass::Daily)),
    ] {
        let active = tc == value;
        let style = if active {
            Style::default().fg(Color::Black).bg(Color::White)
        } else {
            Style::default().fg(Color::DarkGray)
        };
        spans.push(Span::styled(format!(" {label} "), style));
    }

    spans.push(Span::raw(" │ "));

    for (label, value) in [
        ("W", Some(GameResult::Win)),
        ("L", Some(GameResult::Loss)),
        ("D", Some(GameResult::Draw)),
    ] {
        let active = result == Some(value.unwrap());
        let style = if active {
            Style::default().fg(Color::Black).bg(Color::White)
        } else {
            Style::default().fg(Color::DarkGray)
        };
        spans.push(Span::styled(format!(" {label} "), style));
    }

    spans.push(Span::raw(" │ "));

    let analyzed_style = if analyzed {
        Style::default().fg(Color::Black).bg(Color::White)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    spans.push(Span::styled(" analyzed ", analyzed_style));

    let block = Block::default().borders(Borders::BOTTOM);
    let line = Line::from(spans);
    let paragraph = Paragraph::new(line).block(block);
    frame.render_widget(paragraph, area);
}

fn draw_games_table(frame: &mut Frame, area: Rect, app: &mut App) {
    if app.games_state.games.is_empty() {
        let msg = Paragraph::new("  No games found. Use 'chess-trainer fetch' to import games.")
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
            let opening_truncated = if opening.len() > 20 {
                format!("{}...", &opening[..17])
            } else {
                opening.to_string()
            };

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
                Cell::from(opening_truncated),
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

    let line = Line::from(vec![
        Span::raw(format!(
            " {shown} games shown ({total} total, {analyzed} analyzed) "
        )),
        Span::raw("│ "),
        Span::styled("↑↓", Style::default().fg(Color::Cyan)),
        Span::raw(" navigate "),
        Span::styled("gg/G", Style::default().fg(Color::Cyan)),
        Span::raw(" top/bottom "),
        Span::styled("Enter", Style::default().fg(Color::Cyan)),
        Span::raw(" review "),
        Span::styled("1-4", Style::default().fg(Color::Cyan)),
        Span::raw(" filter TC "),
        Span::styled("q", Style::default().fg(Color::Cyan)),
        Span::raw(" quit"),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

fn format_date(unix_ts: i64) -> String {
    chrono::DateTime::from_timestamp(unix_ts, 0)
        .map(|dt| dt.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "?".to_string())
}
