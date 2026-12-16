//! One-line JSON messages over a per-session Unix socket.

use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "snake_case")]
pub enum Msg {
    Set { path: String, output: String, transition: Option<String> },
    Close,
}

pub fn socket(name: &str) -> PathBuf {
    let dir =
        std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let display = std::env::var("WAYLAND_DISPLAY").unwrap_or_default().replace('/', "_");
    dir.join(format!("wallpaper-switcher-{name}-{display}.sock"))
}

pub fn send(name: &str, msg: &Msg) -> std::io::Result<()> {
    let mut s = UnixStream::connect(socket(name))?;
    s.set_read_timeout(Some(Duration::from_secs(2)))?;
    writeln!(s, "{}", serde_json::to_string(msg)?)?;
    let mut reply = String::new();
    BufReader::new(s).read_line(&mut reply)?;
    Ok(())
}

/// Returns None when another live process already owns the socket.
pub fn listen(name: &str, on_msg: impl Fn(Msg) + Send + 'static) -> Option<PathBuf> {
    let path = socket(name);
    if UnixStream::connect(&path).is_ok() {
        return None;
    }
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path).ok()?;
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
            let mut line = String::new();
            let Ok(clone) = stream.try_clone() else { continue };
            if BufReader::new(clone).read_line(&mut line).is_ok() {
                if let Ok(msg) = serde_json::from_str(&line) {
                    on_msg(msg);
                }
                let _ = writeln!(stream, "ok");
            }
        }
    });
    Some(path)
}
