//! User configuration (read-only to us, safe to manage with Home Manager) and
//! mutable state (current wallpaper, history, favourites).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Single folder; `wallpaper_dirs` takes several. Downloads go to the first.
    pub wallpaper_dir: Option<String>,
    pub wallpaper_dirs: Vec<String>,
    /// Replaces the built-in renderer, e.g. `swww img "$WALLPAPER"`.
    pub set_command: Option<String>,
    /// Run after every change, before the per-wallpaper commands.
    pub on_change: Vec<String>,
    pub transition: Transition,
    pub animation: Animation,
    pub ui: Ui,
    pub theme: Theme,
    pub layout: Layout,
    pub thumbnails: Thumbnails,
    pub performance: Performance,
    pub keys: Keys,
    /// Keyed by file name inside a wallpaper folder.
    pub wallpapers: HashMap<String, Meta>,
}

/// Declares a settings section with its defaults in one place.
macro_rules! section {
    ($(#[$meta:meta])* $name:ident { $($(#[$doc:meta])* $field:ident: $ty:ty = $default:expr),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Deserialize, Clone, Debug)]
        #[serde(default, deny_unknown_fields)]
        pub struct $name { $($(#[$doc])* pub $field: $ty,)* }
        impl Default for $name {
            fn default() -> Self {
                Self { $($field: $default,)* }
            }
        }
    };
}

section!(Transition {
    kind: String = "random".into(),
    duration_ms: Option<u64> = None,
});

section!(Animation {
    /// 2.0 is twice as fast, 0.5 half as fast.
    speed: f32 = 1.0,
    enabled: bool = true,
});

section!(Ui {
    /// Default: monitor width / 1920.
    scale: Option<f32> = None,
    font: Option<String> = None,
    /// The toolbar grows with this.
    font_size: f32 = 12.0,
    online_search: bool = true,
    close_on_apply: bool = false,
});

section!(
    /// Colours are sampled from the reference recording.
    Theme {
        base: String = "#1a1a1a".into(),
        surface0: String = "#1f1f1f".into(),
        surface1: String = "#2c2c2c".into(),
        surface2: String = "#3d3d3d".into(),
        text: String = "#e6e6e6".into(),
        subtext: String = "#a6a6a6".into(),
        accent: String = "#c9c9c9".into(),
        crust: String = "#141414".into(),
        radius: f32 = 8.0,
        /// Toolbar tint; lower shows more of the blur behind it.
        opacity: f32 = 0.55,
        blur: bool = true,
        shadows: bool = true,
        /// Darkens the desktop behind the picker.
        dim: f32 = 0.15,
    }
);

section!(Layout {
    card_width: f32 = 400.0,
    card_height: f32 = 420.0,
    /// Horizontal slant per pixel of height; 0 gives upright cards.
    skew: f32 = -0.35,
});

section!(Thumbnails { quality: Quality = Quality::Balanced, cache_limit_mb: u64 = 256 });

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    /// Up to 320 px high, 16-bit.
    Low,
    /// Up to 480 px high, 16-bit dithered.
    Balanced,
    /// Native resolution, 32-bit.
    High,
}

section!(Performance {
    /// Thumbnail decoder threads.
    decode_threads: usize = 2,
});

fn list(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

section!(
    /// Each entry is `key` or `ctrl+shift+key`, using XKB key names.
    Keys {
        left: Vec<String> = list(&["Left", "h"]),
        right: Vec<String> = list(&["Right", "l"]),
        first: Vec<String> = list(&["Home"]),
        last: Vec<String> = list(&["End"]),
        apply: Vec<String> = list(&["Return", "space"]),
        close: Vec<String> = list(&["Escape", "q"]),
        favorite: Vec<String> = list(&["f"]),
        random: Vec<String> = list(&["r"]),
        search: Vec<String> = list(&["slash", "ctrl+f"]),
        next_filter: Vec<String> = list(&["Tab"]),
        previous_filter: Vec<String> = list(&["shift+Tab"]),
    }
);

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Meta {
    pub commands: Vec<String>,
    /// Overrides the detected colour group ("Red" .. "Monochrome").
    pub color: Option<String>,
    pub transition: Option<String>,
}

fn env_dir(var: &str, fallback: &str) -> PathBuf {
    match std::env::var_os(var) {
        Some(v) if !v.is_empty() => PathBuf::from(v),
        _ => home().join(fallback),
    }
}

pub fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| "/".into()))
}

pub fn expand(p: &str) -> PathBuf {
    if p == "~" {
        return home();
    }
    match p.strip_prefix("~/") {
        Some(rest) => home().join(rest),
        None => PathBuf::from(p),
    }
}

/// `config.toml`, or the older `config.json` if only that exists.
pub fn config_path() -> PathBuf {
    let dir = env_dir("XDG_CONFIG_HOME", ".config").join("wallpaper-switcher");
    let (toml, json) = (dir.join("config.toml"), dir.join("config.json"));
    if !toml.exists() && json.exists() { json } else { toml }
}
pub fn state_path() -> PathBuf {
    env_dir("XDG_STATE_HOME", ".local/state").join("wallpaper-switcher/state.json")
}
pub fn cache_dir() -> PathBuf {
    env_dir("XDG_CACHE_HOME", ".cache").join("wallpaper-switcher")
}

impl Config {
    pub fn parse(text: &str, json: bool) -> Result<Self, String> {
        if json {
            serde_json::from_str(text).map_err(|e| e.to_string())
        } else {
            toml::from_str(text).map_err(|e| e.to_string().trim_end().to_owned())
        }
    }

    /// Pulls out-of-range values back and says which.
    pub fn validate(&mut self) -> Vec<String> {
        if self.ui.font.as_deref().is_some_and(|s| s.trim().is_empty()) {
            self.ui.font = None;
        }
        if self.set_command.as_deref().is_some_and(|s| s.trim().is_empty()) {
            self.set_command = None;
        }
        let mut notes = Vec::new();
        let mut clamp = |name: &str, v: &mut f32, lo: f32, hi: f32| {
            let fixed = if v.is_finite() { v.clamp(lo, hi) } else { lo };
            if fixed != *v {
                notes.push(format!("{name} must be {lo}..{hi}"));
                *v = fixed;
            }
        };
        clamp("animation.speed", &mut self.animation.speed, 0.1, 10.0);
        clamp("ui.font_size", &mut self.ui.font_size, 8.0, 32.0);
        if let Some(s) = &mut self.ui.scale {
            clamp("ui.scale", s, 0.4, 3.0);
        }
        clamp("theme.opacity", &mut self.theme.opacity, 0.0, 1.0);
        clamp("theme.radius", &mut self.theme.radius, 0.0, 40.0);
        clamp("theme.dim", &mut self.theme.dim, 0.0, 0.9);
        clamp("layout.card_width", &mut self.layout.card_width, 160.0, 800.0);
        clamp("layout.card_height", &mut self.layout.card_height, 160.0, 800.0);
        clamp("layout.skew", &mut self.layout.skew, -0.6, 0.6);
        if !(16..=8192).contains(&self.thumbnails.cache_limit_mb) {
            notes.push("thumbnails.cache_limit_mb must be 16..8192".into());
            self.thumbnails.cache_limit_mb = self.thumbnails.cache_limit_mb.clamp(16, 8192);
        }
        if !(1..=8).contains(&self.performance.decode_threads) {
            notes.push("performance.decode_threads must be 1..8".into());
            self.performance.decode_threads = self.performance.decode_threads.clamp(1, 8);
        }
        notes
    }

    /// A broken config never stops the app: defaults are used and the error is shown.
    pub fn load() -> (Self, Option<String>) {
        let path = config_path();
        let failed = |e: String| (Self::default(), Some(format!("Config error: {e}")));
        match std::fs::read_to_string(&path) {
            Ok(t) => match Self::parse(&t, path.extension().is_some_and(|e| e == "json")) {
                Ok(mut c) => {
                    let notes = c.validate();
                    let warning =
                        (!notes.is_empty()).then(|| format!("Config: {}", notes.join(", ")));
                    (c, warning)
                }
                Err(e) => failed(e),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Self::default(), None),
            Err(e) => failed(e.to_string()),
        }
    }

    pub fn dirs(&self) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> =
            self.wallpaper_dir.iter().chain(&self.wallpaper_dirs).map(|d| expand(d)).collect();
        if dirs.is_empty() {
            dirs.push(env_dir("XDG_PICTURES_DIR", "Pictures").join("Wallpapers"));
        }
        dirs
    }

    pub fn download_dir(&self) -> PathBuf {
        self.dirs().swap_remove(0)
    }

    pub fn meta(&self, path: &Path) -> Option<&Meta> {
        self.wallpapers.get(path.file_name()?.to_str()?)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct State {
    /// Output name (or "*") to wallpaper path.
    pub current: HashMap<String, String>,
    pub history: Vec<String>,
    pub favorites: Vec<String>,
}

impl State {
    pub fn load() -> Self {
        std::fs::read(state_path())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        write_atomic(&state_path(), &serde_json::to_vec_pretty(self)?)
    }

    pub fn record(&mut self, output: &str, path: &str) {
        if output == "*" {
            self.current.clear();
        }
        self.current.insert(output.into(), path.into());
        self.history.retain(|h| h != path);
        self.history.insert(0, path.into());
        self.history.truncate(200);
    }

    pub fn current_for(&self, output: &str) -> Option<&String> {
        self.current.get(output).or_else(|| self.current.get("*"))
    }

    pub fn toggle_favorite(&mut self, path: &str) {
        match self.favorites.iter().position(|f| f == path) {
            Some(i) => {
                self.favorites.remove(i);
            }
            None => self.favorites.insert(0, path.into()),
        }
    }
}

pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_parses_cleanly() {
        let mut c = Config::parse(include_str!("../../examples/config.toml"), false).unwrap();
        assert!(c.validate().is_empty());
        assert_eq!(c.keys.left, ["Left", "h"]);
    }

    #[test]
    fn json_still_reads() {
        let c = Config::parse(r#"{"wallpaper_dir":"~/w","theme":{"radius":4}}"#, true).unwrap();
        assert_eq!(c.theme.radius, 4.0);
        assert_eq!(c.dirs().len(), 1);
    }

    #[test]
    fn rejects_typos_and_clamps() {
        assert!(Config::parse("[animaton]\nspeed = 2", false).is_err());
        let mut c = Config::parse("[animation]\nspeed = 100.0\n[ui]\nfont = \"  \"", false).unwrap();
        assert_eq!(c.validate().len(), 1);
        assert_eq!(c.animation.speed, 10.0);
        assert!(c.ui.font.is_none());
        assert_eq!(expand("~"), home());
    }
}
