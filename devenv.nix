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

  git-hooks.hooks = {
    rustfmt = {
      enable = true;
      name = "rustfmt";
      entry = "cargo fmt --";
      language = "system";
      types = [ "rust" ];
    };
    clippy = {
      enable = true;
      name = "clippy";
      entry = "cargo clippy --quiet -- -D warnings";
      language = "system";
      pass_filenames = false;
      types = [ "rust" ];
    };
    cargo-test = {
      enable = true;
      name = "cargo test";
      entry = "cargo test --quiet";
      language = "system";
      pass_filenames = false;
      types = [ "rust" ];
    };
  };
}
