# NixOS & Home Manager Integration

This directory contains the Nix packaging and modules for **SH-ell** (`wallpaper-switcher`, `sh-ell-settings`, `skyline`, and `sh-ell`):

- [`packages.nix`](packages.nix): Package derivations for `wallpaper-switcher`, `sh-ell-settings`, `skyline`, `sh-ell-shell`, and the combined `sh-ell` package.
- [`module.nix`](module.nix): NixOS module (`programs.sh-ell.enable = true`).
- [`home-manager.nix`](home-manager.nix): Home Manager module (`programs.sh-ell.enable = true`, with optional `compositor = "niri"` or `"hyprland"`).

## Quick Usage (Flakes)

Add the root repository flake to your system `flake.nix`:

```nix
inputs.sh-ell.url = "path:/path/to/SH-ell";
```

### NixOS module

```nix
imports = [ inputs.sh-ell.nixosModules.default ];
programs.sh-ell.enable = true;
```

### Home Manager module

```nix
imports = [ inputs.sh-ell.homeManagerModules.default ];
programs.sh-ell = {
  enable = true;
  compositor = "niri"; # or "hyprland" or "none"
};
```

Note: `manageWallpaperConfig` defaults to `false` so `sh-ell-settings` can write `~/.config/wallpaper-switcher/config.toml` interactively.

## Building locally

```bash
nix build .#wallpaper-switcher
nix build .#sh-ell-settings
nix build .#skyline
nix build .#sh-ell-shell
nix build .#default
```
