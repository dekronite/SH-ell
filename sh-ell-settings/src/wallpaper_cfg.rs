use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

pub const TRANSITION_KINDS: &[&str] = &[
    "random", "none", "fade", "wipe", "circle", "swipe", "paint", "wave", "blinds", "clock",
    "hex", "ink",
];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum WallpaperQuality {
    Low,
    Balanced,
    High,
}

impl WallpaperQuality {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Balanced => "balanced",
            Self::High => "high",
        }
    }
    pub fn from_str(s: &str) -> Self {
        match s {
            "low" => Self::Low,
            "high" => Self::High,
            _ => Self::Balanced,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WallpaperSwitcherConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wallpaper_dir: Option<String>,
    pub wallpaper_dirs: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub set_command: Option<String>,
    pub on_change: Vec<String>,
    pub transition: WallpaperTransition,
    pub animation: WallpaperAnimation,
    pub ui: WallpaperUi,
    pub theme: WallpaperTheme,
    pub layout: WallpaperLayout,
    pub thumbnails: WallpaperThumbnails,
    pub performance: WallpaperPerformance,
    pub keys: WallpaperKeys,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub wallpapers: BTreeMap<String, WallpaperMeta>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WallpaperTransition {
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WallpaperAnimation {
    pub speed: f32,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WallpaperUi {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    pub font_size: f32,
    pub online_search: bool,
    pub close_on_apply: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WallpaperTheme {
    pub base: String,
    pub surface0: String,
    pub surface1: String,
    pub surface2: String,
    pub text: String,
    pub subtext: String,
    pub accent: String,
    pub crust: String,
    pub radius: f32,
    pub opacity: f32,
    pub blur: bool,
    pub shadows: bool,
    pub dim: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WallpaperLayout {
    pub card_width: f32,
    pub card_height: f32,
    pub skew: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WallpaperThumbnails {
    pub quality: WallpaperQuality,
    pub cache_limit_mb: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WallpaperPerformance {
    pub decode_threads: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WallpaperKeys {
    pub left: Vec<String>,
    pub right: Vec<String>,
    pub first: Vec<String>,
    pub last: Vec<String>,
    pub apply: Vec<String>,
    pub close: Vec<String>,
    pub favorite: Vec<String>,
    pub random: Vec<String>,
    pub search: Vec<String>,
    pub next_filter: Vec<String>,
    pub previous_filter: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct WallpaperMeta {
    pub commands: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transition: Option<String>,
}

impl Default for WallpaperSwitcherConfig {
    fn default() -> Self {
        Self {
            wallpaper_dir: None,
            wallpaper_dirs: vec!["~/Pictures/Wallpapers".into()],
            set_command: None,
            on_change: Vec::new(),
            transition: WallpaperTransition::default(),
            animation: WallpaperAnimation::default(),
            ui: WallpaperUi::default(),
            theme: WallpaperTheme::default(),
            layout: WallpaperLayout::default(),
            thumbnails: WallpaperThumbnails::default(),
            performance: WallpaperPerformance::default(),
            keys: WallpaperKeys::default(),
            wallpapers: BTreeMap::new(),
        }
    }
}

impl Default for WallpaperTransition {
    fn default() -> Self {
        Self { kind: "random".into(), duration_ms: None }
    }
}

impl Default for WallpaperAnimation {
    fn default() -> Self {
        Self { speed: 1.0, enabled: true }
    }
}

impl Default for WallpaperUi {
    fn default() -> Self {
        Self { scale: None, font: None, font_size: 12.0, online_search: true, close_on_apply: false }
    }
}

impl Default for WallpaperTheme {
    fn default() -> Self {
        Self {
            base: "#1a1a1a".into(),
            surface0: "#1f1f1f".into(),
            surface1: "#2c2c2c".into(),
            surface2: "#3d3d3d".into(),
            text: "#e6e6e6".into(),
            subtext: "#a6a6a6".into(),
            accent: "#c9c9c9".into(),
            crust: "#141414".into(),
            radius: 8.0,
            opacity: 0.55,
            blur: true,
            shadows: true,
            dim: 0.15,
        }
    }
}

impl Default for WallpaperLayout {
    fn default() -> Self {
        Self { card_width: 400.0, card_height: 420.0, skew: -0.35 }
    }
}

impl Default for WallpaperThumbnails {
    fn default() -> Self {
        Self { quality: WallpaperQuality::Balanced, cache_limit_mb: 256 }
    }
}

impl Default for WallpaperPerformance {
    fn default() -> Self {
        Self { decode_threads: 2 }
    }
}

fn sv(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

impl Default for WallpaperKeys {
    fn default() -> Self {
        Self {
            left: sv(&["Left", "h"]),
            right: sv(&["Right", "l"]),
            first: sv(&["Home"]),
            last: sv(&["End"]),
            apply: sv(&["Return", "space"]),
            close: sv(&["Escape", "q"]),
            favorite: sv(&["f"]),
            random: sv(&["r"]),
            search: sv(&["slash", "ctrl+f"]),
            next_filter: sv(&["Tab"]),
            previous_filter: sv(&["shift+Tab"]),
        }
    }
}

pub fn config_dir() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from("/tmp")).join("wallpaper-switcher")
}

pub fn toml_config_path() -> PathBuf {
    config_dir().join("config.toml")
}

pub fn json_config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn state_path() -> PathBuf {
    dirs::state_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join(".local/state")))
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("wallpaper-switcher/state.json")
}

pub fn cache_dir() -> PathBuf {
    dirs::cache_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join(".cache")))
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("wallpaper-switcher")
}

pub fn expand_path(p: &str) -> PathBuf {
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
    if p == "~" {
        return home;
    }
    match p.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(p),
    }
}

impl WallpaperSwitcherConfig {
    pub fn normalize(&mut self) {
        if let Some(single) = self.wallpaper_dir.take() {
            let trimmed = single.trim();
            if !trimmed.is_empty() && !self.wallpaper_dirs.iter().any(|d| d == trimmed) {
                self.wallpaper_dirs.insert(0, trimmed.to_string());
            }
        }
        self.wallpaper_dirs.retain(|d| !d.trim().is_empty());
        if self.wallpaper_dirs.is_empty() {
            self.wallpaper_dirs.push("~/Pictures/Wallpapers".into());
        }
        if self.set_command.as_deref().is_some_and(|s| s.trim().is_empty()) {
            self.set_command = None;
        }
        if self.ui.font.as_deref().is_some_and(|s| s.trim().is_empty()) {
            self.ui.font = None;
        }
        self.animation.speed = self.animation.speed.clamp(0.1, 10.0);
        self.ui.font_size = self.ui.font_size.clamp(8.0, 32.0);
        if let Some(s) = &mut self.ui.scale {
            *s = s.clamp(0.4, 3.0);
        }
        self.theme.opacity = self.theme.opacity.clamp(0.0, 1.0);
        self.theme.radius = self.theme.radius.clamp(0.0, 40.0);
        self.theme.dim = self.theme.dim.clamp(0.0, 0.9);
        self.layout.card_width = self.layout.card_width.clamp(160.0, 800.0);
        self.layout.card_height = self.layout.card_height.clamp(160.0, 800.0);
        self.layout.skew = self.layout.skew.clamp(-0.6, 0.6);
        self.thumbnails.cache_limit_mb = self.thumbnails.cache_limit_mb.clamp(16, 8192);
        self.performance.decode_threads = self.performance.decode_threads.clamp(1, 8);
    }

    pub fn load() -> Self {
        let toml_path = toml_config_path();
        let json_path = json_config_path();
        let mut cfg = if toml_path.exists() {
            fs::read_to_string(&toml_path)
                .ok()
                .and_then(|s| toml::from_str::<Self>(&s).ok())
                .unwrap_or_default()
        } else if json_path.exists() {
            fs::read_to_string(&json_path)
                .ok()
                .and_then(|s| serde_json::from_str::<Self>(&s).ok())
                .unwrap_or_default()
        } else {
            Self::default()
        };
        cfg.normalize();
        cfg
    }

    pub fn save(&self) -> Result<(), String> {
        let mut clean = self.clone();
        clean.normalize();
        let path = toml_config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let body = toml::to_string_pretty(&clean).map_err(|e| e.to_string())?;
        let tmp = path.with_extension(format!("toml.tmp.{}", std::process::id()));
        fs::write(&tmp, body).map_err(|e| e.to_string())?;
        fs::rename(tmp, path).map_err(|e| e.to_string())
    }

    pub fn resolved_dirs(&self) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = self
            .wallpaper_dirs
            .iter()
            .filter(|d| !d.trim().is_empty())
            .map(|d| expand_path(d.trim()))
            .collect();
        if out.is_empty() {
            out.push(
                dirs::picture_dir()
                    .or_else(|| dirs::home_dir().map(|h| h.join("Pictures")))
                    .unwrap_or_else(|| PathBuf::from("/tmp"))
                    .join("Wallpapers"),
            );
        }
        out
    }

    pub fn list_wallpapers(&self) -> Vec<WallpaperEntry> {
        let mut seen = HashSet::new();
        let mut items = Vec::new();
        for dir in self.resolved_dirs() {
            let Ok(rd) = fs::read_dir(&dir) else { continue };
            let mut batch = Vec::new();
            for e in rd.flatten() {
                let p = e.path();
                let Ok(md) = fs::metadata(&p) else { continue };
                if !md.is_file() {
                    continue;
                }
                let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
                let video = matches!(ext.as_str(), "mp4" | "mkv" | "mov" | "webm");
                let image = matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp" | "bmp");
                if !video && !image {
                    continue;
                }
                let Some(name) = p.file_name().and_then(|s| s.to_str()).map(str::to_owned) else {
                    continue;
                };
                if seen.insert(name.clone()) {
                    batch.push(WallpaperEntry { path: p, name, video });
                }
            }
            batch.sort_by(|a, b| a.name.cmp(&b.name));
            items.extend(batch);
        }
        items
    }
}

#[derive(Debug, Clone)]
pub struct WallpaperEntry {
    pub path: PathBuf,
    pub name: String,
    pub video: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct WallpaperSwitcherState {
    pub current: HashMap<String, String>,
    pub history: Vec<String>,
    pub favorites: Vec<String>,
}

impl WallpaperSwitcherState {
    pub fn load() -> Self {
        fs::read(state_path())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = state_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let data = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        let tmp = path.with_extension(format!("json.tmp.{}", std::process::id()));
        fs::write(&tmp, data).map_err(|e| e.to_string())?;
        fs::rename(tmp, path).map_err(|e| e.to_string())
    }

    pub fn active_path(&self) -> String {
        self.current
            .get("*")
            .or_else(|| self.current.values().next())
            .cloned()
            .unwrap_or_default()
    }

    pub fn is_favorite(&self, path: &Path) -> bool {
        let s = path.to_string_lossy();
        self.favorites.iter().any(|f| f == s.as_ref())
    }

    pub fn toggle_favorite(&mut self, path: &Path) {
        let s = path.to_string_lossy().to_string();
        match self.favorites.iter().position(|f| f == &s) {
            Some(i) => {
                self.favorites.remove(i);
            }
            None => self.favorites.insert(0, s),
        }
    }
}

pub fn clear_thumbnail_cache() -> Result<(usize, u64), String> {
    let dir = cache_dir().join("thumbs");
    if !dir.exists() {
        return Ok((0, 0));
    }
    let mut count = 0usize;
    let mut bytes = 0u64;
    for entry in fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten() {
        let p = entry.path();
        if let Ok(md) = entry.metadata() {
            bytes += md.len();
        }
        if fs::remove_file(&p).is_ok() {
            count += 1;
        }
    }
    Ok((count, bytes))
}

pub fn spawn_wallpaper_watcher() -> Option<(Vec<RecommendedWatcher>, mpsc::Receiver<()>)> {
    let (tx, rx) = mpsc::channel();
    let mut watchers = Vec::new();
    for dir in [config_dir(), state_path().parent()?.to_path_buf()] {
        let _ = fs::create_dir_all(&dir);
        let txc = tx.clone();
        if let Ok(mut w) = notify::recommended_watcher(move |res: notify::Result<Event>| {
            if let Ok(e) = res {
                if e.kind.is_modify() || e.kind.is_create() {
                    let _ = txc.send(());
                }
            }
        }) {
            if w.watch(&dir, RecursiveMode::NonRecursive).is_ok() {
                watchers.push(w);
            }
        }
    }
    (!watchers.is_empty()).then_some((watchers, rx))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_toml_and_normalize() {
        let mut cfg = WallpaperSwitcherConfig::default();
        cfg.wallpaper_dir = Some("~/Wallpapers".into());
        cfg.wallpaper_dirs = vec!["~/Pictures/Wallpapers".into(), "".into()];
        cfg.ui.font = Some("   ".into());
        cfg.set_command = Some("".into());
        cfg.animation.speed = 99.0;
        cfg.layout.skew = -5.0;
        cfg.normalize();

        assert!(cfg.wallpaper_dir.is_none());
        assert_eq!(cfg.wallpaper_dirs, vec!["~/Wallpapers", "~/Pictures/Wallpapers"]);
        assert!(cfg.ui.font.is_none());
        assert!(cfg.set_command.is_none());
        assert_eq!(cfg.animation.speed, 10.0);
        assert_eq!(cfg.layout.skew, -0.6);

        let serialized = toml::to_string_pretty(&cfg).unwrap();
        let parsed: WallpaperSwitcherConfig = toml::from_str(&serialized).unwrap();
        assert_eq!(cfg, parsed);
    }

    #[test]
    fn bundled_themes_load() {
        let presets = crate::theme::load_theme_presets();
        assert!(presets.len() >= 10, "expected bundled themes to load, got {}", presets.len());
    }
}
