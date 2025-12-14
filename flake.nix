{
  description = "brpc";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs?ref=nixos-unstable";
    rust-overlay.url = "github:oxalica/rust-overlay";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs = { self, nixpkgs, rust-overlay, flake-utils }:
  flake-utils.lib.eachDefaultSystem (system:
    let
      overlays = [ (import rust-overlay) ];
      pkgs = import nixpkgs {
        inherit system overlays;
      };
    in
    {
      devShells.default = with pkgs; mkShell {
        buildInputs = [
          pkg-config
          rust-bin.stable.latest.default
          rust-analyzer
          cargo-expand
          bacon
          just
        ];

        shellHook = ''
          zsh
          exit
        '';
      };
    }
  );
}
