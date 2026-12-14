//! Wallpaper discovery, colour grouping and the on-disk metadata cache.

use crate::config::{self, Config};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

pub const BUCKETS: [&str; 8] =
    ["Red", "Orange", "Yellow", "Green", "Blue", "Purple", "Pink", "Monochrome"];
pub const MONOCHROME: usize = 7;

const IMAGES: [&str; 5] = ["jpg", "jpeg", "png", "webp", "bmp"];
const VIDEOS: [&str; 4] = ["mp4", "mkv", "mov", "webm"];

fn ext(path: &Path) -> String {
    path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

pub fn is_video(path: &Path) -> bool {
    VIDEOS.contains(&ext(path).as_str())
}

pub fn is_supported(path: &Path) -> bool {
    is_video(path) || IMAGES.contains(&ext(path).as_str())
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub mtime: u64,
    /// Identifies this exact version of the file in the caches.
    pub key: String,
    pub video: bool,
}

fn fnv(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf29ce484222325, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

pub fn entry(path: &Path) -> Option<Entry> {
    let md = std::fs::metadata(path).ok()?;
    if !md.is_file() || !is_supported(path) {
        return None;
    }
    let mtime = md.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs();
    let id = format!("{}\0{mtime}\0{}", path.display(), md.len());
    Some(Entry {
        path: path.to_owned(),
        name: path.file_name()?.to_str()?.to_owned(),
        mtime,
        key: format!("{:016x}", fnv(id.as_bytes())),
        video: is_video(path),
    })
}

/// Non-recursive, follows symlinks (Nix and Home Manager link files into place).
pub fn scan(dir: &Path) -> Vec<Entry> {
    let mut out: Vec<Entry> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| entry(&e.path()))
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

#[derive(Serialize, Deserialize, Default)]
pub struct Index {
    colors: HashMap<String, usize>,
    #[serde(skip)]
    pub dirty: bool,
}

impl Index {
    fn path() -> PathBuf {
        config::cache_dir().join("index.json")
    }

    pub fn load() -> Self {
        std::fs::read(Self::path())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn insert(&mut self, key: &str, bucket: usize) {
        self.dirty |= self.colors.insert(key.into(), bucket) != Some(bucket);
    }

    pub fn known(&self, key: &str) -> bool {
        self.colors.contains_key(key)
    }

    pub fn bucket_for(&self, path: &Path, key: &str, cfg: &Config) -> usize {
        cfg.meta(path)
            .and_then(|m| m.color.as_deref())
            .and_then(|c| BUCKETS.iter().position(|b| b.eq_ignore_ascii_case(c)))
            .or_else(|| self.colors.get(key).copied())
            .unwrap_or(MONOCHROME)
    }

    pub fn bucket(&self, e: &Entry, cfg: &Config) -> usize {
        self.bucket_for(&e.path, &e.key, cfg)
    }

    pub fn save(&mut self) {
        if self.dirty {
            if let Ok(b) = serde_json::to_vec(self) {
                let _ = config::write_atomic(&Self::path(), &b);
            }
            self.dirty = false;
        }
    }
}

/// Dominant colour group of an RGBA buffer: a hue histogram weighted by
/// saturation and brightness, so large dark or grey areas don't drown the accent.
pub fn classify(rgba: &[u8]) -> usize {
    let mut weight = [0f32; 7];
    let mut pixels = 0u32;
    for p in rgba.chunks_exact(4).step_by((rgba.len() / 4 / 4000).max(1)) {
        pixels += 1;
        let [r, g, b] = [p[0], p[1], p[2]].map(|c| c as f32 / 255.0);
        let max = r.max(g).max(b);
        let d = max - r.min(g).min(b);
        if max < 0.2 || d / max < 0.3 {
            continue;
        }
        let h = 60.0
            * if max == r {
                ((g - b) / d).rem_euclid(6.0)
            } else if max == g {
                (b - r) / d + 2.0
            } else {
                (r - g) / d + 4.0
            };
        let bin = match h as u32 {
            15..45 => 1,
            45..70 => 2,
            70..170 => 3,
            170..255 => 4,
            255..290 => 5,
            290..345 => 6,
            _ => 0,
        };
        weight[bin] += d / max * max;
    }
    let (best, w) = weight
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map(|(i, w)| (i, *w))
        .unwrap_or((0, 0.0));
    if w < pixels as f32 * 0.04 { MONOCHROME } else { best }
}

/// Several folders; the first file with a given name wins.
pub fn scan_all(dirs: &[PathBuf]) -> Vec<Entry> {
    let mut seen = std::collections::HashSet::new();
    dirs.iter().flat_map(|d| scan(d)).filter(|e| seen.insert(e.name.clone())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(r: u8, g: u8, b: u8) -> Vec<u8> {
        [r, g, b, 255].repeat(100)
    }

    #[test]
    fn colour_groups() {
        assert_eq!(classify(&solid(220, 20, 20)), 0);
        assert_eq!(classify(&solid(230, 150, 10)), 1);
        assert_eq!(classify(&solid(20, 90, 220)), 4);
        assert_eq!(classify(&solid(128, 128, 128)), MONOCHROME);
        assert_eq!(classify(&solid(12, 2, 2)), MONOCHROME);
    }

    #[test]
    fn file_types() {
        assert!(is_supported(Path::new("a.JPG")));
        assert!(is_video(Path::new("a.webm")));
        assert!(!is_supported(Path::new("a.txt")));
    }
}
