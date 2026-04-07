<p align="center">
  <img src="assets/logo.png" alt="RataChess" width="320">
</p>

# ratachess

Analyze your online chess games to find weaknesses.

`ratachess` pulls your games from Chess.com and Lichess, runs them through Stockfish, and produces reports on your openings, blunders, time usage, and rating trends — all from the terminal.

## Requirements

- [Stockfish](https://stockfishchess.org/) on your `PATH` (or set `STOCKFISH_PATH`)
- A [devenv](https://devenv.sh/) shell (`devenv shell`) handles Rust + Stockfish automatically

## Quick Start

```sh
ratachess init                  # create config and database
ratachess sync                  # download new games from your providers
ratachess analyze --depth 12    # run Stockfish on un-analyzed games
ratachess report summary        # see how you're doing
ratachess tui                   # browse games interactively
```

## Commands

| Command | What it does |
|---|---|
| `init` | Create the config file and SQLite database |
| `sync` | Fetch new games from Chess.com / Lichess |
| `analyze` | Evaluate games with Stockfish (`--depth`, `--limit`, `--time-class`, `--workers`, `--force`) |
| `report summary` | Overall stats |
| `report openings` | Win/loss by opening |
| `report tree` | Hierarchical openings tree split by color (`--sort`, `--min-games`, `--max-depth`, `--color`) |
| `report blunders` | Worst moves grouped by phase |
| `report time` | Time-management patterns |
| `report rating` | Rating over time |
| `status` | Sync and analysis progress |
| `tui` | Interactive terminal UI |

All report subcommands accept `--time-class` to filter by `bullet`, `blitz`, `rapid`, or `classical`.

## Configuration

After `ratachess init`, edit the generated config to add your Chess.com and Lichess usernames. Games and analysis live in a local SQLite database — nothing leaves your machine except API calls to the providers.
