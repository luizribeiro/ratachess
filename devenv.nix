{ pkgs, ... }:

{
  packages = [
    pkgs.stockfish
  ];

  env.STOCKFISH_PATH = "${pkgs.stockfish}/bin/stockfish";

  scripts.chess-trainer.exec = ''cargo run --quiet -- "$@"'';

  languages.rust = {
    enable = true;
    channel = "stable";
  };
}
