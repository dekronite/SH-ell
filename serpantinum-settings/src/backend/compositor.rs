use serde_json::Value;
use std::collections::BTreeSet;
use std::env;
use std::process::Stdio;
use tokio::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompositorKind {
    Niri,
    Hyprland,
    Sway,
    Mango,
    Umbriel,
    Unknown,
}

impl CompositorKind {
    pub fn detect() -> Self {
        let desktop = env::var("XDG_CURRENT_DESKTOP")
            .unwrap_or_default()
            .to_lowercase();
        if env::var_os("NIRI_SOCKET").is_some_and(|v| !v.is_empty()) || desktop.contains("niri") {
            Self::Niri
        } else if env::var_os("MANGO_INSTANCE_SIGNATURE").is_some_and(|v| !v.is_empty())
            || desktop.contains("mango")
        {
            Self::Mango
        } else if env::var_os("UMBRIEL_SOCKET").is_some_and(|v| !v.is_empty())
            || desktop.contains("umbriel")
        {
            Self::Umbriel
        } else if env::var_os("SWAYSOCK").is_some_and(|v| !v.is_empty()) || desktop.contains("sway")
        {
            Self::Sway
        } else if env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some_and(|v| !v.is_empty())
            || desktop.contains("hyprland")
        {
            Self::Hyprland
        } else {
            Self::Unknown
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Niri => "niri",
            Self::Hyprland => "hyprland",
            Self::Sway => "sway",
            Self::Mango => "mango",
            Self::Umbriel => "umbriel",
            Self::Unknown => "unknown",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Niri => "Niri",
            Self::Hyprland => "Hyprland",
            Self::Sway => "Sway",
            Self::Mango => "Mango",
            Self::Umbriel => "Umbriel",
            Self::Unknown => "Wayland",
        }
    }

    pub fn default_dpms_resume_cmd(&self) -> &'static str {
        match self {
            Self::Niri => "niri msg action power-on-monitors",
            Self::Sway => "swaymsg \"output * power on\"",
            Self::Umbriel => "umbriel msg dpms-on",
            Self::Hyprland => "hyprctl dispatch dpms on",
            Self::Mango => "mmsg dispatch wakeup_monitor",
            Self::Unknown => "",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorInfo {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub framerate: u32,
    pub scale: f64,
    pub active: bool,
}

impl MonitorInfo {
    pub fn dimensions(&self) -> String {
        format!("{}x{}", self.width, self.height)
    }
}

pub async fn query_monitors(kind: &CompositorKind) -> Vec<MonitorInfo> {
    let cmd = match kind {
        CompositorKind::Niri => "niri msg -j outputs 2>/dev/null",
        CompositorKind::Sway => "swaymsg -t get_outputs -r 2>/dev/null",
        CompositorKind::Mango => "mmsg get all-monitors 2>/dev/null",
        CompositorKind::Umbriel => "umbriel outputs --json 2>/dev/null",
        CompositorKind::Hyprland => "hyprctl monitors all -j 2>/dev/null || hyprctl monitors -j 2>/dev/null",
        CompositorKind::Unknown => return Vec::new(),
    };

    let Ok(out) = Command::new("bash")
        .args(["-c", cmd])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await
    else {
        return Vec::new();
    };

    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let Ok(val) = serde_json::from_str::<Value>(text.trim()) else {
        return Vec::new();
    };
    parse_monitors_json(kind, &val)
}

pub fn parse_monitors_json(kind: &CompositorKind, data: &Value) -> Vec<MonitorInfo> {
    let mut out = Vec::new();
    match kind {
        CompositorKind::Niri => {
            if let Some(obj) = data.as_object() {
                for (name, item) in obj {
                    let modes = item.get("modes").and_then(|v| v.as_array());
                    let mode_idx = item
                        .get("current_mode")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0) as usize;
                    let mode = modes.and_then(|m| m.get(mode_idx).or_else(|| m.first()));
                    let width = mode
                        .and_then(|m| m.get("width"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(1920) as u32;
                    let height = mode
                        .and_then(|m| m.get("height"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(1080) as u32;
                    let rr = mode
                        .and_then(|m| m.get("refresh_rate"))
                        .and_then(|v| v.as_f64())
                        .map(|r| (r / 1000.0).round() as u32)
                        .unwrap_or(60);
                    let scale = item
                        .get("logical")
                        .and_then(|l| l.get("scale"))
                        .or_else(|| item.get("scale"))
                        .and_then(|v| v.as_f64())
                        .unwrap_or(1.0);
                    let active = item.get("active").and_then(|v| v.as_bool()).unwrap_or(true)
                        && !(modes.is_some_and(|m| !m.is_empty())
                            && item.get("current_mode").is_none_or(|v| v.is_null()));
                    out.push(MonitorInfo {
                        name: name.clone(),
                        width,
                        height,
                        framerate: rr,
                        scale,
                        active,
                    });
                }
            }
        }
        CompositorKind::Hyprland => {
            if let Some(arr) = data.as_array() {
                for item in arr {
                    let name = item
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    if name.is_empty() {
                        continue;
                    }
                    let width = item.get("width").and_then(|v| v.as_u64()).unwrap_or(1920) as u32;
                    let height = item.get("height").and_then(|v| v.as_u64()).unwrap_or(1080) as u32;
                    let rr = item
                        .get("refreshRate")
                        .and_then(|v| v.as_f64())
                        .map(|r| r.round() as u32)
                        .unwrap_or(60);
                    let scale = item.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0);
                    let active = !item
                        .get("disabled")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    out.push(MonitorInfo {
                        name,
                        width,
                        height,
                        framerate: rr,
                        scale,
                        active,
                    });
                }
            }
        }
        CompositorKind::Sway => {
            if let Some(arr) = data.as_array() {
                for item in arr {
                    let name = item
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    if name.is_empty() {
                        continue;
                    }
                    let cm = item.get("current_mode");
                    let width = cm
                        .and_then(|m| m.get("width"))
                        .or_else(|| item.get("rect").and_then(|r| r.get("width")))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(1920) as u32;
                    let height = cm
                        .and_then(|m| m.get("height"))
                        .or_else(|| item.get("rect").and_then(|r| r.get("height")))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(1080) as u32;
                    let rr = cm
                        .and_then(|m| m.get("refresh"))
                        .and_then(|v| v.as_f64())
                        .map(|r| (r / 1000.0).round() as u32)
                        .unwrap_or(60);
                    let scale = item.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0);
                    let active = item.get("active").and_then(|v| v.as_bool()).unwrap_or(true);
                    out.push(MonitorInfo {
                        name,
                        width,
                        height,
                        framerate: rr,
                        scale,
                        active,
                    });
                }
            }
        }
        CompositorKind::Mango => {
            let arr = data
                .get("monitors")
                .and_then(|v| v.as_array())
                .or_else(|| data.as_array());
            if let Some(arr) = arr {
                for item in arr {
                    let name = item
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    if name.is_empty() {
                        continue;
                    }
                    let width = item.get("width").and_then(|v| v.as_u64()).unwrap_or(1920) as u32;
                    let height = item.get("height").and_then(|v| v.as_u64()).unwrap_or(1080) as u32;
                    let scale = item.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0);
                    let active = item.get("active").and_then(|v| v.as_bool()).unwrap_or(true);
                    out.push(MonitorInfo {
                        name,
                        width,
                        height,
                        framerate: 60,
                        scale,
                        active,
                    });
                }
            }
        }
        CompositorKind::Umbriel => {
            if let Some(arr) = data.as_array() {
                for item in arr {
                    let name = item
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    if name.is_empty() {
                        continue;
                    }
                    let modes = item.get("modes").and_then(|v| v.as_array());
                    let cm = modes.and_then(|m| {
                        m.iter()
                            .find(|x| x.get("current").and_then(|c| c.as_bool()) == Some(true))
                            .or_else(|| m.first())
                    });
                    let width = cm
                        .and_then(|m| m.get("width"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(1920) as u32;
                    let height = cm
                        .and_then(|m| m.get("height"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(1080) as u32;
                    let rr = cm
                        .and_then(|m| m.get("refresh_mhz"))
                        .and_then(|v| v.as_f64())
                        .map(|r| (r / 1000.0).round() as u32)
                        .unwrap_or(60);
                    let scale = item.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0);
                    let active = item
                        .get("enabled")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(true);
                    out.push(MonitorInfo {
                        name,
                        width,
                        height,
                        framerate: rr,
                        scale,
                        active,
                    });
                }
            }
        }
        CompositorKind::Unknown => {}
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub async fn apply_monitor_power(kind: &CompositorKind, mon: &MonitorInfo, enabled: bool) {
    let name = &mon.name;
    let mode = format!("{}@{}Hz", mon.dimensions(), mon.framerate);
    let sc = mon.scale;
    let cmd = match kind {
        CompositorKind::Niri => {
            format!(
                "niri msg output {} {}",
                shell_quote(name),
                if enabled { "on" } else { "off" }
            )
        }
        CompositorKind::Sway => {
            format!(
                "swaymsg output {} {}",
                shell_quote(name),
                if enabled { "enable" } else { "disable" }
            )
        }
        CompositorKind::Mango => {
            format!(
                "mmsg dispatch {}",
                shell_quote(&format!(
                    "{},{name}",
                    if enabled { "wakeup_monitor" } else { "sleep_monitor" }
                ))
            )
        }
        CompositorKind::Umbriel => {
            let act = if enabled {
                "output-enable"
            } else {
                "output-disable"
            };
            format!(
                "umbriel msg {act} {} 2>/dev/null || umbriel msg {}",
                shell_quote(name),
                shell_quote(&format!("{act}:{name}"))
            )
        }
        CompositorKind::Hyprland => {
            if enabled {
                let spec = format!("{name},{mode},auto,{sc}");
                format!(
                    "hyprctl keyword monitor {}",
                    shell_quote(&spec)
                )
            } else {
                format!("hyprctl keyword monitor {}", shell_quote(&format!("{name},disable")))
            }
        }
        CompositorKind::Unknown => return,
    };

    let _ = Command::new("bash")
        .args(["-c", &cmd])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await;
}

pub async fn apply_monitor_scale(kind: &CompositorKind, mon: &MonitorInfo, scale: f64) {
    let name = &mon.name;
    let sc = format_scale(scale);
    let mode = format!("{}@{}", mon.dimensions(), mon.framerate);
    let cmd = match kind {
        CompositorKind::Niri => {
            format!("niri msg output {} scale {}", shell_quote(name), shell_quote(&sc))
        }
        CompositorKind::Sway => {
            format!("swaymsg output {} scale {}", shell_quote(name), shell_quote(&sc))
        }
        CompositorKind::Umbriel => {
            format!(
                "umbriel config set {} {}",
                shell_quote(&format!("output.\"{name}\".scale")),
                shell_quote(&sc)
            )
        }
        CompositorKind::Hyprland => {
            let lua = format!(
                "hl.monitor({{ output = \"{}\", mode = \"{}\", position = \"auto\", scale = {sc} }})",
                name.replace('"', "\\\""),
                mode.replace('"', "\\\""),
            );
            format!(
                "hyprctl eval {} 2>/dev/null || hyprctl keyword monitor {}",
                shell_quote(&lua),
                shell_quote(&format!("{name},{mode},auto,{sc}"))
            )
        }
        CompositorKind::Mango | CompositorKind::Unknown => return,
    };

    let _ = Command::new("bash")
        .args(["-c", &cmd])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await;
}

/// Port of DisplayMainState.qml's validScalesForResolution().
pub fn valid_scales_for_resolution(width: u32, height: u32) -> Vec<f64> {
    if width == 0 || height == 0 {
        return vec![1.0];
    }
    const COMMON: [f64; 24] = [
        0.5, 0.6, 0.667, 0.75, 0.8, 0.9, 1.0, 1.1, 1.2, 1.25, 1.333, 1.4, 1.5, 1.6, 1.667, 1.75,
        1.8, 1.9, 2.0, 2.25, 2.5, 2.667, 2.75, 3.0,
    ];
    let mut seen: BTreeSet<i64> = BTreeSet::new();
    let mut out = Vec::new();

    let mut try_add = |s: f64| {
        let s_round = (s * 1000.0).round() / 1000.0;
        let key = (s_round * 1000.0).round() as i64;
        if seen.contains(&key) {
            return;
        }
        let lw = width as f64 / s_round;
        let lh = height as f64 / s_round;
        if (lw - lw.round()).abs() < 0.001 && (lh - lh.round()).abs() < 0.001 {
            seen.insert(key);
            out.push(s_round);
        }
    };

    for step in 10..=60 {
        try_add(step as f64 * 0.05);
    }
    for s in COMMON {
        try_add(s);
    }
    out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    if out.is_empty() {
        vec![1.0]
    } else {
        out
    }
}

pub fn format_scale(s: f64) -> String {
    let txt = format!("{s:.3}");
    let trimmed = txt.trim_end_matches('0').trim_end_matches('.');
    if trimmed.contains('.') {
        trimmed.to_string()
    } else {
        format!("{trimmed}.0")
    }
}

fn shell_quote(val: &str) -> String {
    format!("'{}'", val.replace('\'', "'\\''"))
}
