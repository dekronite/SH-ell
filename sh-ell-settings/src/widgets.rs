use crate::anim::{out_back, out_cubic, AnimBank};
use crate::theme::{lerp_color, lighten, ThemePalette, ThemePreset};
use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily,
    FontId, Id, Layout, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use std::sync::Arc;

pub fn setup_nerdfont(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("nerdfont".to_owned(), Arc::new(FontData::from_static(include_bytes!("../assets/SymbolsNerdFontMono-Regular.ttf"))));
    fonts.families.entry(FontFamily::Name("nerdfont".into())).or_default().insert(0, "nerdfont".to_owned());
    fonts.families.entry(FontFamily::Proportional).or_default().push("nerdfont".to_owned());
    ctx.set_fonts(fonts);
}

pub fn icon_font(size: f32) -> FontId { FontId::new(size, FontFamily::Name("nerdfont".into())) }
pub fn body_font(size: f32) -> FontId { FontId::new(size, FontFamily::Proportional) }

pub fn alpha_c(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), ((c.a() as f32 / 255.0) * a * 255.0).round().clamp(0.0, 255.0) as u8)
}

pub fn settings_blob(ui: &mut Ui, pal: &ThemePalette, radius: f32, opacity: f32, add_contents: impl FnOnce(&mut Ui)) {
    egui::Frame::new().fill(alpha_c(pal.surface0, 0.45 * opacity)).corner_radius(CornerRadius::same(radius.round() as u8))
        .inner_margin(egui::Margin::symmetric(0, 2)).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            add_contents(ui);
        });
}

pub fn blob_divider(ui: &mut Ui, pal: &ThemePalette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(Rect::from_min_max(Pos2::new(rect.min.x + 14.0, rect.min.y), Pos2::new(rect.max.x - 14.0, rect.max.y)), 0.0, alpha_c(pal.surface1, 0.35));
}

pub struct SettingsRowProps<'a> {
    pub id: &'a str, pub icon: &'a str, pub title: &'a str, pub description: &'a str,
    pub standalone: bool, pub highlight_flash: f32, pub dimmed: bool,
}

pub fn settings_row(ui: &mut Ui, pal: &ThemePalette, radius: f32, opacity: f32, props: SettingsRowProps<'_>, add_control: impl FnOnce(&mut Ui)) -> Rect {
    let mut bg = if props.standalone { alpha_c(pal.surface0, 0.45 * opacity) } else { Color32::TRANSPARENT };
    if props.highlight_flash > 0.001 { bg = lerp_color(bg, pal.mauve, props.highlight_flash * 0.25); }
    let frame_resp = egui::Frame::new().fill(bg)
        .corner_radius(if props.standalone || props.highlight_flash > 0.001 { CornerRadius::same(radius.round() as u8) } else { CornerRadius::ZERO })
        .inner_margin(egui::Margin::symmetric(14, 11)).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let text_w = (ui.available_width() * 0.58).max(210.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                if !props.icon.is_empty() {
                    let (ir, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                    ui.painter().text(ir.center(), Align2::CENTER_CENTER, props.icon, icon_font(16.0), alpha_c(pal.subtext0, if props.dimmed { 0.35 } else { 0.72 }));
                }
                ui.allocate_ui_with_layout(Vec2::new((text_w - if props.icon.is_empty() { 0.0 } else { 42.0 }).max(120.0), 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    if !props.title.is_empty() {
                        ui.label(egui::RichText::new(props.title).font(body_font(13.0)).color(if props.dimmed { pal.subtext0 } else { pal.text }));
                    }
                    if !props.description.is_empty() {
                        ui.add(egui::Label::new(egui::RichText::new(props.description).font(body_font(11.0)).color(pal.subtext0)).wrap());
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_enabled_ui(!props.dimmed, |ui| add_control(ui));
                });
            });
        });
    frame_resp.response.rect
}

pub fn settings_group_id(
    ui: &mut Ui, anim: &mut AnimBank, pal: &ThemePalette, radius: f32, opacity: f32, dt: f32, dirty: &mut bool,
    props: SettingsRowProps<'_>, expanded: bool,
    add_header_control: impl FnOnce(&mut Ui, &mut AnimBank, &mut bool),
    add_sub_settings: impl FnOnce(&mut Ui, &mut AnimBank, &mut bool),
) -> Rect {
    let gid = Id::new(("group_expand", props.id));
    let header_rect = settings_row(ui, pal, radius, opacity, props, |ui| add_header_control(ui, anim, dirty));
    let eased = out_cubic(anim.animate_linear(gid, if expanded { 1.0 } else { 0.0 }, dt, 0.25));
    if eased > 0.005 {
        ui.add_space(4.0 * eased);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (indent_rect, _) = ui.allocate_exact_size(Vec2::new(20.0, 0.0), Sense::hover());
            let child_resp = ui.vertical(|ui| {
                ui.set_min_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.multiply_opacity(((eased - 0.15) / 0.85).clamp(0.0, 1.0));
                add_sub_settings(ui, anim, dirty);
            });
            let h = child_resp.response.rect.height();
            let lx = indent_rect.center().x;
            ui.painter().rect_filled(Rect::from_min_max(Pos2::new(lx - 1.0, child_resp.response.rect.min.y + 2.0), Pos2::new(lx + 1.0, child_resp.response.rect.min.y + (h - 2.0).max(2.0) * eased)), 1.0, alpha_c(pal.surface2, 0.7 * eased));
        });
        ui.add_space(6.0 * eased);
    }
    header_rect
}

pub fn settings_toggle(ui: &mut Ui, anim: &mut AnimBank, pal: &ThemePalette, id_str: &str, value: &mut bool, dt: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(42.0, 22.0), Sense::click());
    if resp.hovered() { ui.ctx().set_cursor_icon(CursorIcon::PointingHand); }
    let mut changed = false;
    if resp.clicked() { *value = !*value; changed = true; }
    let t = anim.animate_linear(Id::new(("toggle", id_str)), if *value { 1.0 } else { 0.0 }, dt, 0.18);
    let eased = out_back(t).clamp(0.0, 1.05);
    let bg = lerp_color(pal.surface1, pal.mauve, t);
    let bg = if resp.hovered() { lighten(bg, 0.08) } else { bg };
    ui.painter().rect_filled(rect, CornerRadius::same(11), bg);
    let pad = 3.0;
    let kr = (rect.height() - pad * 2.0) * 0.5;
    let kx = (rect.min.x + pad + kr) + ((rect.max.x - pad - kr) - (rect.min.x + pad + kr)) * eased;
    ui.painter().circle_filled(Pos2::new(kx, rect.center().y), kr, lerp_color(pal.subtext0, pal.base, t));
    changed
}

pub fn settings_slider<T: egui::emath::Numeric + std::fmt::Display>(ui: &mut Ui, pal: &ThemePalette, value: &mut T, range: std::ops::RangeInclusive<T>, suffix: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.label(egui::RichText::new(format!("{}{}", value, suffix)).font(body_font(12.0)).color(pal.subtext0));
        if ui.add(egui::Slider::new(value, range).show_value(false).trailing_fill(true)).changed() { changed = true; }
    });
    changed
}

pub fn settings_dropdown(ui: &mut Ui, id_str: &str, current: &mut String, options: &[&str]) -> bool {
    let mut changed = false;
    egui::ComboBox::from_id_salt(id_str).selected_text(current.as_str()).show_ui(ui, |ui| {
        for &opt in options {
            if ui.selectable_label(current == opt, opt).clicked() { *current = opt.to_string(); changed = true; }
        }
    });
    changed
}

pub fn theme_preset_tile(ui: &mut Ui, pal: &ThemePalette, preset: &ThemePreset, selected: bool, radius: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(146.0, 56.0), Sense::click());
    if resp.hovered() { ui.ctx().set_cursor_icon(CursorIcon::PointingHand); }
    let fill = if selected { alpha_c(pal.mauve, 0.2) } else if resp.hovered() { alpha_c(pal.surface1, 0.55) } else { alpha_c(pal.surface0, 0.45) };
    let stroke = if selected { Stroke::new(1.5_f32, pal.mauve) } else { Stroke::new(1.0_f32, alpha_c(pal.surface2, 0.4)) };
    let r = (radius * 0.75).round() as u8;
    ui.painter().rect_filled(rect, CornerRadius::same(r), fill);
    ui.painter().rect_stroke(rect, CornerRadius::same(r), stroke, StrokeKind::Inside);
    ui.painter().text(Pos2::new(rect.min.x + 10.0, rect.min.y + 16.0), Align2::LEFT_CENTER, &preset.name, body_font(12.0), if selected { pal.mauve } else { pal.text });
    for (i, col) in [preset.palette.base, preset.palette.mauve, preset.palette.blue, preset.palette.green, preset.palette.peach].iter().enumerate() {
        let p = Pos2::new(rect.min.x + 15.0 + (i as f32) * 16.0, rect.max.y - 15.0);
        ui.painter().circle_filled(p, 5.0, *col);
        ui.painter().circle_stroke(p, 5.0, Stroke::new(0.8_f32, alpha_c(pal.crust, 0.6)));
    }
    resp.clicked()
}

pub fn settings_color_hex(ui: &mut Ui, pal: &ThemePalette, hex_str: &mut String) -> bool {
    let mut changed = false;
    let cur = crate::theme::parse_hex(hex_str, pal.surface0);
    let mut srgb = [cur.r(), cur.g(), cur.b()];
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if ui.color_edit_button_srgb(&mut srgb).changed() {
            *hex_str = format!("#{:02x}{:02x}{:02x}", srgb[0], srgb[1], srgb[2]);
            changed = true;
        }
        let resp = ui.add(egui::TextEdit::singleline(hex_str).desired_width(74.0).font(body_font(12.0)));
        if resp.changed() {
            changed = true;
        }
    });
    changed
}
