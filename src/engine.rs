use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

pub struct Eval {
    pub cp: Option<i32>,
    pub mate: Option<i32>,
    pub best_move: String,
}

pub struct Engine {
    child: Child,
    stdin: ChildStdin,
    reader: BufReader<ChildStdout>,
}

impl Engine {
    pub fn new(stockfish_path: &str) -> Result<Self, String> {
        let mut child = Command::new(stockfish_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("failed to spawn Stockfish: {e}"))?;

        let stdin = child.stdin.take().ok_or("no stdin")?;
        let stdout = child.stdout.take().ok_or("no stdout")?;
        let reader = BufReader::new(stdout);

        let mut engine = Self {
            child,
            stdin,
            reader,
        };
        engine.send("uci")?;
        engine.wait_for("uciok")?;
        engine.send("setoption name Threads value 1")?;
        engine.send("setoption name Hash value 16")?;
        engine.send("isready")?;
        engine.wait_for("readyok")?;
        Ok(engine)
    }

    pub fn evaluate(&mut self, fen: &str, depth: u8) -> Result<Eval, String> {
        self.send(&format!("position fen {fen}"))?;
        self.send(&format!("go depth {depth}"))?;

        let mut best_cp: Option<i32> = None;
        let mut best_mate: Option<i32> = None;

        let best_move = loop {
            let line = self.read_line()?;
            if line.starts_with("bestmove") {
                break line.split_whitespace().nth(1).unwrap_or("0000").to_string();
            }
            if line.contains("score cp") {
                if let Some(cp) = extract_score_cp(&line) {
                    best_cp = Some(cp);
                    best_mate = None;
                }
            } else if line.contains("score mate")
                && let Some(mate) = extract_score_mate(&line)
            {
                best_mate = Some(mate);
                best_cp = None;
            }
        };

        Ok(Eval {
            cp: best_cp,
            mate: best_mate,
            best_move,
        })
    }

    pub fn quit(mut self) {
        let _ = self.send("quit");
    }

    fn send(&mut self, cmd: &str) -> Result<(), String> {
        writeln!(self.stdin, "{cmd}").map_err(|e| format!("write error: {e}"))?;
        self.stdin
            .flush()
            .map_err(|e| format!("flush error: {e}"))?;
        Ok(())
    }

    fn read_line(&mut self) -> Result<String, String> {
        let mut line = String::new();
        self.reader
            .read_line(&mut line)
            .map_err(|e| format!("read error: {e}"))?;
        Ok(line.trim().to_string())
    }

    fn wait_for(&mut self, expected: &str) -> Result<(), String> {
        loop {
            let line = self.read_line()?;
            if line.starts_with(expected) {
                return Ok(());
            }
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = writeln!(self.stdin, "quit");
        let _ = self.child.wait();
    }
}

fn extract_score_token(line: &str, token: &str) -> Option<i32> {
    let mut iter = line.split_whitespace();
    while let Some(t) = iter.next() {
        if t == token {
            return iter.next()?.parse().ok();
        }
    }
    None
}

fn extract_score_cp(line: &str) -> Option<i32> {
    extract_score_token(line, "cp")
}
fn extract_score_mate(line: &str) -> Option<i32> {
    extract_score_token(line, "mate")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_cp_from_info_line() {
        let line = "info depth 18 seldepth 24 multipv 1 score cp 35 nodes 123456 nps 1000000 time 123 pv e2e4 e7e5";
        assert_eq!(extract_score_cp(line), Some(35));
    }

    #[test]
    fn extract_negative_cp() {
        let line = "info depth 12 score cp -150 nodes 50000 pv d2d4";
        assert_eq!(extract_score_cp(line), Some(-150));
    }

    #[test]
    fn extract_mate_score() {
        let line = "info depth 20 score mate 3 nodes 5000 pv e2e4";
        assert_eq!(extract_score_mate(line), Some(3));
    }

    #[test]
    fn extract_negative_mate() {
        let line = "info depth 15 score mate -2 nodes 3000 pv e7e5";
        assert_eq!(extract_score_mate(line), Some(-2));
    }

    #[test]
    fn no_score_returns_none() {
        assert_eq!(extract_score_cp("info depth 10 nodes 5000"), None);
    }

    #[test]
    fn stockfish_eval_starting_position() {
        let path = match std::env::var("STOCKFISH_PATH") {
            Ok(p) => p,
            Err(_) => return,
        };
        let mut engine = Engine::new(&path).unwrap();
        let eval = engine
            .evaluate(
                "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
                10,
            )
            .unwrap();
        assert!(eval.cp.is_some() || eval.mate.is_some());
        assert!(!eval.best_move.is_empty());
        engine.quit();
    }
}
