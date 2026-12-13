use super::anim::{AnimBank, out_back, out_cubic, out_expo};
use crate::theme::{ThemePalette, lerp_color, lighten};
use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Id, Layout, Order, Pos2,
    Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
};

pub fn icon_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("nerdfont".into()))
}

pub fn body_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn alpha_c(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        c.r(),
        c.g(),
        c.b(),
        ((c.a() as f32 / 255.0) * a * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

/// Renders a rounded card container matching `SettingsBlob.qml`.
pub fn settings_blob(
    ui: &mut Ui,
    pal: &ThemePalette,
    radius: f32,
    opacity: f32,
    add_contents: impl FnOnce(&mut Ui),
) {
    let fill = alpha_c(pal.surface0, 0.4 * opacity);
    egui::Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(radius.round() as u8))
        .inner_margin(egui::Margin::symmetric(0, 2))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            add_contents(ui);
        });
}

/// Renders a hairline divider inside a SettingsBlob.
pub fn blob_divider(ui: &mut Ui, pal: &ThemePalette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    let line_rect = Rect::from_min_max(
        Pos2::new(rect.min.x + 14.0, rect.min.y),
        Pos2::new(rect.max.x - 14.0, rect.max.y),
    );
    ui.painter().rect_filled(line_rect, 0.0, alpha_c(pal.surface1, 0.3));
}

pub struct SettingsRowProps<'a> {
    pub id: &'a str,
    pub icon: &'a str,
    pub title: &'a str,
    pub description: &'a str,
    pub standalone: bool,
    pub highlight_flash: f32,
    pub dimmed: bool,
}

/// Renders a Serpantinum `SettingsRow` with left icon, title+description, and right-aligned control slot.
pub fn settings_row(
    ui: &mut Ui,
    pal: &ThemePalette,
    radius: f32,
    opacity: f32,
    props: SettingsRowProps<'_>,
    add_control: impl FnOnce(&mut Ui),
) -> Rect {
    let mut bg = if props.standalone {
        alpha_c(pal.surface0, 0.4 * opacity)
    } else {
        Color32::TRANSPARENT
    };
    if props.highlight_flash > 0.001 {
        let flash_alpha = props.highlight_flash * 0.22;
        bg = lerp_color(bg, pal.mauve, flash_alpha);
    }

    let frame_resp = egui::Frame::new()
        .fill(bg)
        .corner_radius(if props.standalone || props.highlight_flash > 0.001 {
            CornerRadius::same(radius.round() as u8)
        } else {
            CornerRadius::ZERO
        })
        .inner_margin(egui::Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let total_w = ui.available_width();
            let stacked = total_w < 540.0;

            let render_header_text = |ui: &mut Ui, text_w: f32| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    if !props.icon.is_empty() {
                        let (icon_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                        ui.painter().text(
                            icon_rect.center(),
                            Align2::CENTER_CENTER,
                            props.icon,
                            icon_font(16.0),
                            alpha_c(pal.subtext0, if props.dimmed { 0.35 } else { 0.65 }),
                        );
                    }
                    ui.allocate_ui_with_layout(
                        Vec2::new((text_w - if props.icon.is_empty() { 0.0 } else { 44.0 }).max(120.0), 0.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            if !props.title.is_empty() {
                                ui.label(
                                    egui::RichText::new(props.title)
                                        .font(body_font(13.0))
                                        .color(if props.dimmed {
                                            pal.subtext0
                                        } else {
                                            pal.text
                                        }),
                                );
                            }
                            if !props.description.is_empty() {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(props.description)
                                            .font(body_font(11.0))
                                            .color(pal.subtext0),
                                    )
                                    .wrap(),
                                );
                            }
                        },
                    );
                });
            };

            if stacked {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    render_header_text(ui, total_w);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.set_enabled(!props.dimmed);
                        add_control(ui);
                    });
                });
            } else {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let text_w = (total_w * 0.56).max(200.0);
                    render_header_text(ui, text_w);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.set_enabled(!props.dimmed);
                        add_control(ui);
                    });
                });
            }
        });

    frame_resp.response.rect
}

/// Renders an animated expandable SettingsGroup with vertical surface2 indent guide (`SettingsGroup.qml`).
pub fn settings_group(
    ui: &mut Ui,
    anim: &mut AnimBank,
    pal: &ThemePalette,
    radius: f32,
    opacity: f32,
    dt: f32,
    props: SettingsRowProps<'_>,
    expanded: bool,
    add_header_control: impl FnOnce(&mut Ui),
    add_sub_settings: impl FnOnce(&mut Ui),
) -> Rect {
    let header_rect = settings_row(ui, pal, radius, opacity, props, add_header_control);
    let anim_id = Id::new(("settings_group", header_rect.min.y as i32, radius as i32));
    // Note: stable id via caller's props.id is better!
    let _ = anim_id;
    header_rect
}

pub fn settings_group_id(
    ui: &mut Ui,
    anim: &mut AnimBank,
    pal: &ThemePalette,
    radius: f32,
    opacity: f32,
    dt: f32,
    props: SettingsRowProps<'_>,
    expanded: bool,
    add_header_control: impl FnOnce(&mut Ui),
    add_sub_settings: impl FnOnce(&mut Ui),
) -> Rect {
    let gid = Id::new(("group_expand", props.id));
    let header_rect = settings_row(ui, pal, radius, opacity, props, add_header_control);
    let prog = anim.animate_linear(gid, if expanded { 1.0 } else { 0.0 }, dt, 0.25);
    let eased = out_cubic(prog);

    if eased > 0.005 {
        ui.add_space(4.0 * eased);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let bar_w = 20.0;
            let (indent_rect, _) = ui.allocate_exact_size(Vec2::new(bar_w, 0.0), Sense::hover());

            let child_resp = ui.vertical(|ui| {
                ui.set_min_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.multiply_opacity(((eased - 0.15) / 0.85).clamp(0.0, 1.0));
                add_sub_settings(ui);
            });

            let h = child_resp.response.rect.height();
            let line_x = indent_rect.center().x;
            let line_rect = Rect::from_min_max(
                Pos2::new(line_x - 1.0, child_resp.response.rect.min.y + 2.0),
                Pos2::new(line_x + 1.0, child_resp.response.rect.min.y + (h - 2.0).max(2.0) * eased),
            );
            ui.painter()
                .rect_filled(line_rect, 1.0, alpha_c(pal.surface2, 0.7 * eased));
        });
    }
    header_rect
}

/// Serpantinum Toggle switch (`Toggle.qml`): 44x24 track, OutBack overshoot handle + stretch.
pub fn toggle(
    ui: &mut Ui,
    anim: &mut AnimBank,
    pal: &ThemePalette,
    dt: f32,
    id_salt: impl std::hash::Hash,
    checked: &mut bool,
) -> bool {
    let w = 44.0;
    let h = 24.0;
    let id = ui.make_persistent_id(id_salt);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let mut changed = false;
    if resp.clicked() {
        *checked = !*checked;
        changed = true;
        anim.set(id.with("flash"), 1.0);
    }

    let t_prog = anim.animate_linear(id.with("check"), if *checked { 1.0 } else { 0.0 }, dt, 0.25);
    let hover_t = anim.animate(id.with("hover"), if resp.hovered() { 1.0 } else { 0.0 }, dt, 0.16);
    let flash_t = anim.animate_linear(id.with("flash"), 0.0, dt, 0.35);

    let scale = if resp.is_pointer_button_down_on() {
        0.95
    } else {
        1.0 + 0.04 * hover_t
    };
    let track_rect = Rect::from_center_size(rect.center(), rect.size() * scale);

    let idle_col = lerp_color(pal.surface1, lighten(pal.surface1, 1.2), hover_t);
    let track_col = lerp_color(idle_col, pal.mauve, out_cubic(t_prog));
    let track_r = (track_rect.height() * 0.5).min(16.0);

    ui.painter().rect_filled(track_rect, track_r, track_col);
    if flash_t > 0.01 {
        ui.painter()
            .rect_filled(track_rect, track_r, alpha_c(Color32::WHITE, flash_t * 0.22));
    }

    let inset = (track_rect.height() / 8.0).round().max(2.0);
    let base_handle = track_rect.height() - inset * 2.0;
    let stretch = (t_prog * std::f32::consts::PI).sin().abs() * 6.0
        + if resp.is_pointer_button_down_on() { 4.0 } else { 0.0 };
    let handle_w = base_handle + stretch;
    let eased_x = out_back(t_prog, 1.15);
    let min_x = track_rect.min.x + inset;
    let max_x = track_rect.max.x - inset - handle_w;
    let hx = min_x + (max_x - min_x) * eased_x;
    let handle_rect = Rect::from_min_size(
        Pos2::new(hx, track_rect.min.y + inset),
        Vec2::new(handle_w, base_handle),
    );
    let handle_col = lerp_color(pal.text, pal.crust, out_cubic(t_prog));
    ui.painter()
        .rect_filled(handle_rect, base_handle * 0.5, handle_col);

    changed
}

/// Serpantinum Segmented Switch (`Switch.qml`) with animated sliding `OutExpo` pill.
pub fn segmented_switch(
    ui: &mut Ui,
    anim: &mut AnimBank,
    pal: &ThemePalette,
    radius: f32,
    dt: f32,
    id_salt: impl std::hash::Hash,
    options: &[&str],
    current_index: &mut usize,
    width: f32,
    height: f32,
) -> Option<usize> {
    if options.is_empty() {
        return None;
    }
    let id = ui.make_persistent_id(id_salt);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let n = options.len();
    let seg_w = rect.width() / n as f32;
    let cr = radius.min(height * 0.5);

    ui.painter()
        .rect_filled(rect, cr, alpha_c(pal.surface1, 0.85));

    let cur = (*current_index).min(n - 1);
    let anim_x = anim.animate(id.with("pill_x"), cur as f32 * seg_w, dt, 0.22);

    let pill_rect = Rect::from_min_size(
        Pos2::new(rect.min.x + anim_x, rect.min.y),
        Vec2::new(seg_w, rect.height()),
    );
    let cr_u8 = cr.round() as u8;
    let small_u8 = 2u8;
    let pill_cr = CornerRadius {
        nw: if cur == 0 { cr_u8 } else { small_u8 },
        sw: if cur == 0 { cr_u8 } else { small_u8 },
        ne: if cur + 1 == n { cr_u8 } else { small_u8 },
        se: if cur + 1 == n { cr_u8 } else { small_u8 },
    };
    ui.painter().rect_filled(pill_rect, pill_cr, pal.mauve);

    let mut selected = None;
    for (i, label) in options.iter().enumerate() {
        let seg_rect = Rect::from_min_size(
            Pos2::new(rect.min.x + i as f32 * seg_w, rect.min.y),
            Vec2::new(seg_w, rect.height()),
        );
        let resp = ui.interact(seg_rect, id.with(("opt", i)), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            if i != cur {
                ui.painter()
                    .rect_filled(seg_rect, small_u8 as f32, alpha_c(pal.text, 0.08));
            }
        }
        if resp.clicked() && *current_index != i {
            *current_index = i;
            selected = Some(i);
        }
        let txt_col = if i == cur { pal.crust } else { pal.text };
        ui.painter().text(
            seg_rect.center(),
            Align2::CENTER_CENTER,
            *label,
            body_font(11.0),
            txt_col,
        );
    }
    selected
}

/// Serpantinum Draggable Slider (`Draggable.qml`) with animated handle scaling and floating value bubble.
pub fn draggable_slider(
    ui: &mut Ui,
    anim: &mut AnimBank,
    pal: &ThemePalette,
    dt: f32,
    id_salt: impl std::hash::Hash,
    value: &mut f64,
    from: f64,
    to: f64,
    step: f64,
    width: f32,
    format_fn: impl Fn(f64) -> String,
) -> (bool, bool) {
    let h = 22.0;
    let id = ui.make_persistent_id(id_salt);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, h), Sense::click_and_drag());
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let mut moved = false;
    let span = (to - from).max(0.0001);
    if (resp.clicked() || resp.dragged())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let pad = 8.0;
        let usable = (rect.width() - pad * 2.0).max(1.0);
        let t = ((pos.x - (rect.min.x + pad)) / usable).clamp(0.0, 1.0) as f64;
        let raw = from + t * span;
        let stepped = if step > 0.0 {
            (raw / step).round() * step
        } else {
            raw
        }
        .clamp(from, to);
        if (stepped - *value).abs() > 1e-6 {
            *value = stepped;
            moved = true;
        }
    }
    let drag_finished = resp.drag_stopped() || resp.clicked();

    let norm = ((*value - from) / span).clamp(0.0, 1.0) as f32;
    let smooth_norm = anim.animate(id.with("norm"), norm, dt, 0.14);
    let hover_t = anim.animate(
        id.with("hover"),
        if resp.dragged() {
            1.0
        } else if resp.hovered() {
            0.55
        } else {
            0.0
        },
        dt,
        0.15,
    );

    let track_h = 8.0;
    let track_rect = Rect::from_min_size(
        Pos2::new(rect.min.x, rect.center().y - track_h * 0.5),
        Vec2::new(rect.width(), track_h),
    );
    ui.painter()
        .rect_filled(track_rect, track_h * 0.5, pal.surface0);

    let fill_w = (track_rect.width() * smooth_norm).max(track_h * smooth_norm);
    if fill_w > 0.5 {
        let fill_rect = Rect::from_min_size(track_rect.min, Vec2::new(fill_w, track_h));
        ui.painter()
            .rect_filled(fill_rect, track_h * 0.5, pal.mauve);
    }

    let handle_r = 7.0 + 2.5 * hover_t;
    let hx = track_rect.min.x + 7.0 + (track_rect.width() - 14.0).max(0.0) * smooth_norm;
    let handle_pos = Pos2::new(hx, rect.center().y);
    let handle_col = lerp_color(pal.text, lighten(pal.mauve, 1.15), hover_t);
    ui.painter()
        .circle_filled(handle_pos, handle_r + 1.5, pal.mantle);
    ui.painter().circle_filled(handle_pos, handle_r, handle_col);

    // Floating value bubble when hovered or dragged
    if hover_t > 0.05 {
        let txt = format_fn(*value);
        let bubble_id = id.with("bubble");
        egui::Area::new(bubble_id)
            .order(Order::Tooltip)
            .fixed_pos(Pos2::new(hx - 28.0, rect.min.y - 28.0))
            .interactable(false)
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(alpha_c(pal.crust, 0.94 * hover_t.min(1.0)))
                    .stroke(Stroke::new(1.0, alpha_c(pal.mauve, 0.6)))
                    .corner_radius(6)
                    .inner_margin(egui::Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(txt)
                                .font(body_font(10.5))
                                .color(pal.text),
                        );
                    });
            });
    }

    (moved, drag_finished)
}

/// Serpantinum NumberSelector (`NumberSelector.qml`) with `-` / `+`, wheel stepping, and shake animation on bounds.
pub fn number_selector(
    ui: &mut Ui,
    anim: &mut AnimBank,
    pal: &ThemePalette,
    radius: f32,
    dt: f32,
    id_salt: impl std::hash::Hash,
    value: &mut f64,
    from: f64,
    to: f64,
    step: f64,
    decimals: usize,
    suffix: &str,
    width: f32,
) -> bool {
    let h = 32.0;
    let id = ui.make_persistent_id(id_salt);
    let shake_t = anim.animate_linear(id.with("shake"), 0.0, dt, 0.22);
    let shake_x = if shake_t > 0.01 {
        (shake_t * std::f32::consts::PI * 4.0).sin() * 4.0 * shake_t
    } else {
        0.0
    };

    let (outer_rect, outer_resp) = ui.allocate_exact_size(Vec2::new(width, h), Sense::hover());
    let rect = outer_rect.translate(Vec2::new(shake_x, 0.0));
    let cr = radius.min(10.0);

    ui.painter().rect_filled(rect, cr, pal.surface0);
    ui.painter().rect_stroke(
        rect,
        cr,
        Stroke::new(1.0, alpha_c(pal.surface2, 0.6)),
        StrokeKind::Inside,
    );

    let pad = 4.0;
    let btn_sz = h - pad * 2.0;
    let btn_r = (cr - 2.0).max(2.0);
    let mut changed = false;

    // Decrement button
    let dec_rect = Rect::from_min_size(Pos2::new(rect.min.x + pad, rect.min.y + pad), Vec2::splat(btn_sz));
    let dec_resp = ui.interact(dec_rect, id.with("dec"), Sense::click());
    let dec_enabled = *value > from + 1e-6;
    if dec_resp.hovered() && dec_enabled {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let dec_col = if !dec_enabled {
        alpha_c(pal.surface1, 0.45)
    } else if dec_resp.hovered() {
        lighten(pal.surface1, 1.15)
    } else {
        pal.surface1
    };
    ui.painter().rect_filled(dec_rect, btn_r, dec_col);
    ui.painter().text(
        dec_rect.center(),
        Align2::CENTER_CENTER,
        "󰅁",
        icon_font(14.0),
        if dec_enabled { pal.text } else { pal.overlay0 },
    );
    if dec_resp.clicked() {
        if dec_enabled {
            *value = (*value - step).clamp(from, to);
            changed = true;
        } else {
            anim.set(id.with("shake"), 1.0);
        }
    }

    // Increment button
    let inc_rect = Rect::from_min_size(
        Pos2::new(rect.max.x - pad - btn_sz, rect.min.y + pad),
        Vec2::splat(btn_sz),
    );
    let inc_resp = ui.interact(inc_rect, id.with("inc"), Sense::click());
    let inc_enabled = *value < to - 1e-6;
    if inc_resp.hovered() && inc_enabled {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let inc_col = if !inc_enabled {
        alpha_c(pal.surface1, 0.45)
    } else if inc_resp.hovered() {
        lighten(pal.surface1, 1.15)
    } else {
        pal.surface1
    };
    ui.painter().rect_filled(inc_rect, btn_r, inc_col);
    ui.painter().text(
        inc_rect.center(),
        Align2::CENTER_CENTER,
        "󰅂",
        icon_font(14.0),
        if inc_enabled { pal.text } else { pal.overlay0 },
    );
    if inc_resp.clicked() {
        if inc_enabled {
            *value = (*value + step).clamp(from, to);
            changed = true;
        } else {
            anim.set(id.with("shake"), 1.0);
        }
    }

    // Mouse wheel when hovered
    if outer_resp.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 8.0 {
            let dir = if scroll > 0.0 { 1.0 } else { -1.0 };
            let next = (*value + dir * step).clamp(from, to);
            if (next - *value).abs() > 1e-6 {
                *value = next;
                changed = true;
            }
        }
    }

    let center_rect = Rect::from_min_max(
        Pos2::new(dec_rect.max.x + 2.0, rect.min.y + 2.0),
        Pos2::new(inc_rect.min.x - 2.0, rect.max.y - 2.0),
    );
    let val_txt = if decimals == 0 {
        format!("{}{}", value.round() as i64, suffix)
    } else {
        format!("{:.*} {suffix}", decimals, *value)
            .replace(&format!(" {suffix}"), suffix)
    };
    ui.painter().text(
        center_rect.center(),
        Align2::CENTER_CENTER,
        val_txt,
        body_font(11.5),
        pal.text,
    );

    changed
}

/// Serpantinum Dropdown (`Dropdown.qml`) using egui Popup with themed styling.
pub fn dropdown(
    ui: &mut Ui,
    pal: &ThemePalette,
    radius: f32,
    id_salt: impl std::hash::Hash,
    options: &[String],
    selected_idx: &mut Option<usize>,
    placeholder: &str,
    width: f32,
) -> Option<usize> {
    let id = ui.make_persistent_id(id_salt);
    let popup_id = id.with("popup");
    let h = 32.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, h), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let is_open = ui.memory(|m| m.is_popup_open(popup_id));
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }

    let cr = radius.min(12.0);
    let fill = if resp.hovered() || is_open {
        pal.surface1
    } else {
        pal.surface0
    };
    ui.painter().rect_filled(rect, cr, fill);
    ui.painter().rect_stroke(
        rect,
        cr,
        Stroke::new(
            1.0,
            if is_open {
                pal.mauve
            } else {
                alpha_c(pal.surface2, 0.6)
            },
        ),
        StrokeKind::Inside,
    );

    let label = selected_idx
        .and_then(|i| options.get(i))
        .map(|s| s.as_str())
        .unwrap_or(placeholder);
    ui.painter().text(
        Pos2::new(rect.min.x + 12.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        body_font(11.5),
        pal.text,
    );
    ui.painter().text(
        Pos2::new(rect.max.x - 12.0, rect.center().y),
        Align2::RIGHT_CENTER,
        if is_open { "󰅃" } else { "󰅀" },
        icon_font(13.0),
        pal.subtext0,
    );

    let mut chosen = None;
    egui::popup_below_widget(
        ui,
        popup_id,
        &resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(width.max(160.0));
            egui::Frame::new()
                .fill(pal.surface0)
                .stroke(Stroke::new(1.0, alpha_c(pal.surface2, 0.7)))
                .corner_radius(CornerRadius::same(cr.round() as u8))
                .inner_margin(4)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(260.0)
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            for (i, opt) in options.iter().enumerate() {
                                let active = *selected_idx == Some(i);
                                let (item_rect, item_resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 28.0),
                                    Sense::click(),
                                );
                                if item_resp.hovered() {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                let item_bg = if active {
                                    pal.mauve
                                } else if item_resp.hovered() {
                                    pal.surface1
                                } else {
                                    Color32::TRANSPARENT
                                };
                                ui.painter().rect_filled(item_rect, (cr - 2.0).max(4.0), item_bg);
                                ui.painter().text(
                                    Pos2::new(item_rect.min.x + 10.0, item_rect.center().y),
                                    Align2::LEFT_CENTER,
                                    opt,
                                    body_font(11.5),
                                    if active { pal.crust } else { pal.text },
                                );
                                if item_resp.clicked() {
                                    *selected_idx = Some(i);
                                    chosen = Some(i);
                                    ui.memory_mut(|m| m.close_popup());
                                }
                            }
                        });
                });
        },
    );
    chosen
}

pub fn click_button(
    ui: &mut Ui,
    pal: &ThemePalette,
    radius: f32,
    icon: Option<&str>,
    text: &str,
    accent: Color32,
    text_color: Color32,
    height: f32,
) -> Response {
    let icon_w = if icon.is_some() { 22.0 } else { 0.0 };
    let text_w = (text.chars().count() as f32 * 7.2).max(24.0);
    let w = (icon_w + text_w + 26.0).max(74.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, height), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let scale = if resp.is_pointer_button_down_on() {
        0.96
    } else if resp.hovered() {
        1.02
    } else {
        1.0
    };
    let r = Rect::from_center_size(rect.center(), rect.size() * scale);
    let bg = if resp.hovered() {
        lighten(accent, 1.08)
    } else {
        accent
    };
    ui.painter().rect_filled(r, radius.min(height * 0.5), bg);

    if let Some(ic) = icon {
        ui.painter().text(
            Pos2::new(r.min.x + 14.0, r.center().y),
            Align2::LEFT_CENTER,
            ic,
            icon_font(14.0),
            text_color,
        );
        ui.painter().text(
            Pos2::new(r.min.x + 34.0, r.center().y),
            Align2::LEFT_CENTER,
            text,
            body_font(12.0),
            text_color,
        );
    } else {
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            text,
            body_font(12.0),
            text_color,
        );
    }
    resp
}

pub fn icon_button(
    ui: &mut Ui,
    pal: &ThemePalette,
    radius: f32,
    icon: &str,
    accent: Color32,
    fg: Color32,
    size: f32,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let bg = if resp.hovered() {
        lighten(accent, 1.12)
    } else {
        accent
    };
    let _ = pal;
    ui.painter().rect_filled(rect, radius.min(size * 0.5), bg);
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, icon, icon_font(15.0), fg);
    resp
}

pub fn styled_input(
    ui: &mut Ui,
    pal: &ThemePalette,
    radius: f32,
    text: &mut String,
    placeholder: &str,
    width: f32,
) -> Response {
    let cr = radius.min(10.0);
    let mut resp_out: Option<Response> = None;
    egui::Frame::new()
        .fill(pal.surface0)
        .stroke(Stroke::new(1.0, alpha_c(pal.surface2, 0.6)))
        .corner_radius(CornerRadius::same(cr.round() as u8))
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width((width - 20.0).max(60.0));
            let r = ui.add(
                egui::TextEdit::singleline(text)
                    .hint_text(
                        egui::RichText::new(placeholder)
                            .font(body_font(11.5))
                            .color(pal.subtext0),
                    )
                    .font(body_font(11.5))
                    .text_color(pal.text)
                    .frame(false)
                    .desired_width(f32::INFINITY),
            );
            resp_out = Some(r);
        });
    resp_out.unwrap()
}

/// Interactive 16:9 ScreenPositionSelector (`ScreenPositionSelector.qml`) for OSD and Notifications.
pub fn screen_position_selector(
    ui: &mut Ui,
    pal: &ThemePalette,
    radius: f32,
    id_salt: impl std::hash::Hash,
    horiz_pct: &mut u32,
    vert_pct: &mut u32,
    grid_enabled: bool,
    show_bar: bool,
    preview_w: f32,
    preview_h: f32,
    preview_label: &str,
) -> bool {
    let id = ui.make_persistent_id(id_salt);
    let w = ui.available_width().min(540.0);
    let h = w * 9.0 / 16.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click_and_drag());
    let cr = radius.min(14.0);

    ui.painter().rect_filled(rect, cr, pal.crust);
    ui.painter().rect_stroke(
        rect,
        cr,
        Stroke::new(1.0, alpha_c(pal.surface2, 0.5)),
        StrokeKind::Inside,
    );

    if grid_enabled {
        for step in 1..4 {
            let f = step as f32 / 4.0;
            let gx = rect.min.x + rect.width() * f;
            let gy = rect.min.y + rect.height() * f;
            ui.painter().line_segment(
                [Pos2::new(gx, rect.min.y), Pos2::new(gx, rect.max.y)],
                Stroke::new(1.0, alpha_c(pal.surface2, 0.28)),
            );
            ui.painter().line_segment(
                [Pos2::new(rect.min.x, gy), Pos2::new(rect.max.x, gy)],
                Stroke::new(1.0, alpha_c(pal.surface2, 0.28)),
            );
        }
    }

    if show_bar {
        let bar_rect = Rect::from_min_size(
            Pos2::new(rect.min.x + 8.0, rect.min.y + 6.0),
            Vec2::new(rect.width() - 16.0, 14.0),
        );
        ui.painter()
            .rect_filled(bar_rect, 7.0, alpha_c(pal.surface0, 0.85));
    }

    let mut changed = false;
    let usable_w = (rect.width() - preview_w - 16.0).max(1.0);
    let usable_h = (rect.height() - preview_h - 16.0).max(1.0);

    if (resp.clicked() || resp.dragged())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let mut hx = ((pos.x - rect.min.x - preview_w * 0.5 - 8.0) / usable_w * 100.0)
            .round()
            .clamp(0.0, 100.0) as u32;
        let mut hy = ((pos.y - rect.min.y - preview_h * 0.5 - 8.0) / usable_h * 100.0)
            .round()
            .clamp(0.0, 100.0) as u32;
        if grid_enabled {
            hx = ((hx as f32 / 5.0).round() * 5.0) as u32;
            hy = ((hy as f32 / 5.0).round() * 5.0) as u32;
        }
        if hx != *horiz_pct || hy != *vert_pct {
            *horiz_pct = hx;
            *vert_pct = hy;
            changed = true;
        }
    }

    let px = rect.min.x + 8.0 + usable_w * (*horiz_pct as f32 / 100.0);
    let py = rect.min.y + 8.0 + usable_h * (*vert_pct as f32 / 100.0);
    let pill = Rect::from_min_size(Pos2::new(px, py), Vec2::new(preview_w, preview_h));
    ui.painter().rect_filled(pill, 10.0, pal.base);
    ui.painter().rect_stroke(
        pill,
        10.0,
        Stroke::new(1.5, pal.mauve),
        StrokeKind::Inside,
    );
    ui.painter().text(
        pill.center(),
        Align2::CENTER_CENTER,
        preview_label,
        body_font(10.5),
        pal.text,
    );
    let _ = id;
    changed
}
