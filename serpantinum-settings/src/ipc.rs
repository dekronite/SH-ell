use crate::config::{AudioConfig, DisplayConfig, SerpantinumConfig};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn run(cmd: &str, args: &[&str]) {
    let _ = Command::new(cmd).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

pub fn list_wallpapers() -> Vec<PathBuf> {
    let dir = dirs::picture_dir().unwrap_or_else(|| PathBuf::from("/home/opsec/Pictures")).join("Wallpapers");
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if let Some(ext) = p.extension().and_then(|s| s.to_str()) {
                let ext = ext.to_lowercase();
                if matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp" | "gif") {
                    out.push(p);
                }
            }
        }
    }
    out.sort();
    out
}

pub fn read_active_wallpaper() -> String {
    let p = dirs::state_dir().unwrap_or_else(|| PathBuf::from("/home/opsec/.local/state")).join("rice/wallpaper");
    fs::read_to_string(p).unwrap_or_default().trim().to_string()
}

pub fn read_active_qs_theme_idx() -> Option<usize> {
    let p = dirs::state_dir().unwrap_or_else(|| PathBuf::from("/home/opsec/.local/state")).join("rice/theme");
    fs::read_to_string(p).ok()?.trim().parse::<usize>().ok()
}

pub fn set_quickshell_theme(idx: usize) {
    run("quickshell", &["ipc", "call", "theme", "set", &idx.to_string()]);
}

pub fn set_quickshell_wallpaper(path: &str) {
    run("quickshell", &["ipc", "call", "wallpaper", "set", path]);
}

pub fn next_quickshell_wallpaper() {
    run("quickshell", &["ipc", "call", "wallpaper", "next"]);
}

pub fn apply_gamma(d: &DisplayConfig) {
    if !d.night_light_enabled {
        run("serpantinum-gamma", &["set", "--temp", "6500", "--dim", "0"]);
        return;
    }
    let dim = 1.0 - (d.extra_dim as f32 / 100.0).clamp(0.0, 0.85);
    run("serpantinum-gamma", &["set", "--temp", &d.color_temperature.to_string(), "--brightness", &format!("{:.2}", dim)]);
}

pub fn apply_audio(a: &AudioConfig) {
    let csv = a.bands.iter().map(|b| format!("{:.1}", b)).collect::<Vec<_>>().join(",");
    run("serpantinum-audio", &[
        "apply", "--eq-enabled", &a.eq_enabled.to_string(), "--bands", &csv,
        "--balance", &format!("{:.2}", a.balance), "--mono", &a.mono.to_string(),
        "--swap", &a.channel_swap.to_string(), "--drc", &a.dynamic_range_mode, "--dynamic-eq", &a.dynamic_eq.to_string(),
    ]);
}

pub fn apply_shell_reload(cfg: &SerpantinumConfig) {
    run("serpantinum", &["ipc", "reload-config"]);
    if cfg.theme.matugen {
        run("serpantinum", &["theme", "apply", "--mode", &cfg.theme.mode, "--scheme", &cfg.theme.scheme_type]);
    }
}
