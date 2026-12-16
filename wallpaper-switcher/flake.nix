{
  description = "wallpaper-switcher - SH-ell wallpaper switcher for Wayland";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      forAll = f: nixpkgs.lib.genAttrs [ "x86_64-linux" "aarch64-linux" ]
        (system: f nixpkgs.legacyPackages.${system});
    in
    {
      packages = forAll (pkgs: {
        default = pkgs.rustPlatform.buildRustPackage {
          pname = "wallpaper-switcher";
          version = "0.1.0";
          src = self;
          cargoLock.lockFile = ./Cargo.lock;

          nativeBuildInputs = [ pkgs.pkg-config pkgs.makeWrapper ];
          buildInputs = [ pkgs.wayland pkgs.libxkbcommon pkgs.libGL ];

          # libEGL is loaded at run time, so the linker never records it.
          # The tools are suffixed: your own versions on PATH take priority.
          # For video wallpapers also install pkgs.mpvpaper.
          postFixup = ''
            patchelf --add-rpath ${pkgs.lib.makeLibraryPath [ pkgs.libGL pkgs.wayland ]} $out/bin/wallpaper-switcher
            wrapProgram $out/bin/wallpaper-switcher --suffix PATH : ${
              pkgs.lib.makeBinPath [ pkgs.curl pkgs.ffmpeg-headless pkgs.fontconfig ]
            }
          '';

          meta = {
            license = pkgs.lib.licenses.agpl3Only;
            mainProgram = "wallpaper-switcher";
            platforms = pkgs.lib.platforms.linux;
          };
        };
      });

      devShells = forAll (pkgs: {
        default = pkgs.mkShell {
          inputsFrom = [ self.packages.${pkgs.system}.default ];
          packages = [ pkgs.cargo pkgs.rustc pkgs.clippy pkgs.rustfmt ];
          LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath [ pkgs.libGL pkgs.wayland ];
        };
      });
    };
}
