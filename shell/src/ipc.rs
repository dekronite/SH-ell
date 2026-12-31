//! Commands from keybinds, one line each over a per-session Unix socket.

use crate::Msg;
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::time::Duration;

fn socket() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let display = std::env::var("WAYLAND_DISPLAY").unwrap_or_default().replace('/', "_");
    dir.join(format!("sh-ell-{display}.sock"))
}

pub fn send(command: &str) -> std::io::Result<()> {
    let mut s = UnixStream::connect(socket())?;
    writeln!(s, "{command}")
}

/// False when another shell already owns the socket.
pub fn listen(tx: Sender<Msg>) -> bool {
    let path = socket();
    if UnixStream::connect(&path).is_ok() {
        return false;
    }
    let _ = std::fs::remove_file(&path);
    let Ok(listener) = UnixListener::bind(&path) else {
        eprintln!("sh-ell: cannot open the command socket");
        return true;
    };
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
            let mut line = String::new();
            if BufReader::new(stream).read_line(&mut line).is_ok() {
                let _ = tx.send(Msg::Command(line.trim_end().to_string()));
            }
        }
    });
    true
}
