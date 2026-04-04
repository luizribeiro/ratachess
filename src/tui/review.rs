use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
};
use ratatui_image::picker::Picker;
use ratatui_image::{Resize, StatefulImage};

use super::state::{BoardImageState, GameReviewState, SquareImage};
use super::widgets;
use super::{board, board_image};
use crate::models::{
    AnalyzedMove, Color as ChessColor, GamePhase, GameResult, MoveClassification, ParsedMove,
};

pub(super) fn build_board_image(state: &mut GameReviewState, picker: &Picker) {
    let fen = current_fen(state);
    let last_uci = current_move_uci(state);
    let parsed_board = board::parse_fen_board(&fen);
    let highlights = last_uci
        .as_deref()
        .map(board::parse_uci_squares)
        .unwrap_or_default();
    let highlight_colors = current_highlight_colors(state);

    let mut squares = Vec::with_capacity(64);
    for visual_rank in 0..8u32 {
        for visual_file in 0..8u32 {
            let (board_rank, board_file) =
                board_coords(state.board_flipped, visual_rank, visual_file);
            let bg =
                board::resolve_square_bg(board_rank, board_file, &highlights, highlight_colors);
            let piece = parsed_board[board_rank][board_file];
            let protocol = if piece != ' ' {
                Some(picker.new_resize_protocol(board_image::tile_image(piece, bg)))
            } else {
                None
            };
            squares.push(SquareImage {
                protocol,
                piece,
                bg,
            });
        }
    }
    let sentinel_img = image::DynamicImage::from(image::RgbaImage::from_pixel(
        1,
        1,
        image::Rgba([0, 0, 0, 0]),
    ));
    let sentinel = picker.new_resize_protocol(sentinel_img);
    state.board_image_state = Some(BoardImageState { squares, sentinel });
}

fn board_coords(flipped: bool, visual_rank: u32, visual_file: u32) -> (usize, usize) {
    if flipped {
        (7 - visual_rank as usize, 7 - visual_file as usize)
    } else {
        (visual_rank as usize, visual_file as usize)
    }
}

fn rank_label(board_rank: usize) -> char {
    (b'0' + (8 - board_rank) as u8) as char
}

fn file_label(board_file: usize) -> char {
    (b'a' + board_file as u8) as char
}

const OPENING_LABEL_MAX_WIDTH: usize = INFO_PANEL_WIDTH as usize - 1 - DECORATOR_OVERHEAD;

pub(super) fn needs_animation(state: &GameReviewState) -> bool {
    let name = state
        .game
        .opening_name
        .as_deref()
        .or(state.game.eco_code.as_deref());
    match (state.opening_half_moves, name) {
        (Some(hm), Some(n)) => {
            state.current_half_move >= hm && n.chars().count() > OPENING_LABEL_MAX_WIDTH
        }
        _ => false,
    }
}

pub fn draw(frame: &mut Frame, state: &mut GameReviewState, picker: &Picker) {
    let chunks = Layout::vertical([Constraint::Min(10), Constraint::Length(1)]).split(frame.area());

    draw_main_area(frame, chunks[0], state, picker);
    draw_footer(frame, chunks[1]);
}

fn board_layout(available: Rect, picker: &Picker) -> (u16, u16) {
    let (char_w, char_h) = picker.font_size();
    let max_sq_rows_from_height = available.height / 8;
    let max_sq_rows_from_width =
        (available.width as u32 / 8 * char_w as u32 / char_h as u32) as u16;
    let sq_rows = max_sq_rows_from_height.min(max_sq_rows_from_width).min(4);
    let sq_cols = (sq_rows as u32 * char_h as u32).div_ceil(char_w as u32) as u16;
    (sq_cols * 8, sq_rows * 8)
}

const INFO_PANEL_WIDTH: u16 = 28;
const RANK_LABEL_WIDTH: u16 = 3;
const FILE_LABEL_HEIGHT: u16 = 1;

fn draw_main_area(frame: &mut Frame, area: Rect, state: &mut GameReviewState, picker: &Picker) {
    let columns =
        Layout::horizontal([Constraint::Length(INFO_PANEL_WIDTH), Constraint::Min(20)]).split(area);

    let left_rows =
        Layout::vertical([Constraint::Length(11), Constraint::Min(1)]).split(columns[0]);
    draw_analysis_panel(frame, left_rows[0], state, picker);
    draw_move_list_panel(frame, left_rows[1], state);

    let board_avail = Rect {
        width: columns[1].width.saturating_sub(RANK_LABEL_WIDTH),
        height: columns[1].height.saturating_sub(FILE_LABEL_HEIGHT),
        ..columns[1]
    };
    let (board_width, board_height) = board_layout(board_avail, picker);
    let board_area = Rect::new(
        columns[1].x,
        columns[1].y,
        board_width + RANK_LABEL_WIDTH,
        board_height + FILE_LABEL_HEIGHT,
    );
    draw_board_panel(frame, board_area, state, picker);
}

fn square_rect(inner: Rect, rank: u16, file: u16) -> Rect {
    let base_w = inner.width / 8;
    let extra_w = inner.width % 8;
    let base_h = inner.height / 8;
    let extra_h = inner.height % 8;

    Rect::new(
        inner.x + file * base_w + file.min(extra_w),
        inner.y + rank * base_h + rank.min(extra_h),
        base_w + if file < extra_w { 1 } else { 0 },
        base_h + if rank < extra_h { 1 } else { 0 },
    )
}

fn draw_board_panel(frame: &mut Frame, area: Rect, state: &mut GameReviewState, picker: &Picker) {
    let fen = current_fen(state);
    let last_uci = current_move_uci(state);
    let highlight_colors = current_highlight_colors(state);

    let Some(ref mut bis) = state.board_image_state else {
        return;
    };

    let h_chunks =
        Layout::horizontal([Constraint::Length(RANK_LABEL_WIDTH), Constraint::Min(1)]).split(area);
    let rank_margin = h_chunks[0];
    let v_chunks = Layout::vertical([Constraint::Min(1), Constraint::Length(FILE_LABEL_HEIGHT)])
        .split(h_chunks[1]);
    let squares_area = v_chunks[0];
    let file_margin = v_chunks[1];

    let parsed_board = board::parse_fen_board(&fen);
    let highlights = last_uci
        .as_deref()
        .map(board::parse_uci_squares)
        .unwrap_or_default();

    let mut any_changed = false;
    for visual_rank in 0..8u32 {
        for visual_file in 0..8u32 {
            let idx = (visual_rank * 8 + visual_file) as usize;
            let (board_rank, board_file) =
                board_coords(state.board_flipped, visual_rank, visual_file);
            let bg =
                board::resolve_square_bg(board_rank, board_file, &highlights, highlight_colors);
            let piece = parsed_board[board_rank][board_file];

            let sq = &mut bis.squares[idx];
            if sq.piece != piece || sq.bg != bg {
                sq.protocol = if piece != ' ' {
                    Some(picker.new_resize_protocol(board_image::tile_image(piece, bg)))
                } else {
                    None
                };
                sq.piece = piece;
                sq.bg = bg;
                any_changed = true;
            }
        }
    }

    for visual_rank in 0..8u16 {
        for visual_file in 0..8u16 {
            let idx = (visual_rank * 8 + visual_file) as usize;
            let rect = square_rect(squares_area, visual_rank, visual_file);
            let sq = &mut bis.squares[idx];

            let bg_color = Color::Rgb(sq.bg[0], sq.bg[1], sq.bg[2]);
            frame.render_widget(Block::default().style(Style::default().bg(bg_color)), rect);

            if let Some(ref mut protocol) = sq.protocol {
                frame.render_stateful_widget(
                    StatefulImage::default().resize(Resize::Fit(None)),
                    rect,
                    protocol,
                );
            }
        }
    }

    let label_style = Style::default().fg(Color::DarkGray);
    for visual_rank in 0..8u32 {
        let (board_rank, _) = board_coords(state.board_flipped, visual_rank, 0);
        let rank_char = rank_label(board_rank);
        let sq = square_rect(squares_area, visual_rank as u16, 0);
        let label_rect = Rect::new(rank_margin.x, sq.y + sq.height / 2, rank_margin.width, 1);
        frame.render_widget(
            Paragraph::new(format!("{rank_char} "))
                .style(label_style)
                .alignment(ratatui::layout::Alignment::Right),
            label_rect,
        );
    }
    for visual_file in 0..8u32 {
        let (_, board_file) = board_coords(state.board_flipped, 0, visual_file);
        let file_char = file_label(board_file);
        let sq = square_rect(squares_area, 0, visual_file as u16);
        let label_rect = Rect::new(sq.x, file_margin.y, sq.width, 1);
        frame.render_widget(
            Paragraph::new(file_char.to_string())
                .style(label_style)
                .alignment(ratatui::layout::Alignment::Center),
            label_rect,
        );
    }

    if any_changed {
        let sentinel_img = image::DynamicImage::from(image::RgbaImage::from_pixel(
            1,
            1,
            image::Rgba([0, 0, 0, 0]),
        ));
        bis.sentinel = picker.new_resize_protocol(sentinel_img);
    }
    let sentinel_rect = Rect::new(rank_margin.x, file_margin.y, 1, 1);
    frame.render_stateful_widget(
        StatefulImage::default().resize(Resize::Fit(None)),
        sentinel_rect,
        &mut bis.sentinel,
    );
}

pub(super) fn copy_debug_to_clipboard(state: &GameReviewState) {
    let Some(bis) = state.board_image_state.as_ref() else {
        return;
    };

    let fen = current_fen(state);
    let board_fen = fen.split_whitespace().next().unwrap_or(&fen);
    let mut text = format!(
        "hm={} flip={}\n{board_fen}\n\n",
        state.current_half_move, state.board_flipped
    );

    let mut last_piece_square = None;
    for visual_rank in 0..8u32 {
        for visual_file in 0..8u32 {
            let idx = (visual_rank * 8 + visual_file) as usize;
            let sq = &bis.squares[idx];
            let has_protocol = sq.protocol.is_some();
            if has_protocol {
                let (br, bf) = board_coords(state.board_flipped, visual_rank, visual_file);
                last_piece_square = Some((visual_rank, visual_file, br, bf, sq.piece));
            }
            text.push(if has_protocol { sq.piece } else { '.' });
            text.push(' ');
        }
        text.push('\n');
    }

    text.push('\n');
    if let Some((vr, vf, br, bf, piece)) = last_piece_square {
        text.push_str(&format!(
            "last drawn: '{piece}' vis=({vr},{vf}) board=({},{})\n",
            file_label(bf),
            rank_label(br),
        ));
    } else {
        text.push_str("last drawn: (none)\n");
    }

    let _ = std::process::Command::new("pbcopy")
        .stdin(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;
            if let Some(ref mut stdin) = child.stdin {
                stdin.write_all(text.as_bytes())?;
            }
            child.wait()
        });
}

fn draw_move_list_panel(frame: &mut Frame, area: Rect, state: &GameReviewState) {
    let block = Block::default().borders(Borders::RIGHT).title(" Moves ");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let game = &state.game;
    let (white_label, black_label) = match game.user_color {
        ChessColor::White => ("You", "Opp"),
        ChessColor::Black => ("Opp", "You"),
    };

    let header = Paragraph::new(Line::from(Span::styled(
        format!("     {white_label:<8}{black_label}"),
        Style::default().fg(Color::DarkGray),
    )));
    let header_area = Rect { height: 1, ..inner };
    frame.render_widget(header, header_area);

    let body = Rect {
        y: inner.y + 1,
        height: inner.height.saturating_sub(1),
        ..inner
    };

    if state.parsed_moves.is_empty() {
        let msg = Paragraph::new("  No moves").style(Style::default().fg(Color::DarkGray));
        frame.render_widget(msg, body);
        return;
    }

    let mut lines: Vec<Line> = Vec::new();
    let mut last_phase: Option<GamePhase> = None;
    let opening_label = state
        .game
        .opening_name
        .as_deref()
        .or(state.game.eco_code.as_deref());
    let mut opening_shown = false;
    let mut i = 0;
    while i < state.parsed_moves.len() {
        let pm = &state.parsed_moves[i];
        let move_num = pm.move_number;
        let mut spans: Vec<Span> = Vec::new();

        spans.push(Span::styled(
            format!("{move_num:>3}. "),
            Style::default().fg(Color::DarkGray),
        ));

        const COL_WIDTH: usize = 8;

        let mut line_last_color = pm.color;
        if pm.color == ChessColor::White {
            let half_move_idx = i + 1;
            let cls = find_classification(state, pm.move_number, pm.color);
            let annotation = cls.map(widgets::classification_annotation).unwrap_or("");
            let is_current = state.current_half_move == half_move_idx;
            let style = move_style(is_current, cls);
            let text = format!("{}{}", pm.san, annotation);
            let pad = COL_WIDTH.saturating_sub(text.len());
            spans.push(Span::styled(text, style));
            spans.push(Span::raw(" ".repeat(pad)));
            i += 1;

            if i < state.parsed_moves.len() && state.parsed_moves[i].move_number == move_num {
                let pm2 = &state.parsed_moves[i];
                let half_move_idx2 = i + 1;
                let cls2 = find_classification(state, pm2.move_number, pm2.color);
                let annotation2 = cls2.map(widgets::classification_annotation).unwrap_or("");
                let is_current2 = state.current_half_move == half_move_idx2;
                let style2 = move_style(is_current2, cls2);
                spans.push(Span::styled(format!("{}{}", pm2.san, annotation2), style2));
                line_last_color = ChessColor::Black;
                i += 1;
            }
        } else {
            spans.push(Span::raw(" ".repeat(COL_WIDTH)));
            let half_move_idx = i + 1;
            let cls = find_classification(state, pm.move_number, pm.color);
            let annotation = cls.map(widgets::classification_annotation).unwrap_or("");
            let is_current = state.current_half_move == half_move_idx;
            let style = move_style(is_current, cls);
            spans.push(Span::styled(format!("{}{}", pm.san, annotation), style));
            i += 1;
        }

        let line_phase = find_analyzed_move(state, move_num, line_last_color).map(|am| am.phase);
        if let Some(phase) = phase_transition_label(last_phase, line_phase) {
            lines.push(section_label_line(phase.label(), inner.width as usize));
        }
        if line_phase.is_some() {
            last_phase = line_phase;
        }

        lines.push(Line::from(spans));

        if let (Some(opening_hm), Some(name)) = (state.opening_half_moves, opening_label)
            && !opening_shown
            && i >= opening_hm
        {
            let panel_w = inner.width as usize;
            let max_w = panel_w.saturating_sub(DECORATOR_OVERHEAD);
            lines.push(opening_label_line(name, max_w, state.tick, panel_w));
            opening_shown = true;
        }
    }

    let result_style = match state.game.user_result {
        GameResult::Win => Style::default().fg(Color::Green),
        GameResult::Loss => Style::default().fg(Color::Red),
        GameResult::Draw => Style::default().fg(Color::Yellow),
    };
    lines.push(Line::from(Span::styled(
        format!("     {}", state.game.result_label()),
        result_style,
    )));

    let total_lines = lines.len();
    let visible_height = body.height as usize;
    let current_line = current_move_line(state);
    let scroll = if current_line >= visible_height {
        (current_line - visible_height / 2).min(total_lines.saturating_sub(visible_height))
    } else {
        0
    };

    let paragraph = Paragraph::new(lines).scroll((scroll as u16, 0));
    frame.render_widget(paragraph, body);
}

fn draw_analysis_panel(
    frame: &mut Frame,
    area: Rect,
    state: &mut GameReviewState,
    picker: &Picker,
) {
    let block = Block::default().borders(Borders::RIGHT | Borders::BOTTOM);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let rows = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
    ])
    .split(inner);

    let game = &state.game;
    let (user_piece, user_bg, opp_piece, opp_bg) = match game.user_color {
        ChessColor::White => ('K', board::DARK_RGB, 'k', board::LIGHT_RGB),
        ChessColor::Black => ('k', board::LIGHT_RGB, 'K', board::DARK_RGB),
    };

    let icon_w = 4u16;
    let user_rect = Rect::new(rows[0].x + 1, rows[0].y, icon_w, rows[0].height);
    let opp_rect = Rect::new(
        rows[0].x + rows[0].width - 1 - icon_w,
        rows[0].y,
        icon_w,
        rows[0].height,
    );

    if state.king_icons.is_none() {
        use super::state::KingIcons;
        state.king_icons = Some(KingIcons {
            user: picker.new_resize_protocol(board_image::tile_image(user_piece, user_bg)),
            opp: picker.new_resize_protocol(board_image::tile_image(opp_piece, opp_bg)),
        });
    }
    if let Some(ref mut icons) = state.king_icons {
        let user_bg_color = Color::Rgb(user_bg[0], user_bg[1], user_bg[2]);
        frame.render_widget(
            Block::default().style(Style::default().bg(user_bg_color)),
            user_rect,
        );
        frame.render_stateful_widget(
            StatefulImage::default().resize(Resize::Fit(None)),
            user_rect,
            &mut icons.user,
        );

        let opp_bg_color = Color::Rgb(opp_bg[0], opp_bg[1], opp_bg[2]);
        frame.render_widget(
            Block::default().style(Style::default().bg(opp_bg_color)),
            opp_rect,
        );
        frame.render_stateful_widget(
            StatefulImage::default().resize(Resize::Fit(None)),
            opp_rect,
            &mut icons.opp,
        );
    }
    let tc_widget = Paragraph::new(vec![
        Line::from(Span::styled(
            game.time_class.as_str(),
            Style::default().fg(Color::DarkGray),
        )),
        Line::from(Span::styled(
            game.time_control.as_str(),
            Style::default().fg(Color::DarkGray),
        )),
    ])
    .alignment(ratatui::layout::Alignment::Center);
    frame.render_widget(tc_widget, rows[0]);

    let name_left = format!("  You ({})", game.user_rating);
    let name_right = format!("({}) Opp  ", game.opponent_rating);
    let name_gap = (rows[1].width as usize).saturating_sub(name_left.len() + name_right.len());
    let names_line = Line::from(vec![
        Span::styled(name_left, Style::default().fg(Color::DarkGray)),
        Span::raw(" ".repeat(name_gap)),
        Span::styled(name_right, Style::default().fg(Color::DarkGray)),
    ]);
    frame.render_widget(Paragraph::new(names_line), rows[1]);

    let (w_clock, b_clock) = current_clocks(state);
    let (user_clock, opp_clock) = match game.user_color {
        ChessColor::White => (w_clock, b_clock),
        ChessColor::Black => (b_clock, w_clock),
    };
    let left = format!("  {}", widgets::format_clock(user_clock));
    let right = format!("{}  ", widgets::format_clock(opp_clock));
    let gap = (rows[2].width as usize).saturating_sub(left.len() + right.len());
    let clock_line = Line::from(vec![
        Span::styled(left, Style::default().fg(Color::DarkGray)),
        Span::raw(" ".repeat(gap)),
        Span::styled(right, Style::default().fg(Color::DarkGray)),
    ]);
    frame.render_widget(Paragraph::new(clock_line), rows[2]);

    let fen = current_fen(state);
    let (w_caps, b_caps) = captured_pieces(&fen);
    let diff = material_diff(&w_caps, &b_caps);
    let (user_caps, opp_caps, user_diff) = match game.user_color {
        ChessColor::White => (&w_caps, &b_caps, diff),
        ChessColor::Black => (&b_caps, &w_caps, -diff),
    };
    let left_caps = if user_diff > 0 {
        format!("  {} +{user_diff}", format_captures(user_caps))
    } else {
        format!("  {}", format_captures(user_caps))
    };
    let right_caps = if user_diff < 0 {
        format!("{} +{}  ", format_captures(opp_caps), -user_diff)
    } else {
        format!("{}  ", format_captures(opp_caps))
    };
    let cap_gap = (rows[3].width as usize)
        .saturating_sub(left_caps.chars().count() + right_caps.chars().count());
    let captures_line = Line::from(vec![
        Span::styled(left_caps, Style::default().fg(Color::DarkGray)),
        Span::raw(" ".repeat(cap_gap)),
        Span::styled(right_caps, Style::default().fg(Color::DarkGray)),
    ]);
    frame.render_widget(Paragraph::new(captures_line), rows[3]);

    let (norm_cp, norm_mate) = current_normalized_eval(state);
    widgets::draw_eval_bar(frame, rows[4], norm_cp, norm_mate);

    let content_area = rows[5];

    if state.current_half_move == 0 {
        let msg = Paragraph::new("\n  Starting position\n\n  Use ←/→ to step through moves")
            .style(Style::default().fg(Color::DarkGray))
            .wrap(Wrap { trim: false });
        frame.render_widget(msg, content_area);
        return;
    }

    let Some(pm) = state.parsed_moves.get(state.current_half_move - 1) else {
        return;
    };

    let analyzed = find_analyzed_move(state, pm.move_number, pm.color);

    let mut lines: Vec<Line> = Vec::new();
    lines.push(Line::raw(""));

    let time_spent_suffix = compute_time_spent(state)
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
    } else {
        lines.push(Line::from(Span::styled(
            "  No analysis data",
            Style::default().fg(Color::DarkGray),
        )));
    }

    let paragraph = Paragraph::new(lines).wrap(Wrap { trim: false });
    frame.render_widget(paragraph, content_area);
}

fn captured_pieces(fen: &str) -> (Vec<char>, Vec<char>) {
    let board = board::parse_fen_board(fen);

    let starting: &[(char, u8)] = &[('Q', 1), ('R', 2), ('B', 2), ('N', 2), ('P', 8)];

    let mut white_counts = std::collections::HashMap::new();
    let mut black_counts = std::collections::HashMap::new();
    for rank in &board {
        for &piece in rank {
            if piece == ' ' || piece == 'K' || piece == 'k' {
                continue;
            }
            if piece.is_uppercase() {
                *white_counts.entry(piece).or_insert(0u8) += 1;
            } else {
                *black_counts.entry(piece).or_insert(0u8) += 1;
            }
        }
    }

    let missing =
        |counts: &std::collections::HashMap<char, u8>, to_key: fn(char) -> char| -> Vec<char> {
            let mut result = Vec::new();
            for &(piece, count) in starting {
                let key = to_key(piece);
                let present = *counts.get(&key).unwrap_or(&0);
                for _ in 0..count.saturating_sub(present) {
                    result.push(key);
                }
            }
            result
        };

    let white_captures = missing(&black_counts, |c| c.to_ascii_lowercase());
    let black_captures = missing(&white_counts, |c| c);

    (white_captures, black_captures)
}

fn format_captures(pieces: &[char]) -> String {
    pieces.iter().map(|&c| board::piece_to_symbol(c)).collect()
}

fn piece_value(piece: char) -> i32 {
    match piece.to_ascii_uppercase() {
        'Q' => 9,
        'R' => 5,
        'B' => 3,
        'N' => 3,
        'P' => 1,
        _ => 0,
    }
}

fn material_diff(white_captures: &[char], black_captures: &[char]) -> i32 {
    let w_val: i32 = white_captures.iter().map(|&c| piece_value(c)).sum();
    let b_val: i32 = black_captures.iter().map(|&c| piece_value(c)).sum();
    w_val - b_val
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
        Span::styled("gg/G", Style::default().fg(Color::Cyan)),
        Span::raw(" start/end "),
        Span::styled("f", Style::default().fg(Color::Cyan)),
        Span::raw(" flip "),
        Span::styled("d", Style::default().fg(Color::Cyan)),
        Span::raw(" copy dbg "),
        Span::styled("Esc", Style::default().fg(Color::Cyan)),
        Span::raw(" back "),
        Span::styled("q", Style::default().fg(Color::Cyan)),
        Span::raw(" quit"),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

fn current_highlight_colors(state: &GameReviewState) -> ([u8; 3], [u8; 3]) {
    if state.current_half_move == 0 {
        return board::highlight_rgb(None);
    }
    let pm = &state.parsed_moves[state.current_half_move - 1];
    let cls = find_classification(state, pm.move_number, pm.color);
    board::highlight_rgb(cls)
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

fn phase_transition_label(
    last_phase: Option<GamePhase>,
    current_phase: Option<GamePhase>,
) -> Option<GamePhase> {
    match (last_phase, current_phase) {
        (Some(prev), Some(curr)) if prev != curr => Some(curr),
        _ => None,
    }
}

const LEFT_DECORATOR: &str = " ── ";
const RIGHT_DECORATOR: &str = " ── ";
const DECORATOR_OVERHEAD: usize = 8; // LEFT_DECORATOR (4 cols) + RIGHT_DECORATOR (4 cols)
const PAUSE_TICKS: usize = 4;

fn decorated_label_line(content: &str, width: usize) -> Line<'static> {
    let content_cols = content.chars().count();
    let pad = width.saturating_sub(DECORATOR_OVERHEAD + content_cols);
    let left_pad = pad / 2;
    let right_pad = pad - left_pad;
    Line::from(Span::styled(
        format!(
            "{LEFT_DECORATOR}{}{content}{}{RIGHT_DECORATOR}",
            " ".repeat(left_pad),
            " ".repeat(right_pad)
        ),
        Style::default().fg(Color::DarkGray),
    ))
}

fn section_label_line(label: &str, width: usize) -> Line<'static> {
    decorated_label_line(label, width)
}

fn opening_label_line(label: &str, max_width: usize, tick: usize, width: usize) -> Line<'static> {
    let char_count = label.chars().count();
    if char_count <= max_width {
        return decorated_label_line(label, width);
    }
    let excess = char_count - max_width;
    let cycle = 2 * (PAUSE_TICKS + excess);
    let pos = tick % cycle;
    let offset = if pos < PAUSE_TICKS {
        0
    } else if pos < PAUSE_TICKS + excess {
        pos - PAUSE_TICKS
    } else if pos < 2 * PAUSE_TICKS + excess {
        excess
    } else {
        excess - 1 - (pos - (2 * PAUSE_TICKS + excess))
    };
    let visible: String = label.chars().skip(offset).take(max_width).collect();
    decorated_label_line(&visible, width)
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

fn compute_time_spent(state: &GameReviewState) -> Option<f64> {
    if state.current_half_move == 0 {
        return None;
    }
    let idx = state.current_half_move - 1;
    let tc = &state.game.time_control;
    let init = widgets::parse_initial_clock(tc);
    let inc = widgets::parse_increment(tc);
    time_spent_at(&state.parsed_moves, idx, init, inc)
}

fn time_spent_at(
    moves: &[ParsedMove],
    idx: usize,
    initial: Option<f64>,
    increment: f64,
) -> Option<f64> {
    let curr = moves[idx].clock_seconds?;
    let prev = prev_same_color_clock(moves, idx, initial)?;
    let spent = prev + increment - curr;
    if spent > 0.0 { Some(spent) } else { None }
}

fn prev_same_color_clock(moves: &[ParsedMove], idx: usize, initial: Option<f64>) -> Option<f64> {
    let color = moves[idx].color;
    for i in (0..idx).rev() {
        if moves[i].color == color
            && let Some(c) = moves[i].clock_seconds
        {
            return Some(c);
        }
    }
    initial
}

fn current_clocks(state: &GameReviewState) -> (Option<f64>, Option<f64>) {
    let init = widgets::parse_initial_clock(&state.game.time_control);
    let mut white_clock = init;
    let mut black_clock = init;
    for pm in &state.parsed_moves[..state.current_half_move] {
        if let Some(c) = pm.clock_seconds {
            match pm.color {
                ChessColor::White => white_clock = Some(c),
                ChessColor::Black => black_clock = Some(c),
            }
        }
    }
    (white_clock, black_clock)
}

fn current_move_line(state: &GameReviewState) -> usize {
    if state.current_half_move == 0 {
        return 0;
    }
    let target = &state.parsed_moves[state.current_half_move - 1];
    let base = (target.move_number - 1) as usize;

    let mut extra_rows = 0;
    let mut last_phase: Option<GamePhase> = None;
    let has_opening_label = state.opening_half_moves.is_some()
        && state
            .game
            .opening_name
            .as_deref()
            .or(state.game.eco_code.as_deref())
            .is_some();
    let mut opening_counted = false;
    let mut i = 0;
    while i < state.parsed_moves.len() {
        let pm = &state.parsed_moves[i];
        let move_num = pm.move_number;
        if move_num > target.move_number {
            break;
        }

        let mut line_last_color = pm.color;
        if pm.color == ChessColor::White {
            i += 1;
            if i < state.parsed_moves.len() && state.parsed_moves[i].move_number == move_num {
                line_last_color = ChessColor::Black;
                i += 1;
            }
        } else {
            i += 1;
        }

        let line_phase = find_analyzed_move(state, move_num, line_last_color).map(|am| am.phase);
        if phase_transition_label(last_phase, line_phase).is_some() {
            extra_rows += 1;
        }
        if line_phase.is_some() {
            last_phase = line_phase;
        }

        if has_opening_label
            && !opening_counted
            && move_num < target.move_number
            && i >= state.opening_half_moves.unwrap()
        {
            extra_rows += 1;
            opening_counted = true;
        }
    }

    base + extra_rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ParsedMove;

    fn make_move(color: ChessColor, clock: Option<f64>) -> ParsedMove {
        ParsedMove {
            san: String::new(),
            uci: String::new(),
            fen_before: String::new(),
            fen_after: String::new(),
            move_number: 1,
            color,
            clock_seconds: clock,
        }
    }

    #[test]
    fn time_spent_first_white_move_no_increment() {
        let moves = vec![make_move(ChessColor::White, Some(295.0))];
        assert_eq!(time_spent_at(&moves, 0, Some(300.0), 0.0), Some(5.0));
    }

    #[test]
    fn time_spent_first_black_move_no_increment() {
        let moves = vec![
            make_move(ChessColor::White, Some(298.0)),
            make_move(ChessColor::Black, Some(296.0)),
        ];
        assert_eq!(time_spent_at(&moves, 1, Some(300.0), 0.0), Some(4.0));
    }

    #[test]
    fn time_spent_uses_same_color_prev() {
        let moves = vec![
            make_move(ChessColor::White, Some(290.0)),
            make_move(ChessColor::Black, Some(295.0)),
            make_move(ChessColor::White, Some(285.0)),
        ];
        assert_eq!(time_spent_at(&moves, 2, Some(300.0), 0.0), Some(5.0));
    }

    #[test]
    fn time_spent_none_when_no_initial_and_first_move() {
        let moves = vec![make_move(ChessColor::White, Some(295.0))];
        assert_eq!(time_spent_at(&moves, 0, None, 0.0), None);
    }

    #[test]
    fn time_spent_none_when_clock_missing() {
        let moves = vec![make_move(ChessColor::White, None)];
        assert_eq!(time_spent_at(&moves, 0, Some(300.0), 0.0), None);
    }

    #[test]
    fn time_spent_with_increment() {
        let moves = vec![
            make_move(ChessColor::White, Some(300.0)),
            make_move(ChessColor::Black, Some(299.0)),
            make_move(ChessColor::White, Some(302.0)),
        ];
        // prev=300, inc=5, curr=302 → spent = 300+5-302 = 3.0
        assert_eq!(time_spent_at(&moves, 2, Some(300.0), 5.0), Some(3.0));
    }

    #[test]
    fn time_spent_with_increment_first_move() {
        let moves = vec![make_move(ChessColor::White, Some(181.0))];
        // init=180, inc=2, curr=181 → spent = 180+2-181 = 1.0
        assert_eq!(time_spent_at(&moves, 0, Some(180.0), 2.0), Some(1.0));
    }

    #[test]
    fn prev_clock_skips_missing() {
        let moves = vec![
            make_move(ChessColor::White, Some(290.0)),
            make_move(ChessColor::Black, Some(295.0)),
            make_move(ChessColor::White, None),
            make_move(ChessColor::Black, Some(290.0)),
            make_move(ChessColor::White, Some(280.0)),
        ];
        assert_eq!(prev_same_color_clock(&moves, 4, Some(300.0)), Some(290.0));
    }

    #[test]
    fn captured_pieces_starting_position() {
        let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
        let (w, b) = captured_pieces(fen);
        assert!(w.is_empty());
        assert!(b.is_empty());
    }

    #[test]
    fn captured_pieces_missing_black_pawn_and_knight() {
        let fen = "rnbqkb1r/ppppppp1/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
        let (w, b) = captured_pieces(fen);
        assert_eq!(w, vec!['n', 'p']);
        assert!(b.is_empty());
    }

    #[test]
    fn captured_pieces_missing_white_queen() {
        let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNB1KBNR w KQkq - 0 1";
        let (w, b) = captured_pieces(fen);
        assert!(w.is_empty());
        assert_eq!(b, vec!['Q']);
    }

    #[test]
    fn material_diff_white_ahead() {
        let w_caps = vec!['q'];
        let b_caps = vec!['P'];
        assert_eq!(material_diff(&w_caps, &b_caps), 8);
    }

    #[test]
    fn material_diff_equal() {
        let w_caps = vec!['n'];
        let b_caps = vec!['B'];
        assert_eq!(material_diff(&w_caps, &b_caps), 0);
    }

    #[test]
    fn material_diff_black_ahead() {
        let w_caps: Vec<char> = vec![];
        let b_caps = vec!['R'];
        assert_eq!(material_diff(&w_caps, &b_caps), -5);
    }

    #[test]
    fn format_captures_produces_symbols() {
        let caps = vec!['q', 'p'];
        let result = format_captures(&caps);
        assert_eq!(result, "♛♟");
    }

    #[test]
    fn captured_pieces_white_takes_one_black_knight() {
        // Black missing g8 knight, white has all pieces
        let fen = "rnbqkb1r/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
        let (w_caps, b_caps) = captured_pieces(fen);
        assert_eq!(w_caps, vec!['n']);
        assert!(b_caps.is_empty());
        assert_eq!(material_diff(&w_caps, &b_caps), 3);
    }

    #[test]
    fn phase_transition_no_previous() {
        assert_eq!(phase_transition_label(None, Some(GamePhase::Opening)), None);
    }

    #[test]
    fn phase_transition_same_phase() {
        assert_eq!(
            phase_transition_label(Some(GamePhase::Opening), Some(GamePhase::Opening)),
            None
        );
    }

    #[test]
    fn phase_transition_on_change() {
        assert_eq!(
            phase_transition_label(Some(GamePhase::Opening), Some(GamePhase::Middlegame)),
            Some(GamePhase::Middlegame)
        );
        assert_eq!(
            phase_transition_label(Some(GamePhase::Middlegame), Some(GamePhase::Endgame)),
            Some(GamePhase::Endgame)
        );
    }

    #[test]
    fn phase_transition_no_analysis_data() {
        assert_eq!(phase_transition_label(Some(GamePhase::Opening), None), None);
    }

    #[test]
    fn rank_labels_top_to_bottom() {
        assert_eq!(rank_label(0), '8');
        assert_eq!(rank_label(7), '1');
    }

    #[test]
    fn file_labels_left_to_right() {
        assert_eq!(file_label(0), 'a');
        assert_eq!(file_label(7), 'h');
    }

    #[test]
    fn opening_label_short_centered() {
        let line = opening_label_line("Italian", 16, 0, 25);
        let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
        // 25 - 8 (overhead) - 7 (label) = 10 pad → 5 left + 5 right
        assert_eq!(text, " ──      Italian      ── ");
        assert_eq!(text.chars().count(), 25);
    }

    #[test]
    fn opening_label_long_at_tick_zero_shows_start() {
        let label = "Queen's Gambit Declined";
        let max_w = 12;
        let width = max_w + DECORATOR_OVERHEAD;
        let line = opening_label_line(label, max_w, 0, width);
        let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
        assert_eq!(text, " ── Queen's Gamb ── ");
    }

    #[test]
    fn opening_label_long_at_mid_cycle_shows_shifted() {
        let label = "Queen's Gambit Declined";
        let max_w = 12;
        let width = max_w + DECORATOR_OVERHEAD;
        let excess = label.chars().count() - max_w; // 11
        let slice = |off: usize| -> String { label.chars().skip(off).take(max_w).collect() };
        let line = opening_label_line(label, max_w, PAUSE_TICKS + 5, width);
        let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
        assert_eq!(text, format!(" ── {} ── ", slice(5)));
        let line_end = opening_label_line(label, max_w, PAUSE_TICKS + excess, width);
        let text_end: String = line_end.spans.iter().map(|s| s.content.as_ref()).collect();
        assert_eq!(text_end, format!(" ── {} ── ", slice(excess)));
    }

    #[test]
    fn opening_label_return_phase_scrolls_back() {
        let label = "Queen's Gambit Declined";
        let max_w = 12;
        let width = max_w + DECORATOR_OVERHEAD;
        let excess = label.chars().count() - max_w; // 11
        let cycle = 2 * (PAUSE_TICKS + excess);
        let slice = |off: usize| -> String { label.chars().skip(off).take(max_w).collect() };
        let tick = 2 * PAUSE_TICKS + excess;
        let line = opening_label_line(label, max_w, tick, width);
        let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
        assert_eq!(text, format!(" ── {} ── ", slice(excess - 1)));
        let line_wrap = opening_label_line(label, max_w, cycle - 1, width);
        let text_wrap: String = line_wrap.spans.iter().map(|s| s.content.as_ref()).collect();
        assert_eq!(text_wrap, format!(" ── {} ── ", slice(0)));
    }

    fn make_review_state(
        opening_name: Option<&str>,
        opening_half_moves: Option<usize>,
        current_half_move: usize,
    ) -> GameReviewState {
        GameReviewState {
            game: crate::models::Game {
                uuid: String::new(),
                url: String::new(),
                pgn: String::new(),
                time_class: crate::models::TimeClass::Blitz,
                time_control: String::new(),
                eco_code: None,
                opening_name: opening_name.map(String::from),
                end_time: 0,
                user_color: crate::models::Color::White,
                user_rating: 1500,
                opponent_rating: 1500,
                user_result: crate::models::GameResult::Win,
                user_result_detail: None,
                opponent_result_detail: None,
            },
            analyzed_moves: vec![],
            parsed_moves: vec![],
            opening_half_moves,
            current_half_move,
            board_flipped: false,
            board_image_state: None,
            king_icons: None,
            tick: 0,
        }
    }

    #[test]
    fn needs_animation_false_without_opening() {
        let state = make_review_state(None, None, 5);
        assert!(!needs_animation(&state));
    }

    #[test]
    fn needs_animation_false_for_short_name() {
        let state = make_review_state(Some("Italian"), Some(4), 5);
        assert!(!needs_animation(&state));
    }

    #[test]
    fn needs_animation_true_for_long_name_past_opening() {
        let long = "Queen's Gambit Declined: Exchange Variation";
        let state = make_review_state(Some(long), Some(4), 5);
        assert!(needs_animation(&state));
    }

    #[test]
    fn needs_animation_false_before_opening_shown() {
        let long = "Queen's Gambit Declined: Exchange Variation";
        let state = make_review_state(Some(long), Some(4), 2);
        assert!(!needs_animation(&state));
    }

    #[test]
    fn labels_correct_when_flipped() {
        for visual in 0..8u32 {
            let (rank, file) = board_coords(true, visual, visual);
            let (rank_u, file_u) = board_coords(false, visual, visual);
            assert_eq!(rank_label(rank), rank_label(7 - rank_u));
            assert_eq!(file_label(file), file_label(7 - file_u));
        }
    }
}
