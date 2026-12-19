use crate::config::{AudioConfig, DisplayConfig, ShEllConfig};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn run(cmd: &str, args: &[&str]) {
    let _ = Command::new(cmd)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

pub fn read_active_qs_theme_idx() -> Option<usize> {
    let state = dirs::state_dir().or_else(|| dirs::home_dir().map(|h| h.join(".local/state")))?;
    let primary = state.join("sh-ell/theme");
    let legacy = state.join("rice/theme");
    let raw = fs::read_to_string(&primary).or_else(|_| fs::read_to_string(&legacy)).ok()?;
    raw.trim().parse::<usize>().ok()
}

pub fn set_quickshell_theme(idx: usize) {
    run("quickshell", &["ipc", "call", "theme", "set", &idx.to_string()]);
}

pub fn set_wallpaper(path: &str) {
    run("wallpaper-switcher", &["set", path]);
}

pub fn next_wallpaper() {
    run("wallpaper-switcher", &["random"]);
}

pub fn open_wallpaper_picker() {
    run("wallpaper-switcher", &[]);
}

pub fn apply_gamma(d: &DisplayConfig) {
    if !d.night_light_enabled {
        run("sh-ell-gamma", &["set", "--temp", "6500", "--dim", "0"]);
        return;
    }
    let dim = 1.0 - (d.extra_dim as f32 / 100.0).clamp(0.0, 0.85);
    run(
        "sh-ell-gamma",
        &["set", "--temp", &d.color_temperature.to_string(), "--brightness", &format!("{:.2}", dim)],
    );
}

pub fn apply_audio(a: &AudioConfig) {
    let csv = a.bands.iter().map(|b| format!("{:.1}", b)).collect::<Vec<_>>().join(",");
    run(
        "sh-ell-audio",
        &[
            "apply",
            "--eq-enabled",
            &a.eq_enabled.to_string(),
            "--bands",
            &csv,
            "--balance",
            &format!("{:.2}", a.balance),
            "--mono",
            &a.mono.to_string(),
            "--swap",
            &a.channel_swap.to_string(),
            "--drc",
            &a.dynamic_range_mode,
            "--dynamic-eq",
            &a.dynamic_eq.to_string(),
        ],
    );
}

pub fn apply_shell_reload(cfg: &ShEllConfig) {
    run("sh-ell", &["ipc", "reload-config"]);
    if cfg.theme.matugen {
        run("sh-ell", &["theme", "apply", "--mode", &cfg.theme.mode, "--scheme", &cfg.theme.scheme_type]);
    }
}

#[allow(dead_code)]
fn _unused(_: PathBuf) {}
