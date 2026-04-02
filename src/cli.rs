use clap::{Args, Parser, Subcommand};

fn default_workers() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
}

#[derive(Parser)]
#[command(
    name = "chess-trainer",
    about = "Analyze your Chess.com and Lichess games to find weaknesses"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    Fetch {
        #[arg(long)]
        username: Option<String>,
        #[arg(long)]
        lichess_username: Option<String>,
    },
    Analyze {
        #[arg(long, default_value_t = 12)]
        depth: u8,
        #[arg(long)]
        limit: Option<usize>,
        #[arg(long)]
        time_class: Option<String>,
        #[arg(long, default_value_t = default_workers())]
        workers: usize,
        #[arg(long)]
        force: bool,
    },
    Report {
        #[command(subcommand)]
        kind: ReportKind,
    },
    Status,
    Tui,
}

#[derive(Args, Clone)]
pub struct ReportFilter {
    #[arg(long)]
    pub time_class: Option<String>,
}

#[derive(Subcommand)]
pub enum ReportKind {
    Openings(ReportFilter),
    Blunders(ReportFilter),
    Time(ReportFilter),
    Rating(ReportFilter),
    Summary(ReportFilter),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_workers_is_at_least_one() {
        assert!(default_workers() >= 1);
    }
}
