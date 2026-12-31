//! ~/.config/sh-ell/bar.json, the file the Quickshell bar reads.
//!
//! It is edited as plain JSON and only the keys being changed are touched, so
//! unknown keys, widget options and key order survive a save.

use serde_json::{json, Map, Value};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const SECTIONS: [&str; 3] = ["start", "center", "end"];

pub const WIDGETS: [&str; 12] = [
    "launcher", "workspaces", "title", "clock", "media", "cpu", "ram", "gpu", "volume",
    "wallpaper", "skyline", "settings",
];

/// What the bar uses for keys that are not set; mirrors quickshell/Config.qml.
fn defaults() -> Value {
    json!({
        "position": "top",
        "style": "floating",
        "length": 1.0,
        "thickness": 40,
        "margin": { "edge": 6, "side": 8 },
        "radius": 20,
        "opacity": 0.4,
        "blur": true,
        "shadow": 0,
        "border": { "width": 1, "color": "" },
        "colors": { "background": "", "surface": "", "text": "", "accent": "", "accent2": "", "muted": "" },
        "font": { "family": "", "size": 13 },
        "spacing": 14,
        "padding": 12,
        "start": ["workspaces", "title"],
        "center": ["clock"],
        "end": ["media", "cpu", "ram", "gpu", "volume", "wallpaper", "skyline", "settings", "launcher"]
    })
}

pub struct BarFile {
    path: PathBuf,
    doc: Map<String, Value>,
    /// Why the file cannot be edited. It is left alone while this is set.
    pub error: Option<String>,
    pub dirty: bool,
}

pub fn path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("sh-ell")
        .join("bar.json")
}

impl BarFile {
    pub fn open(path: PathBuf) -> Self {
        let mut file = Self { path, doc: Map::new(), error: None, dirty: false };
        file.reload();
        file
    }

    /// Reads the file again, unless there are edits still to be saved.
    pub fn reload(&mut self) {
        if self.dirty {
            return;
        }
        self.error = None;
        match fs::read_to_string(&self.path) {
            Ok(text) => match serde_json::from_str::<Value>(&text) {
                Ok(Value::Object(doc)) => self.doc = doc,
                Ok(_) => self.error = Some("bar.json is not a JSON object".into()),
                Err(e) => self.error = Some(format!("bar.json has a syntax error: {e}")),
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => self.doc = Map::new(),
            Err(e) => self.error = Some(format!("cannot read bar.json: {e}")),
        }
    }

    /// The value at `key` or `group.key`, falling back to the default.
    pub fn get(&self, key: &str) -> Value {
        let pointer = format!("/{}", key.replace('.', "/"));
        let doc = Value::Object(self.doc.clone());
        match doc.pointer(&pointer) {
            Some(v) => v.clone(),
            None => defaults().pointer(&pointer).cloned().unwrap_or(Value::Null),
        }
    }

    pub fn set(&mut self, key: &str, value: Value) {
        if self.error.is_some() {
            return;
        }
        match key.split_once('.') {
            Some((group, sub)) => {
                let entry = self.doc.entry(group).or_insert_with(|| json!({}));
                if !entry.is_object() {
                    *entry = json!({});
                }
                entry[sub] = value;
            }
            None => {
                self.doc.insert(key.into(), value);
            }
        }
        self.dirty = true;
    }

    pub fn widgets(&self, section: &str) -> Vec<Value> {
        match self.get(section) {
            Value::Array(list) => list,
            _ => defaults()[section].as_array().cloned().unwrap_or_default(),
        }
    }

    fn set_widgets(&mut self, section: &str, list: Vec<Value>) {
        self.set(section, Value::Array(list));
    }

    pub fn add(&mut self, section: &str, name: &str) {
        let mut list = self.widgets(section);
        list.push(name.into());
        self.set_widgets(section, list);
    }

    pub fn remove(&mut self, section: &str, index: usize) {
        let mut list = self.widgets(section);
        if index < list.len() {
            list.remove(index);
            self.set_widgets(section, list);
        }
    }

    /// Moves a widget one place up (-1) or down (1) inside its section.
    pub fn shift(&mut self, section: &str, index: usize, by: isize) {
        let mut list = self.widgets(section);
        let to = index as isize + by;
        if index < list.len() && to >= 0 && (to as usize) < list.len() {
            list.swap(index, to as usize);
            self.set_widgets(section, list);
        }
    }

    /// Moves a widget, with its options, to the end of another section.
    pub fn transfer(&mut self, from: &str, index: usize, to: &str) {
        let mut source = self.widgets(from);
        if from == to || index >= source.len() {
            return;
        }
        let widget = source.remove(index);
        let mut target = self.widgets(to);
        target.push(widget);
        self.set_widgets(from, source);
        self.set_widgets(to, target);
    }

    /// Sets or clears (`None`) a widget option.
    pub fn set_option(&mut self, section: &str, index: usize, key: &str, value: Option<Value>) {
        let mut list = self.widgets(section);
        let Some(widget) = list.get_mut(index) else { return };
        if let Some(name) = widget.as_str() {
            *widget = json!({ "type": name });
        }
        let Some(object) = widget.as_object_mut() else { return };
        match value {
            Some(v) => {
                object.insert(key.into(), v);
            }
            None => {
                object.shift_remove(key);
            }
        }
        // no options left: back to the short form
        if object.len() == 1 {
            if let Some(name) = object.get("type").cloned() {
                *widget = name;
            }
        }
        self.set_widgets(section, list);
    }

    pub fn save(&mut self) -> io::Result<()> {
        if self.error.is_some() || !self.dirty {
            return Ok(());
        }
        // whatever happens, do not retry on every frame
        self.dirty = false;
        write_atomic(&self.path, &(serde_json::to_string_pretty(&self.doc)? + "\n"))
    }
}

fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    // write to what a symlink points at, so the link itself stays
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if let Some(dir) = target.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = target.with_extension(format!("json.tmp.{}", std::process::id()));
    let result = (|| {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(text.as_bytes())?;
        if let Ok(meta) = fs::metadata(&target) {
            file.set_permissions(meta.permissions())?;
        }
        file.sync_all()?;
        fs::rename(&tmp, &target)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sh-ell-bar-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn read(path: &Path) -> Value {
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
    }

    #[test]
    fn keeps_unknown_keys_options_and_order() {
        let path = scratch("keep").join("bar.json");
        fs::write(&path, r#"{"mine":{"a":1},"margin":{"edge":2,"extra":true},
            "start":[{"type":"clock","format":"hh","x":9},"cpu"],"center":[]}"#).unwrap();
        let mut bar = BarFile::open(path.clone());
        bar.set("margin.side", json!(4));
        bar.transfer("start", 0, "center");
        bar.save().unwrap();
        let out = read(&path);
        assert_eq!(out["mine"], json!({"a":1}));
        assert_eq!(out["margin"], json!({"edge":2,"extra":true,"side":4}));
        assert_eq!(out["start"], json!(["cpu"]));
        assert_eq!(out["center"], json!([{"type":"clock","format":"hh","x":9}]));
        assert_eq!(out.as_object().unwrap().keys().collect::<Vec<_>>(), ["mine", "margin", "start", "center"]);
    }

    #[test]
    fn missing_file_gets_only_what_changed() {
        let path = scratch("new").join("sub/bar.json");
        let mut bar = BarFile::open(path.clone());
        assert_eq!(bar.get("font.size"), json!(13));
        bar.set("position", json!("left"));
        bar.save().unwrap();
        assert_eq!(read(&path), json!({"position":"left"}));
    }

    #[test]
    fn edits_widget_lists() {
        let mut bar = BarFile::open(scratch("lists").join("bar.json"));
        bar.add("center", "cpu");
        bar.shift("center", 1, -1);
        assert_eq!(bar.widgets("center"), [json!("cpu"), json!("clock")]);
        bar.set_option("center", 1, "format", Some(json!("hh")));
        assert_eq!(bar.widgets("center")[1], json!({"type":"clock","format":"hh"}));
        bar.set_option("center", 1, "format", None);
        bar.remove("center", 0);
        assert_eq!(bar.widgets("center"), [json!("clock")]);
    }

    #[test]
    fn leaves_a_broken_file_alone() {
        let path = scratch("broken").join("bar.json");
        fs::write(&path, "{ oops").unwrap();
        let mut bar = BarFile::open(path.clone());
        assert!(bar.error.is_some());
        bar.set("position", json!("left"));
        bar.save().unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ oops");
    }

    #[cfg(unix)]
    #[test]
    fn follows_a_symlink() {
        let dir = scratch("link");
        let real = dir.join("real.json");
        let link = dir.join("bar.json");
        fs::write(&real, "{}").unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let mut bar = BarFile::open(link.clone());
        bar.set("radius", json!(3));
        bar.save().unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(read(&real), json!({"radius":3}));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
    }
}
