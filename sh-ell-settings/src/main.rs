mod anim;
mod bar_cfg;
mod bar_page;
mod config;
mod ipc;
mod theme;
mod wallpaper_cfg;
mod widgets;

use bar_cfg::BarFile;
use anim::{out_cubic, out_expo, AnimBank};
use config::{load_config, save_config_atomic, spawn_config_watcher, ShEllConfig};
use eframe::egui::{self, Align2, Color32, CornerRadius, Id, Pos2, Rect, Sense, Stroke, Vec2};
use notify::RecommendedWatcher;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use theme::{load_theme_presets, resolve_palette, ThemePalette, ThemePreset};
use wallpaper_cfg::{
    clear_thumbnail_cache, spawn_wallpaper_watcher, WallpaperEntry, WallpaperQuality,
    WallpaperSwitcherConfig, WallpaperSwitcherState, TRANSITION_KINDS,
};
use widgets::{
    alpha_c, blob_divider, body_font, icon_font, settings_blob, settings_color_hex,
    settings_dropdown, settings_group_id, settings_row, settings_slider, settings_toggle,
    setup_nerdfont, theme_preset_tile, SettingsRowProps,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Welcome,
    General,
    Display,
    Theme,
    Bar,
    Dock,
    Launcher,
    Osd,
    Notifications,
    Screenshot,
    Wellbeing,
    Idle,
    About,
}

impl Tab {
    const ALL: [Tab; 13] = [
        Tab::Welcome,
        Tab::General,
        Tab::Display,
        Tab::Theme,
        Tab::Bar,
        Tab::Dock,
        Tab::Launcher,
        Tab::Osd,
        Tab::Notifications,
        Tab::Screenshot,
        Tab::Wellbeing,
        Tab::Idle,
        Tab::About,
    ];

    fn label(&self) -> &'static str {
        match self {
            Tab::Welcome => "Welcome",
            Tab::General => "General",
            Tab::Display => "Display",
            Tab::Theme => "Theme",
            Tab::Bar => "Bar",
            Tab::Dock => "Dock",
            Tab::Launcher => "Launcher",
            Tab::Osd => "On-Screen Display",
            Tab::Notifications => "Notifications",
            Tab::Screenshot => "Screenshot",
            Tab::Wellbeing => "Wellbeing",
            Tab::Idle => "Idle",
            Tab::About => "About",
        }
    }

    fn icon(&self) -> &'static str {
        match self {
            Tab::Welcome => "\u{f02dc}",
            Tab::General => "\u{f0493}",
            Tab::Display => "\u{f00e0}",
            Tab::Theme => "\u{f03d8}",
            Tab::Bar => "\u{f05b2}",
            Tab::Dock => "\u{f0baf}",
            Tab::Launcher => "\u{f0d46}",
            Tab::Osd => "\u{f057e}",
            Tab::Notifications => "\u{f009a}",
            Tab::Screenshot => "\u{f0e51}",
            Tab::Wellbeing => "\u{f0109}",
            Tab::Idle => "\u{f04b2}",
            Tab::About => "\u{f02fd}",
        }
    }

    fn separator_before(&self) -> bool {
        matches!(self, Tab::Bar | Tab::Wellbeing | Tab::About)
    }

    fn subtabs(&self) -> &'static [&'static (&'static str, &'static str)] {
        match self {
            Tab::General => {
                &[&("\u{f0493}", "General"), &("\u{f057e}", "Audio Engine"), &("\u{f0595}", "Weather")]
            }
            Tab::Display => &[
                &("\u{f0379}", "Display & Gamma"),
                &("\u{f0570}", "Widgets"),
                &("\u{f033e}", "Lock screen"),
            ],
            Tab::Theme => &[
                &("\u{f03d8}", "Appearance"),
                &("\u{f0e09}", "Wallpapers"),
                &("\u{f0493}", "Wallpaper Switcher"),
            ],
            Tab::Bar => &[&("\u{f035c}", "General"), &("\u{f0431}", "Modules")],
            Tab::Notifications => &[&("\u{f009a}", "Notifications"), &("\u{f03d8}", "Styles")],
            _ => &[],
        }
    }
}

struct SettingsApp {
    cfg: ShEllConfig,
    bar: BarFile,
    bar_dirty_at: Option<Instant>,
    wallpaper_cfg: WallpaperSwitcherConfig,
    wallpaper_state: WallpaperSwitcherState,
    presets: Vec<ThemePreset>,
    wallpapers: Vec<WallpaperEntry>,
    wallpaper_filter: String,
    active_wallpaper: String,
    new_dir_input: String,
    new_cmd_input: String,
    wp_dirty_at: Option<Instant>,
    status_msg: Option<(String, Instant)>,
    active_tab: Tab,
    sub_tab: usize,
    search: String,
    highlight_id: String,
    anim: AnimBank,
    _watcher: Option<RecommendedWatcher>,
    watch_rx: Option<mpsc::Receiver<()>>,
    _wp_watchers: Option<Vec<RecommendedWatcher>>,
    wp_watch_rx: Option<mpsc::Receiver<()>>,
}

impl SettingsApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_nerdfont(&cc.egui_ctx);
        let mut cfg = load_config();
        let presets = load_theme_presets();
        if let Some(idx) = ipc::read_active_qs_theme_idx() {
            if let Some(p) = presets.iter().find(|p| p.quickshell_idx == Some(idx)) {
                cfg.theme.active_preset = p.name.clone();
            }
        }
        let wallpaper_cfg = WallpaperSwitcherConfig::load();
        let wallpaper_state = WallpaperSwitcherState::load();
        let wallpapers = wallpaper_cfg.list_wallpapers();
        let active_wallpaper = wallpaper_state.active_path();
        let (watcher, watch_rx) = match spawn_config_watcher() {
            Some((w, r)) => (Some(w), Some(r)),
            None => (None, None),
        };
        let (wp_watchers, wp_watch_rx) = match spawn_wallpaper_watcher() {
            Some((w, r)) => (Some(w), Some(r)),
            None => (None, None),
        };
        Self {
            cfg,
            bar: BarFile::open(bar_cfg::path()),
            bar_dirty_at: None,
            wallpaper_cfg,
            wallpaper_state,
            presets,
            wallpapers,
            wallpaper_filter: String::new(),
            active_wallpaper,
            new_dir_input: String::new(),
            new_cmd_input: String::new(),
            wp_dirty_at: None,
            status_msg: None,
            active_tab: Tab::Theme,
            sub_tab: 0,
            search: String::new(),
            highlight_id: String::new(),
            anim: AnimBank::default(),
            _watcher: watcher,
            watch_rx,
            _wp_watchers: wp_watchers,
            wp_watch_rx,
        }
    }

    fn set_status(&mut self, msg: impl Into<String>) {
        self.status_msg = Some((msg.into(), Instant::now()));
    }

    fn mark_wp_dirty(&mut self) {
        self.wp_dirty_at = Some(Instant::now());
    }

    fn flush_wp_now(&mut self) {
        self.wp_dirty_at = None;
        match self.wallpaper_cfg.save() {
            Ok(()) => self.set_status("Saved ~/.config/wallpaper-switcher/config.toml"),
            Err(e) => self.set_status(format!("Error saving wallpaper-switcher config: {e}")),
        }
    }

    fn save_bar(&mut self) {
        self.bar_dirty_at = None;
        match self.bar.save() {
            Ok(()) => self.set_status("Saved bar.json"),
            Err(e) => self.set_status(format!("Error saving bar.json: {e}")),
        }
    }

    fn refresh_wallpapers(&mut self) {
        self.wallpaper_state = WallpaperSwitcherState::load();
        self.active_wallpaper = self.wallpaper_state.active_path();
        self.wallpapers = self.wallpaper_cfg.list_wallpapers();
    }
}

impl Drop for SettingsApp {
    fn drop(&mut self) {
        if self.wp_dirty_at.is_some() {
            let _ = self.wallpaper_cfg.save();
        }
        let _ = self.bar.save();
    }
}

fn rp<'a>(
    id: &'a str,
    icon: &'a str,
    title: &'a str,
    desc: &'a str,
    hl: &str,
) -> SettingsRowProps<'a> {
    SettingsRowProps {
        id,
        icon,
        title,
        description: desc,
        standalone: false,
        highlight_flash: if hl == id { 1.0 } else { 0.0 },
        dimmed: false,
    }
}

fn parse_csv_keys(s: &str) -> Vec<String> {
    s.split(',')
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(str::to_string)
        .collect()
}

fn keybind_row(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    r: f32,
    hl: &str,
    id: &str,
    label: &str,
    keys: &mut Vec<String>,
) -> bool {
    let mut joined = keys.join(", ");
    let mut changed = false;
    settings_row(ui, pal, r, 1.0, rp(id, "", label, "Comma-separated XKB keys (e.g. Left, h)", hl), |ui| {
        if ui
            .add(egui::TextEdit::singleline(&mut joined).desired_width(190.0).font(body_font(12.0)))
            .changed()
        {
            *keys = parse_csv_keys(&joined);
            changed = true;
        }
    });
    changed
}

impl eframe::App for SettingsApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(rx) = &self.watch_rx {
            let mut ch = false;
            while rx.try_recv().is_ok() {
                ch = true;
            }
            if ch {
                self.bar.reload();
                let d = load_config();
                if d != self.cfg {
                    self.cfg = d;
                }
            }
        }
        if let Some(rx) = &self.wp_watch_rx {
            let mut ch = false;
            while rx.try_recv().is_ok() {
                ch = true;
            }
            if ch {
                if self.wp_dirty_at.is_none() {
                    let loaded = WallpaperSwitcherConfig::load();
                    if loaded != self.wallpaper_cfg {
                        self.wallpaper_cfg = loaded;
                    }
                }
                self.refresh_wallpapers();
            }
        }
        if let Some(t) = self.wp_dirty_at {
            if t.elapsed() >= Duration::from_millis(250) {
                self.flush_wp_now();
            } else {
                ctx.request_repaint_after(Duration::from_millis(80));
            }
        }
        // saved shortly after the last change, so dragging a slider writes once
        if let Some(t) = self.bar_dirty_at {
            if t.elapsed() >= Duration::from_millis(250) {
                self.save_bar();
            } else {
                ctx.request_repaint_after(Duration::from_millis(80));
            }
        }
        if let Some((_, at)) = &self.status_msg {
            if at.elapsed() > Duration::from_secs(4) {
                self.status_msg = None;
            }
        }

        let dt = ctx.input(|i| i.stable_dt).min(0.05);
        let pal = resolve_palette(&self.presets, &self.cfg.theme.active_preset, &self.cfg.theme.mode);
        let r = self.cfg.theme.border_radius;

        let mut vis = if self.cfg.theme.mode == "light" {
            egui::Visuals::light()
        } else {
            egui::Visuals::dark()
        };
        vis.panel_fill = alpha_c(pal.base, 0.75);
        vis.window_fill = alpha_c(pal.base, 0.75);
        vis.widgets.noninteractive.bg_fill = alpha_c(pal.surface0, 0.85);
        vis.widgets.inactive.bg_fill = alpha_c(pal.surface1, 0.85);
        vis.widgets.hovered.bg_fill = alpha_c(pal.surface2, 0.9);
        vis.widgets.active.bg_fill = pal.mauve;
        ctx.set_visuals(vis);

        let (mut dirty_shell, mut dirty_gamma, mut dirty_audio) = (false, false, false);

        egui::SidePanel::left("shell_sidebar")
            .exact_width(215.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(alpha_c(pal.mantle, 0.75))
                    .stroke(Stroke::new(1.0_f32, alpha_c(pal.surface1, 0.35)))
                    .inner_margin(egui::Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("\u{f02dc}").font(icon_font(19.0)).color(pal.mauve));
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(
                            egui::RichText::new("SH-ell")
                                .font(body_font(15.0))
                                .strong()
                                .color(pal.text),
                        );
                        ui.label(
                            egui::RichText::new("Shell Settings")
                                .font(body_font(11.0))
                                .color(pal.subtext0),
                        );
                    });
                });
                ui.add_space(10.0);
                egui::Frame::new()
                    .fill(alpha_c(pal.surface0, 0.6))
                    .corner_radius(CornerRadius::same((r * 0.8) as u8))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("\u{f0349}")
                                    .font(icon_font(13.0))
                                    .color(pal.subtext0),
                            );
                            ui.add(
                                egui::TextEdit::singleline(&mut self.search)
                                    .hint_text("Search...")
                                    .frame(false)
                                    .desired_width(ui.available_width()),
                            );
                        });
                    });
                ui.add_space(8.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    for tab in Tab::ALL {
                        if tab.separator_before() {
                            ui.add_space(4.0);
                            let (sr, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 1.0),
                                Sense::hover(),
                            );
                            ui.painter().rect_filled(
                                Rect::from_min_max(
                                    Pos2::new(sr.min.x + 8.0, sr.min.y),
                                    Pos2::new(sr.max.x - 8.0, sr.max.y),
                                ),
                                0.0,
                                alpha_c(pal.surface1, 0.45),
                            );
                            ui.add_space(4.0);
                        }
                        let sel = self.active_tab == tab && self.search.trim().is_empty();
                        let t = self.anim.animate_linear(
                            Id::new(("tab", tab as u8)),
                            if sel { 1.0 } else { 0.0 },
                            dt,
                            0.18,
                        );
                        let eased = out_expo(t);
                        let (rect, resp) = ui
                            .allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::click());
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            self.active_tab = tab;
                            self.sub_tab = 0;
                            self.search.clear();
                            self.highlight_id.clear();
                            self.anim.trigger(Id::new("fade"), 0.0);
                        }
                        let bg = if eased > 0.01 {
                            alpha_c(pal.mauve, 0.2 * eased)
                        } else if resp.hovered() {
                            alpha_c(pal.surface0, 0.55)
                        } else {
                            Color32::TRANSPARENT
                        };
                        ui.painter().rect_filled(rect, CornerRadius::same((r * 0.75) as u8), bg);
                        if eased > 0.05 {
                            let bh = 16.0 * eased;
                            ui.painter().rect_filled(
                                Rect::from_min_max(
                                    Pos2::new(rect.min.x + 3.0, rect.center().y - bh * 0.5),
                                    Pos2::new(rect.min.x + 6.0, rect.center().y + bh * 0.5),
                                ),
                                1.5,
                                pal.mauve,
                            );
                        }
                        ui.painter().text(
                            Pos2::new(rect.min.x + 18.0, rect.center().y),
                            Align2::CENTER_CENTER,
                            tab.icon(),
                            icon_font(15.0),
                            if sel { pal.mauve } else { pal.subtext0 },
                        );
                        ui.painter().text(
                            Pos2::new(rect.min.x + 34.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            tab.label(),
                            body_font(13.0),
                            if sel { pal.mauve } else { pal.text },
                        );
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(alpha_c(pal.base, 0.75))
                    .inner_margin(egui::Margin::symmetric(22, 16)),
            )
            .show(ctx, |ui| {
                ui.multiply_opacity(out_cubic(
                    self.anim.animate_linear(Id::new("fade"), 1.0, dt, 0.22),
                ));

                ui.horizontal(|ui| {
                    let subs = self.active_tab.subtabs();
                    if self.search.trim().is_empty() && !subs.is_empty() {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for (idx, (ic, name)) in subs.iter().enumerate() {
                            let active = self.sub_tab == idx;
                            let fill = if active {
                                alpha_c(pal.mauve, 0.22)
                            } else {
                                alpha_c(pal.surface0, 0.5)
                            };
                            let stroke = if active {
                                Stroke::new(1.0_f32, pal.mauve)
                            } else {
                                Stroke::NONE
                            };
                            let resp = egui::Frame::new()
                                .fill(fill)
                                .stroke(stroke)
                                .corner_radius(CornerRadius::same(14))
                                .inner_margin(egui::Margin::symmetric(12, 6))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        ui.label(
                                            egui::RichText::new(*ic)
                                                .font(icon_font(13.0))
                                                .color(if active { pal.mauve } else { pal.subtext0 }),
                                        );
                                        ui.label(
                                            egui::RichText::new(*name)
                                                .font(body_font(12.0))
                                                .color(if active { pal.mauve } else { pal.text }),
                                        );
                                    });
                                })
                                .response
                                .interact(Sense::click());
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if resp.clicked() {
                                self.sub_tab = idx;
                                self.anim.trigger(Id::new("fade"), 0.0);
                            }
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(egui::RichText::new("✕").font(body_font(13.0)).color(pal.subtext0))
                            .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if let Some((msg, _)) = &self.status_msg {
                            ui.label(egui::RichText::new(msg).font(body_font(11.0)).color(pal.green));
                        }
                    });
                });
                ui.add_space(10.0);

                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 14.0;
                    let q = self.search.trim().to_lowercase();
                    let hl = self.highlight_id.clone();

                    if !q.is_empty() {
                        self.render_search(ui, &pal, r, &q);
                        return;
                    }

                    match self.active_tab {
                        Tab::Theme => match self.sub_tab {
                            1 => self.render_wallpapers(ui, &pal, r, &hl),
                            2 => self.render_wallpaper_switcher_config(ui, &pal, r, dt, &hl),
                            _ => self.render_theme_appearance(ui, &pal, r, dt, &hl, &mut dirty_shell),
                        },
                        Tab::General => {
                            if self.sub_tab == 1 {
                                self.render_audio(ui, &pal, r, dt, &hl, &mut dirty_audio);
                            } else {
                                ui.label(
                                    egui::RichText::new("General Settings")
                                        .font(body_font(20.0))
                                        .strong()
                                        .color(pal.text),
                                );
                                settings_blob(ui, &pal, r, 1.0, |ui| {
                                    settings_row(
                                        ui,
                                        &pal,
                                        r,
                                        1.0,
                                        rp(
                                            "sfx",
                                            "\u{f057e}",
                                            "Mute UI Sound Effects",
                                            "Disable audio feedback on shell interactions",
                                            &hl,
                                        ),
                                        |ui| {
                                            if settings_toggle(
                                                ui,
                                                &mut self.anim,
                                                &pal,
                                                "sfx_tgl",
                                                &mut self.cfg.general.mute_sfx,
                                                dt,
                                            ) {
                                                dirty_shell = true;
                                            }
                                        },
                                    );
                                });
                            }
                        }
                        Tab::Bar => {
                            if let Some(e) = &self.bar.error {
                                ui.label(egui::RichText::new(e).font(body_font(13.0)).color(pal.red));
                                ui.label("Fix the file to edit it here; it has been left as it is.");
                            } else {
                                let was_dirty = self.bar.dirty;
                                // every change restarts the wait
                                self.bar.dirty = false;
                                if self.sub_tab == 1 {
                                    bar_page::widgets(ui, &pal, r, &mut self.bar);
                                } else {
                                    bar_page::appearance(ui, &pal, r, &mut self.bar);
                                }
                                if self.bar.dirty {
                                    self.bar_dirty_at = Some(Instant::now());
                                    ui.ctx().request_repaint();
                                }
                                self.bar.dirty |= was_dirty;
                            }
                        }
                        Tab::Display => {
                            self.render_display(ui, &pal, r, dt, &hl, &mut dirty_gamma);
                        }
                        _ => {
                            ui.label(
                                egui::RichText::new(self.active_tab.label())
                                    .font(body_font(20.0))
                                    .strong()
                                    .color(pal.text),
                            );
                            settings_blob(ui, &pal, r, 1.0, |ui| {
                                settings_row(
                                    ui,
                                    &pal,
                                    r,
                                    1.0,
                                    rp(
                                        "info",
                                        self.active_tab.icon(),
                                        "SH-ell Settings",
                                        "Synced with ~/.config/sh-ell/settings.json, ~/.config/wallpaper-switcher/config.toml & Quickshell",
                                        &hl,
                                    ),
                                    |ui| {
                                        if ui.button("Reload Shell").clicked() {
                                            dirty_shell = true;
                                        }
                                    },
                                );
                            });
                        }
                    }
                });
            });

        if dirty_shell || dirty_gamma || dirty_audio {
            let _ = save_config_atomic(&self.cfg);
            if dirty_gamma {
                ipc::apply_gamma(&self.cfg.display);
            }
            if dirty_audio {
                ipc::apply_audio(&self.cfg.audio);
            }
            if dirty_shell {
                ipc::apply_shell_reload(&self.cfg);
            }
        }
        self.anim.request_repaint_if_active(ctx);
    }
}

impl SettingsApp {
    fn render_search(&mut self, ui: &mut egui::Ui, pal: &ThemePalette, r: f32, q: &str) {
        ui.label(
            egui::RichText::new(format!("Search results for: {}", self.search))
                .font(body_font(17.0))
                .strong()
                .color(pal.text),
        );
        let hits: &[(&str, &str, Tab, usize, &str)] = &[
            (
                "qs_themes",
                "Quickshell Bar & Shell Themes",
                Tab::Theme,
                0,
                "Mojave Night, Tokyo Ghoul, Dracula, Frostwood, Catppuccin, Sync Wallpaper Switcher",
            ),
            (
                "wp_list",
                "Wallpaper Browser & Favorites",
                Tab::Theme,
                1,
                "Browse images and videos, apply wallpaper, toggle favorites",
            ),
            (
                "sw_dirs",
                "Wallpaper Directories",
                Tab::Theme,
                2,
                "Folders to scan for wallpapers, on_change commands, set_command",
            ),
            (
                "sw_transition",
                "Wallpaper Transitions & Animations",
                Tab::Theme,
                2,
                "fade, wipe, circle, swipe, paint, wave, blinds, clock, hex, ink, speed",
            ),
            (
                "sw_ui",
                "Wallpaper Picker UI & Online Search",
                Tab::Theme,
                2,
                "Wallhaven online search, close on apply, font size, UI scale",
            ),
            (
                "sw_theme",
                "Wallpaper Picker Blur, Shadows & Palette",
                Tab::Theme,
                2,
                "Toolbar blur, card shadows, opacity, dim, border radius, hex colors",
            ),
            (
                "sw_layout",
                "Wallpaper Carousel Layout",
                Tab::Theme,
                2,
                "Card width, card height, skew slant",
            ),
            (
                "sw_thumbs",
                "Wallpaper Thumbnails & Performance",
                Tab::Theme,
                2,
                "Thumbnail quality low balanced high, cache limit, decode threads",
            ),
            (
                "sw_keys",
                "Wallpaper Picker Keybindings",
                Tab::Theme,
                2,
                "Customize left, right, apply, close, favorite, random, search shortcuts",
            ),
            (
                "eq_grp",
                "PipeWire 10-Band Equalizer",
                Tab::General,
                1,
                "Real-time DSP filter chain via sh-ell-audio",
            ),
            (
                "nl_grp",
                "Blue Light Filter (sh-ell-gamma)",
                Tab::Display,
                0,
                "Color temperature and extra software dimming",
            ),
        ];
        let bar_hits: &[(&str, &str, Tab, usize, &str)] = &[
            ("bar", "Bar Layout & Appearance", Tab::Bar, 0,
             "position, style, length, thickness, margin, radius, opacity, shadow, border, font, colours, spacing, padding"),
            ("bar_modules", "Bar Widgets", Tab::Bar, 1,
             "add, remove, reorder start, center and end: clock, launcher, workspaces, title, media, volume, skyline"),
        ];
        for &(id, title, tab, sub, desc) in bar_hits.iter().chain(hits) {
            if title.to_lowercase().contains(q) || desc.to_lowercase().contains(q) {
                let resp = egui::Frame::new()
                    .fill(alpha_c(pal.surface0, 0.5))
                    .corner_radius(CornerRadius::same(r as u8))
                    .inner_margin(egui::Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(tab.icon()).font(icon_font(16.0)).color(pal.mauve));
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new(format!("{}  ›  {}", tab.label(), title))
                                        .font(body_font(13.0))
                                        .strong()
                                        .color(pal.text),
                                );
                                ui.label(egui::RichText::new(desc).font(body_font(11.0)).color(pal.subtext0));
                            });
                        });
                    })
                    .response
                    .interact(Sense::click());
                if resp.clicked() {
                    self.active_tab = tab;
                    self.sub_tab = sub;
                    self.highlight_id = id.to_string();
                    self.search.clear();
                }
            }
        }
    }

    fn render_theme_appearance(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        r: f32,
        dt: f32,
        hl: &str,
        dirty_shell: &mut bool,
    ) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Quickshell & Shell Themes")
                    .font(body_font(20.0))
                    .strong()
                    .color(pal.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Sync Active Theme to Switcher").clicked() {
                    pal.apply_to_wallpaper_switcher(&mut self.wallpaper_cfg.theme);
                    self.flush_wp_now();
                }
            });
        });

        settings_blob(ui, pal, r, 1.0, |ui| {
            settings_row(
                ui,
                pal,
                r,
                1.0,
                rp(
                    "sync_sw",
                    "\u{f03d8}",
                    "Auto-sync Theme to Wallpaper Switcher",
                    "Apply selected SH-ell theme colors to ~/.config/wallpaper-switcher/config.toml",
                    hl,
                ),
                |ui| {
                    if settings_toggle(
                        ui,
                        &mut self.anim,
                        pal,
                        "sync_sw_tgl",
                        &mut self.cfg.theme.sync_wallpaper_switcher,
                        dt,
                    ) {
                        *dirty_shell = true;
                        if self.cfg.theme.sync_wallpaper_switcher {
                            pal.apply_to_wallpaper_switcher(&mut self.wallpaper_cfg.theme);
                            self.flush_wp_now();
                        }
                    }
                },
            );
        });

        egui::Frame::new()
            .fill(alpha_c(pal.surface0, 0.4))
            .corner_radius(CornerRadius::same(r as u8))
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                    let mut picked: Option<(String, Option<usize>, ThemePalette)> = None;
                    for preset in &self.presets {
                        let sel = self.cfg.theme.active_preset.eq_ignore_ascii_case(&preset.name);
                        if theme_preset_tile(ui, pal, preset, sel, r) {
                            picked = Some((preset.name.clone(), preset.quickshell_idx, preset.palette));
                        }
                    }
                    if let Some((name, qs_idx, new_pal)) = picked {
                        self.cfg.theme.active_preset = name;
                        if let Some(idx) = qs_idx {
                            ipc::set_quickshell_theme(idx);
                            self.refresh_wallpapers();
                        }
                        if self.cfg.theme.sync_wallpaper_switcher {
                            new_pal.apply_to_wallpaper_switcher(&mut self.wallpaper_cfg.theme);
                            self.flush_wp_now();
                        }
                        *dirty_shell = true;
                    }
                });
            });
    }

    fn render_wallpapers(&mut self, ui: &mut egui::Ui, pal: &ThemePalette, r: f32, hl: &str) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Wallpaper Switcher")
                    .font(body_font(20.0))
                    .strong()
                    .color(pal.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Open Picker").clicked() {
                    ipc::open_wallpaper_picker();
                }
                if ui.button("Random").clicked() {
                    ipc::next_wallpaper();
                }
                if ui.button("Refresh").clicked() {
                    self.refresh_wallpapers();
                }
                if ui.button("Switcher Settings").clicked() {
                    self.sub_tab = 2;
                }
            });
        });

        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Filter:").font(body_font(12.0)).color(pal.subtext0));
            ui.add(
                egui::TextEdit::singleline(&mut self.wallpaper_filter)
                    .hint_text("Type filename...")
                    .desired_width(220.0),
            );
        });

        let filter = self.wallpaper_filter.trim().to_lowercase();
        let filtered: Vec<WallpaperEntry> = self
            .wallpapers
            .iter()
            .filter(|w| filter.is_empty() || w.name.to_lowercase().contains(&filter))
            .cloned()
            .collect();

        settings_blob(ui, pal, r, 1.0, |ui| {
            if filtered.is_empty() {
                let dirs_desc = self.wallpaper_cfg.wallpaper_dirs.join(", ");
                settings_row(
                    ui,
                    pal,
                    r,
                    1.0,
                    rp("wp_empty", "\u{f0e09}", "No wallpapers found", &dirs_desc, hl),
                    |_| {},
                );
            } else {
                for (idx, wp) in filtered.iter().enumerate() {
                    if idx > 0 {
                        blob_divider(ui, pal);
                    }
                    let full = wp.path.to_string_lossy().to_string();
                    let is_cur = full == self.active_wallpaper;
                    let is_fav = self.wallpaper_state.is_favorite(&wp.path);
                    let title = if wp.video {
                        format!("{} [video]", wp.name)
                    } else {
                        wp.name.clone()
                    };
                    let desc = if is_cur {
                        "Active wallpaper (managed by wallpaper-switcher)"
                    } else {
                        "Click Apply to switch wallpaper"
                    };
                    settings_row(
                        ui,
                        pal,
                        r,
                        1.0,
                        rp("wp_list", "\u{f0e09}", &title, desc, if is_cur { "wp_list" } else { "" }),
                        |ui| {
                            ui.horizontal(|ui| {
                                if ui.selectable_label(is_cur, if is_cur { "Active" } else { "Apply" }).clicked() {
                                    self.active_wallpaper = full.clone();
                                    ipc::set_wallpaper(&full);
                                }
                                if ui.button(if is_fav { "★" } else { "☆" }).clicked() {
                                    self.wallpaper_state.toggle_favorite(&wp.path);
                                    let _ = self.wallpaper_state.save();
                                }
                            });
                        },
                    );
                }
            }
        });
    }

    fn render_wallpaper_switcher_config(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        r: f32,
        dt: f32,
        hl: &str,
    ) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Wallpaper Switcher Configuration")
                    .font(body_font(20.0))
                    .strong()
                    .color(pal.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Open Picker").clicked() {
                    if self.wp_dirty_at.is_some() {
                        self.flush_wp_now();
                    }
                    ipc::open_wallpaper_picker();
                }
                if ui.button("Save Now").clicked() {
                    self.flush_wp_now();
                }
                if ui.button("Reset Defaults").clicked() {
                    let preserved = std::mem::take(&mut self.wallpaper_cfg.wallpapers);
                    self.wallpaper_cfg = WallpaperSwitcherConfig::default();
                    self.wallpaper_cfg.wallpapers = preserved;
                    self.flush_wp_now();
                    self.refresh_wallpapers();
                }
            });
        });

        settings_blob(ui, pal, r, 1.0, |ui| {
            settings_row(
                ui,
                pal,
                r,
                1.0,
                rp(
                    "sw_dirs",
                    "\u{f024b}",
                    "Wallpaper Directories",
                    "Folders scanned by wallpaper-switcher (first directory receives online downloads)",
                    hl,
                ),
                |ui| {
                    ui.horizontal(|ui| {
                        if ui.button("Add").clicked() && !self.new_dir_input.trim().is_empty() {
                            self.wallpaper_cfg.wallpaper_dirs.push(self.new_dir_input.trim().to_string());
                            self.new_dir_input.clear();
                            self.flush_wp_now();
                            self.refresh_wallpapers();
                        }
                        ui.add(
                            egui::TextEdit::singleline(&mut self.new_dir_input)
                                .hint_text("~/Pictures/Wallpapers")
                                .desired_width(180.0),
                        );
                    });
                },
            );
            let mut remove_dir: Option<usize> = None;
            let len = self.wallpaper_cfg.wallpaper_dirs.len();
            for i in 0..len {
                blob_divider(ui, pal);
                let mut val = self.wallpaper_cfg.wallpaper_dirs[i].clone();
                settings_row(ui, pal, r, 1.0, rp("sw_dir_item", "", &format!("Folder {}", i + 1), "", hl), |ui| {
                    ui.horizontal(|ui| {
                        if len > 1 && ui.button("Remove").clicked() {
                            remove_dir = Some(i);
                        }
                        if ui.add(egui::TextEdit::singleline(&mut val).desired_width(220.0)).changed() {
                            self.wallpaper_cfg.wallpaper_dirs[i] = val;
                            self.mark_wp_dirty();
                        }
                    });
                });
            }
            if let Some(idx) = remove_dir {
                self.wallpaper_cfg.wallpaper_dirs.remove(idx);
                self.flush_wp_now();
                self.refresh_wallpapers();
            }

            blob_divider(ui, pal);
            let mut has_set_cmd = self.wallpaper_cfg.set_command.is_some();
            settings_row(
                ui,
                pal,
                r,
                1.0,
                rp(
                    "sw_set_cmd",
                    "\u{f018d}",
                    "Custom Set Command",
                    "Override built-in Wayland wallpaper daemon (uses $WALLPAPER)",
                    hl,
                ),
                |ui| {
                    if settings_toggle(ui, &mut self.anim, pal, "sw_set_cmd_tgl", &mut has_set_cmd, dt) {
                        self.wallpaper_cfg.set_command = if has_set_cmd {
                            Some("swww img \"$WALLPAPER\"".into())
                        } else {
                            None
                        };
                        self.flush_wp_now();
                    }
                },
            );
            let mut dirty_cmd = false;
            if let Some(cmd) = &mut self.wallpaper_cfg.set_command {
                blob_divider(ui, pal);
                settings_row(ui, pal, r, 1.0, rp("sw_set_cmd_val", "", "Command", "Executed with sh -c", hl), |ui| {
                    if ui.add(egui::TextEdit::singleline(cmd).desired_width(240.0)).changed() {
                        dirty_cmd = true;
                    }
                });
            }
            if dirty_cmd {
                self.mark_wp_dirty();
            }
        });

        settings_blob(ui, pal, r, 1.0, |ui| {
            settings_row(
                ui,
                pal,
                r,
                1.0,
                rp(
                    "sw_transition",
                    "\u{f04e8}",
                    "Transition Effect",
                    "Shader transition played by wallpaper-switcher daemon when changing wallpaper",
                    hl,
                ),
                |ui| {
                    if settings_dropdown(ui, "sw_trans_cb", &mut self.wallpaper_cfg.transition.kind, TRANSITION_KINDS) {
                        self.flush_wp_now();
                    }
                },
            );
            blob_divider(ui, pal);
            let mut custom_dur = self.wallpaper_cfg.transition.duration_ms.is_some();
            settings_row(
                ui,
                pal,
                r,
                1.0,
                rp(
                    "sw_dur_tgl",
                    "",
                    "Custom Transition Duration",
                    "Override per-effect default duration",
                    hl,
                ),
                |ui| {
                    if settings_toggle(ui, &mut self.anim, pal, "sw_dur_tgl", &mut custom_dur, dt) {
                        self.wallpaper_cfg.transition.duration_ms = if custom_dur { Some(1200) } else { None };
                        self.flush_wp_now();
                    }
                },
            );
            let mut dirty_dur = false;
            if let Some(dur) = &mut self.wallpaper_cfg.transition.duration_ms {
                blob_divider(ui, pal);
                settings_row(ui, pal, r, 1.0, rp("sw_dur_ms", "", "Duration", "Milliseconds (1..10000)", hl), |ui| {
                    if settings_slider(ui, pal, dur, 100..=5000, " ms") {
                        dirty_dur = true;
                    }
                });
            }
            if dirty_dur {
                self.mark_wp_dirty();
            }
            blob_divider(ui, pal);
            let anim_on = self.wallpaper_cfg.animation.enabled;
            let mut dirty_anim = false;
            settings_group_id(
                ui,
                &mut self.anim,
                pal,
                r,
                1.0,
                dt,
                &mut dirty_anim,
                rp(
                    "sw_anim",
                    "\u{f040a}",
                    "Picker & Transition Animations",
                    "Disable to snap immediately with minimal CPU/GPU usage",
                    hl,
                ),
                anim_on,
                |ui, anim, d| {
                    if settings_toggle(ui, anim, pal, "sw_anim_tgl", &mut self.wallpaper_cfg.animation.enabled, dt) {
                        *d = true;
                    }
                },
                |ui, _, d| {
                    settings_row(ui, pal, r, 1.0, rp("sw_speed", "", "Animation Speed", "2.0 is twice as fast", hl), |ui| {
                        if settings_slider(ui, pal, &mut self.wallpaper_cfg.animation.speed, 0.2_f32..=4.0_f32, "x") {
                            *d = true;
                        }
                    });
                },
            );
            if dirty_anim {
                self.mark_wp_dirty();
            }
        });

        settings_blob(ui, pal, r, 1.0, |ui| {
            settings_row(
                ui,
                pal,
                r,
                1.0,
                rp("sw_ui", "\u{f0349}", "Online Search (Wallhaven)", "Enable Wallhaven search tab in picker", hl),
                |ui| {
                    if settings_toggle(ui, &mut self.anim, pal, "sw_online_tgl", &mut self.wallpaper_cfg.ui.online_search, dt) {
                        self.flush_wp_now();
                    }
                },
            );
            blob_divider(ui, pal);
            settings_row(
                ui,
                pal,
                r,
                1.0,
                rp("sw_close", "", "Close Picker on Apply", "Automatically close overlay after selecting a wallpaper", hl),
                |ui| {
                    if settings_toggle(ui, &mut self.anim, pal, "sw_close_tgl", &mut self.wallpaper_cfg.ui.close_on_apply, dt) {
                        self.flush_wp_now();
                    }
                },
            );
            blob_divider(ui, pal);
            settings_row(
                ui,
                pal,
                r,
                1.0,
                rp("sw_fsize", "", "Toolbar Font Size", "Toolbar scales proportionally with font size", hl),
                |ui| {
                    if settings_slider(ui, pal, &mut self.wallpaper_cfg.ui.font_size, 8.0_f32..=28.0_f32, " px") {
                        self.mark_wp_dirty();
                    }
                },
            );
            blob_divider(ui, pal);
            let mut font_str = self.wallpaper_cfg.ui.font.clone().unwrap_or_default();
            settings_row(
                ui,
                pal,
                r,
                1.0,
                rp("sw_font", "", "Font Family or .ttf Path", "Leave blank for system default (Adwaita Mono)", hl),
                |ui| {
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut font_str)
                                .hint_text("Adwaita Mono")
                                .desired_width(180.0),
                        )
                        .changed()
                    {
                        self.wallpaper_cfg.ui.font = if font_str.trim().is_empty() {
                            None
                        } else {
                            Some(font_str)
                        };
                        self.mark_wp_dirty();
                    }
                },
            );
            blob_divider(ui, pal);
            let mut custom_scale = self.wallpaper_cfg.ui.scale.is_some();
            settings_row(
                ui,
                pal,
                r,
                1.0,
                rp("sw_scale_tgl", "", "Custom UI Scale", "Override automatic monitor-width scaling", hl),
                |ui| {
                    if settings_toggle(ui, &mut self.anim, pal, "sw_scale_tgl", &mut custom_scale, dt) {
                        self.wallpaper_cfg.ui.scale = if custom_scale { Some(1.0) } else { None };
                        self.flush_wp_now();
                    }
                },
            );
            let mut dirty_scale = false;
            if let Some(sc) = &mut self.wallpaper_cfg.ui.scale {
                blob_divider(ui, pal);
                settings_row(ui, pal, r, 1.0, rp("sw_scale", "", "UI Scale Factor", "0.4 .. 3.0", hl), |ui| {
                    if settings_slider(ui, pal, sc, 0.4_f32..=3.0_f32, "x") {
                        dirty_scale = true;
                    }
                });
            }
            if dirty_scale {
                self.mark_wp_dirty();
            }
        });

        settings_blob(ui, pal, r, 1.0, |ui| {
            settings_row(
                ui,
                pal,
                r,
                1.0,
                rp("sw_theme", "\u{f03d8}", "Toolbar Blur", "Native compositor blur (Niri 26.04+) or blurred backdrop", hl),
                |ui| {
                    if settings_toggle(ui, &mut self.anim, pal, "sw_blur_tgl", &mut self.wallpaper_cfg.theme.blur, dt) {
                        self.flush_wp_now();
                    }
                },
            );
            blob_divider(ui, pal);
            settings_row(
                ui,
                pal,
                r,
                1.0,
                rp("sw_shadows", "", "Card & Toolbar Shadows", "Disable to reduce GPU/CPU fill on weaker hardware", hl),
                |ui| {
                    if settings_toggle(ui, &mut self.anim, pal, "sw_shadows_tgl", &mut self.wallpaper_cfg.theme.shadows, dt) {
                        self.flush_wp_now();
                    }
                },
            );
            blob_divider(ui, pal);
            settings_row(ui, pal, r, 1.0, rp("sw_opacity", "", "Toolbar Opacity", "Tint opacity over blur", hl), |ui| {
                if settings_slider(ui, pal, &mut self.wallpaper_cfg.theme.opacity, 0.0_f32..=1.0_f32, "") {
                    self.mark_wp_dirty();
                }
            });
            blob_divider(ui, pal);
            settings_row(ui, pal, r, 1.0, rp("sw_dim", "", "Background Dim", "Darkens desktop behind picker", hl), |ui| {
                if settings_slider(ui, pal, &mut self.wallpaper_cfg.theme.dim, 0.0_f32..=0.9_f32, "") {
                    self.mark_wp_dirty();
                }
            });
            blob_divider(ui, pal);
            settings_row(ui, pal, r, 1.0, rp("sw_radius", "", "Corner Radius", "Card and toolbar roundness", hl), |ui| {
                if settings_slider(ui, pal, &mut self.wallpaper_cfg.theme.radius, 0.0_f32..=40.0_f32, " px") {
                    self.mark_wp_dirty();
                }
            });
            let color_fields: [(&str, &mut String); 8] = [
                ("Base", &mut self.wallpaper_cfg.theme.base),
                ("Surface 0", &mut self.wallpaper_cfg.theme.surface0),
                ("Surface 1", &mut self.wallpaper_cfg.theme.surface1),
                ("Surface 2", &mut self.wallpaper_cfg.theme.surface2),
                ("Text", &mut self.wallpaper_cfg.theme.text),
                ("Subtext", &mut self.wallpaper_cfg.theme.subtext),
                ("Accent", &mut self.wallpaper_cfg.theme.accent),
                ("Crust", &mut self.wallpaper_cfg.theme.crust),
            ];
            let mut color_dirty = false;
            for (label, field) in color_fields {
                blob_divider(ui, pal);
                settings_row(ui, pal, r, 1.0, rp("sw_col", "", label, "Picker palette hex color", hl), |ui| {
                    if settings_color_hex(ui, pal, field) {
                        color_dirty = true;
                    }
                });
            }
            if color_dirty {
                self.mark_wp_dirty();
            }
        });

        settings_blob(ui, pal, r, 1.0, |ui| {
            settings_row(ui, pal, r, 1.0, rp("sw_layout", "\u{f0e09}", "Card Width", "160 .. 800 design px", hl), |ui| {
                if settings_slider(ui, pal, &mut self.wallpaper_cfg.layout.card_width, 160.0_f32..=800.0_f32, " px") {
                    self.mark_wp_dirty();
                }
            });
            blob_divider(ui, pal);
            settings_row(ui, pal, r, 1.0, rp("sw_card_h", "", "Card Height", "160 .. 800 design px", hl), |ui| {
                if settings_slider(ui, pal, &mut self.wallpaper_cfg.layout.card_height, 160.0_f32..=800.0_f32, " px") {
                    self.mark_wp_dirty();
                }
            });
            blob_divider(ui, pal);
            settings_row(ui, pal, r, 1.0, rp("sw_skew", "", "Card Slant (Skew)", "0.0 for upright cards, -0.35 default", hl), |ui| {
                if settings_slider(ui, pal, &mut self.wallpaper_cfg.layout.skew, -0.6_f32..=0.6_f32, "") {
                    self.mark_wp_dirty();
                }
            });
        });

        settings_blob(ui, pal, r, 1.0, |ui| {
            let mut q_str = self.wallpaper_cfg.thumbnails.quality.as_str().to_string();
            settings_row(
                ui,
                pal,
                r,
                1.0,
                rp("sw_thumbs", "\u{f04c5}", "Thumbnail Quality", "Low (320px 16-bit), Balanced (480px 16-bit), High (native 32-bit)", hl),
                |ui| {
                    if settings_dropdown(ui, "sw_qual_cb", &mut q_str, &["low", "balanced", "high"]) {
                        self.wallpaper_cfg.thumbnails.quality = WallpaperQuality::from_str(&q_str);
                        self.flush_wp_now();
                    }
                },
            );
            blob_divider(ui, pal);
            settings_row(ui, pal, r, 1.0, rp("sw_cache_lim", "", "Thumbnail Cache Limit", "Disk cache prune limit", hl), |ui| {
                if settings_slider(ui, pal, &mut self.wallpaper_cfg.thumbnails.cache_limit_mb, 16..=4096, " MB") {
                    self.mark_wp_dirty();
                }
            });
            blob_divider(ui, pal);
            settings_row(ui, pal, r, 1.0, rp("sw_threads", "", "Decode Threads", "Background worker threads (1..8)", hl), |ui| {
                if settings_slider(ui, pal, &mut self.wallpaper_cfg.performance.decode_threads, 1..=8, "") {
                    self.mark_wp_dirty();
                }
            });
            blob_divider(ui, pal);
            settings_row(ui, pal, r, 1.0, rp("sw_clear_cache", "", "Clear Thumbnail Cache", "Remove cached raw thumbnails in ~/.cache/wallpaper-switcher/thumbs", hl), |ui| {
                if ui.button("Clear Cache").clicked() {
                    match clear_thumbnail_cache() {
                        Ok((n, b)) => self.set_status(format!("Removed {n} thumbnails ({:.1} MB)", b as f64 / (1024.0 * 1024.0))),
                        Err(e) => self.set_status(format!("Cache clear failed: {e}")),
                    }
                }
            });
        });

        settings_blob(ui, pal, r, 1.0, |ui| {
            settings_row(
                ui,
                pal,
                r,
                1.0,
                rp("sw_hooks", "\u{f018d}", "On-Change Commands", "Shell commands run after every wallpaper change ($WALLPAPER, $WALLPAPER_NAME)", hl),
                |ui| {
                    ui.horizontal(|ui| {
                        if ui.button("Add").clicked() && !self.new_cmd_input.trim().is_empty() {
                            self.wallpaper_cfg.on_change.push(self.new_cmd_input.trim().to_string());
                            self.new_cmd_input.clear();
                            self.flush_wp_now();
                        }
                        ui.add(
                            egui::TextEdit::singleline(&mut self.new_cmd_input)
                                .hint_text("notify-send 'Wallpaper' \"$WALLPAPER_NAME\"")
                                .desired_width(220.0),
                        );
                    });
                },
            );
            let mut remove_cmd: Option<usize> = None;
            for i in 0..self.wallpaper_cfg.on_change.len() {
                blob_divider(ui, pal);
                let mut cmd = self.wallpaper_cfg.on_change[i].clone();
                settings_row(ui, pal, r, 1.0, rp("sw_hook_item", "", &format!("Command {}", i + 1), "", hl), |ui| {
                    ui.horizontal(|ui| {
                        if ui.button("Remove").clicked() {
                            remove_cmd = Some(i);
                        }
                        if ui.add(egui::TextEdit::singleline(&mut cmd).desired_width(220.0)).changed() {
                            self.wallpaper_cfg.on_change[i] = cmd;
                            self.mark_wp_dirty();
                        }
                    });
                });
            }
            if let Some(idx) = remove_cmd {
                self.wallpaper_cfg.on_change.remove(idx);
                self.flush_wp_now();
            }
        });

        settings_blob(ui, pal, r, 1.0, |ui| {
            let mut changed = false;
            changed |= keybind_row(ui, pal, r, hl, "sw_keys", "Previous Card (left)", &mut self.wallpaper_cfg.keys.left);
            blob_divider(ui, pal);
            changed |= keybind_row(ui, pal, r, hl, "sw_k_r", "Next Card (right)", &mut self.wallpaper_cfg.keys.right);
            blob_divider(ui, pal);
            changed |= keybind_row(ui, pal, r, hl, "sw_k_f", "First Card (first)", &mut self.wallpaper_cfg.keys.first);
            blob_divider(ui, pal);
            changed |= keybind_row(ui, pal, r, hl, "sw_k_l", "Last Card (last)", &mut self.wallpaper_cfg.keys.last);
            blob_divider(ui, pal);
            changed |= keybind_row(ui, pal, r, hl, "sw_k_a", "Apply Wallpaper (apply)", &mut self.wallpaper_cfg.keys.apply);
            blob_divider(ui, pal);
            changed |= keybind_row(ui, pal, r, hl, "sw_k_c", "Close Picker (close)", &mut self.wallpaper_cfg.keys.close);
            blob_divider(ui, pal);
            changed |= keybind_row(ui, pal, r, hl, "sw_k_fav", "Toggle Favorite (favorite)", &mut self.wallpaper_cfg.keys.favorite);
            blob_divider(ui, pal);
            changed |= keybind_row(ui, pal, r, hl, "sw_k_rnd", "Random Wallpaper (random)", &mut self.wallpaper_cfg.keys.random);
            blob_divider(ui, pal);
            changed |= keybind_row(ui, pal, r, hl, "sw_k_s", "Open Search (search)", &mut self.wallpaper_cfg.keys.search);
            blob_divider(ui, pal);
            changed |= keybind_row(ui, pal, r, hl, "sw_k_nf", "Next Filter (next_filter)", &mut self.wallpaper_cfg.keys.next_filter);
            blob_divider(ui, pal);
            changed |= keybind_row(ui, pal, r, hl, "sw_k_pf", "Previous Filter (previous_filter)", &mut self.wallpaper_cfg.keys.previous_filter);
            if changed {
                self.mark_wp_dirty();
            }
        });
    }

    fn render_audio(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        r: f32,
        dt: f32,
        hl: &str,
        dirty_audio: &mut bool,
    ) {
        ui.label(
            egui::RichText::new("Audio Engine (sh-ell-audio)")
                .font(body_font(20.0))
                .strong()
                .color(pal.text),
        );
        settings_blob(ui, pal, r, 1.0, |ui| {
            let eq_on = self.cfg.audio.eq_enabled;
            settings_group_id(
                ui,
                &mut self.anim,
                pal,
                r,
                1.0,
                dt,
                dirty_audio,
                rp("eq_grp", "\u{f057e}", "PipeWire 10-Band Equalizer", "Real-time DSP filter chain via sh-ell-audio", hl),
                eq_on,
                |ui, anim, d| {
                    if settings_toggle(ui, anim, pal, "eq_tgl", &mut self.cfg.audio.eq_enabled, dt) {
                        *d = true;
                    }
                },
                |ui, _anim, d| {
                    settings_row(
                        ui,
                        pal,
                        r,
                        1.0,
                        rp("eq_pre", "", "Equalizer Preset", "Select curve or tune bands below", hl),
                        |ui| {
                            if settings_dropdown(
                                ui,
                                "eq_cb",
                                &mut self.cfg.audio.eq_preset,
                                &["Flat", "Bass Boost", "Vocal Clarity", "Acoustic", "Custom"],
                            ) {
                                self.cfg.audio.bands = match self.cfg.audio.eq_preset.as_str() {
                                    "Bass Boost" => [5.0, 4.0, 2.5, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                                    "Vocal Clarity" => [-2.0, -1.5, 0.0, 1.5, 3.0, 3.5, 2.5, 1.0, 0.0, -1.0],
                                    "Acoustic" => [1.5, 1.0, 0.5, 0.0, 0.5, 1.0, 1.5, 2.0, 1.5, 1.0],
                                    "Flat" => [0.0; 10],
                                    _ => self.cfg.audio.bands,
                                };
                                *d = true;
                            }
                        },
                    );
                    let freqs = ["31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        for (i, label) in freqs.iter().enumerate() {
                            ui.vertical(|ui| {
                                ui.set_width(34.0);
                                ui.label(
                                    egui::RichText::new(format!("{:+.0}", self.cfg.audio.bands[i]))
                                        .font(body_font(10.0))
                                        .color(pal.subtext0),
                                );
                                if ui
                                    .add(
                                        egui::Slider::new(&mut self.cfg.audio.bands[i], -12.0..=12.0)
                                            .vertical()
                                            .show_value(false),
                                    )
                                    .changed()
                                {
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
    }

    fn render_display(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        r: f32,
        dt: f32,
        hl: &str,
        dirty_gamma: &mut bool,
    ) {
        ui.label(
            egui::RichText::new("Display & Gamma")
                .font(body_font(20.0))
                .strong()
                .color(pal.text),
        );
        settings_blob(ui, pal, r, 1.0, |ui| {
            let nl_on = self.cfg.display.night_light_enabled;
            settings_group_id(
                ui,
                &mut self.anim,
                pal,
                r,
                1.0,
                dt,
                dirty_gamma,
                rp("nl_grp", "\u{f00e0}", "Blue Light Filter (sh-ell-gamma)", "Control Wayland gamma temperature", hl),
                nl_on,
                |ui, anim, d| {
                    if settings_toggle(ui, anim, pal, "nl_tgl", &mut self.cfg.display.night_light_enabled, dt) {
                        *d = true;
                    }
                },
                |ui, _anim, d| {
                    settings_row(ui, pal, r, 1.0, rp("ctemp", "", "Color Temperature", "Lower values reduce eye strain", hl), |ui| {
                        if settings_slider(ui, pal, &mut self.cfg.display.color_temperature, 2500..=6500, "K") {
                            *d = true;
                        }
                    });
                    settings_row(ui, pal, r, 1.0, rp("edim", "", "Extra Dimming", "Dim output below backlight minimum", hl), |ui| {
                        if settings_slider(ui, pal, &mut self.cfg.display.extra_dim, 0..=80, "%") {
                            *d = true;
                        }
                    });
                },
            );
        });
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([960.0, 640.0])
            .with_title("SH-ell Settings"),
        ..Default::default()
    };
    eframe::run_native(
        "SH-ell Settings",
        options,
        Box::new(|cc| Ok(Box::new(SettingsApp::new(cc)))),
    )
}
