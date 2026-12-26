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

## About

**SH-ell** is a lightweight, modular Wayland desktop shell built with **Quickshell, QML, and Rust**, engineered for low memory usage and responsive performance across Wayland compositors (Niri and Hyprland).

## Components

| Component | Path | Role |
| :--- | :--- | :--- |
| Bar & Shell | [`quickshell/`](quickshell/) | Top bar, themes, stats, and IPC orchestration |
| Wallpaper Daemon & Picker | [`wallpaper-switcher/`](wallpaper-switcher/) | Low-RAM Wayland wallpaper daemon, OpenGL ES 2 carousel picker, and shader transitions |
| Settings App | [`sh-ell-settings/`](sh-ell-settings/) | Dropdown settings UI for themes, wallpapers, `wallpaper-switcher` config, audio, and display |
| Calendar & Weather Widget | [`skyline/`](skyline/) | GTK4 layer-shell dropdown widget |
| Compositor Configs | [`config/`](config/) | Ready-to-use configs for `hyprland` and `niri` |
| NixOS Packaging | [`nixos/`](nixos/) | Nix package definitions, NixOS module, and Home Manager module |

## Wallpaper & Settings Integration

- Quickshell starts `wallpaper-switcher daemon` automatically and opens the `wallpaper-switcher` picker from the **Wallpaper** bar button (right-click switches to a random wallpaper).
- `sh-ell-settings` manages `~/.config/wallpaper-switcher/config.toml` directly (wallpaper folders, transition effect & duration, animation speed, UI scale/font/online search, blur/shadows/palette colors, carousel card size & slant, thumbnail quality & cache, `on_change` hooks, and keybindings) as well as browsing/applying/favoriting wallpapers.
- Quickshell `wallpaper` IPC remains available:

```bash
quickshell ipc call wallpaper open
quickshell ipc call wallpaper next
quickshell ipc call wallpaper set /path/to/wallpaper.jpg
```

## Build & Install (Nix / NixOS)

```bash
nix build .#default          # builds wallpaper-switcher, sh-ell-settings, skyline, and quickshell assets
nix build .#wallpaper-switcher # build wallpaper-switcher only
nix build .#sh-ell-settings  # build settings app only
nix develop                  # enter dev shell with all Rust & Wayland/GTK4 dependencies
```

See [`nixos/README.md`](nixos/README.md) for NixOS and Home Manager module usage, and [`config/README.md`](config/README.md) for Niri and Hyprland setup.
