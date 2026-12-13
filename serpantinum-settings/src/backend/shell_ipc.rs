use crate::config::SerpantinumPaths;
use std::process::Stdio;
use tokio::process::Command;

/// Execute a Quickshell IPC call against the running Serpantinum shell (if active).
pub async fn call_shell_ipc(paths: &SerpantinumPaths, args: &[&str]) {
    let mut main_qml = None;
    if let Some(dir) = &paths.serpantinum_dir {
        let candidate = dir.join("quickshell/Shell.qml");
        if candidate.exists() {
            main_qml = Some(candidate);
        }
    }

    if let Some(qml) = main_qml {
        let mut cmd = Command::new("quickshell");
        cmd.arg("-p").arg(qml).arg("ipc").arg("call");
        cmd.args(args);
        cmd.stdout(Stdio::null()).stderr(Stdio::null());
        if cmd.status().await.is_ok() {
            return;
        }
    }

    let mut fallback = Command::new("serpantinum");
    fallback.arg("ipc").arg("call").args(args);
    fallback.stdout(Stdio::null()).stderr(Stdio::null());
    let _ = fallback.status().await;
}

pub async fn reload_theme_colors(paths: &SerpantinumPaths) {
    call_shell_ipc(paths, &["theme", "reloadColors"]).await;
}

pub async fn trigger_matugen_for_current_wallpaper(paths: &SerpantinumPaths, mode: &str) {
    if let Some(dir) = &paths.serpantinum_dir {
        let qml = dir.join("quickshell/Shell.qml");
        if qml.exists()
            && let Ok(out) = Command::new("quickshell")
                .args(["-p", &qml.to_string_lossy(), "ipc", "call", "wallpaper", "getWallpaperPath", ""])
                .output()
                .await
            && out.status.success()
        {
            let wp = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !wp.is_empty() {
                call_shell_ipc(paths, &["matugen", "generate", &wp, mode, ""]).await;
                return;
            }
        }
    }
    reload_theme_colors(paths).await;
}

pub async fn send_test_notification() {
    let res = Command::new("serpantinum-core")
        .args([
            "notify",
            "--urgency",
            "critical",
            "--",
            "Test notification",
            "This is a test notification from Serpantinum Settings",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await;

    if res.is_err() || !res.unwrap().success() {
        let _ = Command::new("notify-send")
            .args([
                "-u",
                "critical",
                "Test notification",
                "This is a test notification from Serpantinum Settings",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .await;
    }
}

pub async fn test_osd(paths: &SerpantinumPaths) {
    call_shell_ipc(paths, &["osd", "show", "volume"]).await;
}

pub async fn toggle_launcher(paths: &SerpantinumPaths) {
    let _ = Command::new("serpantinum")
        .args(["msg", "toggle", "launcher"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await;
    call_shell_ipc(paths, &["main", "toggleLauncher"]).await;
}

pub async fn apply_app_theming(paths: &SerpantinumPaths, enabled_apps: &[String]) {
    if let Some(dir) = &paths.serpantinum_dir {
        let script = dir.join("scripts/theming/apptheme.py");
        if script.exists() {
            let joined = enabled_apps.join(",");
            let _ = Command::new("python3")
                .arg(script)
                .arg("apply")
                .arg(format!("--enabled={joined}"))
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .await;
        }
    }
}

pub async fn open_url_or_path(target: &str) {
    let _ = Command::new("xdg-open")
        .arg(target)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}
