mod actions;
mod config;
mod daemon;
mod gfx;
mod ipc;
mod library;
mod picker;
mod search;
mod thumbs;
mod transition;

use std::path::PathBuf;

const HELP: &str = "wallpaper-switcher - SH-ell wallpaper switcher for Wayland

  wallpaper-switcher                        open the picker (run again to close)
  wallpaper-switcher daemon                 wallpaper renderer; start it with your compositor
  wallpaper-switcher set FILE [-o OUTPUT]   apply a wallpaper and run its commands
  wallpaper-switcher random [-o OUTPUT]     apply a random wallpaper
  wallpaper-switcher init-config            write an example config";

fn output_arg(args: &[String]) -> Result<String, String> {
    match args {
        [] => Ok("*".into()),
        [flag, name] if flag == "-o" || flag == "--output" => Ok(name.clone()),
        _ => Err(HELP.into()),
    }
}

fn apply(path: PathBuf, output: &str) -> Result<(), String> {
    let (cfg, warning) = config::Config::load();
    if let Some(w) = warning {
        eprintln!("wallpaper-switcher: {w}");
    }
    let path = std::path::absolute(path).map_err(|e| e.to_string())?;
    actions::apply(&cfg, &path, output)
}

fn run(args: &[String]) -> Result<(), String> {
    let started = std::time::Instant::now();
    match args.first().map(String::as_str) {
        None | Some("toggle") => picker::run(started),
        Some("daemon") => daemon::run(),
        // Spawned by the daemon; not meant to be typed.
        Some("transition-internal") => transition::run(
            transition::Job::from_args(&args[1..]).ok_or("bad transition arguments")?,
        ),
        Some("set") if args.len() >= 2 => {
            let mut path = config::expand(&args[1]);
            // A bare name refers to a file in the wallpaper folder.
            if !path.exists() {
                let (cfg, _) = config::Config::load();
                if let Some(found) =
                    cfg.dirs().into_iter().map(|d| d.join(&path)).find(|p| p.exists())
                {
                    path = found;
                }
            }
            apply(path, &output_arg(&args[2..])?)
        }
        Some("random") => {
            let output = output_arg(&args[1..])?;
            let (cfg, warning) = config::Config::load();
            // apply() repeats it; only needed here if we bail out first.
            let note = warning.map_or(String::new(), |w| format!(" ({w})"));
            let current = config::State::load().current_for(&output).map(PathBuf::from);
            let mut files: Vec<PathBuf> =
                library::scan_all(&cfg.dirs()).into_iter().map(|e| e.path).collect();
            if files.len() > 1 {
                files.retain(|f| Some(f) != current.as_ref());
            }
            if files.is_empty() {
                return Err(format!("no wallpapers in {:?}{note}", cfg.dirs()));
            }
            let seed = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.subsec_nanos() as usize);
            apply(files.swap_remove(seed % files.len()), &output)
        }
        Some("init-config") => {
            let path = config::config_path();
            if path.exists() {
                return Err(format!("{} already exists", path.display()));
            }
            config::write_atomic(&path, include_bytes!("../examples/config.toml"))
                .map_err(|e| e.to_string())?;
            println!("wrote {}", path.display());
            Ok(())
        }
        Some("-h" | "--help" | "help") => {
            println!("{HELP}");
            Ok(())
        }
        _ => Err(HELP.into()),
    }
}

/// Decoding needs big short-lived buffers. Keeping them in their own mappings
/// returns the memory on free instead of parking it in per-thread arenas.
pub fn tune_allocator() {
    // SAFETY: allocator settings, applied before any thread exists.
    #[cfg(target_env = "gnu")]
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 128 * 1024);
        libc::mallopt(libc::M_ARENA_MAX, 2);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = run(&args) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
