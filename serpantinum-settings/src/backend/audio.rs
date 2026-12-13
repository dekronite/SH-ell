use crate::config::schema::AudioEqState;
use crate::config::{SerpantinumPaths, write_atomic};
use std::process::Stdio;
use tokio::process::Command;

pub const EQ_BAND_LABELS: [&str; 10] = [
    "31", "63", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
];

pub const EQ_PRESET_NAMES: [&str; 8] = [
    "Flat", "Bass", "Treble", "Vocal", "Pop", "Rock", "Jazz", "Classic",
];

#[derive(Debug, Clone, Default)]
pub struct AudioProcessorStatus {
    pub installed: bool,
    pub running: bool,
    pub default_sink_name: String,
    pub sink_volume_pct: Option<u32>,
    pub sink_muted: bool,
}

pub async fn probe_audio_status() -> AudioProcessorStatus {
    let installed = which_bin("serpantinum-audio").await;
    let running = if installed {
        Command::new("serpantinum-audio")
            .args(["ctl", "status"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .await
            .map(|s| s.success())
            .unwrap_or(false)
    } else {
        false
    };

    let mut default_sink_name = String::new();
    let mut sink_volume_pct = None;
    let mut sink_muted = false;

    if let Ok(out) = Command::new("wpctl")
        .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
        .output()
        .await
        && out.status.success()
    {
        let txt = String::from_utf8_lossy(&out.stdout);
        // Format: "Volume: 0.65 [MUTED]"
        if let Some(vol_str) = txt.split_whitespace().nth(1)
            && let Ok(v) = vol_str.parse::<f64>()
        {
            sink_volume_pct = Some((v * 100.0).round() as u32);
        }
        sink_muted = txt.contains("MUTED");
    }

    if let Ok(out) = Command::new("wpctl")
        .args(["inspect", "@DEFAULT_AUDIO_SINK@"])
        .output()
        .await
        && out.status.success()
    {
        let txt = String::from_utf8_lossy(&out.stdout);
        for line in txt.lines() {
            if let Some(rest) = line.trim().strip_prefix("node.description = ") {
                default_sink_name = rest.trim_matches('"').to_string();
                break;
            }
        }
    }

    AudioProcessorStatus {
        installed,
        running,
        default_sink_name,
        sink_volume_pct,
        sink_muted,
    }
}

pub async fn apply_eq_state(paths: &SerpantinumPaths, state: &AudioEqState) -> Result<String, String> {
    if let Ok(json) = serde_json::to_string(state) {
        let _ = write_atomic(&paths.eq_state_json, &json);
    }

    if !which_bin("serpantinum-audio").await {
        return Ok("Saved EQ state (serpantinum-audio binary not in PATH)".to_string());
    }

    let args = state.to_ctl_args();
    let ok = Command::new("serpantinum-audio")
        .arg("ctl")
        .args(&args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .map(|s| s.success())
        .unwrap_or(false);

    if ok {
        return Ok(format!(
            "Applied EQ ({}) to serpantinum-audio",
            state.preset
        ));
    }

    let started = Command::new("serpantinum-audio")
        .arg("start")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .map(|s| s.success())
        .unwrap_or(false);
    if !started {
        return Err("Failed to start serpantinum-audio".to_string());
    }

    let retry = Command::new("serpantinum-audio")
        .arg("ctl")
        .args(&args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .map(|s| s.success())
        .unwrap_or(false);
    if retry {
        Ok(format!(
            "Started serpantinum-audio & applied {}",
            state.preset
        ))
    } else {
        Err("serpantinum-audio ctl set failed".to_string())
    }
}

pub async fn set_system_volume_percent(pct: u32) {
    let clamped = pct.min(150);
    let _ = Command::new("wpctl")
        .args(["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{clamped}%")])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await;
}

pub async fn toggle_system_mute() {
    let _ = Command::new("wpctl")
        .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await;
}

pub async fn run_channel_test(paths: &SerpantinumPaths, start: bool) {
    if let Some(dir) = &paths.serpantinum_dir {
        let eq_sh = dir.join("quickshell/media/equalizer.sh");
        if eq_sh.exists() {
            let _ = Command::new("bash")
                .arg(eq_sh)
                .arg(if start { "test" } else { "stop_test" })
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
        }
    }
}

async fn which_bin(bin: &str) -> bool {
    Command::new("which")
        .arg(bin)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .map(|s| s.success())
        .unwrap_or(false)
}
