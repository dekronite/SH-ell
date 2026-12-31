<div align="center">

[![Linux](https://img.shields.io/badge/Linux-FCC624?style=for-the-badge)](#)
[![Rust](https://img.shields.io/badge/Rust-000000?style=for-the-badge)](#)

<h1><em>SH-ell</em></h1>

[![Stars](https://img.shields.io/github/stars/dekronite/SH-ell?color=f59e0b&labelColor=1f2937&style=for-the-badge)](https://github.com/dekronite/SH-ell/stargazers)
[![Forks](https://img.shields.io/github/forks/dekronite/SH-ell?color=64748b&labelColor=1f2937&style=for-the-badge)](https://github.com/dekronite/SH-ell/network/members)
[![Issues](https://img.shields.io/github/issues/dekronite/SH-ell?color=ef4444&labelColor=1f2937&style=for-the-badge)](https://github.com/dekronite/SH-ell/issues)
[![Pull Requests](https://img.shields.io/github/issues-pr/dekronite/SH-ell?color=8b5cf6&labelColor=1f2937&style=for-the-badge)](https://github.com/dekronite/SH-ell/pulls)

<br>

**A lightweight, modular Linux desktop shell built with Rust.**

*Status: working*

</div>

---

About

SH-ell is a lightweight modular Wayland desktop shell built with Rust. It is designed to stay low on RAM and run smoothly on Hyprland and Niri.

What is included

- shell/ - the sh-ell program: bar, Skyline panel, default wallpaper and keybind commands
- wallpaper-switcher/ - Wayland wallpaper daemon, OpenGL ES 2 carousel picker, and shader transitions
- sh-ell-settings/ - dropdown settings app for the bar, wallpapers, wallpaper-switcher options, audio, and display
- skyline/ - weather data helper for the calendar and weather panel, which sh-ell draws
- config/ - ready-to-use configs for Hyprland (config/hyprland/hyprland.lua) and Niri (config/niri/config.kdl)
- nixos/ - Nix package definitions, NixOS module, and Home Manager module

Appearance

SH-ell has one appearance, called default: a glass bar over the bundled wallpaper (shell/assets/default.jpg), with accent colours taken from that picture. The wallpaper is selected on first run, when no wallpaper has been chosen yet, and copied to ~/Pictures/Wallpapers/default.jpg.

The bar is frosted glass: opacity sets how see-through it is, and blur turns the blur behind it on or off. Blur uses the ext-background-effect protocol on Niri (26.04 or later) and layer rules on Hyprland. Its strength is set by the compositor: the blur block in config/niri/config.kdl, or decoration.blur in config/hyprland/hyprland.lua.

Wallpapers and settings

sh-ell starts the wallpaper-switcher daemon. Run wallpaper-switcher, or press Super + Shift + W, to open the picker.

You can configure wallpaper folders, transitions, animations, blur, shadows, colors, card layout, thumbnail quality, and keybindings from sh-ell-settings. It saves directly to ~/.config/wallpaper-switcher/config.toml.

You can also control wallpapers from the terminal:

sh-ell wallpaper open
sh-ell wallpaper next
sh-ell wallpaper set /path/to/wallpaper.jpg

Bar configuration

The bar reads ~/.config/sh-ell/bar.json and applies changes as soon as the file is saved. Every key is optional. Copy config/sh-ell/bar.json to start from the defaults.

| Key | Values |
| --- | --- |
| position | top, bottom, left, right |
| style | floating, attached (square against the screen edge), concave (inverted corners) |
| length | 0.2 to 1, share of the screen edge |
| thickness, radius, spacing, padding, shadow | pixels |
| margin | { "edge": 6, "side": 10 }, used by the floating style |
| opacity | 0 to 1 |
| blur | true or false, blur behind the bar and popups |
| border | { "width": 1 } |
| font | { "family": "", "size": 13 } |
| start, center, end | lists of widgets, in order |

Widgets: launcher, workspaces, title, clock, media, cpu, ram, gpu, volume, skyline, settings.

A widget is a name, or an object with options:

    { "type": "clock", "format": "HH:mm", "verticalFormat": "hh\nmm" }
    { "type": "launcher", "command": ["fuzzel"], "glyph": "≡" }
    { "type": "title", "maxLength": 300 }

Popups

Skyline (calendar and weather) drops from the middle of the bar, on whichever edge the bar is. Click outside or press Escape to close it. It opens from its bar widget, or with sh-ell skyline toggle.

Skyline follows the bar's opacity and font. ~/.config/skyline/config.toml sets the location, units, time format, calendar and keys; see skyline/default_config.toml.

The Bar page of sh-ell-settings edits everything in bar.json, including which widgets are in start, center and end. Keys it does not know are kept.

Runtime tools

fontconfig (fonts), playerctl (media), wpctl and pactl (volume), rofi (launcher), and skyline (weather). The Nix package puts them on PATH.

Building without Nix

cargo build --release in shell/, skyline/, sh-ell-settings/ and wallpaper-switcher/; shell/ needs libxkbcommon. Put the binaries on PATH.

Building on NixOS

git clone https://github.com/dekronite/SH-ell.git
cd SH-ell
nix build .#default

To build individual parts:

nix build .#wallpaper-switcher
nix build .#sh-ell-settings
nix build .#skyline
nix build .#sh-ell-shell

For NixOS and Home Manager module setup, see nixos/README.md. For compositor keybindings and layer rules, see config/README.md.
