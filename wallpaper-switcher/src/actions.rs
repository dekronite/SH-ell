//! Applying a wallpaper: update the background, persist, run user commands.

use crate::config::{self, Config, State};
use crate::ipc::{self, Msg};
use std::fs::OpenOptions;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

/// Commands run in order in one detached shell, so a slow or failing command
/// never blocks the UI and they survive the picker closing. The wallpaper is
/// passed through the environment, never spliced into the script.
pub fn run_commands(commands: &[String], wallpaper: &Path, output: &str) -> std::io::Result<()> {
    if commands.is_empty() {
        return Ok(());
    }
    let log_path = config::cache_dir().join("commands.log");
    std::fs::create_dir_all(config::cache_dir())?;
    let big = std::fs::metadata(&log_path).is_ok_and(|m| m.len() > 256 * 1024);
    let log =
        OpenOptions::new().create(true).write(true).append(!big).truncate(big).open(&log_path)?;
    let script: String = commands
        .iter()
        .map(|c| format!("(\n{c}\n) || echo \"wallpaper-switcher: command exited with $?\" >&2\n"))
        .collect();
    let mut child = Command::new("sh")
        .arg("-c")
        .arg(script)
        .env("WALLPAPER", wallpaper)
        .env("WALLPAPER_NAME", wallpaper.file_name().unwrap_or_default())
        // Not "*": that would glob in an unquoted shell expansion.
        .env("WALLPAPER_OUTPUT", if output == "*" { "all" } else { output })
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        .process_group(0)
        .spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

pub fn start_daemon() -> std::io::Result<()> {
    Command::new(std::env::current_exe()?)
        .arg("daemon")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .process_group(0)
        .spawn()?;
    Ok(())
}

fn send_to_daemon(msg: &Msg) -> Result<(), String> {
    if ipc::send("daemon", msg).is_ok() {
        return Ok(());
    }
    start_daemon().map_err(|e| e.to_string())?;
    for _ in 0..100 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        if ipc::send("daemon", msg).is_ok() {
            return Ok(());
        }
    }
    Err("Wallpaper daemon did not start".into())
}

pub fn apply(cfg: &Config, path: &Path, output: &str) -> Result<(), String> {
    if !path.is_file() {
        return Err("Wallpaper file is missing".into());
    }
    let text = path.to_str().ok_or("Path is not valid UTF-8")?;
    let meta = cfg.meta(path);
    // Saved first so a daemon that is only now starting already sees it.
    let mut state = State::load();
    let previous = state.clone();
    state.record(output, text);
    state.save().map_err(|e| format!("Could not save state: {e}"))?;

    let shown = match &cfg.set_command {
        Some(cmd) => {
            run_commands(std::slice::from_ref(cmd), path, output).map_err(|e| e.to_string())
        }
        None => send_to_daemon(&Msg::Set {
            path: text.into(),
            output: output.into(),
            transition: meta.and_then(|m| m.transition.clone()),
        }),
    };
    if shown.is_err() {
        let _ = previous.save();
        return shown;
    }
    let mut commands = cfg.on_change.clone();
    commands.extend(meta.into_iter().flat_map(|m| m.commands.clone()));
    run_commands(&commands, path, output).map_err(|e| format!("Commands failed to start: {e}"))
}
