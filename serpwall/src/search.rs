//! Online search against the public Wallhaven API (SFW only). Uses `curl`, so
//! no HTTP or TLS stack is linked into the binary.

use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug)]
pub struct Hit {
    pub id: String,
    pub url: String,
    pub thumb: String,
    pub width: u32,
    pub height: u32,
    pub ext: &'static str,
}

impl Hit {
    pub fn file_name(&self) -> String {
        format!("wallhaven-{}.{}", self.id, self.ext)
    }
}

fn curl(url: &str) -> Command {
    let mut c = Command::new("curl");
    c.args(["--silent", "--show-error", "--fail", "--location", "--max-time", "30"]).args([
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--url",
        url,
    ]);
    c
}

pub fn download(url: &str, dest: &Path) -> Result<(), String> {
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let part = PathBuf::from(format!("{}.part", dest.display()));
    let status = curl(url).arg("--output").arg(&part).status().map_err(|e| e.to_string())?;
    if !status.success() {
        let _ = std::fs::remove_file(&part);
        return Err("Download failed".into());
    }
    std::fs::rename(&part, dest).map_err(|e| e.to_string())
}

pub fn encode(q: &str) -> String {
    q.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub fn query(q: &str, page: u32) -> Result<Vec<Hit>, String> {
    let url = format!(
        "https://wallhaven.cc/api/v1/search?q={}&categories=111&purity=100&sorting=relevance&page={page}",
        encode(q)
    );
    let out = curl(&url).output().map_err(|_| "Search needs curl".to_string())?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(if err.contains("429") {
            "Search rate limited, try again soon".into()
        } else {
            "Search failed".into()
        });
    }
    parse(&out.stdout)
}

/// Everything from the network is validated before it names a file or a URL.
pub fn parse(body: &[u8]) -> Result<Vec<Hit>, String> {
    let v: serde_json::Value = serde_json::from_slice(body).map_err(|_| "Search failed")?;
    let data = v["data"].as_array().ok_or("Search failed")?;
    Ok(data
        .iter()
        .filter_map(|d| {
            let id = d["id"].as_str()?;
            let url = d["path"].as_str()?;
            let thumb = d["thumbs"]["original"].as_str().or(d["thumbs"]["large"].as_str())?;
            let ext =
                ["jpg", "png", "webp"].into_iter().find(|e| url.ends_with(&format!(".{e}")))?;
            let safe = !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric());
            (safe && url.starts_with("https://") && thumb.starts_with("https://")).then(|| Hit {
                id: id.into(),
                url: url.into(),
                thumb: thumb.into(),
                width: d["dimension_x"].as_u64().unwrap_or(0) as u32,
                height: d["dimension_y"].as_u64().unwrap_or(0) as u32,
                ext,
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_hostile_ids() {
        let body = br#"{"data":[
          {"id":"ab12","path":"https://w/x.jpg","thumbs":{"large":"https://t/x.jpg"},"dimension_x":10,"dimension_y":5},
          {"id":"../../x","path":"https://w/x.jpg","thumbs":{"large":"https://t/x.jpg"}},
          {"id":"cd","path":"file:///etc/x.jpg","thumbs":{"large":"https://t/x.jpg"}}]}"#;
        let hits = parse(body).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].file_name(), "wallhaven-ab12.jpg");
    }

    #[test]
    fn url_encoding() {
        assert_eq!(encode("a b&c"), "a%20b%26c");
    }
}
