mod board;
mod board_image;
mod games;
mod review;
mod state;
mod widgets;

use std::io;
use std::time::Duration;

use ratatui::{
    DefaultTerminal, Frame,
    crossterm::event::{self, Event, KeyCode, KeyEventKind},
};

use crate::config::BoardRenderer;
use state::{App, Screen};

pub fn run(db_path: &str, renderer: BoardRenderer) -> ! {
    let result = run_inner(db_path, renderer);
    match result {
        Ok(()) => std::process::exit(0),
        Err(e) => {
            eprintln!("TUI error: {e}");
            std::process::exit(1);
        }
    }
}

fn install_panic_hook() {
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        ratatui::restore();
        original_hook(panic_info);
    }));
}

fn run_inner(db_path: &str, renderer: BoardRenderer) -> io::Result<()> {
    install_panic_hook();

    let picker = match renderer {
        BoardRenderer::Auto => {
            std::thread::spawn(board_image::warm_cache);
            ratatui_image::picker::Picker::from_query_stdio().ok()
        }
        BoardRenderer::Unicode => None,
        BoardRenderer::Image => {
            std::thread::spawn(board_image::warm_cache);
            let picker = ratatui_image::picker::Picker::from_query_stdio().map_err(|e| {
                io::Error::other(format!("terminal does not support image rendering: {e}"))
            })?;
            Some(picker)
        }
    };

    let conn = crate::db::open(db_path).map_err(io::Error::other)?;
    let mut app = App::new(conn, picker)?;
    let mut terminal = ratatui::init();
    let result = event_loop(&mut terminal, &mut app);
    ratatui::restore();
    result
}

const TICK_MS: u64 = 200;

fn event_loop(terminal: &mut DefaultTerminal, app: &mut App) -> io::Result<()> {
    loop {
        terminal.draw(|frame| draw(frame, app))?;

        let needs_build = app.picker.is_some()
            && app
                .review_state
                .as_ref()
                .is_some_and(|s| s.board_image_state.is_none());
        if needs_build {
            let picker = app.picker.as_ref().unwrap();
            let state = app.review_state.as_mut().unwrap();
            review::build_board_image(state, picker);
            continue;
        }

        let had_event = if event::poll(Duration::from_millis(TICK_MS))? {
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    continue;
                }
                match app.screen {
                    Screen::GamesList => handle_games_list_input(app, key.code),
                    Screen::GameReview => handle_review_input(app, key.code),
                }
            }
            true
        } else {
            false
        };

        if !had_event && let Some(ref mut state) = app.review_state {
            state.tick += 1;
        }

        if app.should_quit {
            return Ok(());
        }
    }
}

fn draw(frame: &mut Frame, app: &mut App) {
    match app.screen {
        Screen::GamesList => games::draw(frame, app),
        Screen::GameReview => {
            if let Some(ref mut state) = app.review_state {
                review::draw(frame, state, app.picker.as_ref());
            }
        }
    }
}

fn consume_gg(pending_g: &mut bool, key: KeyCode) -> Option<bool> {
    if key == KeyCode::Char('g') {
        if *pending_g {
            *pending_g = false;
            return Some(true);
        }
        *pending_g = true;
        return Some(false);
    }
    *pending_g = false;
    None
}

fn handle_games_list_input(app: &mut App, key: KeyCode) {
    use crate::models::{GameResult, TimeClass};

    if let Some(completed) = consume_gg(&mut app.pending_g, key) {
        if completed && !app.games_state.games.is_empty() {
            app.games_state.table_state.select(Some(0));
        }
        return;
    }

    match key {
        KeyCode::Char('q') | KeyCode::Esc => app.should_quit = true,
        KeyCode::Enter => app.select_game(),

        KeyCode::Down | KeyCode::Char('j') => {
            let len = app.games_state.games.len();
            if len > 0 {
                let i = app.games_state.table_state.selected().unwrap_or(0);
                app.games_state
                    .table_state
                    .select(Some((i + 1).min(len - 1)));
            }
        }
        KeyCode::Up | KeyCode::Char('k') => {
            let i = app.games_state.table_state.selected().unwrap_or(0);
            app.games_state
                .table_state
                .select(Some(i.saturating_sub(1)));
        }
        KeyCode::Char('G') => {
            let len = app.games_state.games.len();
            if len > 0 {
                app.games_state.table_state.select(Some(len - 1));
            }
        }

        KeyCode::Char('0') => {
            app.games_state.filter_time_class = None;
            app.apply_filters();
        }
        KeyCode::Char('1') => {
            app.games_state.filter_time_class = Some(TimeClass::Bullet);
            app.apply_filters();
        }
        KeyCode::Char('2') => {
            app.games_state.filter_time_class = Some(TimeClass::Blitz);
            app.apply_filters();
        }
        KeyCode::Char('3') => {
            app.games_state.filter_time_class = Some(TimeClass::Rapid);
            app.apply_filters();
        }
        KeyCode::Char('4') => {
            app.games_state.filter_time_class = Some(TimeClass::Daily);
            app.apply_filters();
        }

        KeyCode::Char('w') => {
            toggle_result_filter(app, GameResult::Win);
        }
        KeyCode::Char('l') => {
            toggle_result_filter(app, GameResult::Loss);
        }
        KeyCode::Char('d') => {
            toggle_result_filter(app, GameResult::Draw);
        }

        KeyCode::Char('a') => {
            app.games_state.filter_analyzed_only = !app.games_state.filter_analyzed_only;
            app.apply_filters();
        }
        KeyCode::Char('r') => {
            app.games_state.filter_time_class = None;
            app.games_state.filter_result = None;
            app.games_state.filter_analyzed_only = false;
            app.apply_filters();
        }

        _ => {}
    }
}

fn toggle_result_filter(app: &mut App, result: crate::models::GameResult) {
    if app.games_state.filter_result == Some(result) {
        app.games_state.filter_result = None;
    } else {
        app.games_state.filter_result = Some(result);
    }
    app.apply_filters();
}

fn handle_review_input(app: &mut App, key: KeyCode) {
    if let Some(completed) = consume_gg(&mut app.pending_g, key) {
        if completed && let Some(ref mut state) = app.review_state {
            state.current_half_move = 0;
        }
        return;
    }

    let Some(ref mut state) = app.review_state else {
        return;
    };
    let max = state.parsed_moves.len();

    match key {
        KeyCode::Esc => {
            app.back_to_list();
        }
        KeyCode::Char('q') => {
            app.should_quit = true;
        }

        KeyCode::Right | KeyCode::Char('l') => {
            if state.current_half_move < max {
                state.current_half_move += 1;
            }
        }
        KeyCode::Left | KeyCode::Char('h') => {
            state.current_half_move = state.current_half_move.saturating_sub(1);
        }
        KeyCode::Home => {
            state.current_half_move = 0;
        }
        KeyCode::End | KeyCode::Char('G') => {
            state.current_half_move = max;
        }
        KeyCode::Char('f') => {
            state.board_flipped = !state.board_flipped;
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::KeyCode;

    fn test_app() -> App {
        let conn = crate::db::open(":memory:").unwrap();
        App::new(conn, None).unwrap()
    }

    #[test]
    fn consume_gg_first_g_returns_incomplete() {
        let mut pending = false;
        assert_eq!(consume_gg(&mut pending, KeyCode::Char('g')), Some(false));
        assert!(pending);
    }

    #[test]
    fn consume_gg_second_g_returns_completed() {
        let mut pending = true;
        assert_eq!(consume_gg(&mut pending, KeyCode::Char('g')), Some(true));
        assert!(!pending);
    }

    #[test]
    fn consume_gg_non_g_clears_pending() {
        let mut pending = true;
        assert_eq!(consume_gg(&mut pending, KeyCode::Char('j')), None);
        assert!(!pending);
    }

    #[test]
    fn games_list_g_then_j_cancels_pending_and_moves_down() {
        let mut app = test_app();
        app.games_state.games = vec![dummy_game("1"), dummy_game("2"), dummy_game("3")];
        app.games_state.table_state.select(Some(0));

        handle_games_list_input(&mut app, KeyCode::Char('g'));
        assert!(app.pending_g);

        handle_games_list_input(&mut app, KeyCode::Char('j'));
        assert!(!app.pending_g);
        assert_eq!(app.games_state.table_state.selected(), Some(1));
    }

    #[test]
    fn games_list_gg_goes_to_top() {
        let mut app = test_app();
        app.games_state.games = vec![dummy_game("1"), dummy_game("2"), dummy_game("3")];
        app.games_state.table_state.select(Some(2));

        handle_games_list_input(&mut app, KeyCode::Char('g'));
        handle_games_list_input(&mut app, KeyCode::Char('g'));
        assert_eq!(app.games_state.table_state.selected(), Some(0));
    }

    #[test]
    fn games_list_big_g_goes_to_bottom() {
        let mut app = test_app();
        app.games_state.games = vec![dummy_game("1"), dummy_game("2"), dummy_game("3")];
        app.games_state.table_state.select(Some(0));

        handle_games_list_input(&mut app, KeyCode::Char('G'));
        assert_eq!(app.games_state.table_state.selected(), Some(2));
    }

    #[test]
    fn games_list_gg_on_empty_list_does_not_panic() {
        let mut app = test_app();
        app.games_state.games = vec![];
        app.games_state.table_state.select(None);

        handle_games_list_input(&mut app, KeyCode::Char('g'));
        handle_games_list_input(&mut app, KeyCode::Char('g'));
        assert_eq!(app.games_state.table_state.selected(), None);
    }

    #[test]
    fn review_gg_goes_to_start() {
        let mut app = test_app();
        app.review_state = Some(state::GameReviewState {
            game: dummy_game("1"),
            analyzed_moves: vec![],
            parsed_moves: vec![dummy_parsed_move(); 10],
            opening_half_moves: None,
            current_half_move: 5,
            board_flipped: false,
            board_image_state: None,
            king_icons: None,
            tick: 0,
        });

        handle_review_input(&mut app, KeyCode::Char('g'));
        handle_review_input(&mut app, KeyCode::Char('g'));
        assert_eq!(app.review_state.as_ref().unwrap().current_half_move, 0);
    }

    #[test]
    fn review_big_g_goes_to_end() {
        let mut app = test_app();
        app.review_state = Some(state::GameReviewState {
            game: dummy_game("1"),
            analyzed_moves: vec![],
            parsed_moves: vec![dummy_parsed_move(); 10],
            opening_half_moves: None,
            current_half_move: 3,
            board_flipped: false,
            board_image_state: None,
            king_icons: None,
            tick: 0,
        });

        handle_review_input(&mut app, KeyCode::Char('G'));
        assert_eq!(app.review_state.as_ref().unwrap().current_half_move, 10);
    }

    fn dummy_game(uuid: &str) -> crate::models::Game {
        crate::models::Game {
            uuid: uuid.to_string(),
            url: String::new(),
            pgn: String::new(),
            time_class: crate::models::TimeClass::Blitz,
            time_control: String::new(),
            eco_code: None,
            opening_name: None,
            end_time: 0,
            user_color: crate::models::Color::White,
            user_rating: 1500,
            opponent_rating: 1500,
            user_result: crate::models::GameResult::Win,
            user_result_detail: None,
            opponent_result_detail: None,
        }
    }

    fn dummy_parsed_move() -> crate::models::ParsedMove {
        crate::models::ParsedMove {
            san: "e4".to_string(),
            uci: "e2e4".to_string(),
            fen_before: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_string(),
            fen_after: "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1".to_string(),
            move_number: 1,
            color: crate::models::Color::White,
            clock_seconds: None,
        }
    }
}
