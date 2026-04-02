mod state;

use std::io;

use ratatui::{
    crossterm::event::{self, Event, KeyCode, KeyEventKind},
    DefaultTerminal, Frame,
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

fn run_inner(db_path: &str) -> io::Result<()> {
    let conn = crate::db::open(db_path)
        .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;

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
    use ratatui::widgets::Paragraph;
    let text = match app.screen {
        Screen::GamesList => format!(
            "Chess Trainer TUI - {} games loaded - Press q to quit",
            app.games_state.games.len()
        ),
        Screen::GameReview => "Game Review - Press Esc to go back".to_string(),
    };
    frame.render_widget(Paragraph::new(text), frame.area());
}

fn handle_games_list_input(app: &mut App, key: KeyCode) {
    match key {
        KeyCode::Char('q') | KeyCode::Esc => app.should_quit = true,
        KeyCode::Enter => app.select_game(),
        _ => {}
    }
}

fn handle_review_input(app: &mut App, key: KeyCode) {
    match key {
        KeyCode::Esc => app.back_to_list(),
        KeyCode::Char('q') => app.should_quit = true,
        _ => {}
    }
}
