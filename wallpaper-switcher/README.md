# wallpaper-switcher

Wayland wallpaper daemon and OpenGL ES 2 carousel picker for SH-ell.

- `wallpaper-switcher` opens the picker overlay (run again or press Esc to close).
- `wallpaper-switcher daemon` owns the desktop background surfaces and runs transitions in a short-lived helper process.

## Build and install (NixOS)

```bash
nix build            # ./result/bin/wallpaper-switcher
nix develop          # dev shell with cargo, rustc, wayland, libxkbcommon, libGL
cargo build --release
cargo test
```

Optional runtime tools (included in the Nix package wrapper except `mpvpaper`):

| Tool | Used for |
|---|---|
| `curl` | online search (Wallhaven) |
| `ffmpeg` | video thumbnails and in-card preview |
| `fontconfig` | font matching |
| `mpvpaper` | video wallpaper playback |

## Compositor rules

See `config/niri/config.kdl` and `config/hyprland/hyprland.lua`:
- Background layer namespace: `^wallpaper-switcher-bg$`
- Picker layer namespace: `^wallpaper-switcher-picker$`

## Usage

```bash
wallpaper-switcher set forest.png
wallpaper-switcher random -o DP-1
wallpaper-switcher init-config
```

Config: `~/.config/wallpaper-switcher/config.toml` (see `examples/config.toml`; legacy `config.json` is read when `config.toml` is absent).
State: `~/.local/state/wallpaper-switcher/state.json`
Cache: `~/.cache/wallpaper-switcher/`

## Licence

AGPL-3.0 (see `LICENSE.md`).
