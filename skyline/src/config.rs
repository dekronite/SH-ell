use serde::Deserialize;
use std::{fs, path::PathBuf};

pub const APP: &str = "skyline";
const DEFAULT: &str = include_str!("../default_config.toml");

#[derive(Deserialize, Clone, Default)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub appearance: Appearance,
    pub calendar: Calendar,
    pub weather: Weather,
    pub keybinds: Keybinds,
}

#[derive(Deserialize, Clone)]
#[serde(default)]
pub struct General {
    pub monitor: i32,
    pub layer: String,
    pub anchor: String,
    pub margin_top: i32,
    pub margin_right: i32,
    pub margin_bottom: i32,
    pub margin_left: i32,
    pub namespace: String,
    pub time_format: String,
    pub units: String,
}
impl Default for General {
    fn default() -> Self {
        Self {
            monitor: -1,
            layer: "bottom".into(),
            anchor: "center".into(),
            margin_top: 0,
            margin_right: 0,
            margin_bottom: 0,
            margin_left: 0,
            namespace: "skyline".into(),
            time_format: "24h".into(),
            units: "metric".into(),
        }
    }
}

#[derive(Deserialize, Clone)]
#[serde(default)]
pub struct Appearance {
    pub font_family: String,
    pub font_size: u32,
    pub base_color: String,
    pub opacity: f64,
    pub panel_opacity: f64,
    pub accent: String,
    pub text: String,
    pub muted: String,
    pub border_radius: u32,
    pub panel_radius: u32,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            font_family: "JetBrains Mono".into(),
            font_size: 13,
            base_color: "#1e1a29".into(),
            opacity: 0.80,
            panel_opacity: 0.30,
            accent: "#e8e6ee".into(),
            text: "#f4f1fa".into(),
            muted: "#8d86a0".into(),
            border_radius: 22,
            panel_radius: 16,
        }
    }
}

#[derive(Deserialize, Clone)]
#[serde(default)]
pub struct Calendar {
    pub week_starts_monday: bool,
    pub show_overflow_days: bool,
}
impl Default for Calendar {
    fn default() -> Self {
        Self { week_starts_monday: true, show_overflow_days: true }
    }
}

#[derive(Deserialize, Clone)]
#[serde(default)]
pub struct Weather {
    pub location: String,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub refresh_minutes: u64,
    pub step_hours: u32,
}
impl Default for Weather {
    fn default() -> Self {
        Self {
            location: String::new(),
            latitude: None,
            longitude: None,
            refresh_minutes: 20,
            step_hours: 3,
        }
    }
}

#[derive(Deserialize, Clone)]
#[serde(default)]
pub struct Keybinds {
    pub close: String,
    pub prev_month: String,
    pub next_month: String,
    pub prev_day: String,
    pub next_day: String,
}
impl Default for Keybinds {
    fn default() -> Self {
        Self {
            close: "Escape".into(),
            prev_month: "Left".into(),
            next_month: "Right".into(),
            prev_day: "Up".into(),
            next_day: "Down".into(),
        }
    }
}

impl Config {
    pub fn path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(APP)
            .join("config.toml")
    }

    /// Loads the config, writing the documented default file on first run.
    pub fn load() -> Config {
        let p = Self::path();
        if !p.exists() {
            if let Some(dir) = p.parent() {
                let _ = fs::create_dir_all(dir);
            }
            let _ = fs::write(&p, DEFAULT);
        }
        match fs::read_to_string(&p) {
            Ok(s) => toml::from_str::<Config>(&s).unwrap_or_else(|e| {
                eprintln!("config error: {e}; using defaults");
                Config::default()
            }),
            Err(_) => Config::default(),
        }
    }

    pub fn imperial(&self) -> bool {
        self.general.units.eq_ignore_ascii_case("imperial")
    }

    pub fn h12(&self) -> bool {
        self.general.time_format.eq_ignore_ascii_case("12h")
    }
}

pub fn cache_path() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP)
        .join("weather.json")
}

pub fn rgb255(hex: &str) -> (u8, u8, u8) {
    let h = hex.trim().trim_start_matches('#');
    let p = |i: usize| {
        h.get(i..i + 2)
            .and_then(|s| u8::from_str_radix(s, 16).ok())
            .unwrap_or(255)
    };
    (p(0), p(2), p(4))
}

pub fn rgb(hex: &str) -> (f64, f64, f64) {
    let (r, g, b) = rgb255(hex);
    (r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0)
}
