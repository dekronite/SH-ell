//! Mouse, touchpad and keyboard. Toolbar buttons act on press, so they feel
//! immediate and a shaky click still counts; cards act on release, because the
//! same press may turn into a swipe.

use super::app::{Action, App, Drag};
use super::keys::{Command, Mods};
use super::model::Filter;
use crate::gfx::paint::Rect;
use std::time::Instant;

/// Pointer travel, in design pixels, before a press becomes a swipe.
const SLOP: f32 = 9.0;

impl App {
    /// The control under (x, y). Toolbar buttons get a little extra margin.
    pub fn hit(&self, x: f32, y: f32) -> Option<Action> {
        let pad = 3.0 * self.ui;
        let inside = |r: &Rect| r.contains(x, y);
        let near = |r: &Rect| {
            Rect::new(r.x - pad, r.y - pad, r.w + 2.0 * pad, r.h + 2.0 * pad).contains(x, y)
        };
        let exact = self.hits.iter().rev().find(|(r, a)| *a != Action::Bar && inside(r));
        let loose = || self.hits.iter().rev().find(|(r, a)| *a != Action::Bar && near(r));
        let bar = || self.hits.iter().find(|(r, a)| *a == Action::Bar && inside(r));
        exact.or_else(loose).or_else(bar).map(|(_, a)| a.clone())
    }

    pub fn card_at(&self, x: f32, y: f32) -> Option<usize> {
        let skew = self.geometry.skew;
        self.placed
            .iter()
            .rev()
            .find(|(_, r)| r.contains(x - skew * (y - (r.y + r.h / 2.0)), y))
            .map(|(i, _)| *i)
    }

    pub fn press(&mut self, x: f32, y: f32) {
        self.pointer = (x, y);
        if self.closing.is_some() {
            return;
        }
        self.dirty = true;
        match self.hit(x, y) {
            Some(Action::Bar) => self.drag = Some(Drag::Bar),
            Some(action) => {
                self.drag = Some(Drag::Bar);
                self.pressed = Some(action.clone());
                self.search.focused = action == Action::FocusSearch;
                self.act(action);
            }
            None => {
                self.search.focused = false;
                // Catch a gliding carousel.
                let from = self.pos.value;
                self.drag = Some(Drag::Strip { x, y, from, moved: false, samples: Vec::new() });
            }
        }
    }

    pub fn motion(&mut self, x: f32, y: f32) {
        self.pointer = (x, y);
        self.dirty = true;
        let ui = self.ui;
        let pitch = self.geometry.pitch() * ui;
        let last = self.list.len().saturating_sub(1) as f32;
        match &mut self.drag {
            Some(Drag::Bar) => {
                if let Some(action @ Action::Filter(_)) = self.hit(x, y)
                    && matches!(self.pressed, Some(Action::Filter(_)))
                    && self.pressed.as_ref() != Some(&action)
                {
                    self.pressed = Some(action.clone());
                    self.act(action);
                }
            }
            Some(Drag::Strip { x: sx, y: sy, from, moved, samples }) => {
                if !*moved {
                    if (x - *sx).abs() < SLOP * ui && (y - *sy).abs() < SLOP * ui {
                        return;
                    }
                    *moved = true;
                    // Start from here so the strip does not jump by the slop.
                    *sx = x;
                    *from = self.pos.value;
                }
                if self.removing.is_some() || self.list.is_empty() {
                    return;
                }
                let mut value = *from - (x - *sx) / pitch;
                // Rubber band past the ends.
                if value < 0.0 {
                    value *= 0.35;
                } else if value > last {
                    value = last + (value - last) * 0.35;
                }
                let now = Instant::now();
                samples.retain(|(t, _)| now.duration_since(*t).as_millis() < 100);
                samples.push((now, value));
                self.pos.value = value;
                self.pos.target = value;
                self.pos.velocity = 0.0;
                self.focus(value.round().clamp(0.0, last) as usize);
            }
            None => {}
        }
    }

    pub fn release(&mut self) {
        self.pressed = None;
        self.dirty = true;
        let Some(Drag::Strip { x, y, moved, samples, .. }) = self.drag.take() else { return };
        if !moved {
            match self.card_at(x, y) {
                Some(i) => {
                    self.select(i);
                    self.apply_selected();
                }
                None => self.close(),
            }
            return;
        }
        // Fling: carry the swipe's speed and land on a whole card.
        let velocity = match (samples.first(), samples.last()) {
            (Some(a), Some(b)) if b.0.elapsed().as_millis() < 80 => {
                let dt = b.0.duration_since(a.0).as_secs_f32();
                if dt > 0.01 { ((b.1 - a.1) / dt).clamp(-40.0, 40.0) } else { 0.0 }
            }
            _ => 0.0,
        };
        let last = self.list.len().saturating_sub(1) as f32;
        let target = (self.pos.value + velocity * 0.16).round().clamp(0.0, last);
        self.pos.velocity = velocity;
        self.pos.target = target;
        self.focus(target as usize);
    }

    /// `notches` are wheel detents (or the touchpad equivalent); positive is forward.
    pub fn scroll(&mut self, notches: f32) {
        if self.closing.is_some() || notches == 0.0 {
            return;
        }
        if self.wheel * notches < 0.0 {
            self.wheel = 0.0;
        }
        self.wheel += notches;
        let whole = self.wheel.trunc();
        if whole == 0.0 {
            return;
        }
        self.wheel -= whole;
        self.dirty = true;
        // Over the toolbar the wheel walks through the filters.
        if self.bar_rect.contains(self.pointer.0, self.pointer.1) {
            self.set_filter(self.filter.cycle(whole.signum() as isize));
        } else {
            self.step(whole as isize);
        }
    }

    fn act(&mut self, action: Action) {
        match action {
            Action::Filter(f) => self.set_filter(f),
            Action::ToggleSearch => {
                let next = if self.filter == Filter::Search { Filter::All } else { Filter::Search };
                self.set_filter(next);
            }
            Action::ClearSearch => {
                self.search.query.clear();
                self.search.submitted = false;
                self.search.focused = true;
            }
            Action::Submit => self.submit_search(),
            Action::Recent(added) => {
                if added != self.recently_added {
                    self.recently_added = added;
                    self.list.clear();
                    self.rebuild(None);
                }
            }
            Action::ToggleMonitors => self.monitors_open = !self.monitors_open,
            Action::Monitor(name) => {
                self.output = name;
                self.request_backdrop();
            }
            Action::Favorite(i) => {
                self.select(i);
                self.toggle_favorite();
            }
            Action::Preview(i) => {
                self.select(i);
                self.toggle_preview();
            }
            Action::FocusSearch | Action::Bar => {}
        }
    }

    /// `name` is the XKB key name, `text` what the key would type.
    pub fn key(&mut self, name: &str, mods: Mods, text: Option<&str>) {
        if self.closing.is_some() {
            return;
        }
        self.dirty = true;
        let plain = !(mods.ctrl || mods.alt || mods.logo);
        let printable =
            text.filter(|t| plain && t.chars().all(|c| !c.is_control()) && !t.is_empty());
        let command = self.keymap.get(mods, name);
        if self.search.focused && self.filter == Filter::Search {
            match (name, printable) {
                ("Escape", _) => self.search.focused = false,
                ("Return" | "KP_Enter", _) => self.submit_search(),
                ("BackSpace", _) => self.erase_search(mods.ctrl),
                ("u", None) if mods.ctrl => self.erase_search(true),
                (_, Some(t)) => self.type_search(t),
                _ => {
                    if let Some(c @ (Command::NextFilter | Command::PreviousFilter)) = command {
                        self.run(c)
                    }
                }
            }
            return;
        }
        match command {
            Some(c) => self.run(c),
            // Typing on the search tab goes straight into the box.
            None if self.filter == Filter::Search => {
                if let Some(t) = printable {
                    self.search.focused = true;
                    self.type_search(t);
                }
            }
            None => {}
        }
    }

    fn run(&mut self, command: Command) {
        match command {
            Command::Left => self.step(-1),
            Command::Right => self.step(1),
            Command::First => self.select(0),
            Command::Last => self.select(self.list.len().saturating_sub(1)),
            Command::Apply => self.apply_selected(),
            Command::Close => self.close(),
            Command::Favorite => self.toggle_favorite(),
            Command::Random => self.random(),
            Command::Search => {
                self.set_filter(Filter::Search);
                self.search.focused = true;
            }
            Command::NextFilter => self.set_filter(self.filter.cycle(1)),
            Command::PreviousFilter => self.set_filter(self.filter.cycle(-1)),
        }
    }
}
