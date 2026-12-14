{
  description = "Build env for the 5RHNRF (Baofeng UV-5RM Plus / AR-5RM NRF) custom firmware";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay.url = "github:oxalica/rust-overlay";
    rust-overlay.inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs = { nixpkgs, rust-overlay, ... }:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs { inherit system; overlays = [ (import rust-overlay) ]; };
      # Upstream builds its releases with Rust 1.99.1; pin it so binaries reproduce.
      rust = pkgs.rust-bin.stable."1.99.1".default.override {
        targets = [ "thumbv7em-none-eabi" ];
        extensions = [ "llvm-tools" ];
      };
    in {
      devShells.${system}.default = pkgs.mkShell {
        buildInputs = [
          rust
          (pkgs.python3.withPackages (ps: [ ps.pyserial ps.capstone ]))
          pkgs.binutils-unwrapped # nm, for tools/equiv_check.py
        ];
        IN_NRF_DEVSHELL = "1";
      };
    };
}
