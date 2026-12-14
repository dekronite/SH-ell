self:
{ config, lib, pkgs, ... }:

let
  cfg = config.programs.sh-ell;
  shellPkgs = import ./packages.nix { inherit pkgs; };
in
{
  options.programs.sh-ell = {
    enable = lib.mkEnableOption "SH-ell Home Manager integration";

    compositor = lib.mkOption {
      type = lib.types.enum [ "none" "niri" "hyprland" ];
      default = "none";
      description = "Optional compositor config from SH-ell/config to link into ~/.config.";
    };

    enableVideoWallpapers = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Include mpvpaper for video wallpapers in serpwall.";
    };

    manageSerpwallConfig = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = ''
        Whether Home Manager should write a read-only ~/.config/serpwall/config.toml.
        Keep false (default) to configure serpwall live from SH-ell Settings.
      '';
    };

    serpwallConfigText = lib.mkOption {
      type = lib.types.lines;
      default = builtins.readFile ../serpwall/examples/config.toml;
      description = "Contents of ~/.config/serpwall/config.toml when manageSerpwallConfig is true.";
    };
  };

  config = lib.mkIf cfg.enable {
    home.packages =
      [
        shellPkgs.serpwall
        shellPkgs.sh-ell-settings
        shellPkgs.skyline
        pkgs.quickshell
        pkgs.rofi
        pkgs.curl
        pkgs.ffmpeg-headless
        pkgs.fontconfig
      ]
      ++ lib.optional cfg.enableVideoWallpapers pkgs.mpvpaper;

    xdg.configFile."quickshell" = {
      source = ../quickshell;
      recursive = true;
    };

    xdg.configFile."niri/config.kdl" = lib.mkIf (cfg.compositor == "niri") {
      source = ../config/niri/config.kdl;
    };

    xdg.configFile."hypr/hyprland.lua" = lib.mkIf (cfg.compositor == "hyprland") {
      source = ../config/hyprland/hyprland.lua;
    };

    xdg.configFile."serpwall/config.toml" = lib.mkIf cfg.manageSerpwallConfig {
      text = cfg.serpwallConfigText;
    };
  };
}
