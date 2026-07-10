{
  description = "Chinese Calendar - A beautiful calendar with Chinese lunar info, solar terms, and holiday/memo subscriptions";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      flake-utils,
      rust-overlay,
    }:
    flake-utils.lib.eachDefaultSystem (
      system:
      let
        overlays = [ (import rust-overlay) ];
        pkgs = import nixpkgs { inherit system overlays; };

        # Rust toolchain
        rustToolchain = pkgs.rust-bin.stable.latest.default.override {
          extensions = [
            "rust-src"
            "rust-analyzer"
            "clippy"
            "rustfmt"
          ];
        };

        # Runtime dynamic libraries required by eframe/winit/egui
        runtimeLibs = with pkgs; [
          libxkbcommon
          libGL
          wayland
          libx11
          libxcursor
          libxrandr
          libxi
          libxrender
        ];
      in
      {
        # Development environment shell
        devShells.default = pkgs.mkShell {
          name = "chinese-calendar-dev";

          buildInputs = [
            rustToolchain
          ] ++ runtimeLibs;

          nativeBuildInputs = [
            pkgs.pkg-config
          ];

          LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath runtimeLibs;

          shellHook = ''
            echo "╔══════════════════════════════════════════════════════════════╗"
            echo "║  Chinese Calendar development environment                    ║"
            echo "║                                                              ║"
            echo "║  Run: cargo run                                              ║"
            echo "║  Build: cargo build --release                                ║"
            echo "║                                                              ║"
            echo "║  Rust: $(rustc --version | cut -d' ' -f2)                     ║"
            echo "╚══════════════════════════════════════════════════════════════╝"
          '';
        };

        # Main application package
        packages.chinese-calendar = pkgs.rustPlatform.buildRustPackage {
          pname = "chinese-calendar";
          version = "0.1.0";

          src = pkgs.lib.cleanSource ./.;

          cargoLock = {
            lockFile = ./Cargo.lock;
          };

          nativeBuildInputs = [
            pkgs.pkg-config
            pkgs.makeWrapper
          ];

          buildInputs = runtimeLibs;

          postFixup = ''
            wrapProgram $out/bin/chinese-calendar \
              --prefix LD_LIBRARY_PATH : "${pkgs.lib.makeLibraryPath runtimeLibs}"
          '';

          meta = with pkgs.lib; {
            description = "Chinese Calendar application";
            license = licenses.asl20;
            platforms = platforms.linux;
            mainProgram = "chinese-calendar";
          };
        };

        packages.default = self.packages.${system}.chinese-calendar;
      }
    );
}
