# serpwall

A small Rust wallpaper switcher for SH-ell on Wayland, made for niri and Hyprland on NixOS. No Qt and no Quickshell: it talks to
Wayland directly and draws with OpenGL ES 2.

- `serpwall` opens the picker as an overlay; run it again (or press Esc) to close.
  The process exits, so the picker costs nothing while closed.
- `serpwall daemon` owns the desktop background and sleeps until you change it.
  Each transition runs in a short-lived helper process that exits afterwards,
  which gives the graphics driver's memory back.

## Build and install (NixOS)

```bash
nix build            # ./result/bin/serpwall
nix profile install .
```

Or in a flake-based system configuration:

```nix
inputs.serpwall.url = "path:/home/you/src/serpwall";
# in a module that receives `inputs`:
environment.systemPackages = [ inputs.serpwall.packages.${pkgs.system}.default ];
```

If you make this a git repository, `git add` the files first: flakes ignore
untracked ones.

Without flakes packaging, for development:

```bash
nix develop
cargo build --release
cargo test
```

On other distributions you need Rust 1.85+, pkg-config and the wayland,
libxkbcommon and EGL development packages.

Optional run-time tools (the flake adds the first three):

| Tool | Used for | Without it |
|---|---|---|
| `curl` | online search (Wallhaven) | search does not work |
| `ffmpeg` | video thumbnails and in-card preview | no video previews |
| `fontconfig` | finding your font | a fallback is searched for |
| `mpvpaper` | playing video wallpapers | a still frame is shown |

## niri

```kdl
spawn-at-startup "serpwall" "daemon"

binds {
    Mod+Shift+W { spawn "serpwall"; }
}

// Optional: keep the wallpaper visible in the overview backdrop.
layer-rule {
    match namespace="^serpwall-bg$"
    place-within-backdrop true
}
```

Stop other wallpaper programs (swaybg, swww, your Quickshell background), or
they will cover each other.

## Using it

Wallpapers are read from `~/Pictures/Wallpapers` (images and videos).
Browsing never changes your wallpaper; a click or Enter does.

| Input | Action |
|---|---|
| Click a card | apply it |
| Swipe the cards, mouse wheel, Left/Right or `h`/`l` | browse |
| Home / End | first / last |
| Click a filter, or drag across the toolbar | switch filter |
| Tab / Shift+Tab | cycle filters |
| `/` or Ctrl+F, type, Enter | search online |
| Click a search result | download it to your wallpaper folder and apply it |
| `f`, or the star on a card | favourite |
| `r` | random |
| Esc, `q`, click the background | close |

Keys are rebindable under `[keys]`.

```bash
serpwall set forest.png            # a path, or a name in a wallpaper folder
serpwall random -o DP-1            # one monitor (see `niri msg outputs`)
serpwall init-config               # write an example config
```

### Toolbar blur

On niri 26.04 or newer the compositor blurs what is behind the toolbar. Older
compositors get a blurred copy of the current wallpaper drawn there instead.
By default niri blurs the wallpaper; to blur the windows underneath too:

```kdl
layer-rule {
    match namespace="^serpwall-picker$"
    background-effect { xray false; }
}
```

## Configuration

`~/.config/serpwall/config.toml`, with every option and its default in
[`examples/config.toml`](examples/config.toml). Out-of-range values are clamped,
and unknown or mistyped keys are reported. An existing `config.json` is still
read when there is no `config.toml`. The app never writes the file, so Home
Manager can own it:

```nix
xdg.configFile."serpwall/config.toml".source = ./serpwall.toml;
```

| Section | Covers |
|---|---|
| top level | `wallpaper_dirs`, `on_change`, `set_command` |
| `[transition]` | effect and duration |
| `[animation]` | `speed`, `enabled` |
| `[ui]` | scale, font and size, online search, close after applying |
| `[theme]` | colours, radius, opacity, blur, shadows, dimming |
| `[layout]` | card size and slant |
| `[thumbnails]` | quality and cache limit |
| `[performance]` | decode threads |
| `[keys]` | shortcuts |
| `[wallpapers."name"]` | per-wallpaper `commands`, `color`, `transition` |

Commands run with `sh`, detached from the picker, each in its own subshell so
one failure does not stop the next. They get `WALLPAPER` (full path),
`WALLPAPER_NAME` and `WALLPAPER_OUTPUT` (`all` or an output name). Output and
exit codes go to `~/.cache/serpwall/commands.log`. They have your full user
rights, so treat a config from someone else like a shell script.

State (current wallpaper, history, favourites) is in
`~/.local/state/serpwall/`, thumbnails in `~/.cache/serpwall/`.

## Measured

Headless sway with **software** rendering at 1920x1080 and 12 test wallpapers.
Numbers with a real GPU driver will differ.

| | before | now |
|---|---|---|
| Picker open, RSS | 176 MB | 142 MB |
| Picker open, private (anonymous) | 84 MB | 49 MB |
| Picker first frame, warm cache (median) | 74 ms | 74 ms |
| Picker CPU when nothing moves | none | none |
| CPU ticks to step through 8 cards | 243 | 331 |
| Daemon, idle RSS | 5.4 MB | 6.3 MB |
| Binary size | 4.5 MB | 3.3 MB |

Stepping costs more CPU than before because of the added shadows, rim light,
blur and lift effects, which software rendering pays for in full. A GPU should
barely notice, but that is not measured. `shadows`, `blur` and
`[animation] enabled` turn them off.

## Scope and Features

- Only the slanted "classic" carousel. No grid or gallery styles, auto-rotate,
  festive decorations or glass effect.
- Online search uses Wallhaven only (safe-for-work results).
- Colour grouping is computed here and may sort some images differently.

## Layout

```
src/main.rs        command line
src/config/        config, validation and state files
src/library.rs     scanning and colour grouping
src/thumbs.rs      thumbnail workers and cache
src/search.rs      Wallhaven
src/actions.rs     applying a wallpaper, running commands
src/daemon.rs      background surfaces
src/transition.rs  GPU transition helper (+ transition.frag)
src/gfx/           EGL, drawing, text and icons
src/picker/        overlay UI: state, input, carousel, motion, view/
```

## Licence

AGPL-3.0 (see `LICENSE.md`). The transition shader is GLSL ES 1.00 under AGPL-3.0.
