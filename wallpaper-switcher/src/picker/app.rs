//! Picker state and behaviour. Drawing lives in view/, input in input.rs,
//! Wayland in wayland.rs.

use super::carousel::Geometry;
use super::keys::Keymap;
use super::model::{self, Filter, Item};
use super::motion::Spring;
use super::online::Search;
use super::preview::Preview;
use super::textures::Textures;
use crate::config::{Config, State};
use crate::gfx::paint::{Color, Painter, Rect, Tex, hex, upload};
use crate::library::{self, BUCKETS, Index};
use crate::search::Hit;
use crate::thumbs::{self, Done, Job, Pool, Source, Spec};
use crate::{actions, ipc};
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub enum Event {
    Thumb(Done),
    Ipc(ipc::Msg),
    SearchPage {
        generation: u32,
        page: u32,
        result: Result<Vec<Hit>, String>,
    },
    Downloaded {
        generation: u32,
        result: Result<PathBuf, String>,
    },
    Applied(Result<(), String>),
    PreviewFrame {
        id: String,
        pixels: Vec<u8>,
    },
    /// Blurred copy of the wallpaper, for compositors without blur.
    Backdrop {
        w: u32,
        h: u32,
        rgba: Vec<u8>,
    },
    ClearMessage(u32),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Filter(Filter),
    ToggleSearch,
    FocusSearch,
    ClearSearch,
    Submit,
    Recent(bool),
    ToggleMonitors,
    Monitor(String),
    Favorite(usize),
    Preview(usize),
    Bar,
}

pub struct Colors {
    pub base: Color,
    pub surface0: Color,
    pub surface1: Color,
    pub surface2: Color,
    pub text: Color,
    pub subtext: Color,
    pub accent: Color,
    pub crust: Color,
}

pub enum Drag {
    /// Held on the toolbar: sliding across filters selects them.
    Bar,
    Strip {
        x: f32,
        y: f32,
        from: f32,
        moved: bool,
        samples: Vec<(Instant, f32)>,
    },
}

/// Values that glide toward what the toolbar currently wants.
pub struct BarMotion {
    pub drawer: Spring,
    pub switch: Spring,
    pub search: Spring,
    pub monitors: Spring,
    pub highlight_x: Spring,
    pub highlight_w: Spring,
    /// Hover and press amounts per button.
    pub buttons: HashMap<Action, (f32, f32)>,
    pub message: (String, Instant),
    pub placed: bool,
}

pub struct App {
    pub cfg: Config,
    pub state: State,
    pub colors: Colors,
    pub keymap: Keymap,
    pub geometry: Geometry,
    index: Index,
    pub images: Vec<Item>,
    videos: Vec<Item>,
    pub indexing: HashSet<String>,

    pub filter: Filter,
    pub recently_added: bool,
    pub list: Vec<Item>,
    pub selected: usize,
    /// Scroll position in cards.
    pub pos: Spring,
    /// Favourite leaving the Favorites view.
    pub removing: Option<(String, Instant)>,
    /// How far each card has risen under the pointer.
    pub lift: HashMap<String, f32>,
    pub content_since: Instant,
    pub applied: Option<(String, Instant)>,

    pub textures: Textures,
    pub search: Search,
    pub downloading: Option<String>,
    message: Option<String>,
    message_id: u32,

    pub outputs: Vec<String>,
    pub output: String,
    pub monitors_open: bool,

    pub size: (f32, f32),
    /// Logical pixels per design pixel.
    pub ui: f32,

    pub pointer: (f32, f32),
    /// Clickable areas of the last frame, later ones on top.
    pub hits: Vec<(Rect, Action)>,
    /// Cards of the last frame in drawing order.
    pub placed: Vec<(usize, Rect)>,
    pub pressed: Option<Action>,
    pub drag: Option<Drag>,
    pub wheel: f32,

    pub opened: Instant,
    pub closing: Option<Instant>,
    pub last_frame: Instant,
    pub animating: bool,
    pub first_frame: bool,

    pub preview: Option<Preview>,
    pub preview_tex: Option<Tex>,

    pub bar: BarMotion,
    pub bar_rect: Rect,
    pub bar_radius: f32,
    pub native_blur: bool,
    pub backdrop: Option<Tex>,

    pub tx: Sender<Event>,
    apply_tx: Option<std::sync::mpsc::Sender<(PathBuf, String)>>,
    apply_thread: Option<std::thread::JoinHandle<()>>,
    pub dirty: bool,
}

impl App {
    pub fn new(tx: Sender<Event>) -> Self {
        let now = Instant::now();
        let (cfg, mut error) = Config::load();
        let (keymap, bad) = Keymap::new(&cfg.keys);
        if !bad.is_empty() {
            error.get_or_insert(format!("Unknown key: {}", bad.join(", ")));
        }
        let state = State::load();
        let index = Index::load();
        let t = &cfg.theme;
        let colors = Colors {
            base: hex(&t.base),
            surface0: hex(&t.surface0),
            surface1: hex(&t.surface1),
            surface2: hex(&t.surface2),
            text: hex(&t.text),
            subtext: hex(&t.subtext),
            accent: hex(&t.accent),
            crust: hex(&t.crust),
        };
        let (mut images, mut videos) = (Vec::new(), Vec::new());
        let mut indexing = HashSet::new();
        for e in library::scan_all(&cfg.dirs()) {
            if !index.known(&e.key) {
                indexing.insert(e.key.clone());
            }
            let bucket = index.bucket(&e, &cfg);
            let item = Item::local(e, bucket);
            if item.video { videos.push(item) } else { images.push(item) }
        }
        model::sort_images(&mut images);

        // Applying runs on its own thread: it may have to start the daemon.
        let (apply_tx, apply_rx) = std::sync::mpsc::channel::<(PathBuf, String)>();
        let (done, apply_cfg) = (tx.clone(), cfg.clone());
        let apply_thread = std::thread::spawn(move || {
            for (path, output) in apply_rx {
                let _ = done.send(Event::Applied(actions::apply(&apply_cfg, &path, &output)));
            }
        });

        let mut app = Self {
            colors,
            keymap,
            geometry: Geometry::new(&cfg.layout),
            index,
            images,
            videos,
            indexing,
            filter: Filter::All,
            recently_added: false,
            list: Vec::new(),
            selected: 0,
            pos: Spring::new(0.0),
            removing: None,
            lift: HashMap::new(),
            content_since: now - Duration::from_secs(1),
            applied: None,
            textures: Textures::new(),
            search: Search::default(),
            downloading: None,
            message: None,
            message_id: 0,
            outputs: Vec::new(),
            output: "*".into(),
            monitors_open: false,
            size: (1920.0, 1080.0),
            ui: 1.0,
            pointer: (-1.0, -1.0),
            hits: Vec::new(),
            placed: Vec::new(),
            pressed: None,
            drag: None,
            wheel: 0.0,
            opened: now,
            closing: None,
            last_frame: now,
            animating: false,
            first_frame: true,
            preview: None,
            preview_tex: None,
            bar: BarMotion {
                drawer: Spring::new(0.0),
                switch: Spring::new(0.0),
                search: Spring::new(34.0),
                monitors: Spring::new(34.0),
                highlight_x: Spring::new(0.0),
                highlight_w: Spring::new(34.0),
                buttons: HashMap::new(),
                message: (String::new(), now),
                placed: false,
            },
            bar_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
            bar_radius: 0.0,
            native_blur: false,
            backdrop: None,
            tx,
            apply_tx: Some(apply_tx),
            apply_thread: Some(apply_thread),
            dirty: true,
            state,
            cfg,
        };
        app.rebuild(None);
        app.content_since = now - Duration::from_secs(1);
        if let Some(e) = error {
            app.show_message(e);
        }
        app
    }

    /// Animation time in seconds after the user's speed setting.
    pub fn duration(&self, ms: f32) -> f32 {
        if self.cfg.animation.enabled { ms / 1000.0 / self.cfg.animation.speed } else { 0.0 }
    }

    /// Spring stiffness after the user's speed setting.
    pub fn omega(&self, base: f32) -> f32 {
        if self.cfg.animation.enabled { base * self.cfg.animation.speed } else { 1e5 }
    }

    /// Called once the output scale is known.
    pub fn start_workers(&mut self, buffer_scale: f32) {
        if self.textures.pool.is_some() {
            return;
        }
        let k = self.ui * buffer_scale;
        let (w, h) = self.geometry.image();
        self.textures.spec = Spec::new(self.cfg.thumbnails.quality, w * k, h * k);
        let tx = self.tx.clone();
        let pool = Pool::new(self.textures.spec, self.cfg.performance.decode_threads, move |d| {
            let _ = tx.send(Event::Thumb(d));
        });
        for item in self.images.iter().chain(&self.videos) {
            if self.indexing.contains(&item.id) {
                pool.push(Job {
                    key: item.id.clone(),
                    source: Source::Local { path: item.path.clone(), video: item.video },
                    pixels: false,
                });
            }
        }
        self.textures.pool = Some(pool);
    }

    fn current_id(&self) -> Option<String> {
        let current = self.state.current_for(&self.output)?;
        let mut all = self.images.iter().chain(&self.videos);
        all.find(|i| i.path.as_os_str() == current.as_str()).map(|i| i.id.clone())
    }

    /// Replaces the visible list, keeping (or finding) the selection.
    pub fn rebuild(&mut self, keep: Option<String>) {
        let keep = keep
            .or_else(|| self.list.get(self.selected).map(|i| i.id.clone()))
            .or_else(|| self.current_id());
        let before: Vec<String> = self.list.iter().map(|i| i.id.clone()).collect();
        self.list = match self.filter {
            Filter::Search => self.search.results.clone(),
            f => model::build(f, self.recently_added, &self.images, &self.videos, &self.state),
        };
        let found = keep.and_then(|k| self.list.iter().position(|i| i.id == k));
        self.selected = match self.filter {
            Filter::History => 0,
            _ => found.unwrap_or(0),
        };
        self.pos.snap(self.selected as f32);
        if !before.iter().eq(self.list.iter().map(|i| &i.id)) {
            self.content_since = Instant::now();
        }
        if self.filter.is_local() {
            self.filter = model::highlight(&self.list, self.selected);
        }
        self.stop_preview();
        self.dirty = true;
    }

    /// Moves the focus; the carousel glides there.
    pub fn select(&mut self, index: usize) {
        if index >= self.list.len() {
            return;
        }
        self.pos.target = index as f32;
        // Long jumps skip ahead instead of streaming past every card.
        let gap = self.pos.target - self.pos.value;
        if gap.abs() > 6.0 {
            self.pos.value = self.pos.target - 6.0 * gap.signum();
        }
        self.focus(index);
    }

    /// Everything that follows from the focus changing, however it moved.
    pub fn focus(&mut self, index: usize) {
        self.dirty = true;
        if index == self.selected {
            return;
        }
        self.selected = index;
        self.stop_preview();
        if self.filter.is_local() {
            self.filter = model::highlight(&self.list, index);
        }
        self.maybe_more_results();
    }

    pub fn step(&mut self, delta: isize) {
        if self.removing.is_none() && !self.list.is_empty() {
            let next = (self.selected as isize + delta).clamp(0, self.list.len() as isize - 1);
            self.select(next as usize);
        }
    }

    pub fn set_filter(&mut self, filter: Filter) {
        if filter == self.filter || self.removing.is_some() {
            return;
        }
        let previous = std::mem::replace(&mut self.filter, filter);
        self.search.focused = filter == Filter::Search && !self.search.submitted;
        if previous.is_local() && filter.is_local() {
            // Same list: glide to the first card of that colour.
            let target = match filter {
                Filter::Color(b) => self.list.iter().position(|i| i.bucket == b),
                _ => Some(0),
            };
            if let Some(i) = target.filter(|_| !self.list.is_empty()) {
                self.select(i);
                self.filter = filter;
            }
        } else {
            let keep = self.current_id();
            self.list.clear();
            self.rebuild(keep);
            // A colour chosen from another tab jumps straight to its group.
            if let Filter::Color(b) = filter {
                if let Some(i) = self.list.iter().position(|i| i.bucket == b) {
                    self.selected = i;
                    self.pos.snap(i as f32);
                }
                self.filter = filter;
            }
        }
        self.dirty = true;
    }

    pub fn apply_selected(&mut self) {
        if self.downloading.is_some() || self.removing.is_some() {
            return;
        }
        let Some(item) = self.list.get(self.selected).cloned() else { return };
        self.applied = Some((item.id.clone(), Instant::now()));
        self.dirty = true;
        if let Some(hit) = item.remote {
            let dest = self.cfg.download_dir().join(hit.file_name());
            if dest.is_file() {
                return self.queue_apply(dest);
            }
            self.downloading = Some(item.id);
            self.download(hit, dest);
        } else {
            self.queue_apply(item.path);
        }
    }

    pub fn queue_apply(&mut self, path: PathBuf) {
        // Mirrors what `apply` persists, so this window's lists stay current.
        if let Some(p) = path.to_str() {
            self.state.record(&self.output, p);
        }
        if let Some(tx) = &self.apply_tx {
            let _ = tx.send((path, self.output.clone()));
        }
        if self.filter == Filter::History && !self.recently_added {
            let keep = self.list.get(self.selected).map(|i| i.id.clone());
            self.rebuild(keep);
        }
        self.request_backdrop();
        if self.cfg.ui.close_on_apply {
            self.close();
        }
    }

    pub fn random(&mut self) {
        if self.list.len() > 1 {
            let seed = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.subsec_nanos() as usize);
            let next = (self.selected + 1 + seed % (self.list.len() - 1)) % self.list.len();
            self.select(next);
            self.apply_selected();
        }
    }

    pub fn toggle_favorite(&mut self) {
        if self.filter == Filter::Search || self.removing.is_some() {
            return;
        }
        let Some(item) = self.list.get(self.selected) else { return };
        let Some(path) = item.path.to_str().map(str::to_owned) else { return };
        let id = item.id.clone();
        let mut state = State::load();
        state.toggle_favorite(&path);
        if let Err(e) = state.save() {
            return self.show_message(format!("Could not save favourite: {e}"));
        }
        self.state.favorites = state.favorites;
        if self.filter == Filter::Favorites && !self.state.favorites.contains(&path) {
            self.removing = Some((id, Instant::now()));
        }
        self.dirty = true;
    }

    /// How much room card `id` still takes while it is being removed.
    pub fn presence(&self, id: &str, now: Instant) -> (f32, f32) {
        match &self.removing {
            Some((gone, start)) if gone == id => {
                let t = now.duration_since(*start).as_secs_f32();
                let fade = self.duration(140.0).max(0.001);
                let collapse = self.duration(200.0).max(0.001);
                (1.0 - super::motion::ease_out((t - fade) / collapse), 1.0 - (t / fade).min(1.0))
            }
            _ => (1.0, 1.0),
        }
    }

    fn advance_removal(&mut self, now: Instant) {
        let Some((id, start)) = self.removing.clone() else { return };
        let Some(i) = self.list.iter().position(|x| x.id == id) else {
            self.removing = None;
            return;
        };
        let age = now.duration_since(start).as_secs_f32();
        let fade = self.duration(140.0);
        // Glide to the neighbour while the slot closes.
        if age >= fade {
            let next = if i + 1 < self.list.len() { i + 1 } else { i.saturating_sub(1) };
            self.pos.target = next as f32;
        }
        if age >= fade + self.duration(200.0) {
            self.list.remove(i);
            if i < self.pos.target as usize {
                self.pos.target -= 1.0;
                self.pos.value -= 1.0;
            }
            self.selected =
                (self.pos.target.max(0.0) as usize).min(self.list.len().saturating_sub(1));
            self.pos.target = self.selected as f32;
            self.removing = None;
        }
    }

    /// Advances motion to `now`; true while anything is still moving.
    pub fn advance(&mut self, now: Instant) -> (f32, bool) {
        // After idling, one nominal frame rather than the whole pause.
        let dt = if self.animating {
            now.duration_since(self.last_frame).as_secs_f32().min(0.05)
        } else {
            1.0 / 120.0
        };
        self.last_frame = now;
        self.advance_removal(now);
        let dragging = matches!(self.drag, Some(Drag::Strip { moved: true, .. }));
        let omega = self.omega(17.0);
        let moving = !dragging && self.pos.step(dt, omega);
        (dt, moving || self.removing.is_some() || self.preview.is_some())
    }

    // ---- events -----------------------------------------------------------

    pub fn handle(&mut self, event: Event, painter: Option<&Painter>) {
        self.dirty = true;
        match event {
            Event::Thumb(d) => self.thumb_done(d, painter),
            Event::Ipc(ipc::Msg::Close) => self.close(),
            Event::Ipc(ipc::Msg::Set { .. }) => {}
            Event::SearchPage { generation, page, result } => {
                self.search_page(generation, page, result)
            }
            Event::Downloaded { generation, result } => {
                self.downloading = None;
                match result {
                    Ok(path) => {
                        self.add_download(&path);
                        if generation == self.search.generation {
                            self.queue_apply(path);
                        }
                    }
                    Err(e) => self.show_message(e),
                }
            }
            Event::Applied(Err(e)) => {
                self.state = State::load();
                self.show_message(e);
            }
            Event::Applied(Ok(())) => {}
            Event::PreviewFrame { id, pixels } => {
                if let (Some(v), Some(p)) = (&self.preview, painter) {
                    let spec = self.textures.spec;
                    if v.id == id {
                        let tex = crate::gfx::paint::upload_pixels(
                            &p.gl,
                            spec.w,
                            spec.h,
                            spec.compact,
                            &pixels,
                        );
                        if let Some(old) = self.preview_tex.replace(tex) {
                            p.delete(old);
                        }
                    }
                }
            }
            Event::Backdrop { w, h, rgba } => {
                if let Some(p) = painter
                    && let Some(old) = self.backdrop.replace(upload(&p.gl, w, h, &rgba))
                {
                    p.delete(old);
                }
            }
            Event::ClearMessage(id) => {
                if id == self.message_id {
                    self.message = None;
                }
            }
        }
    }

    /// Only needed when the compositor cannot blur for us.
    pub fn request_backdrop(&mut self) {
        if self.native_blur || !self.cfg.theme.blur {
            return;
        }
        let Some(path) = self.state.current_for(&self.output).map(PathBuf::from) else { return };
        let (tx, aspect) = (self.tx.clone(), self.size.0 / self.size.1.max(1.0));
        let cache_key = self.output.replace('*', "all");
        std::thread::spawn(move || {
            let source = if library::is_video(&path) {
                let cached = crate::config::cache_dir().join(format!("backdrop-{cache_key}"));
                thumbs::poster(&path, &cached)
            } else {
                Some(path)
            };
            let Some(full) = source.and_then(|p| thumbs::decode(&p)) else { return };
            let (w, h) = (160, (160.0 / aspect).round().max(1.0) as u32);
            let small = thumbs::cover(&full, w, h)
                .resize_exact(w, h, image::imageops::FilterType::Triangle)
                .into_rgba8();
            let rgba = image::imageops::blur(&small, 3.0).into_raw();
            let _ = tx.send(Event::Backdrop { w, h, rgba });
        });
    }

    fn thumb_done(&mut self, d: Done, painter: Option<&Painter>) {
        // Remote results get their colour from the thumbnail; local ones are indexed.
        if d.ok {
            if d.key.starts_with("wh-") {
                for item in
                    self.list.iter_mut().chain(&mut self.search.results).filter(|i| i.id == d.key)
                {
                    item.bucket = d.bucket;
                }
            } else {
                self.index.insert(&d.key, d.bucket);
            }
        }
        self.textures.done(&d, painter);
        let was_indexing = !self.indexing.is_empty();
        self.indexing.remove(&d.key);
        if was_indexing && self.indexing.is_empty() {
            // Colours are all known now: regroup once and remember them.
            for item in &mut self.images {
                item.bucket = self.index.bucket_for(&item.path, &item.id, &self.cfg);
            }
            model::sort_images(&mut self.images);
            self.index.save();
            if self.filter != Filter::Search {
                let keep = self.list.get(self.selected).map(|i| i.id.clone());
                self.rebuild(keep);
            }
        }
    }

    /// Makes a finished download part of the local library.
    fn add_download(&mut self, path: &std::path::Path) {
        let Some(e) = library::entry(path) else { return };
        let found = self.list.iter().chain(&self.search.results).find(|i| i.path == path);
        let bucket = found.map_or(library::MONOCHROME, |i| i.bucket);
        self.index.insert(&e.key, bucket);
        self.images.push(Item::local(e, bucket));
        model::sort_images(&mut self.images);
    }

    pub fn show_message(&mut self, text: String) {
        eprintln!("wallpaper-switcher: {text}");
        self.message = Some(text);
        self.message_id += 1;
        self.dirty = true;
        let (tx, id) = (self.tx.clone(), self.message_id);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(3500));
            let _ = tx.send(Event::ClearMessage(id));
        });
    }

    pub fn clear_message(&mut self) {
        self.message = None;
    }

    /// Text of the drawer at the left of the toolbar, and whether it spins.
    pub fn notification(&self) -> (String, bool) {
        let s = |t: &str| t.to_owned();
        if self.downloading.is_some() {
            return (s("Downloading wallpaper..."), true);
        }
        if let Some(m) = &self.message {
            return (m.clone(), false);
        }
        if self.filter == Filter::Search {
            if !self.cfg.ui.online_search {
                return (s("Online search is disabled"), false);
            }
            if !self.search.submitted {
                return (s("Press Enter to search"), false);
            }
            let slots = &self.textures.slots;
            let pending = self
                .list
                .iter()
                .any(|i| slots.get(&i.id).is_some_and(|s| s.tex.is_none() && !s.failed));
            return match (self.search.loading, self.list.is_empty()) {
                (true, true) => (s("Searching for wallpapers..."), true),
                (true, false) => (s("Loading more..."), true),
                (false, true) => (s("No wallpapers found"), false),
                _ if pending => (s("Loading previews..."), true),
                _ => (String::new(), false),
            };
        }
        if !self.indexing.is_empty() {
            return (s("Generating thumbnails..."), true);
        }
        if self.list.is_empty() {
            return (s("No wallpapers found"), false);
        }
        let label = match self.filter {
            Filter::Favorites => "Favorites",
            Filter::Video => "Videos",
            Filter::Color(b) => BUCKETS[b],
            _ => "",
        };
        (s(label), false)
    }

    pub fn close(&mut self) {
        if self.closing.is_none() {
            self.closing = Some(Instant::now());
            self.drag = None;
            self.stop_preview();
            self.dirty = true;
        }
    }

    /// Runs after the surface is gone: waits for an in-flight apply, then tidies
    /// the caches while nobody is watching.
    pub fn finish(&mut self) {
        self.apply_tx = None;
        if let Some(t) = self.apply_thread.take() {
            let _ = t.join();
        }
        self.index.save();
        thumbs::prune(self.cfg.thumbnails.cache_limit_mb);
    }

    pub fn stop_preview(&mut self) {
        self.preview = None;
    }

    pub fn toggle_preview(&mut self) {
        let Some(item) = self.list.get(self.selected) else { return };
        if self.preview.as_ref().is_some_and(|p| p.id == item.id) {
            return self.stop_preview();
        }
        let (tx, id) = (self.tx.clone(), item.id.clone());
        self.preview = Preview::start(&item.id, &item.path, self.textures.spec, move |pixels| {
            tx.send(Event::PreviewFrame { id: id.clone(), pixels }).is_ok()
        });
        if self.preview.is_none() {
            self.show_message("Video preview needs ffmpeg".into());
        }
    }
}
