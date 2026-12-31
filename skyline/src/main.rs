//! Data helper for the Skyline panel, which Quickshell draws.
//!
//! `skyline`        opens or closes the panel
//! `skyline fetch`  prints settings and weather as JSON, one object per line:
//!                  the cached forecast first, then a new one if that is stale

mod config;
mod weather;

use serde_json::json;
use std::io::Write;
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        None | Some("toggle") => toggle(),
        Some("fetch") => {
            fetch();
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("usage: skyline [toggle | fetch]");
            ExitCode::FAILURE
        }
    }
}

fn toggle() -> ExitCode {
    match Command::new("quickshell").args(["ipc", "call", "skyline", "toggle"]).status() {
        Ok(s) if s.success() => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("skyline: cannot run quickshell: {e}");
            ExitCode::FAILURE
        }
    }
}

fn fetch() {
    // Named apart from the toggle, so that `pkill -x skyline || skyline` from an
    // older keybind does not hit a fetch in progress.
    let _ = std::fs::write("/proc/self/comm", "skyline-fetch");
    // fails only if a provider is already installed
    // deprecated only for lacking post-quantum key exchange, which this does not need
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let _ = provider.install_default();
    let cfg = config::Config::load();
    let cached = weather::load_cache(&cfg);
    let fresh = cached.as_ref().is_some_and(|s| {
        s.matches(&cfg) && s.age_secs() < cfg.refresh_secs()
    });
    print(&cfg, cached.as_ref(), None, !fresh);
    if fresh {
        return;
    }
    match weather::fetch(&cfg, cached.as_ref()) {
        Ok(s) => {
            weather::save_cache(&s);
            print(&cfg, Some(&s), None, false);
        }
        Err(e) => {
            eprintln!("weather: {e}");
            print(&cfg, cached.as_ref(), Some(&e), false);
        }
    }
}

fn print(cfg: &config::Config, snap: Option<&weather::Snapshot>, error: Option<&str>, loading: bool) {
    let line = json!({
        "settings": cfg.for_panel(),
        "weather": snap,
        "error": error,
        "loading": loading,
    });
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}
