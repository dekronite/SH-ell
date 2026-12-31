//! The Bar page: every key of bar.json.

use crate::bar_cfg::{BarFile, SECTIONS, WIDGETS};
use crate::palette::{parse_hex, Palette};
use crate::widgets::{
    blob_divider, body_font, settings_blob, settings_row, SettingsRowProps,
};
use eframe::egui::{self, Ui};
use serde_json::{json, Value};

fn heading(ui: &mut Ui, pal: &Palette, text: &str) {
    ui.label(egui::RichText::new(text).font(body_font(20.0)).strong().color(pal.text));
}

fn row(ui: &mut Ui, pal: &Palette, r: f32, title: &str, desc: &str, control: impl FnOnce(&mut Ui)) {
    let props = SettingsRowProps {
        id: title,
        icon: "",
        title,
        description: desc,
        standalone: false,
        highlight_flash: 0.0,
        dimmed: false,
    };
    settings_row(ui, pal, r, 1.0, props, control);
}

fn choice(ui: &mut Ui, bar: &mut BarFile, key: &str, options: &[&str]) {
    let current = bar.get(key).as_str().unwrap_or(options[0]).to_string();
    egui::ComboBox::from_id_salt(key).selected_text(&current).show_ui(ui, |ui| {
        for &option in options {
            if ui.selectable_label(current == option, option).clicked() && current != option {
                bar.set(key, option.into());
            }
        }
    });
}

fn number(ui: &mut Ui, bar: &mut BarFile, key: &str, min: f64, max: f64, decimals: usize) {
    let mut value = bar.get(key).as_f64().unwrap_or(min);
    let slider = egui::Slider::new(&mut value, min..=max)
        .fixed_decimals(decimals)
        // showing an out-of-range value must not rewrite it
        .clamping(egui::SliderClamping::Edits);
    if ui.add(slider).changed() {
        if decimals == 0 {
            bar.set(key, json!(value.round() as i64));
        } else {
            let scale = 10f64.powi(decimals as i32);
            bar.set(key, json!((value * scale).round() / scale));
        }
    }
}

/// A text field that hands over its text whenever `accept` allows it. While it
/// has focus it keeps what was typed, even if that is not acceptable yet.
fn text_field(
    ui: &mut Ui,
    id: egui::Id,
    current: &str,
    hint: &str,
    width: f32,
    accept: impl Fn(&str) -> bool,
) -> Option<String> {
    let focused = ui.memory(|m| m.has_focus(id));
    let mut text = if focused {
        ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| current.to_string())
    } else {
        current.to_string()
    };
    let response = ui.add(
        egui::TextEdit::singleline(&mut text)
            .id(id)
            .hint_text(hint)
            .desired_width(width),
    );
    ui.data_mut(|d| d.insert_temp(id, text.clone()));
    (response.changed() && accept(&text)).then_some(text)
}

fn is_colour(s: &str) -> bool {
    match s.strip_prefix('#') {
        Some(hex) => matches!(hex.len(), 3 | 6 | 8) && hex.chars().all(|c| c.is_ascii_hexdigit()),
        None => s.is_empty(),
    }
}

/// "" means the default colour.
fn colour(ui: &mut Ui, pal: &Palette, bar: &mut BarFile, key: &str) {
    let current = bar.get(key).as_str().unwrap_or("").to_string();
    // the row lays controls out from the right
    if ui.add_enabled(!current.is_empty(), egui::Button::new("Default")).clicked() {
        bar.set(key, "".into());
    }
    if let Some(text) = text_field(ui, egui::Id::new(key), &current, "default", 80.0, is_colour) {
        bar.set(key, text.into());
    }
    // the picker edits #rrggbb only; other forms stay as typed
    let rgb = parse_hex(&current, pal.surface0);
    let mut picked = [rgb.r(), rgb.g(), rgb.b()];
    if (current.is_empty() || current.len() == 7) && ui.color_edit_button_srgb(&mut picked).changed() {
        bar.set(key, format!("#{:02x}{:02x}{:02x}", picked[0], picked[1], picked[2]).into());
    }
}

pub fn appearance(ui: &mut Ui, pal: &Palette, r: f32, bar: &mut BarFile) {
    heading(ui, pal, "Bar");
    settings_blob(ui, pal, r, 1.0, |ui| {
        row(ui, pal, r, "Position", "Screen edge", |ui| {
            choice(ui, bar, "position", &["top", "bottom", "left", "right"])
        });
        blob_divider(ui, pal);
        row(ui, pal, r, "Style", "attached is square against the edge, concave has inverted corners", |ui| {
            choice(ui, bar, "style", &["floating", "attached", "concave"])
        });
        row(ui, pal, r, "Blur", "Blur behind the bar; the compositor sets its strength", |ui| {
            let mut on = bar.get("blur").as_bool().unwrap_or(true);
            if ui.checkbox(&mut on, "").changed() {
                bar.set("blur", on.into());
            }
        });
        let sliders: [(&str, &str, &str, f64, f64, usize); 10] = [
            ("length", "Length", "Share of the screen edge", 0.2, 1.0, 2),
            ("thickness", "Thickness", "Pixels", 24.0, 120.0, 0),
            ("margin.edge", "Edge margin", "Gap to the screen edge, floating style", 0.0, 200.0, 0),
            ("margin.side", "Side margin", "Gap at both ends, floating style", 0.0, 500.0, 0),
            ("radius", "Corner radius", "Pixels", 0.0, 60.0, 0),
            ("opacity", "Opacity", "Background opacity, lower is more see-through", 0.0, 1.0, 2),
            ("shadow", "Shadow", "Size in pixels, 0 is flat", 0.0, 40.0, 0),
            ("border.width", "Border width", "Pixels", 0.0, 8.0, 0),
            ("spacing", "Spacing", "Between widgets", 0.0, 80.0, 0),
            ("padding", "Padding", "At both ends of the bar", 0.0, 80.0, 0),
        ];
        for (key, title, desc, min, max, decimals) in sliders {
            blob_divider(ui, pal);
            row(ui, pal, r, title, desc, |ui| number(ui, bar, key, min, max, decimals));
        }
    });

    heading(ui, pal, "Font");
    settings_blob(ui, pal, r, 1.0, |ui| {
        row(ui, pal, r, "Family", "Empty uses the system font", |ui| {
            let current = bar.get("font.family").as_str().unwrap_or("").to_string();
            if let Some(t) = text_field(ui, egui::Id::new("font.family"), &current, "system", 180.0, |_| true) {
                bar.set("font.family", t.into());
            }
        });
        blob_divider(ui, pal);
        row(ui, pal, r, "Size", "Pixels", |ui| number(ui, bar, "font.size", 8.0, 32.0, 0));
    });

    heading(ui, pal, "Colours");
    settings_blob(ui, pal, r, 1.0, |ui| {
        row(ui, pal, r, "Border", "#rrggbb, or the default colour", |ui| colour(ui, pal, bar, "border.color"));
        for (key, title) in [
            ("colors.background", "Background"),
            ("colors.surface", "Surface"),
            ("colors.text", "Text"),
            ("colors.accent", "Accent"),
            ("colors.accent2", "Second accent"),
            ("colors.muted", "Muted"),
        ] {
            blob_divider(ui, pal);
            row(ui, pal, r, title, "#rrggbb, or the default colour", |ui| colour(ui, pal, bar, key));
        }
    });
}

enum Edit {
    Remove(usize),
    Shift(usize, isize),
    Transfer(usize, &'static str),
    Option(usize, &'static str, Option<Value>),
}

/// Fields for the options a widget understands.
fn options(ui: &mut Ui, section: &str, index: usize, name: &str, widget: &Value, edits: &mut Vec<Edit>) {
    let fields: &[(&'static str, &str)] = match name {
        "clock" => &[("format", "ddd d MMM   hh:mm"), ("verticalFormat", "hh\\nmm")],
        "launcher" => &[("command", r#"["rofi","-show","drun"]"#), ("glyph", "≡")],
        "title" => &[("maxLength", "240")],
        "media" => &[("maxLength", "200")],
        _ => return,
    };
    for &(key, hint) in fields {
        ui.horizontal(|ui| {
            ui.add_space(14.0);
            ui.label(egui::RichText::new(key).font(body_font(11.0)));
            // shown the way JSON writes it, so line breaks appear as \n
            let current = match widget.get(key) {
                None => String::new(),
                Some(Value::String(s)) => {
                    let quoted = Value::from(s.as_str()).to_string();
                    quoted[1..quoted.len() - 1].to_string()
                }
                Some(v) => v.to_string(),
            };
            let parse = |text: &str| -> Option<Value> {
                match key {
                    "command" => serde_json::from_str::<Vec<String>>(text).ok().map(Value::from),
                    "maxLength" => text.parse::<u32>().ok().filter(|n| *n > 0).map(Value::from),
                    "glyph" => Some(Value::from(text)),
                    _ => serde_json::from_str::<String>(&format!("\"{text}\"")).ok().map(Value::from),
                }
            };
            let id = egui::Id::new((section, index, key));
            let accept = |t: &str| t.is_empty() || parse(t).is_some();
            if let Some(text) = text_field(ui, id, &current, hint, 240.0, accept) {
                edits.push(Edit::Option(index, key, if text.is_empty() { None } else { parse(&text) }));
            }
        });
    }
}

pub fn widgets(ui: &mut Ui, pal: &Palette, r: f32, bar: &mut BarFile) {
    for (s, &section) in SECTIONS.iter().enumerate() {
        heading(ui, pal, ["Start", "Center", "End"][s]);
        let list = bar.widgets(section);
        let mut edits = Vec::new();
        let mut added = None;
        settings_blob(ui, pal, r, 1.0, |ui| {
            for (i, widget) in list.iter().enumerate() {
                let name = widget
                    .as_str()
                    .or_else(|| widget.get("type").and_then(Value::as_str))
                    .unwrap_or("(unrecognised)");
                row(ui, pal, r, name, "", |ui| {
                    // right to left
                    if ui.button("Remove").clicked() {
                        edits.push(Edit::Remove(i));
                    }
                    egui::ComboBox::from_id_salt((section, i))
                        .selected_text("Move to")
                        .show_ui(ui, |ui| {
                            for &other in SECTIONS.iter().filter(|o| **o != section) {
                                if ui.selectable_label(false, other).clicked() {
                                    edits.push(Edit::Transfer(i, other));
                                }
                            }
                        });
                    if ui.add_enabled(i + 1 < list.len(), egui::Button::new("⏷")).clicked() {
                        edits.push(Edit::Shift(i, 1));
                    }
                    if ui.add_enabled(i > 0, egui::Button::new("⏶")).clicked() {
                        edits.push(Edit::Shift(i, -1));
                    }
                });
                options(ui, section, i, name, widget, &mut edits);
                blob_divider(ui, pal);
            }
            row(ui, pal, r, "Add widget", "", |ui| {
                egui::ComboBox::from_id_salt(("add", section))
                    .selected_text("Choose")
                    .height(360.0)
                    .show_ui(ui, |ui| {
                        for name in WIDGETS {
                            if ui.selectable_label(false, name).clicked() {
                                added = Some(name);
                            }
                        }
                    });
            });
        });
        // one click makes one edit, so indices stay valid
        for edit in edits {
            match edit {
                Edit::Remove(i) => bar.remove(section, i),
                Edit::Shift(i, by) => bar.shift(section, i, by),
                Edit::Transfer(i, to) => bar.transfer(section, i, to),
                Edit::Option(i, key, value) => bar.set_option(section, i, key, value),
            }
        }
        if let Some(name) = added {
            bar.add(section, name);
        }
    }
}
