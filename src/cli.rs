use clap::{Args, Parser, Subcommand, ValueEnum};

fn default_workers() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
}

#[derive(Parser)]
#[command(
    name = "ratachess",
    about = "Analyze your online chess games to find weaknesses"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand)]
pub enum Command {
    Init,
    Sync,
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
    Tree(TreeArgs),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum TreeSort {
    Frequency,
    WinRate,
    Weakness,
}

#[derive(Args, Clone)]
pub struct TreeArgs {
    #[command(flatten)]
    pub filter: ReportFilter,

    #[arg(long, value_enum, default_value_t = TreeSort::Frequency)]
    pub sort: TreeSort,

    #[arg(long, default_value_t = 3)]
    pub min_games: i32,

    #[arg(long, default_value_t = 4)]
    pub max_depth: usize,

    #[arg(long)]
    pub color: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_workers_is_at_least_one() {
        assert!(default_workers() >= 1);
    }
}
