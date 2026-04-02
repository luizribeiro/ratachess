use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, Borders, Paragraph, Wrap},
};

use super::board;
use super::state::GameReviewState;
use super::widgets;
use crate::models::{AnalyzedMove, Color as ChessColor, MoveClassification};

pub fn draw(frame: &mut Frame, state: &GameReviewState) {
    let chunks = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(10),
        Constraint::Length(1),
    ])
    .split(frame.area());

    draw_header(frame, chunks[0], state);
    draw_main_area(frame, chunks[1], state);
    draw_footer(frame, chunks[2]);
}

fn draw_header(frame: &mut Frame, area: Rect, state: &GameReviewState) {
    let game = &state.game;
    let opening = game
        .opening_name
        .as_deref()
        .unwrap_or(game.eco_code.as_deref().unwrap_or("?"));

    let title = format!(
        " You ({}) vs Opponent ({}) │ {} {} │ {} ",
        game.user_rating, game.opponent_rating, game.time_class, game.time_control, opening,
    );

    let block = Block::default()
        .borders(Borders::BOTTOM)
        .title(title)
        .title_alignment(ratatui::layout::Alignment::Left);
    frame.render_widget(block, area);
}

fn draw_main_area(frame: &mut Frame, area: Rect, state: &GameReviewState) {
    let columns = Layout::horizontal([Constraint::Length(28), Constraint::Min(20)]).split(area);

    let left_rows =
        Layout::vertical([Constraint::Length(10), Constraint::Min(1)]).split(columns[0]);

    draw_board_panel(frame, left_rows[0], state);
    draw_analysis_panel(frame, left_rows[1], state);
    draw_move_list_panel(frame, columns[1], state);
}

fn draw_board_panel(frame: &mut Frame, area: Rect, state: &GameReviewState) {
    let fen = current_fen(state);
    let last_uci = current_move_uci(state);
    let board_lines = board::render_board(&fen, state.board_flipped, last_uci.as_deref());

    let block = Block::default().borders(Borders::RIGHT);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let text = Text::from(board_lines);
    let paragraph = Paragraph::new(text);
    frame.render_widget(paragraph, inner);
}

fn draw_move_list_panel(frame: &mut Frame, area: Rect, state: &GameReviewState) {
    let block = Block::default().borders(Borders::RIGHT).title(" Moves ");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if state.parsed_moves.is_empty() {
        let msg = Paragraph::new("  No moves").style(Style::default().fg(Color::DarkGray));
        frame.render_widget(msg, inner);
        return;
    }

    let mut lines: Vec<Line> = Vec::new();
    let mut i = 0;
    while i < state.parsed_moves.len() {
        let pm = &state.parsed_moves[i];
        let move_num = pm.move_number;
        let mut spans: Vec<Span> = Vec::new();

        spans.push(Span::styled(
            format!("{move_num:>3}. "),
            Style::default().fg(Color::DarkGray),
        ));

        if pm.color == ChessColor::White {
            let half_move_idx = i + 1;
            let cls = find_classification(state, pm.move_number, pm.color);
            let annotation = cls.map(widgets::classification_annotation).unwrap_or("");
            let is_current = state.current_half_move == half_move_idx;
            let style = move_style(is_current, cls);
            spans.push(Span::styled(format!("{}{:<8}", pm.san, annotation), style));
            i += 1;

            if i < state.parsed_moves.len() && state.parsed_moves[i].move_number == move_num {
                let pm2 = &state.parsed_moves[i];
                let half_move_idx2 = i + 1;
                let cls2 = find_classification(state, pm2.move_number, pm2.color);
                let annotation2 = cls2.map(widgets::classification_annotation).unwrap_or("");
                let is_current2 = state.current_half_move == half_move_idx2;
                let style2 = move_style(is_current2, cls2);
                spans.push(Span::styled(format!("{}{}", pm2.san, annotation2), style2));
                i += 1;
            }
        } else {
            spans.push(Span::styled(
                "...     ",
                Style::default().fg(Color::DarkGray),
            ));
            let half_move_idx = i + 1;
            let cls = find_classification(state, pm.move_number, pm.color);
            let annotation = cls.map(widgets::classification_annotation).unwrap_or("");
            let is_current = state.current_half_move == half_move_idx;
            let style = move_style(is_current, cls);
            spans.push(Span::styled(format!("{}{}", pm.san, annotation), style));
            i += 1;
        }

        lines.push(Line::from(spans));
    }

    let total_lines = lines.len();
    let visible_height = inner.height as usize;
    let current_line = current_move_line(state);
    let scroll = if current_line >= visible_height {
        (current_line - visible_height / 2).min(total_lines.saturating_sub(visible_height))
    } else {
        0
    };

    let paragraph = Paragraph::new(lines).scroll((scroll as u16, 0));
    frame.render_widget(paragraph, inner);
}

fn draw_analysis_panel(frame: &mut Frame, area: Rect, state: &GameReviewState) {
    let block = Block::default().borders(Borders::RIGHT);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let rows = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
    ])
    .split(inner);

    let (w_clock, b_clock) = current_clocks(state);
    let clock_line = Line::from(vec![
        Span::styled("  W ", Style::default().fg(Color::DarkGray)),
        Span::raw(widgets::format_clock(w_clock)),
        Span::styled("    B ", Style::default().fg(Color::DarkGray)),
        Span::raw(widgets::format_clock(b_clock)),
    ]);
    frame.render_widget(Paragraph::new(clock_line), rows[0]);

    let (norm_cp, norm_mate) = current_normalized_eval(state);
    widgets::draw_eval_bar(frame, rows[1], norm_cp, norm_mate);

    let content_area = rows[2];

    if state.current_half_move == 0 {
        let msg = Paragraph::new("  Starting position\n\n  Use ←/→ to step through moves")
            .style(Style::default().fg(Color::DarkGray));
        frame.render_widget(msg, content_area);
        return;
    }

    let Some(pm) = state.parsed_moves.get(state.current_half_move - 1) else {
        return;
    };

    let analyzed = find_analyzed_move(state, pm.move_number, pm.color);

    let mut lines: Vec<Line> = Vec::new();
    lines.push(Line::raw(""));

    let time_spent_suffix = analyzed
        .and_then(|am| am.time_spent)
        .map(|s| format!(" ({:.1}s)", s))
        .unwrap_or_default();

    lines.push(Line::from(vec![
        Span::styled("  Move:  ", Style::default().fg(Color::DarkGray)),
        Span::raw(format!(
            "{}. {}{}{}",
            pm.move_number,
            if pm.color == ChessColor::Black {
                "..."
            } else {
                ""
            },
            pm.san,
            time_spent_suffix,
        )),
    ]));

    if let Some(am) = analyzed {
        let cls_color = widgets::classification_color(am.classification);

        lines.push(Line::from(vec![
            Span::styled("  Best:  ", Style::default().fg(Color::DarkGray)),
            Span::raw(am.best_move_uci.clone()),
        ]));

        lines.push(Line::from(vec![
            Span::styled("  Class: ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                am.classification.as_str().to_string(),
                Style::default().fg(cls_color).add_modifier(Modifier::BOLD),
            ),
        ]));

        lines.push(Line::raw(""));

        lines.push(Line::from(vec![
            Span::styled("  Phase: ", Style::default().fg(Color::DarkGray)),
            Span::raw(am.phase.as_str().to_string()),
        ]));
    } else {
        lines.push(Line::from(Span::styled(
            "  No analysis data",
            Style::default().fg(Color::DarkGray),
        )));
    }

    let paragraph = Paragraph::new(lines).wrap(Wrap { trim: false });
    frame.render_widget(paragraph, content_area);
}

fn current_normalized_eval(state: &GameReviewState) -> (Option<i32>, Option<i32>) {
    if state.current_half_move == 0 {
        return (Some(0), None);
    }
    let pm = &state.parsed_moves[state.current_half_move - 1];
    find_analyzed_move(state, pm.move_number, pm.color)
        .map(|am| widgets::normalize_display_eval(am.eval_after_cp, am.eval_after_mate, am.color))
        .unwrap_or((None, None))
}

fn draw_footer(frame: &mut Frame, area: Rect) {
    let line = Line::from(vec![
        Span::raw(" "),
        Span::styled("←/→", Style::default().fg(Color::Cyan)),
        Span::raw(" step "),
        Span::styled("Home/End", Style::default().fg(Color::Cyan)),
        Span::raw(" start/end "),
        Span::styled("f", Style::default().fg(Color::Cyan)),
        Span::raw(" flip "),
        Span::styled("Esc", Style::default().fg(Color::Cyan)),
        Span::raw(" back "),
        Span::styled("q", Style::default().fg(Color::Cyan)),
        Span::raw(" quit"),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

fn current_move_uci(state: &GameReviewState) -> Option<String> {
    if state.current_half_move == 0 {
        return None;
    }
    Some(state.parsed_moves[state.current_half_move - 1].uci.clone())
}

fn current_fen(state: &GameReviewState) -> String {
    if state.current_half_move == 0 {
        if let Some(first) = state.parsed_moves.first() {
            return first.fen_before.clone();
        }
        return "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_string();
    }
    state.parsed_moves[state.current_half_move - 1]
        .fen_after
        .clone()
}

fn find_analyzed_move(
    state: &GameReviewState,
    move_number: i32,
    color: ChessColor,
) -> Option<&AnalyzedMove> {
    state
        .analyzed_moves
        .iter()
        .find(|am| am.move_number == move_number && am.color == color)
}

fn find_classification(
    state: &GameReviewState,
    move_number: i32,
    color: ChessColor,
) -> Option<MoveClassification> {
    find_analyzed_move(state, move_number, color).map(|am| am.classification)
}

fn move_style(is_current: bool, cls: Option<MoveClassification>) -> Style {
    let base = if is_current {
        Style::default().add_modifier(Modifier::REVERSED)
    } else {
        Style::default()
    };
    match cls {
        Some(
            c @ (MoveClassification::Inaccuracy
            | MoveClassification::Mistake
            | MoveClassification::Blunder),
        ) => base.fg(widgets::classification_color(c)),
        _ => base,
    }
}

fn current_clocks(state: &GameReviewState) -> (Option<f64>, Option<f64>) {
    let mut white_clock = None;
    let mut black_clock = None;
    for i in 0..state.current_half_move {
        let pm = &state.parsed_moves[i];
        if let Some(am) = find_analyzed_move(state, pm.move_number, pm.color) {
            match am.color {
                ChessColor::White => white_clock = am.clock_seconds,
                ChessColor::Black => black_clock = am.clock_seconds,
            }
        }
    }
    (white_clock, black_clock)
}

fn current_move_line(state: &GameReviewState) -> usize {
    if state.current_half_move == 0 {
        return 0;
    }
    let pm = &state.parsed_moves[state.current_half_move - 1];
    (pm.move_number - 1) as usize
}
