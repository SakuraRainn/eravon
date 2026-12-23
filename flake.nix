{
  description = "Eravon";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { self, nixpkgs, rust-overlay }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forAll = f: nixpkgs.lib.genAttrs systems (system: f (import nixpkgs {
        inherit system;
        overlays = [ rust-overlay.overlays.default ];
      }));
    in {
      packages = forAll (pkgs:
        let
          toolchain = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
          rustPlatform = pkgs.makeRustPlatform { cargo = toolchain; rustc = toolchain; };
          runtimeLibs = with pkgs; [ libxkbcommon wayland libglvnd libx11 libxcursor libxrandr libxi ];
          # Programs the app runs: xdg-open / xdg-mime (open links and folders, register eravon://) and
          # notify-send (the system notifier the release build turns on). Appended to PATH, so the user's own win.
          runtimePrograms = with pkgs; [ xdg-utils libnotify ];
        in rec {
          eravon = rustPlatform.buildRustPackage {
            pname = "eravon";
            version = "0.1.5";
            src = self;
            cargoLock.lockFile = ./Cargo.lock;
            # The same build as packaging/linux/build.sh: both shipped crates, with the system notifier.
            cargoBuildFlags = [ "-p" "app" "-p" "eravon-cli" "--features" "app/real-notify" ];
            doCheck = false;
            nativeBuildInputs = [ pkgs.pkg-config pkgs.makeWrapper ];
            buildInputs = runtimeLibs;
            postInstall = ''
              # Keep only the two shipped binaries.
              for b in $out/bin/*; do
                case "$(basename "$b")" in eravon-app|eravon) ;; *) rm "$b" ;; esac
              done
              wrapProgram $out/bin/eravon-app \
                --prefix LD_LIBRARY_PATH : ${pkgs.lib.makeLibraryPath runtimeLibs} \
                --suffix PATH : ${pkgs.lib.makeBinPath runtimePrograms}
              wrapProgram $out/bin/eravon \
                --suffix PATH : ${pkgs.lib.makeBinPath runtimePrograms}

              install -Dm644 packaging/linux/eravon-app.desktop $out/share/applications/eravon-app.desktop
              install -Dm644 packaging/linux/eravon-url.desktop $out/share/applications/eravon-url.desktop
              for s in 16 24 32 48 64 128 256 512; do
                install -Dm644 packaging/icon/hicolor/$s.png $out/share/icons/hicolor/''${s}x''${s}/apps/eravon-app.png
              done
              install -Dm644 packaging/icon/eravon.svg $out/share/icons/hicolor/scalable/apps/eravon-app.svg
            '';
            meta = {
              description = "Eravon: payment links with funds held on chain until the order completes";
              license = nixpkgs.lib.licenses.mit;
              mainProgram = "eravon-app";
            };
          };
          default = eravon;
        });
    };
}
