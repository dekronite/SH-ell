//! Starts the wallpaper-switcher daemon. Until a wallpaper has been chosen, the
//! bundled one is copied into the library and selected.

use crate::{config::xdg, process};
use std::path::PathBuf;
use std::process::Command;

fn bundled() -> Option<PathBuf> {
    let from_env = std::env::var_os("SH_ELL_ASSETS").map(PathBuf::from);
    let beside = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.parent()?.join("share/sh-ell")));
    let source = Some(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/assets")));
    [from_env, beside, source].into_iter().flatten().map(|d| d.join("default.jpg")).find(|p| p.exists())
}

fn select_default() -> Option<()> {
    let state = xdg("XDG_STATE_HOME", ".local/state").join("wallpaper-switcher/state.json");
    if state.exists() {
        return None;
    }
    let dir = PathBuf::from(std::env::var_os("HOME")?).join("Pictures/Wallpapers");
    let picture = dir.join("default.jpg");
    std::fs::create_dir_all(&dir).ok()?;
    std::fs::create_dir_all(state.parent()?).ok()?;
    if !picture.exists() {
        std::fs::write(&picture, std::fs::read(bundled()?).ok()?).ok()?;
    }
    let json = serde_json::json!({ "current": { "*": picture.to_str()? } });
    std::fs::write(state, format!("{json}\n")).ok()
}

/// Called from the main thread, so that the daemon ends with the shell.
pub fn start() {
    select_default();
    let mut command = Command::new("wallpaper-switcher");
    command.arg("daemon");
    process::tie(&mut command);
    match command.spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || child.wait());
        }
        Err(e) => eprintln!("sh-ell: cannot start the wallpaper daemon: {e}"),
    }
}
