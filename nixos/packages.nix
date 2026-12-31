{ pkgs }:

let
  glWaylandLibs = with pkgs; [
    wayland
    libxkbcommon
    libGL
    libx11
    libxcursor
    libxrandr
    libxi
  ];

  wallpaper-switcher = pkgs.rustPlatform.buildRustPackage {
    pname = "wallpaper-switcher";
    version = "0.1.0";
    src = ../wallpaper-switcher;
    cargoLock.lockFile = ../wallpaper-switcher/Cargo.lock;

    nativeBuildInputs = [ pkgs.pkg-config pkgs.makeWrapper ];
    buildInputs = [ pkgs.wayland pkgs.libxkbcommon pkgs.libGL ];

    postFixup = ''
      patchelf --add-rpath ${pkgs.lib.makeLibraryPath [ pkgs.libGL pkgs.wayland ]} $out/bin/wallpaper-switcher
      wrapProgram $out/bin/wallpaper-switcher --suffix PATH : ${
        pkgs.lib.makeBinPath [ pkgs.curl pkgs.ffmpeg-headless pkgs.fontconfig ]
      }
    '';

    meta = with pkgs.lib; {
      description = "SH-ell Wayland wallpaper daemon and carousel picker";
      license = licenses.agpl3Only;
      mainProgram = "wallpaper-switcher";
      platforms = platforms.linux;
    };
  };

  sh-ell-settings = pkgs.rustPlatform.buildRustPackage {
    pname = "sh-ell-settings";
    version = "0.1.0";
    src = ../sh-ell-settings;
    cargoLock.lockFile = ../sh-ell-settings/Cargo.lock;

    nativeBuildInputs = [ pkgs.pkg-config pkgs.makeWrapper ];
    buildInputs = glWaylandLibs;

    postFixup = ''
      patchelf --add-rpath ${pkgs.lib.makeLibraryPath glWaylandLibs} $out/bin/sh-ell-settings
      wrapProgram $out/bin/sh-ell-settings \
        --suffix PATH : ${pkgs.lib.makeBinPath [ wallpaper-switcher ]} \
        --prefix LD_LIBRARY_PATH : ${pkgs.lib.makeLibraryPath glWaylandLibs}
    '';

    meta = with pkgs.lib; {
      description = "SH-ell settings application";
      mainProgram = "sh-ell-settings";
      platforms = platforms.linux;
    };
  };

  skyline = pkgs.rustPlatform.buildRustPackage {
    pname = "skyline";
    version = "0.1.0";
    src = ../skyline;
    cargoLock.lockFile = ../skyline/Cargo.lock;

    meta = with pkgs.lib; {
      description = "Data helper for the SH-ell Skyline calendar and weather panel";
      mainProgram = "skyline";
      platforms = platforms.linux;
    };
  };

  sh-ell-shell = pkgs.rustPlatform.buildRustPackage {
    pname = "sh-ell-shell";
    version = "0.1.0";
    src = ../shell;
    cargoLock.lockFile = ../shell/Cargo.lock;

    nativeBuildInputs = [ pkgs.pkg-config pkgs.makeWrapper ];
    buildInputs = [ pkgs.libxkbcommon ];

    postInstall = ''
      install -Dm644 assets/default.jpg $out/share/sh-ell/default.jpg
    '';

    postFixup = ''
      wrapProgram $out/bin/sh-ell \
        --set-default SH_ELL_ASSETS $out/share/sh-ell \
        --suffix PATH : ${pkgs.lib.makeBinPath [
          skyline
          wallpaper-switcher
          sh-ell-settings
          pkgs.fontconfig
          pkgs.playerctl
          pkgs.wireplumber
          pkgs.pulseaudio # pactl only
          pkgs.procps
          pkgs.rofi
        ]}
    '';

    meta = with pkgs.lib; {
      description = "SH-ell bar and popups";
      mainProgram = "sh-ell";
      platforms = platforms.linux;
    };
  };

  sh-ell = pkgs.symlinkJoin {
    name = "sh-ell-0.1.0";
    paths = [
      wallpaper-switcher
      sh-ell-settings
      skyline
      sh-ell-shell
    ];
    meta = with pkgs.lib; {
      description = "SH-ell desktop shell suite";
      platforms = platforms.linux;
    };
  };
in
{
  inherit wallpaper-switcher sh-ell-settings skyline sh-ell-shell sh-ell;
  default = sh-ell;
}
