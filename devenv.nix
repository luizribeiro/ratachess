{ pkgs, ... }:

{
  packages = [
    pkgs.stockfish
  ];

  env.STOCKFISH_PATH = "${pkgs.stockfish}/bin/stockfish";

  languages.rust = {
    enable = true;
    channel = "stable";
  };
}
