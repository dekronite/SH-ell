use crate::config::{rgb, rgb255, Config};
use crate::weather::{self, describe, Icon, Snapshot};
use chrono::{Datelike, Duration, Local, NaiveDate, NaiveDateTime, Timelike};
use gtk::gio::prelude::ListModelExt as _;
use gtk::{cairo, gdk, glib, prelude::*};
use gtk4 as gtk;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::Rc;

type Rgb = (f64, f64, f64);

// ------------------------------------------------------------- drawing

fn set_class(w: &impl IsA<gtk::Widget>, name: &str, on: bool) {
    if on {
        w.add_css_class(name);
    } else {
        w.remove_css_class(name);
    }
}

fn rrect(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, 3.0 * PI / 2.0);
    cr.close_path();
}

/// Centres text using a monospace advance estimate (no font measuring needed).
fn text_c(cr: &cairo::Context, s: &str, x: f64, y: f64, size: f64) {
    let w = s.chars().count() as f64 * size * 0.6;
    cr.move_to(x - w / 2.0, y);
    let _ = cr.show_text(s);
}

fn cloud(cr: &cairo::Context, cx: f64, cy: f64, s: f64) {
    cr.new_path();
    cr.new_sub_path();
    cr.arc(cx - 0.20 * s, cy + 0.08 * s, 0.16 * s, 0.0, 2.0 * PI);
    cr.new_sub_path();
    cr.arc(cx - 0.02 * s, cy - 0.02 * s, 0.22 * s, 0.0, 2.0 * PI);
    cr.new_sub_path();
    cr.arc(cx + 0.20 * s, cy + 0.08 * s, 0.16 * s, 0.0, 2.0 * PI);
    cr.rectangle(cx - 0.20 * s, cy + 0.08 * s, 0.40 * s, 0.16 * s);
    let _ = cr.fill();
}

fn sun(cr: &cairo::Context, x: f64, y: f64, r: f64) {
    cr.new_path();
    cr.arc(x, y, r, 0.0, 2.0 * PI);
    let _ = cr.fill();
    for i in 0..8 {
        let a = i as f64 * PI / 4.0;
        cr.move_to(x + a.cos() * r * 1.45, y + a.sin() * r * 1.45);
        cr.line_to(x + a.cos() * r * 1.85, y + a.sin() * r * 1.85);
    }
    let _ = cr.stroke();
}

fn draw_icon(cr: &cairo::Context, icon: Icon, cx: f64, cy: f64, s: f64, c: Rgb) {
    cr.set_source_rgba(c.0, c.1, c.2, 1.0);
    cr.set_line_width((s * 0.08).max(1.2));
    cr.set_line_cap(cairo::LineCap::Round);
    match icon {
        Icon::Sun => sun(cr, cx, cy, s * 0.2),
        Icon::PartlyCloudy => {
            sun(cr, cx + 0.16 * s, cy - 0.14 * s, s * 0.14);
            cloud(cr, cx - 0.04 * s, cy + 0.08 * s, s * 0.85);
        }
        Icon::Cloud => cloud(cr, cx, cy, s),
        Icon::Rain => {
            cloud(cr, cx, cy - 0.12 * s, s * 0.9);
            for i in -1..=1 {
                let x = cx + i as f64 * 0.17 * s;
                cr.move_to(x, cy + 0.2 * s);
                cr.line_to(x - 0.05 * s, cy + 0.36 * s);
            }
            let _ = cr.stroke();
        }
        Icon::Snow => {
            cloud(cr, cx, cy - 0.12 * s, s * 0.9);
            for i in -1..=1 {
                cr.new_sub_path();
                cr.arc(cx + i as f64 * 0.17 * s, cy + 0.30 * s, 0.04 * s, 0.0, 2.0 * PI);
            }
            let _ = cr.fill();
        }
        Icon::Storm => {
            cloud(cr, cx, cy - 0.12 * s, s * 0.9);
            cr.move_to(cx + 0.04 * s, cy + 0.14 * s);
            cr.line_to(cx - 0.10 * s, cy + 0.32 * s);
            cr.line_to(cx - 0.01 * s, cy + 0.32 * s);
            cr.line_to(cx - 0.06 * s, cy + 0.46 * s);
            cr.line_to(cx + 0.12 * s, cy + 0.24 * s);
            cr.line_to(cx + 0.03 * s, cy + 0.24 * s);
            cr.close_path();
            let _ = cr.fill();
        }
        Icon::Fog => {
            for i in -1..=1 {
                let y = cy + i as f64 * 0.16 * s;
                cr.move_to(cx - 0.3 * s, y);
                cr.line_to(cx + 0.3 * s, y);
            }
            let _ = cr.stroke();
        }
        Icon::Wind => {
            for (dy, len) in [(-0.16, 0.55), (0.0, 0.66), (0.16, 0.45)] {
                cr.move_to(cx - 0.32 * s, cy + dy * s);
                cr.line_to(cx - 0.32 * s + len * s, cy + dy * s);
            }
            let _ = cr.stroke();
        }
        Icon::Drop => {
            cr.move_to(cx, cy - 0.30 * s);
            cr.curve_to(cx + 0.26 * s, cy + 0.04 * s, cx + 0.20 * s, cy + 0.30 * s, cx, cy + 0.30 * s);
            cr.curve_to(cx - 0.20 * s, cy + 0.30 * s, cx - 0.26 * s, cy + 0.04 * s, cx, cy - 0.30 * s);
            let _ = cr.fill();
        }
        Icon::Thermo => {
            cr.set_line_width(s * 0.14);
            cr.move_to(cx, cy - 0.30 * s);
            cr.line_to(cx, cy + 0.12 * s);
            let _ = cr.stroke();
            cr.new_sub_path();
            cr.arc(cx, cy + 0.20 * s, 0.14 * s, 0.0, 2.0 * PI);
            let _ = cr.fill();
        }
    }
}

#[derive(Clone)]
struct IconArea {
    area: gtk::DrawingArea,
    icon: Rc<Cell<Icon>>,
}

impl IconArea {
    fn new(size: i32, icon: Icon, color: Rgb) -> Self {
        let cell = Rc::new(Cell::new(icon));
        let area = gtk::DrawingArea::new();
        area.set_content_width(size);
        area.set_content_height(size);
        let c = cell.clone();
        area.set_draw_func(move |_, cr, w, h| {
            draw_icon(cr, c.get(), w as f64 / 2.0, h as f64 / 2.0, w.min(h) as f64, color);
        });
        Self { area, icon: cell }
    }

    fn set(&self, icon: Icon) {
        if self.icon.get() != icon {
            self.icon.set(icon);
            self.area.queue_draw();
        }
    }
}

struct FanPill {
    time: String,
    temp: String,
    icon: Icon,
    active: bool,
}

#[derive(Default)]
struct DrawData {
    frac: Option<f64>,
    pills: Vec<FanPill>,
}

struct Tile {
    button: gtk::Button,
    name: gtk::Label,
    icon: IconArea,
    bar: gtk::Box,
    temp: gtk::Label,
}

// ------------------------------------------------------------ widgets

fn label(text: &str, classes: &[&str]) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    for c in classes {
        l.add_css_class(c);
    }
    l
}

fn nav(text: &str) -> gtk::Button {
    let b = gtk::Button::with_label(text);
    b.add_css_class("nav");
    b.set_focus_on_click(false);
    b
}

pub struct Ui {
    cfg: Config,
    root: gtk::Box,
    snap: RefCell<Option<Snapshot>>,
    month: Cell<(i32, u32)>,
    day: Cell<usize>,
    last_min: Cell<u32>,
    draw: Rc<RefCell<DrawData>>,
    // calendar
    prev_m: gtk::Button,
    next_m: gtk::Button,
    month_label: gtk::Label,
    cells: Vec<gtk::Label>,
    // centre
    clock: gtk::Label,
    date: gtk::Label,
    rise: gtk::Label,
    sunset: gtk::Label,
    arc: gtk::DrawingArea,
    fan: gtk::DrawingArea,
    // right
    prev_d: gtk::Button,
    next_d: gtk::Button,
    day_name: gtk::Label,
    temp: gtk::Label,
    city: gtk::Label,
    cond: gtk::Label,
    tiles: Vec<Tile>,
    metrics: Vec<gtk::Label>,
}

impl Ui {
    fn new(cfg: &Config) -> Rc<Ui> {
        let a = &cfg.appearance;
        let (text, muted, accent) = (rgb(&a.text), rgb(&a.muted), rgb(&a.accent));
        let family = a.font_family.clone();
        let draw = Rc::new(RefCell::new(DrawData::default()));
        let today = Local::now();

        // ---- calendar panel
        let prev_m = nav("‹");
        let next_m = nav("›");
        let month_label = label("", &["month"]);
        month_label.set_hexpand(true);
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        head.append(&prev_m);
        head.append(&month_label);
        head.append(&next_m);

        let grid = gtk::Grid::new();
        grid.set_row_spacing(4);
        grid.set_column_spacing(4);
        let dow: [&str; 7] = if cfg.calendar.week_starts_monday {
            ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
        } else {
            ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"]
        };
        for (i, d) in dow.iter().enumerate() {
            let l = label(d, &["dow", "muted"]);
            l.set_size_request(34, 24);
            grid.attach(&l, i as i32, 0, 1, 1);
        }
        let mut cells = Vec::new();
        for r in 0..6 {
            for c in 0..7 {
                let l = label("", &["day"]);
                l.set_size_request(34, 32);
                grid.attach(&l, c, r + 1, 1, 1);
                cells.push(l);
            }
        }
        let cal = gtk::Box::new(gtk::Orientation::Vertical, 10);
        cal.add_css_class("panel");
        cal.set_valign(gtk::Align::Center);
        cal.append(&head);
        cal.append(&grid);

        // ---- centre: arc + clock + forecast fan
        let arc = gtk::DrawingArea::new();
        arc.set_content_width(390);
        arc.set_content_height(200);
        {
            let d = draw.clone();
            arc.set_draw_func(move |_, cr, w, h| {
                let (w, h) = (w as f64, h as f64);
                let (cx, cy) = (w / 2.0, h - 16.0);
                let r = (w / 2.0 - 16.0).min(h - 24.0);
                cr.set_line_cap(cairo::LineCap::Round);
                cr.set_line_width(6.0);
                cr.set_source_rgba(accent.0, accent.1, accent.2, 0.22);
                cr.arc(cx, cy, r, PI, 2.0 * PI);
                let _ = cr.stroke();
                if let Some(f) = d.borrow().frac {
                    cr.set_source_rgba(accent.0, accent.1, accent.2, 1.0);
                    if f > 0.0 {
                        cr.arc(cx, cy, r, PI, PI + f * PI);
                        let _ = cr.stroke();
                    }
                    if f > 0.0 && f < 1.0 {
                        let ang = PI + f * PI;
                        cr.new_sub_path();
                        cr.arc(cx + r * ang.cos(), cy + r * ang.sin(), 8.0, 0.0, 2.0 * PI);
                        let _ = cr.fill();
                    }
                }
            });
        }
        let clock = label("--:--:--", &["clock"]);
        let date = label("", &["date", "muted"]);
        let cbox = gtk::Box::new(gtk::Orientation::Vertical, 0);
        cbox.set_halign(gtk::Align::Center);
        cbox.set_valign(gtk::Align::End);
        cbox.set_margin_bottom(6);
        cbox.append(&clock);
        cbox.append(&date);
        let rise = label("", &["small", "muted"]);
        rise.set_halign(gtk::Align::Start);
        rise.set_valign(gtk::Align::End);
        let sunset = label("", &["small", "muted"]);
        sunset.set_halign(gtk::Align::End);
        sunset.set_valign(gtk::Align::End);
        let overlay = gtk::Overlay::new();
        overlay.set_child(Some(&arc));
        overlay.add_overlay(&cbox);
        overlay.add_overlay(&rise);
        overlay.add_overlay(&sunset);

        let fan = gtk::DrawingArea::new();
        fan.set_content_width(440);
        fan.set_content_height(120);
        {
            let d = draw.clone();
            fan.set_draw_func(move |_, cr, w, h| {
                let (w, h) = (w as f64, h as f64);
                let data = d.borrow();
                let n = data.pills.len();
                if n == 0 {
                    return;
                }
                let mid = (n as f64 - 1.0) / 2.0;
                let step = (w - 70.0) / (n.max(2) as f64 - 1.0);
                cr.select_font_face(&family, cairo::FontSlant::Normal, cairo::FontWeight::Bold);
                for (i, p) in data.pills.iter().enumerate() {
                    let k = i as f64 - mid;
                    let x = 35.0 + step * i as f64;
                    let y = h * 0.5 + k * k * 1.4 - if p.active { 6.0 } else { 0.0 };
                    let (pw, ph) = if p.active { (58.0, 80.0) } else { (50.0, 68.0) };
                    let _ = cr.save();
                    cr.translate(x, y);
                    cr.rotate(k * 3.4_f64.to_radians());
                    rrect(cr, -pw / 2.0, -ph / 2.0, pw, ph, 11.0);
                    if p.active {
                        cr.set_source_rgba(accent.0, accent.1, accent.2, 1.0);
                    } else {
                        cr.set_source_rgba(0.06, 0.05, 0.09, 0.85);
                    }
                    let _ = cr.fill();
                    let ink = if p.active { (0.08, 0.07, 0.11) } else { text };
                    cr.set_source_rgba(ink.0, ink.1, ink.2, 1.0);
                    cr.set_font_size(11.0);
                    text_c(cr, &p.time, 0.0, -ph / 2.0 + 17.0, 11.0);
                    draw_icon(cr, p.icon, 0.0, 2.0, 24.0, ink);
                    cr.set_source_rgba(ink.0, ink.1, ink.2, 1.0);
                    cr.set_font_size(13.0);
                    text_c(cr, &p.temp, 0.0, ph / 2.0 - 10.0, 13.0);
                    let _ = cr.restore();
                }
            });
        }
        let centre = gtk::Box::new(gtk::Orientation::Vertical, 6);
        centre.set_valign(gtk::Align::Center);
        centre.append(&overlay);
        centre.append(&fan);

        // ---- right panel
        let prev_d = nav("‹");
        let next_d = nav("›");
        let day_name = label("", &["month"]);
        day_name.set_hexpand(true);
        let rhead = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        rhead.append(&prev_d);
        rhead.append(&day_name);
        rhead.append(&next_d);

        let temp = label("--", &["big-temp"]);
        temp.set_halign(gtk::Align::End);
        let city = label("", &["city"]);
        city.set_halign(gtk::Align::End);
        let cond = label("", &["muted"]);
        cond.set_halign(gtk::Align::End);

        let strip = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        strip.set_homogeneous(true);
        let mut tiles = Vec::new();
        for _ in 0..5 {
            let button = gtk::Button::new();
            button.add_css_class("tile");
            button.set_focus_on_click(false);
            let col = gtk::Box::new(gtk::Orientation::Vertical, 4);
            col.set_halign(gtk::Align::Center);
            let name = label("", &["tile-name"]);
            let icon = IconArea::new(22, Icon::Cloud, text);
            let bar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            bar.add_css_class("bar");
            bar.set_size_request(16, 4);
            bar.set_halign(gtk::Align::Center);
            let t = label("", &["tile-temp"]);
            col.append(&name);
            col.append(&icon.area);
            col.append(&bar);
            col.append(&t);
            button.set_child(Some(&col));
            strip.append(&button);
            tiles.push(Tile { button, name, icon, bar, temp: t });
        }

        let mgrid = gtk::Grid::new();
        mgrid.set_row_spacing(8);
        mgrid.set_column_spacing(8);
        mgrid.set_column_homogeneous(true);
        let kinds = [(Icon::Wind, "Wind"), (Icon::Drop, "Humid"), (Icon::Drop, "Rain"), (Icon::Thermo, "Feels")];
        let mut metrics = Vec::new();
        for (i, (icon, cap)) in kinds.iter().enumerate() {
            let ic = IconArea::new(20, *icon, muted);
            let val = label("--", &["metric-value"]);
            val.set_halign(gtk::Align::Start);
            let c = label(cap, &["metric-cap", "muted"]);
            c.set_halign(gtk::Align::Start);
            let v = gtk::Box::new(gtk::Orientation::Vertical, 0);
            v.append(&val);
            v.append(&c);
            let b = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            b.add_css_class("metric");
            b.append(&ic.area);
            b.append(&v);
            mgrid.attach(&b, (i % 2) as i32, (i / 2) as i32, 1, 1);
            metrics.push(val);
        }

        let right = gtk::Box::new(gtk::Orientation::Vertical, 8);
        right.set_size_request(330, -1);
        right.append(&rhead);
        right.append(&temp);
        right.append(&city);
        right.append(&cond);
        right.append(&strip);
        right.append(&mgrid);

        let root = gtk::Box::new(gtk::Orientation::Horizontal, 28);
        root.add_css_class("root");
        root.append(&cal);
        root.append(&centre);
        root.append(&right);

        let ui = Rc::new(Ui {
            cfg: cfg.clone(),
            root,
            snap: RefCell::new(None),
            month: Cell::new((today.year(), today.month())),
            day: Cell::new(0),
            last_min: Cell::new(99),
            draw,
            prev_m,
            next_m,
            month_label,
            cells,
            clock,
            date,
            rise,
            sunset,
            arc,
            fan,
            prev_d,
            next_d,
            day_name,
            temp,
            city,
            cond,
            tiles,
            metrics,
        });
        ui.wire();
        ui
    }

    fn wire(self: &Rc<Self>) {
        let u = self.clone();
        self.prev_m.connect_clicked(move |_| u.shift_month(-1));
        let u = self.clone();
        self.next_m.connect_clicked(move |_| u.shift_month(1));
        let u = self.clone();
        self.prev_d.connect_clicked(move |_| u.shift_day(-1));
        let u = self.clone();
        self.next_d.connect_clicked(move |_| u.shift_day(1));
        for (i, t) in self.tiles.iter().enumerate() {
            let u = self.clone();
            t.button.connect_clicked(move |_| {
                u.day.set(i);
                u.update_weather();
            });
        }
    }

    // ---- state changes
    fn shift_month(&self, delta: i32) {
        let (y, m) = self.month.get();
        let idx = y * 12 + (m as i32 - 1) + delta;
        self.month.set((idx.div_euclid(12), (idx.rem_euclid(12) + 1) as u32));
        self.update_calendar();
    }

    fn shift_day(&self, delta: i32) {
        let n = (self.day.get() as i32 + delta).clamp(0, 6) as usize;
        self.day.set(n);
        self.update_weather();
    }

    fn set_snapshot(&self, s: Snapshot, save: bool) {
        if save {
            weather::save_cache(&s);
        }
        *self.snap.borrow_mut() = Some(s);
        self.update_weather();
        self.update_dynamic();
    }

    fn set_offline(&self) {
        if self.snap.borrow().is_none() {
            self.cond.set_text("offline");
            self.city.set_text("no data");
        }
    }

    fn refresh_all(&self) {
        self.update_calendar();
        self.update_weather();
        self.update_dynamic();
        self.tick();
    }

    fn fmt_time(&self, t: NaiveDateTime) -> String {
        if self.cfg.h12() {
            t.format("%-I:%M %p").to_string()
        } else {
            t.format("%H:%M").to_string()
        }
    }

    // ---- updates
    fn tick(&self) {
        let now = Local::now();
        let fmt = if self.cfg.h12() { "%I:%M:%S" } else { "%H:%M:%S" };
        self.clock.set_text(&now.format(fmt).to_string());
        self.date.set_text(&now.format("%A, %B %-d").to_string());
        let minute = now.minute();
        if minute != self.last_min.get() {
            self.last_min.set(minute);
            self.update_dynamic();
            if now.hour() == 0 && minute == 0 {
                self.month.set((now.year(), now.month()));
                self.update_calendar();
            }
        }
    }

    fn update_calendar(&self) {
        let (y, m) = self.month.get();
        let Some(first) = NaiveDate::from_ymd_opt(y, m, 1) else { return };
        self.month_label.set_text(&first.format("%B %Y").to_string().to_uppercase());
        let lead = if self.cfg.calendar.week_starts_monday {
            first.weekday().num_days_from_monday()
        } else {
            first.weekday().num_days_from_sunday()
        } as i64;
        let start = first - Duration::days(lead);
        let today = Local::now().date_naive();
        for (i, l) in self.cells.iter().enumerate() {
            let d = start + Duration::days(i as i64);
            let other = d.month() != m;
            if other && !self.cfg.calendar.show_overflow_days {
                l.set_text("");
            } else {
                l.set_text(&d.day().to_string());
            }
            set_class(l, "muted", other);
            set_class(l, "today", d == today);
        }
    }

    fn update_weather(&self) {
        let snap = self.snap.borrow();
        let Some(s) = snap.as_ref() else { return };
        let imperial = self.cfg.imperial();
        let unit = if imperial { "°F" } else { "°C" };
        let speed = if imperial { "mph" } else { "km/h" };
        let idx = self.day.get();

        if let Some(v) = s.day_view(idx) {
            self.day_name.set_text(&v.label.to_uppercase());
            self.temp.set_text(&format!("{:.1}{}", v.temp, unit));
            self.city.set_text(&s.city);
            self.cond.set_text(describe(v.code).0);
            let vals = [
                format!("{:.0} {}", v.wind, speed),
                format!("{:.0}%", v.humidity),
                format!("{:.0}%", v.rain),
                format!("{:.1}°", v.feels),
            ];
            for (l, val) in self.metrics.iter().zip(vals.iter()) {
                l.set_text(val);
            }
        }

        for (i, t) in self.tiles.iter().enumerate() {
            let Some(d) = s.daily.get(i) else { continue };
            let name = NaiveDate::parse_from_str(&d.date, "%Y-%m-%d")
                .map(|x| x.format("%a").to_string())
                .unwrap_or_default();
            t.name.set_text(&name);
            t.icon.set(describe(d.code).1);
            t.temp.set_text(&format!("{:.0}°", d.hi));
            let c = if imperial { (d.hi - 32.0) / 1.8 } else { d.hi };
            let w = (8.0 + (d.hi - d.lo).abs() * 2.5).clamp(8.0, 30.0) as i32;
            t.bar.set_size_request(w, 4);
            set_class(&t.bar, "cold", c < 5.0);
            set_class(&t.bar, "mild", (5.0..15.0).contains(&c));
            set_class(&t.bar, "warm", c >= 15.0);
            set_class(&t.button, "selected", i == idx);
        }
    }

    /// Sun position, sunrise/sunset labels and the forecast fan (runs once a minute).
    fn update_dynamic(&self) {
        let now = Local::now().naive_local();
        {
            let snap = self.snap.borrow();
            let mut d = self.draw.borrow_mut();
            d.frac = None;
            d.pills.clear();
            if let Some(s) = snap.as_ref() {
                let parse = |x: &str| NaiveDateTime::parse_from_str(x, "%Y-%m-%dT%H:%M").ok();
                if let Some(day) = s.daily.first() {
                    if let (Some(r), Some(st)) = (parse(&day.sunrise), parse(&day.sunset)) {
                        let total = (st - r).num_seconds().max(1) as f64;
                        d.frac = Some(((now - r).num_seconds() as f64 / total).clamp(0.0, 1.0));
                        self.rise.set_text(&self.fmt_time(r));
                        self.sunset.set_text(&self.fmt_time(st));
                    }
                }
                let step = self.cfg.weather.step_hours.clamp(1, 6) as i64;
                let base_h = (now.hour() as i64 / step) * step;
                if let Some(base) = now.date().and_hms_opt(base_h as u32, 0, 0) {
                    for i in 0..8 {
                        let t = base + Duration::hours(step * (i - 1));
                        if let Some(h) = s.hour_at(t) {
                            d.pills.push(FanPill {
                                time: self.fmt_time(t),
                                temp: format!("{:.1}°", h.temp),
                                icon: describe(h.code).1,
                                active: i == 1,
                            });
                        }
                    }
                }
            }
        }
        self.arc.queue_draw();
        self.fan.queue_draw();
    }
}

// ------------------------------------------------------------- window

fn install_css(cfg: &Config) {
    let a = &cfg.appearance;
    let (r, g, b) = rgb255(&a.base_color);
    let css = include_str!("../style.css")
        .replace("$panel_opacity", &a.panel_opacity.to_string())
        .replace("$opacity", &a.opacity.to_string())
        .replace("$base_rgb", &format!("{r},{g},{b}"))
        .replace("$font", &a.font_family)
        .replace("$fs", &a.font_size.to_string())
        .replace("$text", &a.text)
        .replace("$muted", &a.muted)
        .replace("$accent", &a.accent)
        .replace("$pradius", &a.panel_radius.to_string())
        .replace("$radius", &a.border_radius.to_string());
    let provider = gtk::CssProvider::new();
    provider.load_from_string(&css);
    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn apply_layer(win: &gtk::ApplicationWindow, cfg: &Config) {
    let g = &cfg.general;
    win.init_layer_shell();
    win.set_namespace(Some(&g.namespace));
    win.set_layer(match g.layer.as_str() {
        "background" => Layer::Background,
        "top" => Layer::Top,
        "overlay" => Layer::Overlay,
        _ => Layer::Bottom,
    });
    win.set_keyboard_mode(KeyboardMode::OnDemand);

    let edges: &[Edge] = match g.anchor.as_str() {
        "top" => &[Edge::Top],
        "bottom" => &[Edge::Bottom],
        "left" => &[Edge::Left],
        "right" => &[Edge::Right],
        "top-left" => &[Edge::Top, Edge::Left],
        "top-right" => &[Edge::Top, Edge::Right],
        "bottom-left" => &[Edge::Bottom, Edge::Left],
        "bottom-right" => &[Edge::Bottom, Edge::Right],
        _ => &[], // centre
    };
    for e in edges {
        win.set_anchor(*e, true);
    }
    win.set_margin(Edge::Top, g.margin_top);
    win.set_margin(Edge::Right, g.margin_right);
    win.set_margin(Edge::Bottom, g.margin_bottom);
    win.set_margin(Edge::Left, g.margin_left);

    if g.monitor >= 0 {
        if let Some(display) = gdk::Display::default() {
            if let Some(obj) = display.monitors().item(g.monitor as u32) {
                if let Ok(m) = obj.downcast::<gdk::Monitor>() {
                    win.set_monitor(Some(&m));
                }
            }
        }
    }
}

pub fn build(app: &gtk::Application, cfg: Config) {
    install_css(&cfg);

    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .decorated(false)
        .resizable(false)
        .build();
    window.add_css_class("skyline");
    apply_layer(&window, &cfg);

    let ui = Ui::new(&cfg);
    window.set_child(Some(&ui.root));

    // keybinds (need keyboard focus: click the widget first)
    {
        let ui = ui.clone();
        let app = app.clone();
        let kb = cfg.keybinds.clone();
        let key = gtk::EventControllerKey::new();
        key.connect_key_pressed(move |_, keyval, _, _| {
            let name = keyval.name().map(|s| s.to_string()).unwrap_or_default();
            let is = |bind: &str| name.eq_ignore_ascii_case(bind);
            if is(&kb.close) {
                app.quit();
            } else if is(&kb.prev_month) {
                ui.shift_month(-1);
            } else if is(&kb.next_month) {
                ui.shift_month(1);
            } else if is(&kb.prev_day) {
                ui.shift_day(-1);
            } else if is(&kb.next_day) {
                ui.shift_day(1);
            } else {
                return glib::Propagation::Proceed;
            }
            glib::Propagation::Stop
        });
        window.add_controller(key);
    }

    // cached data first, network only when stale
    let interval = cfg.weather.refresh_minutes.max(5);
    let mut fresh = false;
    if let Some(s) = weather::load_cache(&cfg) {
        fresh = s.age_secs() < (interval * 60) as i64;
        ui.set_snapshot(s, false);
    }
    ui.refresh_all();

    let (tx, rx) = async_channel::unbounded::<Result<Snapshot, String>>();
    {
        let ui = ui.clone();
        glib::spawn_future_local(async move {
            while let Ok(msg) = rx.recv().await {
                match msg {
                    Ok(s) => ui.set_snapshot(s, true),
                    Err(e) => {
                        eprintln!("weather: {e}");
                        ui.set_offline();
                    }
                }
            }
        });
    }

    let fetch: Rc<dyn Fn()> = {
        let ui = ui.clone();
        let cfg = cfg.clone();
        Rc::new(move || {
            let prev = ui.snap.borrow().clone();
            let (cfg, tx) = (cfg.clone(), tx.clone());
            std::thread::spawn(move || {
                let _ = tx.send_blocking(weather::fetch(&cfg, prev.as_ref()));
            });
        })
    };
    if !fresh {
        fetch();
    }
    {
        let fetch = fetch.clone();
        glib::timeout_add_seconds_local((interval * 60) as u32, move || {
            fetch();
            glib::ControlFlow::Continue
        });
    }
    {
        let ui = ui.clone();
        glib::timeout_add_seconds_local(1, move || {
            ui.tick();
            glib::ControlFlow::Continue
        });
    }

    window.present();
}
