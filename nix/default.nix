{
  pkgs ? import <nixpkgs> { },
}:
let
  manifest = (pkgs.lib.importTOML ../Cargo.toml).package;
in
pkgs.rustPlatform.buildRustPackage {
  pname = manifest.name;
  version = manifest.version;
  cargoLock.lockFile = ../Cargo.lock;
  src = pkgs.lib.cleanSource ../.;
  doCheck = true;

  nativeBuildInputs = [ pkgs.rustfmt ];

  buildInputs = pkgs.lib.optionals (pkgs.stdenv.isLinux) [ pkgs.chromium ];

  postFixup = pkgs.lib.optionalString (pkgs.stdenv.isLinux) ''
    wrapProgram $out/bin/db-deck-search \
      --prefix PATH : "${pkgs.chromium}/bin"
  '';
}
