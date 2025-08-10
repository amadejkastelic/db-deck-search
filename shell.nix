{
  pkgs ? import <nixos-unstable> { },
  pre-commit-check ? null,
}:
pkgs.mkShell {
  RUST_SRC_PATH = "${pkgs.rust.packages.stable.rustPlatform.rustLibSrc}";
  inputsFrom = [ (pkgs.callPackage ./nix/default.nix { }) ];
  buildInputs =
    with pkgs;
    [
      # Rust
      rust-analyzer
      rustfmt
      clippy

      # Sqlite client
      litecli
    ]
    ++ pkgs.lib.optionals (pkgs.stdenv.isLinux) [
      chromium
    ];
  shellHook = if pre-commit-check != null then pre-commit-check.shellHook else "";
}
