//! Data for the widgets. Everything is event driven except the usage figures,
//! which are read from /proc on a slow timer while a widget shows them.

use crate::{Msg, process};
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use std::ffi::CString;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::process::Command;
use std::time::Duration;

#[derive(Default)]
pub struct Stats {
    pub cpu: u64,
    pub ram: u64,
    pub gpu: Option<u64>,
    last: (u64, u64),
}

impl Stats {
    pub fn read(&mut self) {
        if let Some(line) = fs::read_to_string("/proc/stat").ok().as_deref().and_then(|s| s.lines().next()) {
            let v: Vec<u64> = line.split_whitespace().skip(1).filter_map(|n| n.parse().ok()).collect();
            if v.len() >= 7 {
                let busy = v[0] + v[1] + v[2] + v[5] + v[6];
                let total = busy + v[3] + v[4];
                let (b, t) = (busy.saturating_sub(self.last.0), total.saturating_sub(self.last.1));
                if self.last.1 > 0 && t > 0 {
                    self.cpu = b * 100 / t;
                }
                self.last = (busy, total);
            }
        }
        if let Ok(info) = fs::read_to_string("/proc/meminfo") {
            let field = |name: &str| {
                info.lines()
                    .find_map(|l| l.strip_prefix(name)?.split_whitespace().next()?.parse::<u64>().ok())
                    .unwrap_or(0)
            };
            let total = field("MemTotal:");
            if total > 0 {
                self.ram = total.saturating_sub(field("MemAvailable:")) * 100 / total;
            }
        }
    }

    /// GPU temperature from sysfs; false if there is no sensor.
    pub fn read_gpu(&mut self) -> bool {
        let Ok(cards) = fs::read_dir("/sys/class/drm") else { return false };
        for card in cards.flatten() {
            let Ok(monitors) = fs::read_dir(card.path().join("device/hwmon")) else { continue };
            for monitor in monitors.flatten() {
                if let Ok(t) = fs::read_to_string(monitor.path().join("temp1_input"))
                    && let Ok(t) = t.trim().parse::<u64>()
                {
                    self.gpu = Some(t / 1000);
                    return true;
                }
            }
        }
        false
    }
}

/// NVIDIA has no sysfs sensor, so one nvidia-smi stays running and reports.
pub fn nvidia(tx: Sender<Msg>) {
    std::thread::spawn(move || {
        let mut command = Command::new("nvidia-smi");
        command.args(["--query-gpu=temperature.gpu", "--format=csv,noheader", "-l", "3"]);
        process::lines(command, |line| {
            if let Ok(t) = line.trim().parse() {
                let _ = tx.send(Msg::Gpu(t));
            }
        });
    });
}

fn volume() -> Option<(u32, bool)> {
    let out = Command::new("wpctl").args(["get-volume", "@DEFAULT_AUDIO_SINK@"]).output().ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    let value: f32 = text.split_whitespace().nth(1)?.parse().ok()?;
    Some(((value * 100.0).round() as u32, text.contains("MUTED")))
}

pub fn audio(tx: Sender<Msg>) {
    std::thread::spawn(move || {
        loop {
            let _ = tx.send(Msg::Volume(volume()));
            let mut command = Command::new("pactl");
            command.arg("subscribe").env("LC_ALL", "C");
            process::lines(command, |line| {
                // not "sink-input", which changes whenever anything plays
                if line.contains("on sink #") || line.contains("on server") {
                    let _ = tx.send(Msg::Volume(volume()));
                }
            });
            std::thread::sleep(Duration::from_secs(5));
        }
    });
}

pub fn media(tx: Sender<Msg>) {
    std::thread::spawn(move || {
        loop {
            let mut command = Command::new("playerctl");
            command.args(["--follow", "metadata", "--format", "{{status}}\t{{title}}"]);
            process::lines(command, |line| {
                let player = line.split_once('\t').map(|(status, title)| (status == "Playing", title.to_string()));
                let _ = tx.send(Msg::Media(player));
            });
            let _ = tx.send(Msg::Media(None));
            std::thread::sleep(Duration::from_secs(5));
        }
    });
}

/// `skyline fetch` prints the settings and the forecast, one JSON object a line.
pub fn weather(tx: Sender<Msg>) {
    std::thread::spawn(move || {
        let on_line = |line: String| {
            if let Ok(v) = serde_json::from_str(&line) {
                let _ = tx.send(Msg::Weather(Some(v)));
            }
        };
        let mut command = Command::new("sh");
        command.args(["-c", "exec \"$(command -v skyline || echo /usr/local/bin/skyline)\" fetch"]);
        if !process::lines(command, on_line) {
            let _ = tx.send(Msg::Weather(None));
        }
    });
}

/// Reports changes to bar.json. The directory is watched, so that editors which
/// replace the file are followed.
pub fn config(tx: Sender<Msg>) {
    let Some(dir) = crate::config::Config::path().parent().map(|p| p.to_path_buf()) else { return };
    let _ = fs::create_dir_all(&dir);
    let Ok(path) = CString::new(dir.as_os_str().as_bytes()) else { return };
    std::thread::spawn(move || {
        // SAFETY: plain inotify calls on a descriptor and buffer owned here.
        unsafe {
            let fd = libc::inotify_init1(libc::IN_CLOEXEC);
            let mask = libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO | libc::IN_DELETE;
            if fd < 0 || libc::inotify_add_watch(fd, path.as_ptr(), mask) < 0 {
                eprintln!("sh-ell: cannot watch bar.json");
                return;
            }
            let mut buf = [0u8; 4096];
            while libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) > 0 {
                let _ = tx.send(Msg::Config);
            }
        }
    });
}
