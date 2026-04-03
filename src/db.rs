use rusqlite::{Connection, params};

use crate::models::{
    AnalyzedMove, Color, Game, GamePhase, GameResult, MoveClassification, ResultDetail, TimeClass,
};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS fetched_months (
    year INTEGER NOT NULL,
    month INTEGER NOT NULL,
    PRIMARY KEY (year, month)
);

CREATE TABLE IF NOT EXISTS games (
    uuid TEXT PRIMARY KEY,
    pgn TEXT NOT NULL,
    url TEXT NOT NULL,
    end_time INTEGER NOT NULL,
    time_class TEXT NOT NULL,
    time_control TEXT NOT NULL,
    eco_code TEXT,
    opening_name TEXT,
    user_color TEXT NOT NULL,
    user_rating INTEGER NOT NULL,
    opponent_rating INTEGER NOT NULL,
    user_result TEXT NOT NULL,
    analyzed INTEGER NOT NULL DEFAULT 0,
    result_detail TEXT,
    opponent_result_detail TEXT
);

CREATE TABLE IF NOT EXISTS analyzed_moves (
    game_uuid TEXT NOT NULL REFERENCES games(uuid),
    move_number INTEGER NOT NULL,
    color TEXT NOT NULL,
    san TEXT NOT NULL,
    uci TEXT NOT NULL,
    eval_before_cp INTEGER,
    eval_before_mate INTEGER,
    eval_after_cp INTEGER,
    eval_after_mate INTEGER,
    best_move_uci TEXT NOT NULL,
    classification TEXT NOT NULL,
    eval_loss_cp INTEGER NOT NULL,
    phase TEXT NOT NULL,
    clock_seconds REAL,
    time_spent REAL,
    PRIMARY KEY (game_uuid, move_number, color)
);

CREATE INDEX IF NOT EXISTS idx_moves_classification ON analyzed_moves(classification);
CREATE INDEX IF NOT EXISTS idx_moves_phase ON analyzed_moves(phase);
CREATE INDEX IF NOT EXISTS idx_games_time_class ON games(time_class);
CREATE INDEX IF NOT EXISTS idx_games_eco ON games(eco_code);
CREATE INDEX IF NOT EXISTS idx_games_analyzed ON games(analyzed);
CREATE INDEX IF NOT EXISTS idx_games_end_time ON games(end_time);
";

pub fn open(path: &str) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
    conn.execute_batch(SCHEMA)?;
    add_column_if_missing(&conn, "ALTER TABLE games ADD COLUMN result_detail TEXT")?;
    add_column_if_missing(
        &conn,
        "ALTER TABLE games ADD COLUMN opponent_result_detail TEXT",
    )?;
    add_column_if_missing(
        &conn,
        "ALTER TABLE games ADD COLUMN opening_half_moves INTEGER",
    )?;
    Ok(conn)
}

fn add_column_if_missing(conn: &Connection, sql: &str) -> rusqlite::Result<()> {
    match conn.execute(sql, []) {
        Ok(_) => Ok(()),
        Err(ref e) if e.to_string().contains("duplicate column") => Ok(()),
        Err(e) => Err(e),
    }
}

pub fn is_month_fetched(conn: &Connection, year: i32, month: i32) -> rusqlite::Result<bool> {
    let count: i32 = conn.query_row(
        "SELECT COUNT(*) FROM fetched_months WHERE year = ?1 AND month = ?2",
        params![year, month],
        |row| row.get(0),
    )?;
    Ok(count > 0)
}

pub fn mark_month_fetched(conn: &Connection, year: i32, month: i32) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO fetched_months (year, month) VALUES (?1, ?2)",
        params![year, month],
    )?;
    Ok(())
}

#[cfg(test)]
pub fn unmark_month_fetched(conn: &Connection, year: i32, month: i32) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM fetched_months WHERE year = ?1 AND month = ?2",
        params![year, month],
    )?;
    Ok(())
}

pub(crate) fn latest_game_time(
    conn: &Connection,
    url_prefix: &str,
) -> rusqlite::Result<Option<i64>> {
    conn.query_row(
        "SELECT MAX(end_time) FROM games WHERE url LIKE ?1",
        params![format!("{url_prefix}%")],
        |row| row.get(0),
    )
}

pub fn upsert_game(conn: &Connection, game: &Game) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO games (uuid, pgn, url, end_time, time_class, time_control, eco_code, opening_name, opening_half_moves, user_color, user_rating, opponent_rating, user_result, result_detail, opponent_result_detail)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
         ON CONFLICT(uuid) DO UPDATE SET
            pgn = excluded.pgn,
            url = excluded.url,
            end_time = excluded.end_time,
            time_class = excluded.time_class,
            time_control = excluded.time_control,
            eco_code = excluded.eco_code,
            opening_name = excluded.opening_name,
            opening_half_moves = excluded.opening_half_moves,
            user_color = excluded.user_color,
            user_rating = excluded.user_rating,
            opponent_rating = excluded.opponent_rating,
            user_result = excluded.user_result,
            result_detail = excluded.result_detail,
            opponent_result_detail = excluded.opponent_result_detail",
        params![
            game.uuid,
            game.pgn,
            game.url,
            game.end_time,
            game.time_class.as_str(),
            game.time_control,
            game.eco_code,
            game.opening_name,
            game.opening_half_moves,
            game.user_color.as_str(),
            game.user_rating,
            game.opponent_rating,
            game.user_result.as_str(),
            game.user_result_detail.map(|d| d.as_str()),
            game.opponent_result_detail.map(|d| d.as_str()),
        ],
    )?;
    Ok(())
}

pub fn insert_analyzed_moves(conn: &Connection, moves: &[AnalyzedMove]) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    {
        let mut stmt = tx.prepare(
            "INSERT OR REPLACE INTO analyzed_moves
             (game_uuid, move_number, color, san, uci, eval_before_cp, eval_before_mate,
              eval_after_cp, eval_after_mate, best_move_uci, classification, eval_loss_cp,
              phase, clock_seconds, time_spent)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        )?;
        for m in moves {
            stmt.execute(params![
                m.game_uuid,
                m.move_number,
                m.color.as_str(),
                m.san,
                m.uci,
                m.eval_before_cp,
                m.eval_before_mate,
                m.eval_after_cp,
                m.eval_after_mate,
                m.best_move_uci,
                m.classification.as_str(),
                m.eval_loss_cp,
                m.phase.as_str(),
                m.clock_seconds,
                m.time_spent,
            ])?;
        }
    }
    tx.commit()?;
    Ok(())
}

pub fn reset_analysis(conn: &Connection, time_class: Option<&str>) -> rusqlite::Result<usize> {
    if let Some(tc) = time_class {
        conn.execute(
            "DELETE FROM analyzed_moves WHERE game_uuid IN (SELECT uuid FROM games WHERE time_class = ?1)",
            params![tc],
        )?;
        let count = conn.execute(
            "UPDATE games SET analyzed = 0 WHERE time_class = ?1",
            params![tc],
        )?;
        Ok(count)
    } else {
        conn.execute("DELETE FROM analyzed_moves", [])?;
        let count = conn.execute("UPDATE games SET analyzed = 0", [])?;
        Ok(count)
    }
}

pub fn mark_game_analyzed(conn: &Connection, uuid: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE games SET analyzed = 1 WHERE uuid = ?1",
        params![uuid],
    )?;
    Ok(())
}

fn row_to_analyzed_move(row: &rusqlite::Row) -> rusqlite::Result<AnalyzedMove> {
    Ok(AnalyzedMove {
        game_uuid: row.get(0)?,
        move_number: row.get(1)?,
        color: match row.get::<_, String>(2)?.as_str() {
            "white" => Color::White,
            _ => Color::Black,
        },
        san: row.get(3)?,
        uci: row.get(4)?,
        eval_before_cp: row.get(5)?,
        eval_before_mate: row.get(6)?,
        eval_after_cp: row.get(7)?,
        eval_after_mate: row.get(8)?,
        best_move_uci: row.get(9)?,
        classification: MoveClassification::from_str_opt(&row.get::<_, String>(10)?)
            .unwrap_or(MoveClassification::Good),
        eval_loss_cp: row.get(11)?,
        phase: GamePhase::from_str_opt(&row.get::<_, String>(12)?).unwrap_or(GamePhase::Middlegame),
        clock_seconds: row.get(13)?,
        time_spent: row.get(14)?,
    })
}

const ANALYZED_MOVE_COLUMNS: &str =
    "game_uuid, move_number, color, san, uci, eval_before_cp, eval_before_mate,
     eval_after_cp, eval_after_mate, best_move_uci, classification, eval_loss_cp,
     phase, clock_seconds, time_spent";

fn row_to_game(row: &rusqlite::Row) -> rusqlite::Result<Game> {
    Ok(Game {
        uuid: row.get(0)?,
        pgn: row.get(1)?,
        url: row.get(2)?,
        end_time: row.get(3)?,
        time_class: TimeClass::from_str_opt(&row.get::<_, String>(4)?).unwrap_or(TimeClass::Blitz),
        time_control: row.get(5)?,
        eco_code: row.get(6)?,
        opening_name: row.get(7)?,
        opening_half_moves: row.get(8)?,
        user_color: match row.get::<_, String>(9)?.as_str() {
            "white" => Color::White,
            _ => Color::Black,
        },
        user_rating: row.get(10)?,
        opponent_rating: row.get(11)?,
        user_result: match row.get::<_, String>(12)?.as_str() {
            "win" => GameResult::Win,
            "loss" => GameResult::Loss,
            _ => GameResult::Draw,
        },
        user_result_detail: row
            .get::<_, Option<String>>(13)?
            .and_then(|s| ResultDetail::from_str_opt(&s)),
        opponent_result_detail: row
            .get::<_, Option<String>>(14)?
            .and_then(|s| ResultDetail::from_str_opt(&s)),
    })
}

const GAME_COLUMNS: &str =
    "uuid, pgn, url, end_time, time_class, time_control, eco_code, opening_name, opening_half_moves,
     user_color, user_rating, opponent_rating, user_result, result_detail, opponent_result_detail";

pub fn get_unanalyzed_games(
    conn: &Connection,
    limit: Option<usize>,
    time_class: Option<&str>,
) -> rusqlite::Result<Vec<Game>> {
    let sql = match (time_class.is_some(), limit.is_some()) {
        (true, true) => format!(
            "SELECT {GAME_COLUMNS} FROM games WHERE analyzed = 0 AND time_class = ?1 ORDER BY end_time ASC LIMIT ?2"
        ),
        (true, false) => format!(
            "SELECT {GAME_COLUMNS} FROM games WHERE analyzed = 0 AND time_class = ?1 ORDER BY end_time ASC"
        ),
        (false, true) => format!(
            "SELECT {GAME_COLUMNS} FROM games WHERE analyzed = 0 ORDER BY end_time ASC LIMIT ?1"
        ),
        (false, false) => {
            format!("SELECT {GAME_COLUMNS} FROM games WHERE analyzed = 0 ORDER BY end_time ASC")
        }
    };

    let mut stmt = conn.prepare(&sql)?;
    let rows = match (time_class, limit) {
        (Some(tc), Some(lim)) => stmt.query_map(params![tc, lim], row_to_game)?,
        (Some(tc), None) => stmt.query_map(params![tc], row_to_game)?,
        (None, Some(lim)) => stmt.query_map(params![lim], row_to_game)?,
        (None, None) => stmt.query_map([], row_to_game)?,
    };
    rows.collect()
}

pub fn get_all_games(
    conn: &Connection,
    time_class: Option<&str>,
    result: Option<&str>,
) -> rusqlite::Result<Vec<Game>> {
    get_all_games_filtered(conn, time_class, result, false)
}

pub fn get_all_games_filtered(
    conn: &Connection,
    time_class: Option<&str>,
    result: Option<&str>,
    analyzed_only: bool,
) -> rusqlite::Result<Vec<Game>> {
    let mut conditions = Vec::new();
    let mut param_values: Vec<Box<dyn rusqlite::types::ToSql>> = Vec::new();

    if let Some(tc) = time_class {
        param_values.push(Box::new(tc.to_string()));
        conditions.push(format!("time_class = ?{}", param_values.len()));
    }
    if let Some(r) = result {
        param_values.push(Box::new(r.to_string()));
        conditions.push(format!("user_result = ?{}", param_values.len()));
    }
    if analyzed_only {
        conditions.push("analyzed = 1".to_string());
    }

    let where_clause = if conditions.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", conditions.join(" AND "))
    };

    let sql = format!("SELECT {GAME_COLUMNS} FROM games{where_clause} ORDER BY end_time DESC");

    let mut stmt = conn.prepare(&sql)?;
    let params: Vec<&dyn rusqlite::types::ToSql> =
        param_values.iter().map(|p| p.as_ref()).collect();
    let rows = stmt.query_map(params.as_slice(), row_to_game)?;
    rows.collect()
}

pub fn get_analyzed_moves_for_game(
    conn: &Connection,
    game_uuid: &str,
) -> rusqlite::Result<Vec<AnalyzedMove>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {ANALYZED_MOVE_COLUMNS} FROM analyzed_moves WHERE game_uuid = ?1 ORDER BY move_number, CASE WHEN color = 'white' THEN 0 ELSE 1 END"
    ))?;
    let rows = stmt.query_map(params![game_uuid], row_to_analyzed_move)?;
    rows.collect()
}

pub struct DbStats {
    pub total_games: i32,
    pub analyzed_games: i32,
    pub total_moves: i32,
    pub games_by_time_class: Vec<(String, i32)>,
}

pub fn get_stats(conn: &Connection) -> rusqlite::Result<DbStats> {
    let total_games: i32 = conn.query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0))?;
    let analyzed_games: i32 =
        conn.query_row("SELECT COUNT(*) FROM games WHERE analyzed = 1", [], |r| {
            r.get(0)
        })?;
    let total_moves: i32 =
        conn.query_row("SELECT COUNT(*) FROM analyzed_moves", [], |r| r.get(0))?;

    let mut stmt = conn.prepare(
        "SELECT time_class, COUNT(*) FROM games GROUP BY time_class ORDER BY COUNT(*) DESC",
    )?;
    let games_by_time_class = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i32>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    Ok(DbStats {
        total_games,
        analyzed_games,
        total_moves,
        games_by_time_class,
    })
}

pub struct OpeningRecord {
    pub eco_code: String,
    pub opening_name: String,
    pub games: i32,
    pub wins: i32,
    pub draws: i32,
    pub losses: i32,
    pub win_rate: f64,
}

pub fn report_openings(
    conn: &Connection,
    time_class: Option<&str>,
) -> rusqlite::Result<Vec<OpeningRecord>> {
    let (sql, has_param) = if time_class.is_some() {
        (
            "SELECT COALESCE(eco_code, '?'), COALESCE(opening_name, 'Unknown'),
                COUNT(*),
                SUM(CASE WHEN user_result = 'win' THEN 1 ELSE 0 END),
                SUM(CASE WHEN user_result = 'draw' THEN 1 ELSE 0 END),
                SUM(CASE WHEN user_result = 'loss' THEN 1 ELSE 0 END)
         FROM games WHERE time_class = ?1
         GROUP BY eco_code, opening_name ORDER BY COUNT(*) DESC",
            true,
        )
    } else {
        (
            "SELECT COALESCE(eco_code, '?'), COALESCE(opening_name, 'Unknown'),
                COUNT(*),
                SUM(CASE WHEN user_result = 'win' THEN 1 ELSE 0 END),
                SUM(CASE WHEN user_result = 'draw' THEN 1 ELSE 0 END),
                SUM(CASE WHEN user_result = 'loss' THEN 1 ELSE 0 END)
         FROM games
         GROUP BY eco_code, opening_name ORDER BY COUNT(*) DESC",
            false,
        )
    };

    let map_row = |row: &rusqlite::Row| {
        let games: i32 = row.get(2)?;
        let wins: i32 = row.get(3)?;
        let draws: i32 = row.get(4)?;
        let losses: i32 = row.get(5)?;
        Ok(OpeningRecord {
            eco_code: row.get(0)?,
            opening_name: row.get(1)?,
            games,
            wins,
            draws,
            losses,
            win_rate: if games > 0 {
                wins as f64 / games as f64 * 100.0
            } else {
                0.0
            },
        })
    };

    let mut stmt = conn.prepare(sql)?;
    let rows = if has_param {
        stmt.query_map(params![time_class.unwrap()], map_row)?
    } else {
        stmt.query_map([], map_row)?
    };
    rows.collect()
}

pub struct BlunderRecord {
    pub phase: String,
    pub total_moves: i32,
    pub blunders: i32,
    pub mistakes: i32,
    pub inaccuracies: i32,
    pub blunder_rate: f64,
}

pub fn report_blunders(
    conn: &Connection,
    time_class: Option<&str>,
) -> rusqlite::Result<Vec<BlunderRecord>> {
    let (sql, has_param) = if time_class.is_some() {
        (
            "SELECT am.phase,
                COUNT(*),
                SUM(CASE WHEN am.classification = 'blunder' THEN 1 ELSE 0 END),
                SUM(CASE WHEN am.classification = 'mistake' THEN 1 ELSE 0 END),
                SUM(CASE WHEN am.classification = 'inaccuracy' THEN 1 ELSE 0 END)
         FROM analyzed_moves am
         JOIN games g ON am.game_uuid = g.uuid
         WHERE am.color = g.user_color AND g.time_class = ?1
         GROUP BY am.phase ORDER BY am.phase",
            true,
        )
    } else {
        (
            "SELECT am.phase,
                COUNT(*),
                SUM(CASE WHEN am.classification = 'blunder' THEN 1 ELSE 0 END),
                SUM(CASE WHEN am.classification = 'mistake' THEN 1 ELSE 0 END),
                SUM(CASE WHEN am.classification = 'inaccuracy' THEN 1 ELSE 0 END)
         FROM analyzed_moves am
         JOIN games g ON am.game_uuid = g.uuid
         WHERE am.color = g.user_color
         GROUP BY am.phase ORDER BY am.phase",
            false,
        )
    };

    let map_row = |row: &rusqlite::Row| {
        let total: i32 = row.get(1)?;
        let blunders: i32 = row.get(2)?;
        Ok(BlunderRecord {
            phase: row.get(0)?,
            total_moves: total,
            blunders,
            mistakes: row.get(3)?,
            inaccuracies: row.get(4)?,
            blunder_rate: if total > 0 {
                blunders as f64 / total as f64 * 100.0
            } else {
                0.0
            },
        })
    };

    let mut stmt = conn.prepare(sql)?;
    let rows = if has_param {
        stmt.query_map(params![time_class.unwrap()], map_row)?
    } else {
        stmt.query_map([], map_row)?
    };
    rows.collect()
}

pub struct TimeBlunderRecord {
    pub time_bucket: String,
    pub total_moves: i32,
    pub blunders: i32,
    pub blunder_rate: f64,
}

pub fn report_time_blunders(
    conn: &Connection,
    time_class: Option<&str>,
) -> rusqlite::Result<Vec<TimeBlunderRecord>> {
    let (sql, has_param) = if time_class.is_some() {
        (
            "SELECT
            CASE
                WHEN am.clock_seconds IS NULL THEN 'unknown'
                WHEN am.clock_seconds < 10 THEN '< 10s'
                WHEN am.clock_seconds < 30 THEN '10-30s'
                WHEN am.clock_seconds < 60 THEN '30-60s'
                WHEN am.clock_seconds < 120 THEN '1-2min'
                WHEN am.clock_seconds < 300 THEN '2-5min'
                ELSE '5+ min'
            END as bucket,
            COUNT(*),
            SUM(CASE WHEN am.classification = 'blunder' THEN 1 ELSE 0 END)
         FROM analyzed_moves am
         JOIN games g ON am.game_uuid = g.uuid
         WHERE am.color = g.user_color AND g.time_class = ?1
         GROUP BY bucket ORDER BY MIN(COALESCE(am.clock_seconds, 999999))",
            true,
        )
    } else {
        (
            "SELECT
            CASE
                WHEN am.clock_seconds IS NULL THEN 'unknown'
                WHEN am.clock_seconds < 10 THEN '< 10s'
                WHEN am.clock_seconds < 30 THEN '10-30s'
                WHEN am.clock_seconds < 60 THEN '30-60s'
                WHEN am.clock_seconds < 120 THEN '1-2min'
                WHEN am.clock_seconds < 300 THEN '2-5min'
                ELSE '5+ min'
            END as bucket,
            COUNT(*),
            SUM(CASE WHEN am.classification = 'blunder' THEN 1 ELSE 0 END)
         FROM analyzed_moves am
         JOIN games g ON am.game_uuid = g.uuid
         WHERE am.color = g.user_color
         GROUP BY bucket ORDER BY MIN(COALESCE(am.clock_seconds, 999999))",
            false,
        )
    };

    let map_row = |row: &rusqlite::Row| {
        let total: i32 = row.get(1)?;
        let blunders: i32 = row.get(2)?;
        Ok(TimeBlunderRecord {
            time_bucket: row.get(0)?,
            total_moves: total,
            blunders,
            blunder_rate: if total > 0 {
                blunders as f64 / total as f64 * 100.0
            } else {
                0.0
            },
        })
    };

    let mut stmt = conn.prepare(sql)?;
    let rows = if has_param {
        stmt.query_map(params![time_class.unwrap()], map_row)?
    } else {
        stmt.query_map([], map_row)?
    };
    rows.collect()
}

pub struct RatingRecord {
    pub month: String,
    pub time_class: String,
    pub avg_rating: f64,
    pub games: i32,
    pub win_rate: f64,
}

pub fn report_rating(
    conn: &Connection,
    time_class: Option<&str>,
) -> rusqlite::Result<Vec<RatingRecord>> {
    let (sql, has_param) = if time_class.is_some() {
        (
            "SELECT
            strftime('%Y-%m', end_time, 'unixepoch') as month,
            time_class,
            AVG(user_rating),
            COUNT(*),
            AVG(CASE WHEN user_result = 'win' THEN 100.0 ELSE 0.0 END)
         FROM games WHERE time_class = ?1
         GROUP BY month, time_class ORDER BY month, time_class",
            true,
        )
    } else {
        (
            "SELECT
            strftime('%Y-%m', end_time, 'unixepoch') as month,
            time_class,
            AVG(user_rating),
            COUNT(*),
            AVG(CASE WHEN user_result = 'win' THEN 100.0 ELSE 0.0 END)
         FROM games
         GROUP BY month, time_class ORDER BY month, time_class",
            false,
        )
    };

    let map_row = |row: &rusqlite::Row| {
        Ok(RatingRecord {
            month: row.get(0)?,
            time_class: row.get(1)?,
            avg_rating: row.get(2)?,
            games: row.get(3)?,
            win_rate: row.get(4)?,
        })
    };

    let mut stmt = conn.prepare(sql)?;
    let rows = if has_param {
        stmt.query_map(params![time_class.unwrap()], map_row)?
    } else {
        stmt.query_map([], map_row)?
    };
    rows.collect()
}

pub struct SummaryStats {
    pub total_analyzed_games: i32,
    pub total_user_moves: i32,
    pub blunder_rate_by_phase: Vec<(String, f64)>,
    pub worst_opening: Option<(String, f64, i32)>,
    pub best_opening: Option<(String, f64, i32)>,
    pub avg_blunder_rate: f64,
    pub time_pressure_blunder_rate: f64,
    pub normal_blunder_rate: f64,
}

const MIN_GAMES_FOR_OPENING_INSIGHT: i32 = 3;

fn query_scalar_with_tc(
    conn: &Connection,
    sql_no_tc: &str,
    sql_with_tc: &str,
    time_class: Option<&str>,
) -> f64 {
    if let Some(tc) = time_class {
        conn.query_row(sql_with_tc, params![tc], |r| r.get(0))
            .unwrap_or(0.0)
    } else {
        conn.query_row(sql_no_tc, [], |r| r.get(0)).unwrap_or(0.0)
    }
}

pub fn report_summary(
    conn: &Connection,
    time_class: Option<&str>,
) -> rusqlite::Result<SummaryStats> {
    let total_analyzed_games: i32 = if let Some(tc) = time_class {
        conn.query_row(
            "SELECT COUNT(*) FROM games WHERE analyzed = 1 AND time_class = ?1",
            params![tc],
            |r| r.get(0),
        )?
    } else {
        conn.query_row("SELECT COUNT(*) FROM games WHERE analyzed = 1", [], |r| {
            r.get(0)
        })?
    };

    let total_user_moves: i32 = if let Some(tc) = time_class {
        conn.query_row(
            "SELECT COUNT(*) FROM analyzed_moves am JOIN games g ON am.game_uuid = g.uuid
             WHERE am.color = g.user_color AND g.time_class = ?1",
            params![tc],
            |r| r.get(0),
        )?
    } else {
        conn.query_row(
            "SELECT COUNT(*) FROM analyzed_moves am JOIN games g ON am.game_uuid = g.uuid
             WHERE am.color = g.user_color",
            [],
            |r| r.get(0),
        )?
    };

    let blunder_rate_by_phase = if let Some(tc) = time_class {
        let mut stmt = conn.prepare(
            "SELECT am.phase,
                    CAST(SUM(CASE WHEN am.classification = 'blunder' THEN 1 ELSE 0 END) AS REAL) / COUNT(*) * 100
             FROM analyzed_moves am JOIN games g ON am.game_uuid = g.uuid
             WHERE am.color = g.user_color AND g.time_class = ?1
             GROUP BY am.phase"
        )?;
        stmt.query_map(params![tc], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, f64>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?
    } else {
        let mut stmt = conn.prepare(
            "SELECT am.phase,
                    CAST(SUM(CASE WHEN am.classification = 'blunder' THEN 1 ELSE 0 END) AS REAL) / COUNT(*) * 100
             FROM analyzed_moves am JOIN games g ON am.game_uuid = g.uuid
             WHERE am.color = g.user_color
             GROUP BY am.phase"
        )?;
        stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, f64>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?
    };

    let opening_row_mapper = |row: &rusqlite::Row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, f64>(1)?,
            row.get::<_, i32>(2)?,
        ))
    };

    let worst_opening: Option<(String, f64, i32)> = if let Some(tc) = time_class {
        conn.query_row(
            "SELECT COALESCE(opening_name, eco_code, '?'),
                    CAST(SUM(CASE WHEN user_result = 'win' THEN 1 ELSE 0 END) AS REAL) / COUNT(*) * 100,
                    COUNT(*)
             FROM games WHERE time_class = ?1
             GROUP BY COALESCE(opening_name, eco_code)
             HAVING COUNT(*) >= ?2
             ORDER BY CAST(SUM(CASE WHEN user_result = 'win' THEN 1 ELSE 0 END) AS REAL) / COUNT(*) ASC
             LIMIT 1",
            params![tc, MIN_GAMES_FOR_OPENING_INSIGHT],
            opening_row_mapper,
        ).ok()
    } else {
        conn.query_row(
            "SELECT COALESCE(opening_name, eco_code, '?'),
                    CAST(SUM(CASE WHEN user_result = 'win' THEN 1 ELSE 0 END) AS REAL) / COUNT(*) * 100,
                    COUNT(*)
             FROM games
             GROUP BY COALESCE(opening_name, eco_code)
             HAVING COUNT(*) >= ?1
             ORDER BY CAST(SUM(CASE WHEN user_result = 'win' THEN 1 ELSE 0 END) AS REAL) / COUNT(*) ASC
             LIMIT 1",
            params![MIN_GAMES_FOR_OPENING_INSIGHT],
            opening_row_mapper,
        ).ok()
    };

    let best_opening: Option<(String, f64, i32)> = if let Some(tc) = time_class {
        conn.query_row(
            "SELECT COALESCE(opening_name, eco_code, '?'),
                    CAST(SUM(CASE WHEN user_result = 'win' THEN 1 ELSE 0 END) AS REAL) / COUNT(*) * 100,
                    COUNT(*)
             FROM games WHERE time_class = ?1
             GROUP BY COALESCE(opening_name, eco_code)
             HAVING COUNT(*) >= ?2
             ORDER BY CAST(SUM(CASE WHEN user_result = 'win' THEN 1 ELSE 0 END) AS REAL) / COUNT(*) DESC
             LIMIT 1",
            params![tc, MIN_GAMES_FOR_OPENING_INSIGHT],
            opening_row_mapper,
        ).ok()
    } else {
        conn.query_row(
            "SELECT COALESCE(opening_name, eco_code, '?'),
                    CAST(SUM(CASE WHEN user_result = 'win' THEN 1 ELSE 0 END) AS REAL) / COUNT(*) * 100,
                    COUNT(*)
             FROM games
             GROUP BY COALESCE(opening_name, eco_code)
             HAVING COUNT(*) >= ?1
             ORDER BY CAST(SUM(CASE WHEN user_result = 'win' THEN 1 ELSE 0 END) AS REAL) / COUNT(*) DESC
             LIMIT 1",
            params![MIN_GAMES_FOR_OPENING_INSIGHT],
            opening_row_mapper,
        ).ok()
    };

    let avg_blunder_rate = query_scalar_with_tc(
        conn,
        "SELECT COALESCE(CAST(SUM(CASE WHEN am.classification = 'blunder' THEN 1 ELSE 0 END) AS REAL) / NULLIF(COUNT(*), 0) * 100, 0)
         FROM analyzed_moves am JOIN games g ON am.game_uuid = g.uuid
         WHERE am.color = g.user_color",
        "SELECT COALESCE(CAST(SUM(CASE WHEN am.classification = 'blunder' THEN 1 ELSE 0 END) AS REAL) / NULLIF(COUNT(*), 0) * 100, 0)
         FROM analyzed_moves am JOIN games g ON am.game_uuid = g.uuid
         WHERE am.color = g.user_color AND g.time_class = ?1",
        time_class,
    );

    let time_pressure_blunder_rate = query_scalar_with_tc(
        conn,
        "SELECT COALESCE(CAST(SUM(CASE WHEN am.classification = 'blunder' THEN 1 ELSE 0 END) AS REAL) / NULLIF(COUNT(*), 0) * 100, 0)
         FROM analyzed_moves am JOIN games g ON am.game_uuid = g.uuid
         WHERE am.color = g.user_color AND am.clock_seconds IS NOT NULL AND am.clock_seconds < 30",
        "SELECT COALESCE(CAST(SUM(CASE WHEN am.classification = 'blunder' THEN 1 ELSE 0 END) AS REAL) / NULLIF(COUNT(*), 0) * 100, 0)
         FROM analyzed_moves am JOIN games g ON am.game_uuid = g.uuid
         WHERE am.color = g.user_color AND am.clock_seconds IS NOT NULL AND am.clock_seconds < 30 AND g.time_class = ?1",
        time_class,
    );

    let normal_blunder_rate = query_scalar_with_tc(
        conn,
        "SELECT COALESCE(CAST(SUM(CASE WHEN am.classification = 'blunder' THEN 1 ELSE 0 END) AS REAL) / NULLIF(COUNT(*), 0) * 100, 0)
         FROM analyzed_moves am JOIN games g ON am.game_uuid = g.uuid
         WHERE am.color = g.user_color AND am.clock_seconds IS NOT NULL AND am.clock_seconds >= 30",
        "SELECT COALESCE(CAST(SUM(CASE WHEN am.classification = 'blunder' THEN 1 ELSE 0 END) AS REAL) / NULLIF(COUNT(*), 0) * 100, 0)
         FROM analyzed_moves am JOIN games g ON am.game_uuid = g.uuid
         WHERE am.color = g.user_color AND am.clock_seconds IS NOT NULL AND am.clock_seconds >= 30 AND g.time_class = ?1",
        time_class,
    );

    Ok(SummaryStats {
        total_analyzed_games,
        total_user_moves,
        blunder_rate_by_phase,
        worst_opening,
        best_opening,
        avg_blunder_rate,
        time_pressure_blunder_rate,
        normal_blunder_rate,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{GamePhase, MoveClassification};

    fn test_db() -> Connection {
        open(":memory:").unwrap()
    }

    fn sample_game(uuid: &str) -> Game {
        Game {
            uuid: uuid.to_string(),
            pgn: "1. e4 e5 *".to_string(),
            url: "https://chess.com/game/123".to_string(),
            end_time: 1700000000,
            time_class: TimeClass::Blitz,
            time_control: "300".to_string(),
            eco_code: Some("C20".to_string()),
            opening_name: Some("King's Pawn".to_string()),
            opening_half_moves: Some(2),
            user_color: Color::White,
            user_rating: 500,
            opponent_rating: 520,
            user_result: GameResult::Win,
            user_result_detail: None,
            opponent_result_detail: Some(ResultDetail::Checkmate),
        }
    }

    #[test]
    fn schema_creates_tables() {
        let conn = test_db();
        let count: i32 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('games', 'analyzed_moves', 'fetched_months')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 3);
    }

    #[test]
    fn upsert_and_query_game() {
        let conn = test_db();
        let game = sample_game("abc-123");
        upsert_game(&conn, &game).unwrap();

        let games = get_unanalyzed_games(&conn, None, None).unwrap();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].uuid, "abc-123");
        assert_eq!(games[0].user_rating, 500);
        assert_eq!(games[0].user_result_detail, None);
        assert_eq!(
            games[0].opponent_result_detail,
            Some(ResultDetail::Checkmate)
        );
    }

    #[test]
    fn upsert_and_query_game_without_result_detail() {
        let conn = test_db();
        let mut game = sample_game("abc-456");
        game.user_result_detail = None;
        game.opponent_result_detail = None;
        upsert_game(&conn, &game).unwrap();

        let games = get_unanalyzed_games(&conn, None, None).unwrap();
        assert_eq!(games[0].user_result_detail, None);
        assert_eq!(games[0].opponent_result_detail, None);
    }

    #[test]
    fn upsert_updates_existing() {
        let conn = test_db();
        let mut game = sample_game("abc-123");
        upsert_game(&conn, &game).unwrap();

        game.user_rating = 600;
        upsert_game(&conn, &game).unwrap();

        let games = get_unanalyzed_games(&conn, None, None).unwrap();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].user_rating, 600);
    }

    #[test]
    fn month_tracking() {
        let conn = test_db();
        assert!(!is_month_fetched(&conn, 2024, 3).unwrap());
        mark_month_fetched(&conn, 2024, 3).unwrap();
        assert!(is_month_fetched(&conn, 2024, 3).unwrap());
        unmark_month_fetched(&conn, 2024, 3).unwrap();
        assert!(!is_month_fetched(&conn, 2024, 3).unwrap());
    }

    #[test]
    fn analyzed_moves_insert_and_mark() {
        let conn = test_db();
        let game = sample_game("game-1");
        upsert_game(&conn, &game).unwrap();

        let moves = vec![AnalyzedMove {
            game_uuid: "game-1".to_string(),
            move_number: 1,
            color: Color::White,
            san: "e4".to_string(),
            uci: "e2e4".to_string(),
            eval_before_cp: Some(20),
            eval_before_mate: None,
            eval_after_cp: Some(15),
            eval_after_mate: None,
            best_move_uci: "e2e4".to_string(),
            classification: MoveClassification::Best,
            eval_loss_cp: 5,
            phase: GamePhase::Opening,
            clock_seconds: Some(299.0),
            time_spent: Some(1.0),
        }];
        insert_analyzed_moves(&conn, &moves).unwrap();
        mark_game_analyzed(&conn, "game-1").unwrap();

        let unanalyzed = get_unanalyzed_games(&conn, None, None).unwrap();
        assert!(unanalyzed.is_empty());

        let stats = get_stats(&conn).unwrap();
        assert_eq!(stats.total_games, 1);
        assert_eq!(stats.analyzed_games, 1);
        assert_eq!(stats.total_moves, 1);
    }

    #[test]
    fn filter_by_time_class() {
        let conn = test_db();
        let mut blitz = sample_game("blitz-1");
        blitz.time_class = TimeClass::Blitz;
        upsert_game(&conn, &blitz).unwrap();

        let mut rapid = sample_game("rapid-1");
        rapid.time_class = TimeClass::Rapid;
        upsert_game(&conn, &rapid).unwrap();

        let blitz_only = get_unanalyzed_games(&conn, None, Some("blitz")).unwrap();
        assert_eq!(blitz_only.len(), 1);
        assert_eq!(blitz_only[0].uuid, "blitz-1");
    }

    #[test]
    fn get_all_games_no_filter() {
        let conn = test_db();
        upsert_game(&conn, &sample_game("g1")).unwrap();
        let mut g2 = sample_game("g2");
        g2.time_class = TimeClass::Rapid;
        g2.end_time = 1700000001;
        upsert_game(&conn, &g2).unwrap();

        let games = get_all_games(&conn, None, None).unwrap();
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].uuid, "g2");
    }

    #[test]
    fn get_all_games_filter_time_class() {
        let conn = test_db();
        upsert_game(&conn, &sample_game("g1")).unwrap();
        let mut g2 = sample_game("g2");
        g2.time_class = TimeClass::Rapid;
        upsert_game(&conn, &g2).unwrap();

        let games = get_all_games(&conn, Some("blitz"), None).unwrap();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].uuid, "g1");
    }

    #[test]
    fn get_all_games_filter_result() {
        let conn = test_db();
        upsert_game(&conn, &sample_game("g1")).unwrap();
        let mut g2 = sample_game("g2");
        g2.user_result = GameResult::Loss;
        upsert_game(&conn, &g2).unwrap();

        let games = get_all_games(&conn, None, Some("loss")).unwrap();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].uuid, "g2");
    }

    #[test]
    fn get_all_games_filtered_analyzed_only() {
        let conn = test_db();
        upsert_game(&conn, &sample_game("g1")).unwrap();
        upsert_game(&conn, &sample_game("g2")).unwrap();
        mark_game_analyzed(&conn, "g1").unwrap();

        let all = get_all_games_filtered(&conn, None, None, false).unwrap();
        assert_eq!(all.len(), 2);

        let analyzed = get_all_games_filtered(&conn, None, None, true).unwrap();
        assert_eq!(analyzed.len(), 1);
        assert_eq!(analyzed[0].uuid, "g1");
    }

    #[test]
    fn get_analyzed_moves_for_game_round_trip() {
        let conn = test_db();
        upsert_game(&conn, &sample_game("g1")).unwrap();

        let moves = vec![
            AnalyzedMove {
                game_uuid: "g1".to_string(),
                move_number: 1,
                color: Color::White,
                san: "e4".to_string(),
                uci: "e2e4".to_string(),
                eval_before_cp: Some(20),
                eval_before_mate: None,
                eval_after_cp: Some(15),
                eval_after_mate: None,
                best_move_uci: "e2e4".to_string(),
                classification: MoveClassification::Best,
                eval_loss_cp: 5,
                phase: GamePhase::Opening,
                clock_seconds: Some(299.0),
                time_spent: Some(1.0),
            },
            AnalyzedMove {
                game_uuid: "g1".to_string(),
                move_number: 1,
                color: Color::Black,
                san: "e5".to_string(),
                uci: "e7e5".to_string(),
                eval_before_cp: Some(15),
                eval_before_mate: None,
                eval_after_cp: Some(30),
                eval_after_mate: None,
                best_move_uci: "c7c5".to_string(),
                classification: MoveClassification::Inaccuracy,
                eval_loss_cp: 55,
                phase: GamePhase::Opening,
                clock_seconds: Some(298.0),
                time_spent: Some(2.0),
            },
        ];
        insert_analyzed_moves(&conn, &moves).unwrap();

        let loaded = get_analyzed_moves_for_game(&conn, "g1").unwrap();
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].san, "e4");
        assert_eq!(loaded[0].classification, MoveClassification::Best);
        assert_eq!(loaded[0].phase, GamePhase::Opening);
        assert_eq!(loaded[1].san, "e5");
        assert_eq!(loaded[1].classification, MoveClassification::Inaccuracy);
        assert_eq!(loaded[1].eval_loss_cp, 55);
    }

    #[test]
    fn get_analyzed_moves_empty_for_unanalyzed() {
        let conn = test_db();
        upsert_game(&conn, &sample_game("g1")).unwrap();
        let moves = get_analyzed_moves_for_game(&conn, "g1").unwrap();
        assert!(moves.is_empty());
    }

    #[test]
    fn stats_by_time_class() {
        let conn = test_db();
        upsert_game(&conn, &sample_game("g1")).unwrap();
        let mut g2 = sample_game("g2");
        g2.time_class = TimeClass::Rapid;
        upsert_game(&conn, &g2).unwrap();

        let stats = get_stats(&conn).unwrap();
        assert_eq!(stats.total_games, 2);
        assert_eq!(stats.games_by_time_class.len(), 2);
    }

    #[test]
    fn latest_game_time_returns_max() {
        let conn = test_db();
        let mut g1 = sample_game("li-1");
        g1.url = "https://lichess.org/abc123".to_string();
        g1.end_time = 1700000000;
        upsert_game(&conn, &g1).unwrap();

        let mut g2 = sample_game("li-2");
        g2.url = "https://lichess.org/def456".to_string();
        g2.end_time = 1700005000;
        upsert_game(&conn, &g2).unwrap();

        let mut g3 = sample_game("cc-1");
        g3.url = "https://www.chess.com/game/live/xyz".to_string();
        g3.end_time = 1800000000;
        upsert_game(&conn, &g3).unwrap();

        let result = latest_game_time(&conn, "https://lichess.org/").unwrap();
        assert_eq!(result, Some(1700005000));
    }

    #[test]
    fn latest_game_time_returns_none_when_empty() {
        let conn = test_db();
        let result = latest_game_time(&conn, "https://lichess.org/").unwrap();
        assert_eq!(result, None);
    }
}
