//! The Skyline panel: calendar, clock and weather.

use crate::draw::{self, Canvas, Rect};
use crate::icons::Icon;
use crate::time;
use serde_json::{Value, json};

#[derive(Clone, Copy)]
pub enum Press {
    Month(i64),
    Day(i64),
    SelectDay(usize),
}

pub struct Skyline {
    settings: Value,
    weather: Value,
    status: &'static str,
    month: i64,
    day: usize,
    pub asked: std::time::Instant,
}

const PAD: f32 = 20.0;
const GAP: f32 = 28.0;
const WIDTHS: [f32; 3] = [262.0, 368.0, 280.0];
const HEIGHTS: [f32; 3] = [270.0, 278.0, 326.0];

impl Skyline {
    pub fn new() -> Skyline {
        Skyline {
            settings: json!({
                "h12": false, "imperial": false, "weekStartsMonday": true, "showOverflowDays": true,
                "stepHours": 3, "refreshSecs": 1200,
                "keys": {"close": "Escape", "prevMonth": "Left", "nextMonth": "Right",
                         "prevDay": "Up", "nextDay": "Down"}
            }),
            weather: Value::Null,
            status: "loading",
            month: 0,
            day: 0,
            asked: std::time::Instant::now(),
        }
    }

    pub fn refresh_due(&self) -> bool {
        let every = self.settings["refreshSecs"].as_u64().unwrap_or(1200).max(300);
        self.asked.elapsed().as_secs() >= every
    }

    pub fn read(&mut self, message: Option<Value>) {
        let Some(mut m) = message else {
            self.status = "offline";
            return;
        };
        if m["settings"].is_object() {
            self.settings = m["settings"].take();
        }
        if m["weather"].is_object() {
            self.weather = m["weather"].take();
        }
        self.status = if m["error"].is_string() {
            "offline"
        } else if m["loading"] == true {
            "loading"
        } else {
            ""
        };
    }

    /// Columns side by side, fewer where the screen is too narrow.
    fn columns(max_width: f32) -> usize {
        let sum = |n: usize| WIDTHS[..n].iter().sum::<f32>() + GAP * (n - 1) as f32 + 2.0 * PAD;
        if max_width >= sum(3) { 3 } else if max_width >= WIDTHS[1] + WIDTHS[2] + GAP + 2.0 * PAD { 2 } else { 1 }
    }

    /// Where each column goes, and the panel's size.
    fn layout(max_width: f32) -> ([(f32, f32); 3], f32, f32) {
        match Self::columns(max_width) {
            3 => {
                let h = HEIGHTS[2];
                let mut x = PAD;
                let at = [0, 1, 2].map(|i| {
                    let here = (x, PAD + (h - HEIGHTS[i]) / 2.0);
                    x += WIDTHS[i] + GAP;
                    here
                });
                (at, x - GAP + PAD, h + 2.0 * PAD)
            }
            2 => {
                let w = WIDTHS[1] + WIDTHS[2] + GAP + 2.0 * PAD;
                let at = [
                    ((w - WIDTHS[0]) / 2.0, PAD),
                    (PAD, PAD + HEIGHTS[0] + GAP),
                    (PAD + WIDTHS[1] + GAP, PAD + HEIGHTS[0] + GAP),
                ];
                (at, w, HEIGHTS[0] + HEIGHTS[2] + GAP + 2.0 * PAD)
            }
            _ => {
                let w = WIDTHS[1] + 2.0 * PAD;
                let mut y = PAD;
                let at = [0, 1, 2].map(|i| {
                    let here = ((w - WIDTHS[i]) / 2.0, y);
                    y += HEIGHTS[i] + GAP;
                    here
                });
                (at, w, y - GAP + PAD)
            }
        }
    }

    pub fn size(max_width: f32) -> (f32, f32) {
        let (_, w, h) = Self::layout(max_width);
        (w, h)
    }

    fn clamp_day(&mut self, by: i64) {
        self.day = (self.day as i64 + by).clamp(0, 6) as usize;
    }

    pub fn press(&mut self, press: Press) {
        match press {
            Press::Month(by) => self.month += by,
            Press::Day(by) => self.clamp_day(by),
            Press::SelectDay(day) => self.day = day,
        }
    }

    /// True if the panel should close.
    pub fn key(&mut self, name: &str) -> bool {
        let is = |bind: &str| {
            self.settings["keys"][bind].as_str().is_some_and(|k| k.eq_ignore_ascii_case(name))
        };
        if is("close") {
            return true;
        }
        if is("prevMonth") {
            self.month -= 1;
        } else if is("nextMonth") {
            self.month += 1;
        } else if is("prevDay") {
            self.clamp_day(-1);
        } else if is("nextDay") {
            self.clamp_day(1);
        }
        false
    }

    fn clock(&self, hour: i64, minute: i64) -> String {
        if self.settings["h12"] == true {
            format!("{}:{minute:02} {}", (hour + 11) % 12 + 1, if hour < 12 { "AM" } else { "PM" })
        } else {
            format!("{hour:02}:{minute:02}")
        }
    }

    pub fn draw(&self, c: &mut Canvas, size: f32, max_width: f32, hover: (f32, f32), scroll: f32) -> Vec<(Rect, Press)> {
        let (at, _, _) = Self::layout(max_width);
        let mut hits = Vec::new();
        self.calendar(c, size, at[0].0, at[0].1 - scroll, hover, &mut hits);
        self.sun(c, size, at[1].0, at[1].1 - scroll);
        self.forecast(c, size, at[2].0, at[2].1 - scroll, hover, &mut hits);
        hits
    }

    fn arrows(&self, c: &mut Canvas, x: f32, y: f32, width: f32, hover: (f32, f32), press: fn(i64) -> Press, hits: &mut Vec<(Rect, Press)>) {
        for (bx, icon, by) in [(x, Icon::Left, -1), (x + width - 28.0, Icon::Right, 1)] {
            let r = Rect::new(bx, y, 28.0, 26.0);
            if r.has(hover.0, hover.1) {
                c.fill(r, 8.0, draw::SURFACE);
            }
            icon.draw(c, bx + 14.0, y + 13.0, 16.0, draw::MUTED);
            hits.push((r, press(by)));
        }
    }

    fn calendar(&self, c: &mut Canvas, size: f32, x: f32, y: f32, hover: (f32, f32), hits: &mut Vec<(Rect, Press)>) {
        let now = time::now();
        let months = now.year * 12 + now.month - 1 + self.month;
        let (year, month) = (months.div_euclid(12), months.rem_euclid(12) + 1);
        let w = WIDTHS[0];
        self.arrows(c, x, y, w, hover, Press::Month, hits);
        let title = format!("{} {year}", time::MONTHS[(month - 1) as usize]);
        c.text(&title, size, true, x + w / 2.0, y + 13.0, draw::TEXT, false);

        let monday = self.settings["weekStartsMonday"] != false;
        let first = time::days(year, month, 1);
        let lead = (time::weekday(first) + 7 - usize::from(monday)) % 7;
        for i in 0..7 {
            let name = &time::DAYS[(i + usize::from(monday)) % 7][..2];
            c.text(name, size - 1.0, false, x + 17.0 + i as f32 * 38.0, y + 47.0, draw::MUTED, false);
        }
        let today = time::days(now.year, now.month, now.day);
        for i in 0..42 {
            let n = first - lead as i64 + i as i64;
            let (_, m, day) = time::date(n);
            let r = Rect::new(x + (i % 7) as f32 * 38.0, y + 62.0 + (i / 7) as f32 * 35.0, 34.0, 30.0);
            let (cx, cy) = r.centre();
            if n == today {
                c.fill(r, 8.0, draw::ACCENT);
            }
            if m == month || self.settings["showOverflowDays"] != false {
                let colour = if n == today {
                    draw::BG
                } else if m == month {
                    draw::TEXT
                } else {
                    draw::MUTED.alpha(0.5)
                };
                c.text(&day.to_string(), size, false, cx, cy, colour, false);
            }
        }
    }

    fn sun(&self, c: &mut Canvas, size: f32, x: f32, y: f32) {
        let now = time::now();
        let w = WIDTHS[1];
        let today = time::days(now.year, now.month, now.day);
        let minutes = today * 1440 + now.hour * 60 + now.minute;
        // "YYYY-MM-DDTHH:MM"
        let parse = |v: &Value| -> Option<(i64, i64, i64)> {
            let s = v.as_str()?;
            let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
            let (h, m) = (n(11, 13)?, n(14, 16)?);
            Some((time::days(n(0, 4)?, n(5, 7)?, n(8, 10)?) * 1440 + h * 60 + m, h, m))
        };
        let rise = parse(&self.weather["daily"][0]["sunrise"]);
        let set = parse(&self.weather["daily"][0]["sunset"]);
        let (cx, cy, r) = (x + w / 2.0, y + 150.0, 140.0);
        let frac = match (rise, set) {
            (Some(a), Some(b)) => ((minutes - a.0) as f32 / (b.0 - a.0).max(1) as f32).clamp(0.0, 1.0),
            _ => 0.0,
        };
        let scale = c.scale;
        let bounds = Rect::new(cx - r - 8.0, cy - r - 8.0, 2.0 * r + 16.0, r + 9.0);
        for (colour, upto) in [(draw::TEXT.alpha(0.12), 1.0), (draw::ACCENT.alpha(0.8), frac)] {
            c.paint(bounds, colour, |px, py| {
                let (dx, dy) = (px - cx, py - cy);
                let along = (std::f32::consts::PI + dy.atan2(dx)) / std::f32::consts::PI;
                if dy > 0.0 || along > upto { 0.0 } else { 0.5 - ((dx.hypot(dy) - r).abs() - 1.5) * scale }
            });
        }
        if frac > 0.0 && frac < 1.0 {
            let a = std::f32::consts::PI * (1.0 + frac);
            c.dot(cx + r * a.cos(), cy + r * a.sin(), 7.0, draw::ACCENT);
        }
        let clock = self.clock(now.hour, now.minute);
        let clock = format!("{clock}:{:02}", now.second);
        c.text(&clock, size * 3.0, true, cx, y + 98.0, draw::TEXT, false);
        let date = format!(
            "{}, {} {}",
            time::DAYS[time::weekday(today)],
            time::MONTHS[(now.month - 1) as usize],
            now.day
        );
        c.text(&date, size, false, cx, y + 132.0, draw::MUTED, false);
        if let (Some(a), Some(b)) = (rise, set) {
            c.text(&self.clock(a.1, a.2), size - 1.0, false, cx - r, y + 168.0, draw::MUTED, false);
            c.text(&self.clock(b.1, b.2), size - 1.0, false, cx + r, y + 168.0, draw::MUTED, false);
        }

        // the next hours
        let Some(hourly) = self.weather["hourly"].as_array() else { return };
        let step = self.settings["stepHours"].as_i64().unwrap_or(3).clamp(1, 6);
        let base = today * 24 + now.hour / step * step;
        let pill = (w - 7.0 * 4.0) / 8.0;
        let mut col = 0;
        for i in -1..7 {
            let t = base + i * step;
            let (yy, mm, dd) = time::date(t.div_euclid(24));
            let hour = t.rem_euclid(24);
            let key = format!("{yy:04}-{mm:02}-{dd:02}T{hour:02}:00");
            let Some(h) = hourly.iter().find(|h| h["time"] == key.as_str()) else { continue };
            let r = Rect::new(x + col as f32 * (pill + 4.0), y + 192.0, pill, 84.0);
            col += 1;
            if i == 0 {
                c.fill(r, 10.0, draw::SURFACE);
            }
            let label = if self.settings["h12"] == true {
                format!("{} {}", (hour + 11) % 12 + 1, if hour < 12 { "AM" } else { "PM" })
            } else {
                format!("{hour:02}:00")
            };
            let (px, _) = r.centre();
            c.text(&label, size - 3.0, false, px, r.y + 14.0, draw::MUTED, false);
            Icon::weather(h["code"].as_u64().unwrap_or(3)).0.draw(c, px, r.y + 42.0, 22.0, draw::TEXT);
            let temp = format!("{}°", h["temp"].as_f64().unwrap_or(0.0).round());
            c.text(&temp, size, true, px, r.y + 68.0, draw::TEXT, false);
        }
    }

    fn forecast(&self, c: &mut Canvas, size: f32, x: f32, y: f32, hover: (f32, f32), hits: &mut Vec<(Rect, Press)>) {
        let w = WIDTHS[2];
        let right = x + w;
        let daily = self.weather["daily"].as_array().cloned().unwrap_or_default();
        let number = |v: &Value| v.as_f64().unwrap_or(0.0);
        let day_of = |d: &Value| -> usize {
            let s = d["date"].as_str().unwrap_or("");
            let n = |a: usize, b: usize| s.get(a..b).and_then(|v| v.parse::<i64>().ok()).unwrap_or(1);
            time::weekday(time::days(n(0, 4), n(5, 7), n(8, 10)))
        };
        let selected = daily.get(self.day);
        self.arrows(c, x, y, w, hover, Press::Day, hits);
        let name = selected.map_or("Weather", |d| time::DAYS[day_of(d)]);
        c.text(name, size, true, x + w / 2.0, y + 13.0, draw::TEXT, false);

        let align = |c: &mut Canvas, s: &str, px: f32, bold: bool, cy: f32, colour| {
            let width = c.fonts.width(s, px, bold);
            c.text_left(s, px, bold, right - width, cy, colour);
        };
        // current conditions for today, noon values for the other days
        let now = &self.weather["now"];
        let at = if self.day == 0 {
            now.clone()
        } else {
            let noon = format!("{}T12:00", selected.and_then(|d| d["date"].as_str()).unwrap_or(""));
            self.weather["hourly"]
                .as_array()
                .and_then(|h| h.iter().find(|h| h["time"] == noon.as_str()))
                .cloned()
                .unwrap_or(Value::Null)
        };
        let temp = selected.map(|d| if self.day == 0 { number(&now["temp"]) } else { number(&d["hi"]) });
        let unit = if self.settings["imperial"] == true { "°F" } else { "°C" };
        let big = temp.map_or("--".into(), |t| format!("{t:.1}{unit}"));
        align(c, &big, size * 2.8, true, y + 58.0, draw::TEXT);
        let city = match self.weather["city"].as_str() {
            Some(city) => city,
            None if self.status == "offline" => "No forecast",
            None => "Loading",
        };
        align(c, city, size, true, y + 90.0, draw::TEXT);
        let code = selected.map(|d| if self.day == 0 { &now["code"] } else { &d["code"] });
        let sky = code.map_or("", |v| Icon::weather(v.as_u64().unwrap_or(3)).1);
        let sky = match (self.status, sky) {
            ("offline", "") => "Check the connection".into(),
            ("offline", sky) => format!("{sky} (offline)"),
            (_, sky) => sky.to_string(),
        };
        align(c, &sky, size, false, y + 110.0, draw::MUTED);

        let tile = (w - 12.0) / 7.0;
        for (i, d) in daily.iter().take(7).enumerate() {
            let r = Rect::new(x + i as f32 * (tile + 2.0), y + 128.0, tile, 80.0);
            if i == self.day || r.has(hover.0, hover.1) {
                c.fill(r, 9.0, draw::SURFACE);
            }
            let (px, _) = r.centre();
            let colour = if i == self.day { draw::TEXT } else { draw::MUTED };
            c.text(&time::DAYS[day_of(d)][..3], size - 2.0, false, px, r.y + 14.0, colour, false);
            Icon::weather(d["code"].as_u64().unwrap_or(3)).0.draw(c, px, r.y + 40.0, 20.0, draw::TEXT);
            let hi = format!("{}°", number(&d["hi"]).round());
            c.text(&hi, size - 1.0, true, px, r.y + 65.0, draw::TEXT, false);
            hits.push((r, Press::SelectDay(i)));
        }

        let have = selected.is_some();
        let show = |v: f64, unit: &str| if have { format!("{}{unit}", v.round()) } else { "--".into() };
        let rain = if self.day == 0 { number(&now["rain"]) } else { selected.map_or(0.0, |d| number(&d["rain"])) };
        let wind = if self.settings["imperial"] == true { " mph" } else { " km/h" };
        let cards = [
            (Icon::Wind, "Wind", show(number(&at["wind"]), wind)),
            (Icon::Drop, "Humidity", show(number(&at["humidity"]), "%")),
            (Icon::Rain, "Rain", show(rain, "%")),
            (Icon::Thermo, "Feels like", show(number(&at["feels"]), "°")),
        ];
        for (i, (icon, label, value)) in cards.iter().enumerate() {
            let r = Rect::new(
                x + (i % 2) as f32 * (w + 8.0) / 2.0,
                y + 218.0 + (i / 2) as f32 * 56.0,
                (w - 8.0) / 2.0,
                48.0,
            );
            c.fill(r, 10.0, draw::SURFACE);
            icon.draw(c, r.x + 22.0, r.y + 24.0, 20.0, draw::MUTED);
            c.text_left(value, size, true, r.x + 42.0, r.y + 16.0, draw::TEXT);
            c.text_left(label, size - 2.0, false, r.x + 42.0, r.y + 33.0, draw::MUTED);
        }
    }
}
