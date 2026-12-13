mod anim;
mod config;
mod ipc;
mod theme;
mod widgets;

use anim::{out_cubic, out_expo, AnimBank};
use config::{load_config, save_config_atomic, spawn_config_watcher, SerpantinumConfig};
use eframe::egui::{self, Align2, Color32, CornerRadius, Id, Pos2, Rect, Sense, Stroke, Vec2};
use notify::RecommendedWatcher;
use std::path::PathBuf;
use std::sync::mpsc;
use theme::{load_theme_presets, resolve_palette, ThemePreset};
use widgets::{
    alpha_c, blob_divider, body_font, icon_font, settings_blob, settings_dropdown,
    settings_group_id, settings_row, settings_slider, settings_toggle, setup_nerdfont,
    theme_preset_tile, SettingsRowProps,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab { Welcome, General, Display, Theme, Bar, Dock, Launcher, Osd, Notifications, Screenshot, Wellbeing, Idle, About }

impl Tab {
    const ALL: [Tab; 13] = [Tab::Welcome, Tab::General, Tab::Display, Tab::Theme, Tab::Bar, Tab::Dock, Tab::Launcher, Tab::Osd, Tab::Notifications, Tab::Screenshot, Tab::Wellbeing, Tab::Idle, Tab::About];
    fn label(&self) -> &'static str {
        match self {
            Tab::Welcome => "Welcome", Tab::General => "General", Tab::Display => "Display", Tab::Theme => "Theme",
            Tab::Bar => "Bar", Tab::Dock => "Dock", Tab::Launcher => "Launcher", Tab::Osd => "On-Screen Display",
            Tab::Notifications => "Notifications", Tab::Screenshot => "Screenshot", Tab::Wellbeing => "Wellbeing",
            Tab::Idle => "Idle", Tab::About => "About",
        }
    }
    fn icon(&self) -> &'static str {
        match self {
            Tab::Welcome => "\u{f02dc}", Tab::General => "\u{f0493}", Tab::Display => "\u{f00e0}", Tab::Theme => "\u{f03d8}",
            Tab::Bar => "\u{f05b2}", Tab::Dock => "\u{f0baf}", Tab::Launcher => "\u{f0d46}", Tab::Osd => "\u{f057e}",
            Tab::Notifications => "\u{f009a}", Tab::Screenshot => "\u{f0e51}", Tab::Wellbeing => "\u{f0109}",
            Tab::Idle => "\u{f04b2}", Tab::About => "\u{f02fd}",
        }
    }
    fn separator_before(&self) -> bool { matches!(self, Tab::Bar | Tab::Wellbeing | Tab::About) }
    fn subtabs(&self) -> &'static [&'static (&'static str, &'static str)] {
        match self {
            Tab::General => &[&("\u{f0493}", "General"), &("\u{f057e}", "Audio Engine"), &("\u{f0595}", "Weather")],
            Tab::Display => &[&("\u{f0379}", "Display & Gamma"), &("\u{f0570}", "Widgets"), &("\u{f033e}", "Lock screen")],
            Tab::Theme => &[&("\u{f03d8}", "Appearance"), &("\u{f0e09}", "Wallpapers"), &("\u{f03d7}", "App theming")],
            Tab::Bar => &[&("\u{f035c}", "General"), &("\u{f0431}", "Modules")],
            Tab::Notifications => &[&("\u{f009a}", "Notifications"), &("\u{f03d8}", "Styles")],
            _ => &[],
        }
    }
}

struct SettingsApp {
    cfg: SerpantinumConfig, presets: Vec<ThemePreset>, wallpapers: Vec<PathBuf>, active_wallpaper: String,
    active_tab: Tab, sub_tab: usize, search: String, highlight_id: String, anim: AnimBank,
    _watcher: Option<RecommendedWatcher>, watch_rx: Option<mpsc::Receiver<()>>,
}

impl SettingsApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_nerdfont(&cc.egui_ctx);
        let mut cfg = load_config();
        let presets = load_theme_presets();
        if let Some(idx) = ipc::read_active_qs_theme_idx() {
            if let Some(p) = presets.iter().find(|p| p.quickshell_idx == Some(idx)) { cfg.theme.active_preset = p.name.clone(); }
        }
        let wallpapers = ipc::list_wallpapers();
        let active_wallpaper = ipc::read_active_wallpaper();
        let (watcher, watch_rx) = match spawn_config_watcher() { Some((w, r)) => (Some(w), Some(r)), None => (None, None) };
        Self { cfg, presets, wallpapers, active_wallpaper, active_tab: Tab::Theme, sub_tab: 0, search: String::new(), highlight_id: String::new(), anim: AnimBank::default(), _watcher: watcher, watch_rx }
    }
}

fn rp<'a>(id: &'a str, icon: &'a str, title: &'a str, desc: &'a str, hl: &str) -> SettingsRowProps<'a> {
    SettingsRowProps { id, icon, title, description: desc, standalone: false, highlight_flash: if hl == id { 1.0 } else { 0.0 }, dimmed: false }
}

impl eframe::App for SettingsApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(rx) = &self.watch_rx {
            let mut ch = false;
            while rx.try_recv().is_ok() { ch = true; }
            if ch { let d = load_config(); if d != self.cfg { self.cfg = d; } }
        }
        let dt = ctx.input(|i| i.stable_dt).min(0.05);
        let pal = resolve_palette(&self.presets, &self.cfg.theme.active_preset, &self.cfg.theme.mode);
        let r = self.cfg.theme.border_radius;

        let mut vis = if self.cfg.theme.mode == "light" { egui::Visuals::light() } else { egui::Visuals::dark() };
        vis.panel_fill = alpha_c(pal.base, 0.75);
        vis.window_fill = alpha_c(pal.base, 0.75);
        vis.widgets.noninteractive.bg_fill = alpha_c(pal.surface0, 0.85);
        vis.widgets.inactive.bg_fill = alpha_c(pal.surface1, 0.85);
        vis.widgets.hovered.bg_fill = alpha_c(pal.surface2, 0.9);
        vis.widgets.active.bg_fill = pal.mauve;
        ctx.set_visuals(vis);

        let (mut dirty_shell, mut dirty_gamma, mut dirty_audio) = (false, false, false);

        egui::SidePanel::left("serp_sidebar").exact_width(215.0).resizable(false)
            .frame(egui::Frame::new().fill(alpha_c(pal.mantle, 0.75)).stroke(Stroke::new(1.0, alpha_c(pal.surface1, 0.35))).inner_margin(egui::Margin::same(14)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("\u{f02dc}").font(icon_font(19.0)).color(pal.mauve));
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(egui::RichText::new("Serpantinum").font(body_font(15.0)).strong().color(pal.text));
                        ui.label(egui::RichText::new("Shell Settings").font(body_font(11.0)).color(pal.subtext0));
                    });
                });
                ui.add_space(10.0);
                egui::Frame::new().fill(alpha_c(pal.surface0, 0.6)).corner_radius(CornerRadius::same((r * 0.8) as u8))
                    .inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("\u{f0349}").font(icon_font(13.0)).color(pal.subtext0));
                            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search...").frame(false).desired_width(ui.available_width()));
                        });
                    });
                ui.add_space(8.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    for tab in Tab::ALL {
                        if tab.separator_before() {
                            ui.add_space(4.0);
                            let (sr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                            ui.painter().rect_filled(Rect::from_min_max(Pos2::new(sr.min.x + 8.0, sr.min.y), Pos2::new(sr.max.x - 8.0, sr.max.y)), 0.0, alpha_c(pal.surface1, 0.45));
                            ui.add_space(4.0);
                        }
                        let sel = self.active_tab == tab && self.search.trim().is_empty();
                        let t = self.anim.animate_linear(Id::new(("tab", tab as u8)), if sel { 1.0 } else { 0.0 }, dt, 0.18);
                        let eased = out_expo(t);
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::click());
                        if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                        if resp.clicked() { self.active_tab = tab; self.sub_tab = 0; self.search.clear(); self.highlight_id.clear(); self.anim.trigger(Id::new("fade"), 0.0); }
                        let bg = if eased > 0.01 { alpha_c(pal.mauve, 0.2 * eased) } else if resp.hovered() { alpha_c(pal.surface0, 0.55) } else { Color32::TRANSPARENT };
                        ui.painter().rect_filled(rect, CornerRadius::same((r * 0.75) as u8), bg);
                        if eased > 0.05 {
                            let bh = 16.0 * eased;
                            ui.painter().rect_filled(Rect::from_min_max(Pos2::new(rect.min.x + 3.0, rect.center().y - bh * 0.5), Pos2::new(rect.min.x + 6.0, rect.center().y + bh * 0.5)), 1.5, pal.mauve);
                        }
                        ui.painter().text(Pos2::new(rect.min.x + 18.0, rect.center().y), Align2::CENTER_CENTER, tab.icon(), icon_font(15.0), if sel { pal.mauve } else { pal.subtext0 });
                        ui.painter().text(Pos2::new(rect.min.x + 34.0, rect.center().y), Align2::LEFT_CENTER, tab.label(), body_font(13.0), if sel { pal.mauve } else { pal.text });
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(alpha_c(pal.base, 0.75)).inner_margin(egui::Margin::symmetric(22, 16)))
            .show(ctx, |ui| {
                ui.multiply_opacity(out_cubic(self.anim.animate_linear(Id::new("fade"), 1.0, dt, 0.22)));

                ui.horizontal(|ui| {
                    let subs = self.active_tab.subtabs();
                    if self.search.trim().is_empty() && !subs.is_empty() {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for (idx, (ic, name)) in subs.iter().enumerate() {
                            let active = self.sub_tab == idx;
                            let fill = if active { alpha_c(pal.mauve, 0.22) } else { alpha_c(pal.surface0, 0.5) };
                            let stroke = if active { Stroke::new(1.0, pal.mauve) } else { Stroke::NONE };
                            let resp = egui::Frame::new().fill(fill).stroke(stroke).corner_radius(CornerRadius::same(14))
                                .inner_margin(egui::Margin::symmetric(12, 6)).show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        ui.label(egui::RichText::new(*ic).font(icon_font(13.0)).color(if active { pal.mauve } else { pal.subtext0 }));
                                        ui.label(egui::RichText::new(*name).font(body_font(12.0)).color(if active { pal.mauve } else { pal.text }));
                                    });
                                }).response.interact(Sense::click());
                            if resp.clicked() { self.sub_tab = idx; self.anim.trigger(Id::new("fade"), 0.0); }
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(egui::RichText::new("✕").font(body_font(13.0)).color(pal.subtext0)).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                });
                ui.add_space(10.0);

                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 14.0;
                    let q = self.search.trim().to_lowercase();
                    let hl = self.highlight_id.clone();

                    if !q.is_empty() {
                        ui.label(egui::RichText::new(format!("Search results for: {}", self.search)).font(body_font(17.0)).strong().color(pal.text));
                        let hits: &[(&str, &str, Tab, usize, &str)] = &[
                            ("qs_themes", "Quickshell Bar & Shell Themes", Tab::Theme, 0, "Mojave Night, Tokyo Ghoul, Dracula, Frostwood, Catppuccin"),
                            ("wp_list", "Wallpaper Switcher (~/Pictures/Wallpapers)", Tab::Theme, 1, "Switch desktop wallpaper synced with your bar"),
                            ("eq_grp", "PipeWire 10-Band Equalizer", Tab::General, 1, "Real-time DSP filter chain via serpantinum-audio"),
                            ("nl_grp", "Blue Light Filter (serpantinum-gamma)", Tab::Display, 0, "Color temperature and extra software dimming"),
                        ];
                        for &(id, title, tab, sub, desc) in hits {
                            if title.to_lowercase().contains(&q) || desc.to_lowercase().contains(&q) {
                                let resp = egui::Frame::new().fill(alpha_c(pal.surface0, 0.5)).corner_radius(CornerRadius::same(r as u8))
                                    .inner_margin(egui::Margin::symmetric(14, 10)).show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            ui.label(egui::RichText::new(tab.icon()).font(icon_font(16.0)).color(pal.mauve));
                                            ui.vertical(|ui| {
                                                ui.label(egui::RichText::new(format!("{}  ›  {}", tab.label(), title)).font(body_font(13.0)).strong().color(pal.text));
                                                ui.label(egui::RichText::new(desc).font(body_font(11.0)).color(pal.subtext0));
                                            });
                                        });
                                    }).response.interact(Sense::click());
                                if resp.clicked() { self.active_tab = tab; self.sub_tab = sub; self.highlight_id = id.to_string(); self.search.clear(); }
                            }
                        }
                        return;
                    }

                    match self.active_tab {
                        Tab::Theme => {
                            if self.sub_tab == 1 {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new("Wallpaper Switcher").font(body_font(20.0)).strong().color(pal.text));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.button("Next Wallpaper").clicked() {
                                            ipc::next_quickshell_wallpaper();
                                            if !self.wallpapers.is_empty() {
                                                let ci = self.wallpapers.iter().position(|p| p.to_string_lossy() == self.active_wallpaper).unwrap_or(0);
                                                self.active_wallpaper = self.wallpapers[(ci + 1) % self.wallpapers.len()].to_string_lossy().to_string();
                                            }
                                        }
                                        if ui.button("Refresh").clicked() { self.wallpapers = ipc::list_wallpapers(); self.active_wallpaper = ipc::read_active_wallpaper(); }
                                    });
                                });
                                settings_blob(ui, &pal, r, 1.0, |ui| {
                                    if self.wallpapers.is_empty() {
                                        settings_row(ui, &pal, r, 1.0, rp("wp_empty", "\u{f0e09}", "No wallpapers found", "Place images in ~/Pictures/Wallpapers", &hl), |_| {});
                                    } else {
                                        for (idx, wp) in self.wallpapers.iter().enumerate() {
                                            if idx > 0 { blob_divider(ui, &pal); }
                                            let full = wp.to_string_lossy().to_string();
                                            let fname = wp.file_name().and_then(|s| s.to_str()).unwrap_or("wallpaper");
                                            let is_cur = full == self.active_wallpaper;
                                            settings_row(ui, &pal, r, 1.0, rp("wp_list", "\u{f0e09}", fname, if is_cur { "Active desktop & bar wallpaper" } else { "Click Apply to switch wallpaper" }, if is_cur { "wp_list" } else { "" }), |ui| {
                                                if ui.selectable_label(is_cur, if is_cur { "Active" } else { "Apply" }).clicked() {
                                                    self.active_wallpaper = full.clone();
                                                    ipc::set_quickshell_wallpaper(&full);
                                                }
                                            });
                                        }
                                    }
                                });
                            } else {
                                ui.label(egui::RichText::new("Quickshell & Shell Themes").font(body_font(20.0)).strong().color(pal.text));
                                egui::Frame::new().fill(alpha_c(pal.surface0, 0.4)).corner_radius(CornerRadius::same(r as u8))
                                    .inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                                            for preset in &self.presets {
                                                let sel = self.cfg.theme.active_preset.eq_ignore_ascii_case(&preset.name);
                                                if theme_preset_tile(ui, &pal, preset, sel, r) {
                                                    self.cfg.theme.active_preset = preset.name.clone();
                                                    if let Some(qs_idx) = preset.quickshell_idx {
                                                        ipc::set_quickshell_theme(qs_idx);
                                                        self.active_wallpaper = ipc::read_active_wallpaper();
                                                    }
                                                    dirty_shell = true;
                                                }
                                            }
                                        });
                                    });
                            }
                        }

                        Tab::General => {
                            if self.sub_tab == 1 {
                                ui.label(egui::RichText::new("Audio Engine (serpantinum-audio)").font(body_font(20.0)).strong().color(pal.text));
                                settings_blob(ui, &pal, r, 1.0, |ui| {
                                    let eq_on = self.cfg.audio.eq_enabled;
                                    settings_group_id(ui, &mut self.anim, &pal, r, 1.0, dt, &mut dirty_audio,
                                        rp("eq_grp", "\u{f057e}", "PipeWire 10-Band Equalizer", "Real-time DSP filter chain via serpantinum-audio", &hl),
                                        eq_on,

                                        |ui, anim, d| { if settings_toggle(ui, anim, &pal, "eq_tgl", &mut self.cfg.audio.eq_enabled, dt) { *d = true; } },
                                        |ui, _anim, d| {
                                            settings_row(ui, &pal, r, 1.0, rp("eq_pre", "", "Equalizer Preset", "Select curve or tune bands below", &hl), |ui| {
                                                if settings_dropdown(ui, "eq_cb", &mut self.cfg.audio.eq_preset, &["Flat", "Bass Boost", "Vocal Clarity", "Acoustic", "Custom"]) {
                                                    self.cfg.audio.bands = match self.cfg.audio.eq_preset.as_str() {
                                                        "Bass Boost" => [5.0, 4.0, 2.5, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                                                        "Vocal Clarity" => [-2.0, -1.5, 0.0, 1.5, 3.0, 3.5, 2.5, 1.0, 0.0, -1.0],
                                                        "Acoustic" => [1.5, 1.0, 0.5, 0.0, 0.5, 1.0, 1.5, 2.0, 1.5, 1.0],
                                                        "Flat" => [0.0; 10],
                                                        _ => self.cfg.audio.bands,
                                                    };
                                                    *d = true;
                                                }
                                            });
                                            let freqs = ["31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 12.0;
                                                for (i, label) in freqs.iter().enumerate() {
                                                    ui.vertical(|ui| {
                                                        ui.set_width(34.0);
                                                        ui.label(egui::RichText::new(format!("{:+.0}", self.cfg.audio.bands[i])).font(body_font(10.0)).color(pal.subtext0));
                                                        if ui.add(egui::Slider::new(&mut self.cfg.audio.bands[i], -12.0..=12.0).vertical().show_value(false)).changed() {
                                                            self.cfg.audio.eq_preset = "Custom".into();
                                                            *d = true;
                                                        }
                                                        ui.label(egui::RichText::new(*label).font(body_font(10.0)).color(pal.text));
                                                    });
                                                }
                                            });
                                        },
                                    );
                                });
                            } else {
                                ui.label(egui::RichText::new("General Settings").font(body_font(20.0)).strong().color(pal.text));
                                settings_blob(ui, &pal, r, 1.0, |ui| {
                                    settings_row(ui, &pal, r, 1.0, rp("sfx", "\u{f057e}", "Mute UI Sound Effects", "Disable audio feedback on shell interactions", &hl), |ui| {
                                        if settings_toggle(ui, &mut self.anim, &pal, "sfx_tgl", &mut self.cfg.general.mute_sfx, dt) { dirty_shell = true; }
                                    });
                                });
                            }
                        }

                        Tab::Display => {
                            ui.label(egui::RichText::new("Display & Gamma").font(body_font(20.0)).strong().color(pal.text));
                            settings_blob(ui, &pal, r, 1.0, |ui| {
                                let nl_on = self.cfg.display.night_light_enabled;
                                settings_group_id(ui, &mut self.anim, &pal, r, 1.0, dt, &mut dirty_gamma,
                                    rp("nl_grp", "\u{f00e0}", "Blue Light Filter (serpantinum-gamma)", "Control Wayland gamma temperature", &hl),
                                    nl_on,

                                    |ui, anim, d| { if settings_toggle(ui, anim, &pal, "nl_tgl", &mut self.cfg.display.night_light_enabled, dt) { *d = true; } },
                                    |ui, _anim, d| {
                                        settings_row(ui, &pal, r, 1.0, rp("ctemp", "", "Color Temperature", "Lower values reduce eye strain", &hl), |ui| {
                                            if settings_slider(ui, &pal, &mut self.cfg.display.color_temperature, 2500..=6500, "K") { *d = true; }
                                        });
                                        settings_row(ui, &pal, r, 1.0, rp("edim", "", "Extra Dimming", "Dim output below backlight minimum", &hl), |ui| {
                                            if settings_slider(ui, &pal, &mut self.cfg.display.extra_dim, 0..=80, "%") { *d = true; }
                                        });
                                    },
                                );
                            });
                        }

                        _ => {
                            ui.label(egui::RichText::new(self.active_tab.label()).font(body_font(20.0)).strong().color(pal.text));
                            settings_blob(ui, &pal, r, 1.0, |ui| {
                                settings_row(ui, &pal, r, 1.0, rp("info", self.active_tab.icon(), "Serpantinum Shell Settings", "Synced with ~/.config/serpantinum/settings.json & Quickshell", &hl), |ui| {
                                    if ui.button("Reload Shell").clicked() { dirty_shell = true; }
                                });
                            });
                        }
                    }
                });
            });

        if dirty_shell || dirty_gamma || dirty_audio {
            let _ = save_config_atomic(&self.cfg);
            if dirty_gamma { ipc::apply_gamma(&self.cfg.display); }
            if dirty_audio { ipc::apply_audio(&self.cfg.audio); }
            if dirty_shell { ipc::apply_shell_reload(&self.cfg); }
        }
        self.anim.request_repaint_if_active(ctx);
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([960.0, 640.0])
            .with_title("Serpantinum Settings"),
        ..Default::default()
    };
    eframe::run_native("Serpantinum Settings", options, Box::new(|cc| Ok(Box::new(SettingsApp::new(cc)))))
}
