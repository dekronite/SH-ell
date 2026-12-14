//! Background workers that turn wallpapers into ready-to-upload thumbnails.
//!
//! The cache holds raw pixels, so reopening the picker reads a file and hands it
//! to the GPU with no image decoding. Visible cards jump the queue; indexing of
//! the rest runs behind them.

use crate::{config, config::Quality, library};
use image::{DynamicImage, RgbaImage, imageops::FilterType};
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Condvar, Mutex};

/// Size and pixel layout of thumbnails for this run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spec {
    pub w: u32,
    pub h: u32,
    /// Two bytes per pixel (RGB565) instead of four (RGBA).
    pub compact: bool,
}

impl Spec {
    /// `w`×`h` is the size the card is drawn at, in buffer pixels.
    pub fn new(quality: Quality, w: f32, h: f32) -> Self {
        let cap = match quality {
            Quality::Low => 320.0,
            Quality::Balanced => 480.0,
            Quality::High => f32::MAX,
        };
        let k = (cap / h).min(1.0);
        Self {
            w: (w * k).round() as u32,
            h: (h * k).round() as u32,
            compact: quality != Quality::High,
        }
    }

    pub fn bytes(&self) -> usize {
        self.w as usize * self.h as usize * if self.compact { 2 } else { 4 }
    }

    fn path(&self, key: &str) -> PathBuf {
        let bits = if self.compact { 16 } else { 32 };
        config::cache_dir().join(format!("thumbs/{key}-{}x{}-{bits}.raw", self.w, self.h))
    }
}

pub struct Job {
    pub key: String,
    pub source: Source,
    /// False for indexing jobs, which only need the colour.
    pub pixels: bool,
}

pub enum Source {
    Local { path: PathBuf, video: bool },
    Remote { url: String },
}

pub struct Done {
    pub key: String,
    pub bucket: usize,
    pub pixels: Option<Vec<u8>>,
    pub ok: bool,
    pub indexing: bool,
}

#[derive(Default)]
struct Queue {
    urgent: VecDeque<Job>,
    background: VecDeque<Job>,
}

pub struct Pool {
    queue: Arc<(Mutex<Queue>, Condvar)>,
}

impl Pool {
    pub fn new(spec: Spec, threads: usize, done: impl Fn(Done) + Send + Clone + 'static) -> Self {
        let pool = Self { queue: Arc::default() };
        for _ in 0..threads.max(1) {
            let (queue, done) = (pool.queue.clone(), done.clone());
            std::thread::spawn(move || {
                loop {
                    let job = {
                        let (lock, cv) = &*queue;
                        let mut q = lock.lock().unwrap_or_else(|e| e.into_inner());
                        loop {
                            if let Some(j) =
                                q.urgent.pop_front().or_else(|| q.background.pop_front())
                            {
                                break j;
                            }
                            q = cv.wait(q).unwrap_or_else(|e| e.into_inner());
                        }
                    };
                    let result = load(&job, spec);
                    done(Done {
                        bucket: result.as_ref().map_or(library::MONOCHROME, |r| r.1),
                        ok: result.is_some(),
                        indexing: !job.pixels,
                        pixels: result.map(|r| r.0).filter(|_| job.pixels),
                        key: job.key,
                    });
                }
            });
        }
        pool
    }

    pub fn push(&self, job: Job) {
        let (lock, cv) = &*self.queue;
        let mut q = lock.lock().unwrap_or_else(|e| e.into_inner());
        if job.pixels {
            q.urgent.push_front(job)
        } else {
            q.background.push_back(job)
        }
        cv.notify_one();
    }

    /// Drops queued cards that scrolled away, returning their keys.
    pub fn cancel_except(&self, wanted: &HashSet<String>) -> Vec<String> {
        let mut q = self.queue.0.lock().unwrap_or_else(|e| e.into_inner());
        let mut cancelled = Vec::new();
        q.urgent.retain(|j| {
            let keep = wanted.contains(&j.key);
            if !keep {
                cancelled.push(j.key.clone());
            }
            keep
        });
        cancelled
    }
}

/// A cache hit only; cheap enough to call before the first frame.
pub fn cached(key: &str, spec: Spec) -> Option<Vec<u8>> {
    let data = std::fs::read(spec.path(key)).ok()?;
    (data.len() == spec.bytes()).then_some(data)
}

fn load(job: &Job, spec: Spec) -> Option<(Vec<u8>, usize)> {
    if let Some(data) = cached(&job.key, spec) {
        let bucket = library::classify(&sample(&data, spec));
        return Some((data, bucket));
    }
    let path = spec.path(&job.key);
    let full = match &job.source {
        Source::Local { path, video: false } => decode(path)?,
        Source::Local { path: video, video: true } => {
            let frame = poster(video, &path)?;
            let img = decode(&frame);
            let _ = std::fs::remove_file(frame);
            img?
        }
        Source::Remote { url } => {
            std::fs::create_dir_all(path.parent()?).ok()?;
            let tmp = path.with_extension("dl");
            crate::search::download(url, &tmp).ok()?;
            let img = decode(&tmp);
            let _ = std::fs::remove_file(&tmp);
            img?
        }
    };
    let rgba = cover(&full, spec.w, spec.h).into_rgba8();
    // Small sources are not upscaled by `cover`, but the cache has one size.
    let rgba = if rgba.dimensions() == (spec.w, spec.h) {
        rgba
    } else {
        image::imageops::resize(&rgba, spec.w, spec.h, FilterType::Triangle)
    };
    let bucket = library::classify(&rgba);
    let data = if spec.compact { to_565(&rgba) } else { rgba.into_raw() };
    let _ = config::write_atomic(&path, &data);
    Some((data, bucket))
}

/// RGB565 with ordered dithering, which hides banding in skies and gradients.
fn to_565(img: &RgbaImage) -> Vec<u8> {
    const BAYER: [[u32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    let mut out = Vec::with_capacity(img.width() as usize * img.height() as usize * 2);
    for (x, y, p) in img.enumerate_pixels() {
        let d = BAYER[(y % 4) as usize][(x % 4) as usize];
        let q = |v: u8, step: u32| (v as u32 + d * step / 16).min(255);
        let v = (q(p[0], 8) >> 3) << 11 | (q(p[1], 4) >> 2) << 5 | q(p[2], 8) >> 3;
        out.extend_from_slice(&(v as u16).to_ne_bytes());
    }
    out
}

/// A small RGBA picture of cached pixels, for colour grouping.
fn sample(data: &[u8], spec: Spec) -> RgbaImage {
    let (w, h) = ((spec.w / 8).max(1), (spec.h / 8).max(1));
    RgbaImage::from_fn(w, h, |x, y| {
        let i =
            (y * 8).min(spec.h - 1) as usize * spec.w as usize + (x * 8).min(spec.w - 1) as usize;
        if spec.compact {
            let v = u16::from_ne_bytes([data[i * 2], data[i * 2 + 1]]) as u32;
            image::Rgba([
                ((v >> 11) * 255 / 31) as u8,
                (((v >> 5) & 63) * 255 / 63) as u8,
                ((v & 31) * 255 / 31) as u8,
                255,
            ])
        } else {
            image::Rgba([data[i * 4], data[i * 4 + 1], data[i * 4 + 2], data[i * 4 + 3]])
        }
    })
}

/// Keeps the cache under `limit_mb`, dropping the least recently written files.
pub fn prune(limit_mb: u64) {
    let Ok(dir) = std::fs::read_dir(config::cache_dir().join("thumbs")) else { return };
    let mut files: Vec<_> = dir
        .flatten()
        .filter_map(|e| {
            let md = e.metadata().ok()?;
            Some((md.modified().ok()?, md.len(), e.path()))
        })
        .collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    let mut total = 0;
    for (_, len, path) in files {
        total += len;
        // Old JPEG thumbnails from the first release are never read again.
        if total > limit_mb * 1024 * 1024 || path.extension().is_some_and(|e| e == "jpg") {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Decodes by content, not extension.
pub fn decode(path: &Path) -> Option<DynamicImage> {
    image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.decode().ok()
}

/// Centre-crops to the target aspect ratio and scales down.
pub fn cover(img: &DynamicImage, w: u32, h: u32) -> DynamicImage {
    let (iw, ih) = (img.width(), img.height());
    let (cw, ch) = if iw as u64 * h as u64 > ih as u64 * w as u64 {
        (((ih as u64 * w as u64 / h as u64) as u32).max(1), ih)
    } else {
        (iw, ((iw as u64 * h as u64 / w as u64) as u32).max(1))
    };
    let cropped = img.crop_imm((iw - cw) / 2, (ih - ch) / 2, cw, ch);
    if cw <= w { cropped } else { cropped.resize_exact(w, h, FilterType::Triangle) }
}

/// First useful frame of a video, extracted with ffmpeg.
pub fn poster(video: &Path, cached: &Path) -> Option<PathBuf> {
    let out = cached.with_extension("poster.png");
    std::fs::create_dir_all(out.parent()?).ok()?;
    let ok = Command::new("ffmpeg")
        .args(["-v", "error", "-nostdin", "-y", "-i"])
        .arg(video)
        .args(["-vf", "thumbnail=30", "-frames:v", "1"])
        .arg(&out)
        .status()
        .is_ok_and(|s| s.success());
    ok.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_cache_keeps_colour_and_size() {
        let spec = Spec::new(Quality::Balanced, 1077.0, 600.0);
        assert_eq!((spec.h, spec.compact), (480, true));
        let img = RgbaImage::from_pixel(spec.w, spec.h, image::Rgba([0, 0, 255, 255]));
        let data = to_565(&img);
        assert_eq!(data.len(), spec.bytes());
        assert_eq!(sample(&data, spec).get_pixel(3, 3).0, [0, 0, 255, 255]);
    }
}
