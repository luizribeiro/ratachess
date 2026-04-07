use std::io;

use ratatui::widgets::TableState;
use ratatui_image::picker::Picker;
use ratatui_image::protocol::StatefulProtocol;
use rusqlite::Connection;

use super::filter_panel::FilterPanelState;
use crate::db;
use crate::models::{AnalyzedMove, Filters, Game, ParsedMove};
use crate::{opening, pgn};

#[derive(PartialEq, Eq)]
pub enum Screen {
    GamesList,
    GameReview,
}

pub struct App {
    pub screen: Screen,
    pub games_state: GamesListState,
    pub review_state: Option<GameReviewState>,
    pub filter_panel: Option<FilterPanelState>,
    pub conn: Connection,
    pub should_quit: bool,
    pub should_sync: bool,
    pub pending_g: bool,
    pub picker: Picker,
}

pub struct GamesListState {
    pub games: Vec<Game>,
    pub table_state: TableState,
    pub filters: Filters,
    pub total_count: i32,
    pub analyzed_count: i32,
}

pub struct GameReviewState {
    pub game: Game,
    pub analyzed_moves: Vec<AnalyzedMove>,
    pub parsed_moves: Vec<ParsedMove>,
    pub opening_half_moves: Option<usize>,
    pub current_half_move: usize,
    pub board_flipped: bool,
    pub board_image_state: Option<BoardImageState>,
    pub king_icons: Option<KingIcons>,
    pub tick: usize,
}

pub struct KingIcons {
    pub user: StatefulProtocol,
    pub opp: StatefulProtocol,
}

pub struct BoardImageState {
    pub squares: Vec<SquareImage>,
    pub sentinel: StatefulProtocol,
}

pub struct SquareImage {
    pub protocol: Option<StatefulProtocol>,
    pub piece: char,
    pub bg: [u8; 3],
}

impl App {
    pub fn new(conn: Connection, picker: Picker) -> io::Result<Self> {
        let stats = db::get_stats(&conn).map_err(io::Error::other)?;
        let filters = Filters::default();
        let games = db::get_games_with_filters(&conn, &filters).map_err(io::Error::other)?;

        let mut table_state = TableState::default();
        if !games.is_empty() {
            table_state.select(Some(0));
        }

        Ok(Self {
            screen: Screen::GamesList,
            games_state: GamesListState {
                games,
                table_state,
                filters,
                total_count: stats.total_games,
                analyzed_count: stats.analyzed_games,
            },
            review_state: None,
            filter_panel: None,
            conn,
            should_quit: false,
            should_sync: false,
            pending_g: false,
            picker,
        })
    }

    pub fn refresh(&mut self) {
        if let Ok(stats) = db::get_stats(&self.conn) {
            self.games_state.total_count = stats.total_games;
            self.games_state.analyzed_count = stats.analyzed_games;
        }
        self.apply_filters();
    }

    pub fn apply_filters(&mut self) {
        let games =
            db::get_games_with_filters(&self.conn, &self.games_state.filters).unwrap_or_default();

        self.games_state.games = games;
        if self.games_state.games.is_empty() {
            self.games_state.table_state.select(None);
        } else {
            self.games_state.table_state.select(Some(0));
        }
    }

    pub fn select_game(&mut self) {
        self.pending_g = false;
        let Some(idx) = self.games_state.table_state.selected() else {
            return;
        };
        let Some(game) = self.games_state.games.get(idx) else {
            return;
        };

        let analyzed_moves =
            db::get_analyzed_moves_for_game(&self.conn, &game.uuid).unwrap_or_default();
        let parsed_moves = pgn::parse_pgn(&game.pgn);
        let opening_half_moves = opening::classify(&parsed_moves).map(|(_, _, hm)| hm);
        let board_flipped = game.user_color == crate::models::Color::Black;

        self.review_state = Some(GameReviewState {
            game: game.clone(),
            analyzed_moves,
            parsed_moves,
            opening_half_moves,
            current_half_move: 0,
            board_flipped,
            board_image_state: None,
            king_icons: None,
            tick: 0,
        });
        self.screen = Screen::GameReview;
    }

    pub fn back_to_list(&mut self) {
        self.pending_g = false;
        self.screen = Screen::GamesList;
        self.review_state = None;
    }
}
