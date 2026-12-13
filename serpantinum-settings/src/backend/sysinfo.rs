use std::env;
use std::fs;
use std::process::Command;

#[derive(Debug, Clone, Default)]
pub struct SystemSpecs {
    pub hostname: String,
    pub cpu_model: String,
    pub cpu_cores: usize,
    pub gpu_model: String,
    pub total_ram_gb: String,
    pub disk_summary: String,
    pub os_name: String,
    pub kernel_version: String,
    pub desktop_env: String,
    pub shell: String,
    pub uptime: String,
    pub serpantinum_version: String,
}

impl SystemSpecs {
    pub fn collect(serpantinum_dir: Option<&std::path::Path>) -> Self {
        let hostname = fs::read_to_string("/etc/hostname")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| env::var("HOSTNAME").unwrap_or_else(|_| "Unknown".into()));

        let (cpu_model, cpu_cores) = read_cpu_info();
        let total_ram_gb = read_mem_info();
        let os_name = read_os_release();
        let kernel_version = read_kernel();
        let uptime = read_uptime();
        let disk_summary = read_disk_summary();
        let gpu_model = read_gpu_model();

        let desktop_env = env::var("XDG_CURRENT_DESKTOP")
            .or_else(|_| env::var("DESKTOP_SESSION"))
            .unwrap_or_else(|_| "Wayland".into());
        let shell = env::var("SHELL")
            .ok()
            .and_then(|s| s.rsplit('/').next().map(|n| n.to_string()))
            .unwrap_or_else(|| "bash".into());

        let serpantinum_version = read_serpantinum_version(serpantinum_dir);

        Self {
            hostname,
            cpu_model,
            cpu_cores,
            gpu_model,
            total_ram_gb,
            disk_summary,
            os_name,
            kernel_version,
            desktop_env,
            shell,
            uptime,
            serpantinum_version,
        }
    }
}

fn read_cpu_info() -> (String, usize) {
    let Ok(raw) = fs::read_to_string("/proc/cpuinfo") else {
        return ("Unknown".into(), 0);
    };
    let mut model = String::new();
    let mut cores = 0usize;
    for line in raw.lines() {
        if line.starts_with("processor") {
            cores += 1;
        } else if model.is_empty() && line.starts_with("model name")
            && let Some((_, rhs)) = line.split_once(':')
        {
            model = rhs.trim().to_string();
        }
    }
    if model.is_empty() {
        model = "Unknown".into();
    }
    (model, cores)
}

fn read_mem_info() -> String {
    let Ok(raw) = fs::read_to_string("/proc/meminfo") else {
        return "Unknown".into();
    };
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            let kb: f64 = rest
                .split_whitespace()
                .next()
                .and_then(|n| n.parse().ok())
                .unwrap_or(0.0);
            if kb > 0.0 {
                let gb = kb / 1024.0 / 1024.0;
                return format!("{gb:.1} GB");
            }
        }
    }
    "Unknown".into()
}

fn read_os_release() -> String {
    let Ok(raw) = fs::read_to_string("/etc/os-release") else {
        return "Linux".into();
    };
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("PRETTY_NAME=") {
            return rest.trim_matches('"').to_string();
        }
    }
    "Linux".into()
}

fn read_kernel() -> String {
    if let Ok(raw) = fs::read_to_string("/proc/sys/kernel/osrelease") {
        let k = raw.trim();
        if !k.is_empty() {
            return k.to_string();
        }
    }
    "Linux".into()
}

fn read_uptime() -> String {
    let Ok(raw) = fs::read_to_string("/proc/uptime") else {
        return "Unknown".into();
    };
    let secs = raw
        .split_whitespace()
        .next()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0) as u64;
    let mins = (secs / 60) % 60;
    let hours = (secs / 3600) % 24;
    let days = secs / 86400;
    if days > 0 {
        format!("{days}d {hours}h {mins}m")
    } else if hours > 0 {
        format!("{hours}h {mins}m")
    } else {
        format!("{mins}m")
    }
}

fn read_disk_summary() -> String {
    let Ok(out) = Command::new("df").args(["-BG", "--output=used,size", "/"]).output() else {
        return "Unknown".into();
    };
    if !out.status.success() {
        return "Unknown".into();
    }
    let txt = String::from_utf8_lossy(&out.stdout);
    if let Some(line) = txt.lines().nth(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 2 {
            let used = parts[0].trim_end_matches('G');
            let total = parts[1].trim_end_matches('G');
            return format!("{used} / {total} GB");
        }
    }
    "Unknown".into()
}

fn read_gpu_model() -> String {
    if let Ok(out) = Command::new("lspci").output()
        && out.status.success()
    {
        let txt = String::from_utf8_lossy(&out.stdout);
        for line in txt.lines() {
            if (line.contains("VGA compatible controller") || line.contains("3D controller"))
                && let Some((_, desc)) = line.split_once(": ")
            {
                return desc.trim().to_string();
            }
        }
    }
    "Unknown".into()
}

fn read_serpantinum_version(dir: Option<&std::path::Path>) -> String {
    if let Some(d) = dir {
        for cand in [d.join("version.txt"), d.join("../version.txt")] {
            if let Ok(v) = fs::read_to_string(cand) {
                let t = v.trim();
                if !t.is_empty() {
                    return t.to_string();
                }
            }
        }
    }
    "2.0.0".into()
}
