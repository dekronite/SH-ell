use crate::config::{cache_path, Config};
use chrono::{Local, NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Icon {
    Sun,
    PartlyCloudy,
    Cloud,
    Rain,
    Snow,
    Storm,
    Fog,
    Wind,
    Drop,
    Thermo,
}

/// WMO weather code -> (text, icon)
pub fn describe(code: u32) -> (&'static str, Icon) {
    match code {
        0 => ("Clear", Icon::Sun),
        1 => ("Mostly clear", Icon::PartlyCloudy),
        2 => ("Partly cloudy", Icon::PartlyCloudy),
        3 => ("Cloudy", Icon::Cloud),
        45 | 48 => ("Fog", Icon::Fog),
        51..=57 => ("Drizzle", Icon::Rain),
        61..=67 => ("Rain", Icon::Rain),
        71..=77 => ("Snow", Icon::Snow),
        80..=82 => ("Showers", Icon::Rain),
        85 | 86 => ("Snow showers", Icon::Snow),
        95..=99 => ("Thunderstorm", Icon::Storm),
        _ => ("Unknown", Icon::Cloud),
    }
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Now {
    pub temp: f64,
    pub feels: f64,
    pub humidity: f64,
    pub wind: f64,
    pub rain: f64,
    pub code: u32,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Hour {
    pub time: String, // "YYYY-MM-DDTHH:00", local time at the location
    pub temp: f64,
    pub feels: f64,
    pub humidity: f64,
    pub wind: f64,
    pub rain: f64,
    pub code: u32,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Day {
    pub date: String,
    pub code: u32,
    pub hi: f64,
    pub lo: f64,
    pub rain: f64,
    pub sunrise: String,
    pub sunset: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Snapshot {
    pub fetched: i64,
    pub geo_at: i64,
    pub imperial: bool,
    pub key: String,
    pub lat: f64,
    pub lon: f64,
    pub city: String,
    pub now: Now,
    pub hourly: Vec<Hour>,
    pub daily: Vec<Day>,
}

pub struct DayView {
    pub label: String,
    pub temp: f64,
    pub code: u32,
    pub wind: f64,
    pub humidity: f64,
    pub rain: f64,
    pub feels: f64,
}

impl Snapshot {
    pub fn age_secs(&self) -> i64 {
        Local::now().timestamp() - self.fetched
    }

    pub fn hour_at(&self, t: NaiveDateTime) -> Option<&Hour> {
        let key = t.format("%Y-%m-%dT%H:00").to_string();
        self.hourly.iter().find(|h| h.time == key)
    }

    /// Values for the right-hand panel: today = live data, other days = noon values.
    pub fn day_view(&self, idx: usize) -> Option<DayView> {
        let day = self.daily.get(idx)?;
        let label = NaiveDate::parse_from_str(&day.date, "%Y-%m-%d")
            .map(|d| d.format("%A").to_string())
            .unwrap_or_default();
        if idx == 0 {
            let n = &self.now;
            return Some(DayView {
                label,
                temp: n.temp,
                code: n.code,
                wind: n.wind,
                humidity: n.humidity,
                rain: n.rain,
                feels: n.feels,
            });
        }
        let key = format!("{}T12:00", day.date);
        let h = self.hourly.iter().find(|h| h.time == key);
        Some(DayView {
            label,
            temp: day.hi,
            code: day.code,
            wind: h.map_or(0.0, |h| h.wind),
            humidity: h.map_or(0.0, |h| h.humidity),
            rain: day.rain,
            feels: h.map_or(day.hi, |h| h.feels),
        })
    }
}

// ---------------------------------------------------------------- network

fn http_get(url: &str) -> Result<String, String> {
    let mut resp = ureq::get(url).call().map_err(|e| e.to_string())?;
    resp.body_mut().read_to_string().map_err(|e| e.to_string())
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.' {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

fn nums(v: &Value) -> Vec<f64> {
    v.as_array()
        .map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect())
        .unwrap_or_default()
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect())
        .unwrap_or_default()
}

fn at(v: &[f64], i: usize) -> f64 {
    v.get(i).copied().unwrap_or(0.0)
}

/// (lat, lon, city, key, geo_at). Config overrides win; IP results are reused for a day.
fn locate(cfg: &Config, prev: Option<&Snapshot>) -> Result<(f64, f64, String, String, i64), String> {
    let w = &cfg.weather;
    let now = Local::now().timestamp();

    if let (Some(lat), Some(lon)) = (w.latitude, w.longitude) {
        let city = if w.location.is_empty() {
            format!("{lat:.2}, {lon:.2}")
        } else {
            w.location.clone()
        };
        return Ok((lat, lon, city, format!("fixed:{lat}:{lon}"), now));
    }

    if !w.location.is_empty() {
        let key = format!("city:{}", w.location);
        if let Some(p) = prev.filter(|p| p.key == key) {
            return Ok((p.lat, p.lon, p.city.clone(), key, p.geo_at));
        }
        let url = format!(
            "https://geocoding-api.open-meteo.com/v1/search?name={}&count=1",
            encode(&w.location)
        );
        let v: Value = serde_json::from_str(&http_get(&url)?).map_err(|e| e.to_string())?;
        let r = v["results"]
            .get(0)
            .ok_or_else(|| format!("location '{}' not found", w.location))?;
        return Ok((
            r["latitude"].as_f64().unwrap_or(0.0),
            r["longitude"].as_f64().unwrap_or(0.0),
            r["name"].as_str().unwrap_or(&w.location).to_string(),
            key,
            now,
        ));
    }

    if let Some(p) = prev.filter(|p| p.key == "ip" && now - p.geo_at < 86_400) {
        return Ok((p.lat, p.lon, p.city.clone(), "ip".into(), p.geo_at));
    }
    let v: Value = serde_json::from_str(&http_get("https://ipwho.is/")?).map_err(|e| e.to_string())?;
    if v["success"].as_bool() == Some(false) {
        return Err("IP geolocation failed".into());
    }
    Ok((
        v["latitude"].as_f64().unwrap_or(0.0),
        v["longitude"].as_f64().unwrap_or(0.0),
        v["city"].as_str().unwrap_or("Unknown").to_string(),
        "ip".into(),
        now,
    ))
}

pub fn fetch(cfg: &Config, prev: Option<&Snapshot>) -> Result<Snapshot, String> {
    let imperial = cfg.imperial();
    let (lat, lon, city, key, geo_at) = locate(cfg, prev)?;

    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}\
         &current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m\
         &hourly=temperature_2m,apparent_temperature,relative_humidity_2m,precipitation_probability,weather_code,wind_speed_10m\
         &daily=weather_code,temperature_2m_max,temperature_2m_min,sunrise,sunset,precipitation_probability_max\
         &timezone=auto&forecast_days=7&temperature_unit={}&wind_speed_unit={}",
        if imperial { "fahrenheit" } else { "celsius" },
        if imperial { "mph" } else { "kmh" }
    );
    let v: Value = serde_json::from_str(&http_get(&url)?).map_err(|e| e.to_string())?;

    let h = &v["hourly"];
    let times = strs(&h["time"]);
    let (temp, feels, hum) = (
        nums(&h["temperature_2m"]),
        nums(&h["apparent_temperature"]),
        nums(&h["relative_humidity_2m"]),
    );
    let (prob, code, wind) = (
        nums(&h["precipitation_probability"]),
        nums(&h["weather_code"]),
        nums(&h["wind_speed_10m"]),
    );
    let hourly: Vec<Hour> = times
        .iter()
        .enumerate()
        .map(|(i, t)| Hour {
            time: t.clone(),
            temp: at(&temp, i),
            feels: at(&feels, i),
            humidity: at(&hum, i),
            wind: at(&wind, i),
            rain: at(&prob, i),
            code: at(&code, i) as u32,
        })
        .collect();

    let d = &v["daily"];
    let dates = strs(&d["time"]);
    let (dcode, hi, lo, drain) = (
        nums(&d["weather_code"]),
        nums(&d["temperature_2m_max"]),
        nums(&d["temperature_2m_min"]),
        nums(&d["precipitation_probability_max"]),
    );
    let (rise, set) = (strs(&d["sunrise"]), strs(&d["sunset"]));
    let daily: Vec<Day> = dates
        .iter()
        .enumerate()
        .map(|(i, date)| Day {
            date: date.clone(),
            code: at(&dcode, i) as u32,
            hi: at(&hi, i),
            lo: at(&lo, i),
            rain: at(&drain, i),
            sunrise: rise.get(i).cloned().unwrap_or_default(),
            sunset: set.get(i).cloned().unwrap_or_default(),
        })
        .collect();
    if daily.is_empty() {
        return Err("empty forecast".into());
    }

    let c = &v["current"];
    let cur_time = c["time"].as_str().unwrap_or("");
    let hour_key = format!("{}:00", cur_time.get(..13).unwrap_or(""));
    let rain_now = hourly.iter().find(|h| h.time == hour_key).map_or(0.0, |h| h.rain);
    let f = |k: &str| c[k].as_f64().unwrap_or(0.0);
    let now = Now {
        temp: f("temperature_2m"),
        feels: f("apparent_temperature"),
        humidity: f("relative_humidity_2m"),
        wind: f("wind_speed_10m"),
        rain: rain_now,
        code: f("weather_code") as u32,
    };

    Ok(Snapshot {
        fetched: Local::now().timestamp(),
        geo_at,
        imperial,
        key,
        lat,
        lon,
        city,
        now,
        hourly,
        daily,
    })
}

// ------------------------------------------------------------------ cache

pub fn save_cache(s: &Snapshot) {
    let p = cache_path();
    if let Some(dir) = p.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(j) = serde_json::to_string(s) {
        let _ = fs::write(p, j);
    }
}

pub fn load_cache(cfg: &Config) -> Option<Snapshot> {
    let s: Snapshot = serde_json::from_str(&fs::read_to_string(cache_path()).ok()?).ok()?;
    (s.imperial == cfg.imperial() && !s.daily.is_empty()).then_some(s)
}
