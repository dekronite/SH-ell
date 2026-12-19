use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct ShEllConfig {
    pub general: GeneralConfig,
    pub theme: ThemeConfig,
    pub bar: BarConfig,
    pub dock: DockConfig,
    pub display: DisplayConfig,
    pub audio: AudioConfig,
    pub notifications: NotificationsConfig,
    pub idle: IdleConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct GeneralConfig {
    pub language: String,
    pub mute_sfx: bool,
    pub auto_update: bool,
    pub weather_interval: u32,
    pub weather_unit: String,
    pub touchpad_swipe: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct ThemeConfig {
    pub font_family: String,
    pub border_radius: f32,
    pub active_preset: String,
    pub matugen: bool,
    pub sync_wallpaper_switcher: bool,
    pub mode: String,
    pub scheme_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct BarConfig {
    pub position: String,
    pub width: u32,
    pub height: u32,
    pub opacity: u32,
    pub style: String,
    pub autohide: bool,
    pub autohide_timeout: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct DockConfig {
    pub enabled: bool,
    pub autohide: bool,
    pub icon_size: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplayConfig {
    pub night_light_enabled: bool,
    pub color_temperature: u32,
    pub extra_dim: u8,
    pub auto_schedule: bool,
    pub lockscreen_blur: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct AudioConfig {
    pub eq_enabled: bool,
    pub eq_preset: String,
    pub bands: [f32; 10],
    pub balance: f32,
    pub mono: bool,
    pub channel_swap: bool,
    pub dynamic_range_mode: String,
    pub dynamic_eq: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct NotificationsConfig {
    pub do_not_disturb: bool,
    pub position: String,
    pub timeout: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct IdleConfig {
    pub enabled: bool,
    pub dim_timeout: u32,
    pub lock_timeout: u32,
    pub dpms_timeout: u32,
}

impl Default for ShEllConfig {
    fn default() -> Self {
        Self {
            general: GeneralConfig {
                language: "en".into(),
                mute_sfx: false,
                auto_update: true,
                weather_interval: 30,
                weather_unit: "metric".into(),
                touchpad_swipe: true,
            },
            theme: ThemeConfig {
                font_family: "Adwaita Mono".into(),
                border_radius: 10.0,
                active_preset: "Mojave Night".into(),
                matugen: false,
                sync_wallpaper_switcher: false,
                mode: "dark".into(),
                scheme_type: "scheme-tonal-spot".into(),
            },
            bar: BarConfig {
                position: "top".into(),
                width: 100,
                height: 40,
                opacity: 100,
                style: "fill".into(),
                autohide: false,
                autohide_timeout: 1000,
            },
            dock: DockConfig { enabled: true, autohide: false, icon_size: 42 },
            display: DisplayConfig {
                night_light_enabled: false,
                color_temperature: 4500,
                extra_dim: 0,
                auto_schedule: true,
                lockscreen_blur: 45.0,
            },
            audio: AudioConfig {
                eq_enabled: false,
                eq_preset: "Flat".into(),
                bands: [0.0; 10],
                balance: 0.0,
                mono: false,
                channel_swap: false,
                dynamic_range_mode: "normal".into(),
                dynamic_eq: false,
            },
            notifications: NotificationsConfig {
                do_not_disturb: false,
                position: "top-right".into(),
                timeout: 5000,
            },
            idle: IdleConfig { enabled: true, dim_timeout: 150, lock_timeout: 300, dpms_timeout: 450 },
        }
    }
}
impl Default for GeneralConfig { fn default() -> Self { ShEllConfig::default().general } }
impl Default for ThemeConfig { fn default() -> Self { ShEllConfig::default().theme } }
impl Default for BarConfig { fn default() -> Self { ShEllConfig::default().bar } }
impl Default for DockConfig { fn default() -> Self { ShEllConfig::default().dock } }
impl Default for DisplayConfig { fn default() -> Self { ShEllConfig::default().display } }
impl Default for AudioConfig { fn default() -> Self { ShEllConfig::default().audio } }
impl Default for NotificationsConfig { fn default() -> Self { ShEllConfig::default().notifications } }
impl Default for IdleConfig { fn default() -> Self { ShEllConfig::default().idle } }

pub fn config_path() -> PathBuf {
    if let Ok(c) = std::env::var("SH_ELL_CONFIG") {
        return PathBuf::from(c);
    }
    dirs::config_dir().unwrap_or_else(|| PathBuf::from("/tmp")).join("sh-ell").join("settings.json")
}

pub fn load_config() -> ShEllConfig {
    let path = config_path();
    fs::read_to_string(&path)
        .ok()
        .and_then(|r| serde_json::from_str(&r).ok())
        .unwrap_or_default()
}

pub fn save_config_atomic(cfg: &ShEllConfig) -> std::io::Result<()> {
    let path = config_path();
    if let Some(p) = path.parent() {
        fs::create_dir_all(p)?;
    }
    let tmp = path.with_extension(format!("json.tmp.{}", std::process::id()));
    fs::write(&tmp, serde_json::to_string_pretty(cfg)?)?;
    fs::rename(tmp, path)
}

pub fn spawn_config_watcher() -> Option<(RecommendedWatcher, mpsc::Receiver<()>)> {
    let dir = config_path().parent()?.to_path_buf();
    let _ = fs::create_dir_all(&dir);
    let (tx, rx) = mpsc::channel();
    let mut w = notify::recommended_watcher(move |res: notify::Result<Event>| {
        if let Ok(e) = res {
            if e.kind.is_modify() || e.kind.is_create() {
                let _ = tx.send(());
            }
        }
    })
    .ok()?;
    w.watch(&dir, RecursiveMode::NonRecursive).ok()?;
    Some((w, rx))
}
