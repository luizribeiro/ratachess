mod board;
mod games;
mod review;
mod state;
mod widgets;

use std::io;

use ratatui::{
    DefaultTerminal, Frame,
    crossterm::event::{self, Event, KeyCode, KeyEventKind},
};

use state::{App, Screen};

pub fn run(db_path: &str) -> ! {
    let result = run_inner(db_path);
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

fn run_inner(db_path: &str) -> io::Result<()> {
    install_panic_hook();

    let conn = crate::db::open(db_path).map_err(io::Error::other)?;

    let mut app = App::new(conn)?;
    let mut terminal = ratatui::init();
    let result = event_loop(&mut terminal, &mut app);
    ratatui::restore();
    result
}

fn event_loop(terminal: &mut DefaultTerminal, app: &mut App) -> io::Result<()> {
    loop {
        terminal.draw(|frame| draw(frame, app))?;

        if let Event::Key(key) = event::read()? {
            if key.kind != KeyEventKind::Press {
                continue;
            }
            match app.screen {
                Screen::GamesList => handle_games_list_input(app, key.code),
                Screen::GameReview => handle_review_input(app, key.code),
            }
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
            if let Some(ref state) = app.review_state {
                review::draw(frame, state);
            }
        }
    }
}

fn handle_games_list_input(app: &mut App, key: KeyCode) {
    use crate::models::{GameResult, TimeClass};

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
        KeyCode::End => {
            state.current_half_move = max;
        }
        KeyCode::Char('f') => {
            state.board_flipped = !state.board_flipped;
        }
        _ => {}
    }
}
