self:
{ config, lib, pkgs, ... }:

let
  cfg = config.programs.sh-ell;
  shellPkgs = import ./packages.nix { inherit pkgs; };
in
{
  options.programs.sh-ell = {
    enable = lib.mkEnableOption "SH-ell desktop shell, wallpaper-switcher, settings, and skyline";

    enableVideoWallpapers = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Install mpvpaper for animated video wallpapers in wallpaper-switcher.";
    };

    extraPackages = lib.mkOption {
      type = lib.types.listOf lib.types.package;
      default = [ ];
      description = "Additional packages installed alongside SH-ell.";
    };
  };

  config = lib.mkIf cfg.enable {
    environment.systemPackages =
      [
        shellPkgs.wallpaper-switcher
        shellPkgs.sh-ell-settings
        shellPkgs.skyline
        shellPkgs.sh-ell-quickshell
        pkgs.quickshell
        pkgs.rofi
        pkgs.curl
        pkgs.ffmpeg-headless
        pkgs.fontconfig
      ]
      ++ lib.optional cfg.enableVideoWallpapers pkgs.mpvpaper
      ++ cfg.extraPackages;
  };
}
