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
      # Pinned so binaries reproduce (upstream used 1.99.1).
      rust = pkgs.rust-bin.stable."1.100.1".default.override {
        targets = [ "thumbv7em-none-eabi" ];
        extensions = [ "llvm-tools" ];
      };
      # Size experiments: nightly can rebuild core with size flags (-Zbuild-std).
      rust-nightly = pkgs.rust-bin.nightly."2026-12-13".default.override {
        targets = [ "thumbv7em-none-eabi" ];
        extensions = [ "llvm-tools" "rust-src" ];
      };
      shell = toolchain: pkgs.mkShell {
        buildInputs = [
          toolchain
          (pkgs.python3.withPackages (ps: [ ps.pyserial ps.capstone ]))
          pkgs.binutils-unwrapped # nm, for tools/equiv_check.py
        ];
        IN_NRF_DEVSHELL = "1";
      };
    in {
      devShells.${system} = {
        default = shell rust;
        nightly = shell rust-nightly;
      };
    };
}
