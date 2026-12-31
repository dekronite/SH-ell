use crate::config::{AudioConfig, DisplayConfig};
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

pub fn apply_shell_reload() {
    run("sh-ell", &["ipc", "reload-config"]);
}

#[allow(dead_code)]
fn _unused(_: PathBuf) {}
