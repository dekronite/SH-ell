//! Bar settings, read from ~/.config/sh-ell/bar.json.

use serde_json::Value;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq)]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

impl Edge {
    pub fn vertical(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    Floating,
    Attached,
    Concave,
}

/// A widget entry is either "clock" or { "type": "clock", ...options }.
#[derive(Clone)]
pub struct Widget {
    pub kind: String,
    options: Value,
}

impl Widget {
    pub fn text(&self, key: &str) -> Option<&str> {
        self.options.get(key)?.as_str().filter(|s| !s.is_empty())
    }

    pub fn number(&self, key: &str, fallback: f32) -> f32 {
        self.options.get(key).and_then(Value::as_f64).map_or(fallback, |v| v as f32)
    }

    pub fn command(&self) -> Option<Vec<String>> {
        let list = self.options.get("command")?.as_array()?;
        let out: Vec<String> = list.iter().filter_map(|v| v.as_str().map(String::from)).collect();
        (!out.is_empty()).then_some(out)
    }
}

pub struct Config {
    /// the parsed file, to tell real changes apart
    pub source: Value,
    pub edge: Edge,
    pub style: Style,
    pub length: f32,
    pub thickness: f32,
    pub edge_margin: f32,
    pub side_margin: f32,
    pub radius: f32,
    pub opacity: f32,
    pub blur: bool,
    pub shadow: f32,
    pub border: f32,
    pub spacing: f32,
    pub padding: f32,
    pub font_family: String,
    pub font_size: f32,
    pub start: Vec<Widget>,
    pub center: Vec<Widget>,
    pub end: Vec<Widget>,
}

impl Config {
    pub fn path() -> PathBuf {
        xdg("XDG_CONFIG_HOME", ".config").join("sh-ell/bar.json")
    }

    /// The defaults if there is no file; None if it cannot be used, so that the
    /// last good settings stay.
    pub fn load() -> Option<Config> {
        match std::fs::read_to_string(Self::path()) {
            Ok(text) => match serde_json::from_str::<Value>(&text) {
                Ok(v) if v.is_object() => Some(Self::from(&v)),
                _ => {
                    eprintln!("sh-ell: bar.json is not a JSON object, ignored");
                    None
                }
            },
            Err(_) => Some(Self::from(&Value::Null)),
        }
    }

    pub fn from(v: &Value) -> Config {
        let num = |pointer: &str, fallback: f64, min: f64, max: f64| {
            v.pointer(pointer).and_then(Value::as_f64).unwrap_or(fallback).clamp(min, max) as f32
        };
        let text = |key: &str| v.get(key).and_then(Value::as_str).unwrap_or("");
        let list = |key: &str, fallback: &[&str]| -> Vec<Widget> {
            let entries = v.get(key).and_then(Value::as_array).cloned().unwrap_or_else(|| {
                fallback.iter().map(|s| Value::from(*s)).collect()
            });
            entries
                .into_iter()
                .filter_map(|e| {
                    let kind = e.as_str().or_else(|| e.get("type")?.as_str())?.to_string();
                    Some(Widget { kind, options: e })
                })
                .collect()
        };
        let edge = match text("position") {
            "bottom" => Edge::Bottom,
            "left" => Edge::Left,
            "right" => Edge::Right,
            _ => Edge::Top,
        };
        let style = match text("style") {
            "attached" => Style::Attached,
            "concave" => Style::Concave,
            _ => Style::Floating,
        };
        let floating = style == Style::Floating;
        Config {
            source: v.clone(),
            edge,
            style,
            length: num("/length", 1.0, 0.2, 1.0),
            thickness: num("/thickness", 38.0, 24.0, 120.0).round(),
            edge_margin: if floating { num("/margin/edge", 6.0, 0.0, 200.0).round() } else { 0.0 },
            side_margin: if floating { num("/margin/side", 10.0, 0.0, 500.0).round() } else { 0.0 },
            radius: num("/radius", 12.0, 0.0, 60.0).round(),
            opacity: num("/opacity", 0.45, 0.0, 1.0),
            blur: v.get("blur").and_then(Value::as_bool).unwrap_or(true),
            shadow: num("/shadow", 0.0, 0.0, 40.0).round(),
            border: num("/border/width", 1.0, 0.0, 8.0).round(),
            spacing: num("/spacing", 14.0, 0.0, 80.0),
            padding: num("/padding", 12.0, 0.0, 80.0),
            font_family: v.pointer("/font/family").and_then(Value::as_str).unwrap_or("").into(),
            font_size: num("/font/size", 13.0, 8.0, 32.0),
            start: list("start", &["workspaces", "title"]),
            center: list("center", &["clock"]),
            end: list("end", &["media", "cpu", "ram", "gpu", "volume", "skyline", "settings", "launcher"]),
        }
    }

    pub fn widgets(&self) -> impl Iterator<Item = &Widget> {
        self.start.iter().chain(&self.center).chain(&self.end)
    }

    pub fn has(&self, kind: &str) -> bool {
        self.widgets().any(|w| w.kind == kind)
    }
}

pub fn xdg(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(fallback))
}
