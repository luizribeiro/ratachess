use std::io;

use ratatui::{
    crossterm::event::{self, Event, KeyCode, KeyEventKind},
    DefaultTerminal, Frame,
};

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
    let _conn = crate::db::open(db_path)
        .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;

    let mut terminal = ratatui::init();
    let result = event_loop(&mut terminal);
    ratatui::restore();
    result
}

fn event_loop(terminal: &mut DefaultTerminal) -> io::Result<()> {
    loop {
        terminal.draw(draw)?;

        if let Event::Key(key) = event::read()? {
            if key.kind != KeyEventKind::Press {
                continue;
            }
            if key.code == KeyCode::Char('q') || key.code == KeyCode::Esc {
                return Ok(());
            }
        }
    }
}

fn draw(frame: &mut Frame) {
    use ratatui::widgets::Paragraph;
    let text = Paragraph::new("Chess Trainer TUI - Press q to quit");
    frame.render_widget(text, frame.area());
}
