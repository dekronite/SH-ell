//! Workspaces and the focused window, from the Niri or Hyprland socket.

use crate::Msg;
use serde_json::{Value, json};
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Clone, Default)]
pub struct Workspace {
    pub id: i64,
    pub index: i64,
    /// empty when the compositor's list is shown on every monitor
    pub output: String,
    pub current: bool,
    pub focused: bool,
}

#[derive(Clone, Default)]
pub struct State {
    pub workspaces: Vec<Workspace>,
    pub title: String,
    pub focused_output: String,
}

fn niri_socket() -> Option<PathBuf> {
    std::env::var_os("NIRI_SOCKET").map(PathBuf::from)
}

fn hypr_dir() -> Option<PathBuf> {
    let signature = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")?;
    Some(PathBuf::from(runtime).join("hypr").join(signature))
}

pub fn watch(tx: Sender<Msg>) {
    std::thread::spawn(move || {
        loop {
            let result = if let Some(path) = niri_socket() {
                niri(path, &tx)
            } else if let Some(dir) = hypr_dir() {
                hyprland(dir, &tx)
            } else {
                return;
            };
            if let Err(e) = result {
                eprintln!("sh-ell: compositor events: {e}");
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

fn niri(path: PathBuf, tx: &Sender<Msg>) -> std::io::Result<()> {
    let mut stream = UnixStream::connect(path)?;
    stream.write_all(b"\"EventStream\"\n")?;
    let mut spaces: Vec<Value> = Vec::new();
    let mut windows: Vec<Value> = Vec::new();
    for line in BufReader::new(stream).lines() {
        let Ok(event) = serde_json::from_str::<Value>(&line?) else { continue };
        if let Some(list) = event.pointer("/WorkspacesChanged/workspaces").and_then(Value::as_array) {
            spaces = list.clone();
            spaces.sort_by_key(|w| w["idx"].as_i64());
        } else if let Some(e) = event.get("WorkspaceActivated") {
            let output = spaces.iter().find(|w| w["id"] == e["id"]).map(|w| w["output"].clone());
            let Some(output) = output else { continue };
            for w in &mut spaces {
                if w["output"] == output {
                    w["is_active"] = Value::from(w["id"] == e["id"]);
                }
                if e["focused"] == true {
                    w["is_focused"] = Value::from(w["id"] == e["id"]);
                }
            }
        } else if let Some(list) = event.pointer("/WindowsChanged/windows").and_then(Value::as_array) {
            windows = list.clone();
        } else if let Some(window) = event.pointer("/WindowOpenedOrChanged/window") {
            windows.retain(|w| w["id"] != window["id"]);
            if window["is_focused"] == true {
                windows.iter_mut().for_each(|w| w["is_focused"] = Value::from(false));
            }
            windows.push(window.clone());
        } else if let Some(e) = event.get("WindowClosed") {
            windows.retain(|w| w["id"] != e["id"]);
        } else if let Some(e) = event.get("WindowFocusChanged") {
            windows.iter_mut().for_each(|w| w["is_focused"] = Value::from(w["id"] == e["id"]));
        } else {
            continue;
        }
        let state = State {
            workspaces: spaces
                .iter()
                .map(|w| Workspace {
                    id: w["id"].as_i64().unwrap_or(0),
                    index: w["idx"].as_i64().unwrap_or(0),
                    output: w["output"].as_str().unwrap_or("").into(),
                    current: w["is_active"] == true,
                    focused: w["is_focused"] == true,
                })
                .collect(),
            title: windows
                .iter()
                .find(|w| w["is_focused"] == true)
                .and_then(|w| w["title"].as_str())
                .unwrap_or("")
                .into(),
            focused_output: spaces
                .iter()
                .find(|w| w["is_focused"] == true)
                .and_then(|w| w["output"].as_str())
                .unwrap_or("")
                .into(),
        };
        let _ = tx.send(Msg::Wm(state));
    }
    Ok(())
}

fn hypr_request(dir: &std::path::Path, request: &str) -> std::io::Result<String> {
    let mut stream = UnixStream::connect(dir.join(".socket.sock"))?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.write_all(request.as_bytes())?;
    let mut reply = String::new();
    stream.read_to_string(&mut reply)?;
    Ok(reply)
}

fn hypr_state(dir: &std::path::Path) -> std::io::Result<State> {
    let get = |what: &str| -> std::io::Result<Value> {
        Ok(serde_json::from_str(&hypr_request(dir, what)?).unwrap_or(Value::Null))
    };
    let monitors = get("j/monitors")?;
    let monitors = monitors.as_array().cloned().unwrap_or_default();
    let focused = monitors.iter().find(|m| m["focused"] == true);
    let list = get("j/workspaces")?;
    let mut workspaces: Vec<Workspace> = list
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|w| w["id"].as_i64().filter(|id| *id > 0))
        .map(|id| Workspace {
            id,
            index: id,
            output: String::new(),
            current: monitors.iter().any(|m| m["activeWorkspace"]["id"] == id),
            focused: focused.is_some_and(|m| m["activeWorkspace"]["id"] == id),
        })
        .collect();
    workspaces.sort_by_key(|w| w.id);
    Ok(State {
        workspaces,
        title: get("j/activewindow")?["title"].as_str().unwrap_or("").into(),
        focused_output: focused.and_then(|m| m["name"].as_str()).unwrap_or("").into(),
    })
}

fn hyprland(dir: PathBuf, tx: &Sender<Msg>) -> std::io::Result<()> {
    let events = UnixStream::connect(dir.join(".socket2.sock"))?;
    let _ = tx.send(Msg::Wm(hypr_state(&dir)?));
    for line in BufReader::new(events).split(b'\n') {
        let line = String::from_utf8_lossy(&line?).into_owned();
        let name = line.split(">>").next().unwrap_or("");
        if ["workspace", "focusedmon", "createworkspace", "destroyworkspace", "moveworkspace",
            "activewindow", "windowtitle", "closewindow"]
            .contains(&name)
        {
            let _ = tx.send(Msg::Wm(hypr_state(&dir)?));
        }
    }
    Ok(())
}

pub fn focus_workspace(id: i64) {
    std::thread::spawn(move || {
        if let Some(path) = niri_socket() {
            let request = json!({"Action":{"FocusWorkspace":{"reference":{"Id": id}}}});
            if let Ok(mut s) = UnixStream::connect(path) {
                let _ = writeln!(s, "{request}");
                let _ = BufReader::new(s).read_line(&mut String::new());
            }
        } else if let Some(dir) = hypr_dir() {
            // Lua configs take a Lua dispatcher, hyprlang ones the old form
            let lua = format!("dispatch hl.dsp.focus({{ workspace = {id} }})");
            if !hypr_request(&dir, &lua).is_ok_and(|r| r.trim() == "ok") {
                let _ = hypr_request(&dir, &format!("dispatch workspace {id}"));
            }
        }
    });
}
