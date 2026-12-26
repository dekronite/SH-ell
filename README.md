<div align="center">

[![Linux](https://img.shields.io/badge/Linux-FCC624?style=for-the-badge&logo=linux&logoColor=black)](#)
[![Quickshell](https://img.shields.io/badge/Quickshell-4B9CD3?style=for-the-badge)](#)
[![Rust](https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white)](#)

<h1><em>SH-ell</em></h1>

[![Stars](https://img.shields.io/github/stars/dekronite/SH-ell?color=f59e0b&labelColor=1f2937&style=for-the-badge)](https://github.com/dekronite/SH-ell/stargazers)
[![Forks](https://img.shields.io/github/forks/dekronite/SH-ell?color=64748b&labelColor=1f2937&style=for-the-badge)](https://github.com/dekronite/SH-ell/network/members)
[![Issues](https://img.shields.io/github/issues/dekronite/SH-ell?color=ef4444&labelColor=1f2937&style=for-the-badge)](https://github.com/dekronite/SH-ell/issues)
[![Pull Requests](https://img.shields.io/github/issues-pr/dekronite/SH-ell?color=8b5cf6&labelColor=1f2937&style=for-the-badge)](https://github.com/dekronite/SH-ell/pulls)

<br>

<img src="images/shell.png" alt="SH-ell Desktop" width="720">

**A lightweight, modular Linux desktop shell built with Quickshell, QML, and Rust.**

*Status: working*

</div>

---

About

SH-ell is a lightweight modular Wayland desktop shell built with Quickshell, QML, and Rust. It is designed to stay low on RAM and run smoothly on Hyprland and Niri.

What is included

- quickshell/ - top bar, theme switcher, system stats, and IPC handlers
- wallpaper-switcher/ - Wayland wallpaper daemon, OpenGL ES 2 carousel picker, and shader transitions
- sh-ell-settings/ - dropdown settings app for themes, wallpapers, wallpaper-switcher options, audio, and display
- skyline/ - GTK4 calendar and weather dropdown widget
- config/ - ready-to-use configs for Hyprland (config/hyprland/hyprland.lua) and Niri (config/niri/config.kdl)
- nixos/ - Nix package definitions, NixOS module, and Home Manager module

Wallpapers and settings

Quickshell starts the wallpaper-switcher daemon automatically. Left-clicking the Wallpaper button on the bar opens the picker, and right-clicking switches to a random wallpaper.

You can configure wallpaper folders, transitions, animations, blur, shadows, colors, card layout, thumbnail quality, and keybindings from sh-ell-settings. It saves directly to ~/.config/wallpaper-switcher/config.toml.

You can also control wallpapers from the terminal:

quickshell ipc call wallpaper open
quickshell ipc call wallpaper next
quickshell ipc call wallpaper set /path/to/wallpaper.jpg

Building on NixOS

git clone https://github.com/dekronite/SH-ell.git
cd SH-ell
nix build .#default

To build individual parts:

nix build .#wallpaper-switcher
nix build .#sh-ell-settings
nix build .#skyline

For NixOS and Home Manager module setup, see nixos/README.md. For compositor keybindings and layer rules, see config/README.md.
