{
  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-26.11";
  };

  outputs = {
    nixpkgs,
    flake-utils,
    ...
  }:
    flake-utils.lib.eachDefaultSystem (
      system: let
        pkgs = import nixpkgs {inherit system;};
        cargoToml = pkgs.lib.importTOML ./Cargo.toml;
        tracelLlvm =
          pkgs.runCommand "tracel-llvm-23.1.0-4" {
            nativeBuildInputs = [pkgs.patchelf pkgs.xz];
            src = pkgs.fetchurl {
              url = "https://github.com/tracel-ai/tracel-llvm/releases/download/v23.1.0-4/linux-x64.tar.xz";
              hash = "sha256-w5S7GxCseF8W09ktaIqTQ7qGn3IOnPnKPxq/L0AfFl8=";
            };
          } ''
            mkdir -p "$out"
            tar -xf "$src" --strip-components=1 -C "$out"
            patchelf --set-interpreter "${pkgs.stdenv.cc.bintools.dynamicLinker}" \
              --set-rpath "${pkgs.lib.makeLibraryPath [pkgs.stdenv.cc.cc.lib pkgs.stdenv.cc.libc]}" \
              "$out/bin/llvm-config"
          '';
        rocmRoot = pkgs.symlinkJoin {
          name = "rocm-development";
          paths = with pkgs.rocmPackages; [clr rocm-runtime rocm-device-libs];
        };
        developmentPackages = with pkgs; [
          cargo
          rustc
          rustfmt
          clippy
          rust-analyzer
          lld
          wasm-bindgen-cli
          cargo-watch
          miniserve
          nodejs_22

          (writeShellScriptBin "serve" ''
            set -euo pipefail
            cargo run
            miniserve "$OUTPUT" --index index.html --interfaces 127.0.0.1 --port 8000 &
            server_process_id=$!
            trap 'kill "$server_process_id" 2>/dev/null || true; wait "$server_process_id" 2>/dev/null || true' EXIT
            printf '%s\n' 'Serving the generated site at http://blog.localhost:8000/'
            cargo watch --postpone --watch src --watch components --watch posts --watch assets --watch Cargo.toml --watch Cargo.lock --exec run
          '')

          (writeShellScriptBin "ci" ''
            set -euo pipefail
            cargo fmt --all -- --check --color always
            if [ "''${BLOG_ROCM:-}" = 1 ]; then
              cargo clippy --all-features --workspace -- -D warnings
              cargo test --workspace --all-features
            else
              cargo clippy --all-features --workspace --exclude captcha-solver -- -D warnings
              cargo clippy -p captcha-solver --features training -- -D warnings
              cargo test --workspace --all-features --exclude captcha-solver
              cargo test -p captcha-solver --features training
            fi
            cargo run
            nix build
          '')
        ];
      in {
        packages.default = pkgs.rustPlatform.buildRustPackage {
          pname = cargoToml.package.name;
          version = cargoToml.package.version;
          src = ./.;
          cargoLock = {
            lockFile = ./Cargo.lock;
            outputHashes."tracel-llvm-bundler-23.1.0-4" = "sha256-9rBQTYE3xUFRyMbo0I017t1AE4I/s9UqQbvrEo7+KnM=";
          };
          nativeBuildInputs = [pkgs.lld pkgs.wasm-bindgen-cli];
          doCheck = false;
          installPhase = ''
            runHook preInstall
            SOURCE="$PWD/posts" OUTPUT="$out" SITE_URL="https://ksevelyar.dev" target/${pkgs.stdenv.hostPlatform.rust.rustcTarget}/release/blog
            runHook postInstall
          '';
        };

        devShells.default = pkgs.mkShell {
          packages = developmentPackages;
          SOURCE = "posts";
          OUTPUT = "dist";
          SITE_URL = "https://ksevelyar.dev";
        };

        devShells.rocm = pkgs.mkShell {
          packages = developmentPackages ++ [rocmRoot pkgs.rocmPackages.rocminfo];
          SOURCE = "posts";
          OUTPUT = "dist";
          SITE_URL = "https://ksevelyar.dev";
          BLOG_ROCM = "1";
          ROCM_PATH = "${rocmRoot}";
          HIP_PATH = "${rocmRoot}";
          TRACEL_LLVM_PATH = "${tracelLlvm}";
          LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath [rocmRoot pkgs.stdenv.cc.cc.lib];
          CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS = "-C link-arg=-fuse-ld=lld";
        };
      }
    );
}
