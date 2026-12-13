use super::anim::{AnimBank, out_back, out_cubic};
use super::tabs::TabDef;
use super::widgets::{alpha_c, body_font, icon_font};
use crate::theme::{ThemePalette, lerp_color};
use egui::{Align2, Color32, CursorIcon, Id, Pos2, Rect, Sense, Ui, Vec2};

pub struct SidebarAction {
    pub select_tab: Option<usize>,
    pub select_sub: Option<usize>,
    pub toggle_search: bool,
}

pub fn render_sidebar(
    ui: &mut Ui,
    anim: &mut AnimBank,
    pal: &ThemePalette,
    tabs: &[TabDef],
    current_tab: usize,
    current_sub: usize,
    expanded_tab: Option<usize>,
    expanded_sub: Option<usize>,
    search_active: bool,
    compact: bool,
    intro_sidebar: f32,
    intro_tabs: f32,
    clamped_radius: f32,
    dt: f32,
) -> (SidebarAction, Option<usize>) {
    let mut action = SidebarAction {
        select_tab: None,
        select_sub: None,
        toggle_search: false,
    };
    let mut next_expanded_tab = expanded_tab;

    let target_w = if compact { 64.0 } else { 232.0 };
    let sidebar_w = anim.animate(Id::new("sidebar_width"), target_w, dt, 0.16);
    let (sidebar_rect, _) = ui.allocate_exact_size(
        Vec2::new(sidebar_w, ui.available_height()),
        Sense::hover(),
    );

    let slide_x = -30.0 * (1.0 - intro_sidebar);
    let draw_rect = sidebar_rect.translate(Vec2::new(slide_x, 0.0));
    let bg_col = alpha_c(pal.surface0, 0.4 * intro_sidebar);

    let r_u8 = clamped_radius.round() as u8;
    ui.painter().rect_filled(
        draw_rect,
        egui::CornerRadius {
            nw: r_u8,
            sw: r_u8,
            ne: 0,
            se: 0,
        },
        bg_col,
    );

    let inner = draw_rect.shrink(12.0);
    let mut child_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child_ui.multiply_opacity(intro_sidebar);
    child_ui.spacing_mut().item_spacing.y = 8.0;

    // Header: "Settings" + Search IconButton
    let (hdr_rect, _) =
        child_ui.allocate_exact_size(Vec2::new(inner.width(), 40.0), Sense::hover());
    if !compact {
        child_ui.painter().text(
            Pos2::new(hdr_rect.min.x + 10.0, hdr_rect.center().y),
            Align2::LEFT_CENTER,
            "Settings",
            egui::FontId::new(15.0, egui::FontFamily::Proportional),
            pal.text,
        );
    }

    let search_btn_rect = if compact {
        Rect::from_center_size(hdr_rect.center(), Vec2::splat(34.0))
    } else {
        Rect::from_min_size(
            Pos2::new(hdr_rect.max.x - 34.0, hdr_rect.center().y - 17.0),
            Vec2::splat(34.0),
        )
    };
    let search_resp = child_ui.interact(
        search_btn_rect,
        Id::new("sidebar_search_btn"),
        Sense::click(),
    );
    if search_resp.hovered() {
        child_ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let s_bg = if search_active {
        alpha_c(pal.mauve, 0.18)
    } else if search_resp.hovered() {
        pal.surface1
    } else {
        alpha_c(pal.surface0, 0.7)
    };
    child_ui.painter().rect_filled(
        search_btn_rect,
        clamped_radius.min(10.0),
        s_bg,
    );
    child_ui.painter().text(
        search_btn_rect.center(),
        Align2::CENTER_CENTER,
        "󰍉",
        icon_font(16.0),
        if search_active { pal.mauve } else { pal.text },
    );
    if search_resp.clicked() {
        action.toggle_search = true;
    }

    // Scrollable tabs list
    egui::ScrollArea::vertical()
        .id_salt("sidebar_tabs_scroll")
        .auto_shrink([false, false])
        .show(&mut child_ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;

            let pill_id = Id::new("sidebar_active_pill");
            let mut active_row_rect: Option<Rect> = None;

            // Background layer shape index so we can draw the sliding pill behind row labels
            let pill_shape_idx = ui.painter().add(egui::Shape::Noop);

            for (ti, tab) in tabs.iter().enumerate() {
                // Staggered tab intro progress (matches GuidePopup.getTabProgress)
                let start = ti as f32 * 0.04;
                let p = ((intro_tabs - start) / 0.42).clamp(0.0, 1.0);
                let tab_prog = if intro_tabs >= 1.0 {
                    1.0
                } else {
                    out_back(p, 0.85)
                };
                let tab_op = if intro_tabs >= 1.0 {
                    1.0
                } else {
                    ((intro_tabs - start) / 0.28).clamp(0.0, 1.0)
                };

                if tab.separator_before {
                    ui.add_space(6.0);
                    let (sep_r, _) =
                        ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().rect_filled(
                        Rect::from_min_max(
                            Pos2::new(sep_r.min.x + 10.0, sep_r.min.y),
                            Pos2::new(sep_r.max.x - 10.0, sep_r.max.y),
                        ),
                        0.0,
                        alpha_c(pal.surface2, 0.4 * tab_op),
                    );
                    ui.add_space(8.0);
                }

                let has_subtabs = !tab.subtabs.is_empty();
                let is_expanded = has_subtabs && expanded_tab == Some(ti);
                let header_active = if has_subtabs {
                    current_tab == ti && !is_expanded
                } else {
                    current_tab == ti
                };

                let (hdr_rect, hdr_resp) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
                if hdr_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let draw_hdr = hdr_rect.translate(Vec2::new(-24.0 * (1.0 - tab_prog), 0.0));
                if header_active {
                    active_row_rect = Some(draw_hdr);
                } else if hdr_resp.hovered() {
                    ui.painter()
                        .rect_filled(draw_hdr, 20.0f32.min(clamped_radius), alpha_c(pal.text, 0.06));
                }

                let hover_t = anim.animate(
                    Id::new(("tab_hover", ti)),
                    if hdr_resp.hovered() { 1.0 } else { 0.0 },
                    dt,
                    0.09,
                );
                let fg = if header_active {
                    pal.mauve
                } else {
                    lerp_color(pal.subtext1, pal.text, hover_t)
                };
                let fg = alpha_c(fg, tab_op);

                let icon_pos = if compact {
                    draw_hdr.center()
                } else {
                    Pos2::new(draw_hdr.min.x + 26.0, draw_hdr.center().y)
                };
                ui.painter()
                    .text(icon_pos, Align2::CENTER_CENTER, tab.icon, icon_font(18.0), fg);

                if !compact {
                    ui.painter().text(
                        Pos2::new(draw_hdr.min.x + 50.0, draw_hdr.center().y),
                        Align2::LEFT_CENTER,
                        tab.title,
                        body_font(13.0),
                        fg,
                    );
                    if has_subtabs {
                        let exp_p = anim.animate_linear(
                            Id::new(("tab_exp_chev", ti)),
                            if is_expanded { 1.0 } else { 0.0 },
                            dt,
                            0.15,
                        );
                        ui.painter().text(
                            Pos2::new(draw_hdr.max.x - 16.0, draw_hdr.center().y),
                            Align2::CENTER_CENTER,
                            if exp_p > 0.5 { "󰅃" } else { "󰅀" },
                            icon_font(12.0),
                            fg,
                        );
                    }
                }

                if hdr_resp.clicked() {
                    if has_subtabs {
                        if is_expanded {
                            next_expanded_tab = None;
                        } else {
                            next_expanded_tab = Some(ti);
                            if current_tab != ti {
                                action.select_tab = Some(ti);
                                action.select_sub = Some(0);
                            }
                        }
                    } else {
                        next_expanded_tab = None;
                        action.select_tab = Some(ti);
                        action.select_sub = Some(0);
                    }
                }

                // Expandable subtabs
                let exp_prog = out_cubic(anim.animate_linear(
                    Id::new(("tab_sub_exp", ti)),
                    if is_expanded { 1.0 } else { 0.0 },
                    dt,
                    0.15,
                ));
                if has_subtabs && exp_prog > 0.01 {
                    let sub_op = ((exp_prog - 0.15) / 0.85).clamp(0.0, 1.0);
                    ui.scope(|ui| {
                        ui.multiply_opacity(sub_op);
                        let indent = if compact { 0.0 } else { 20.0 };
                        for (si, sub) in tab.subtabs.iter().enumerate() {
                            if let Some(parent_idx) = sub.group_parent {
                                if expanded_sub != Some(parent_idx) {
                                    continue;
                                }
                            }
                            let sub_indent = if sub.group_parent.is_some() && !compact {
                                indent + 20.0
                            } else {
                                indent
                            };

                            let is_cur_sub = current_tab == ti
                                && expanded_tab == Some(ti)
                                && ((sub.is_group
                                    && expanded_sub != Some(si)
                                    && current_sub >= sub.first_leaf
                                    && current_sub < sub.first_leaf + sub.child_count)
                                    || (!sub.is_group && current_sub == si));

                            let row_h = 36.0 * exp_prog;
                            let (full_r, resp) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), row_h),
                                Sense::click(),
                            );
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            let s_rect = Rect::from_min_max(
                                Pos2::new(full_r.min.x + sub_indent, full_r.min.y),
                                full_r.max,
                            );
                            if is_cur_sub && exp_prog > 0.85 {
                                active_row_rect = Some(s_rect);
                            } else if resp.hovered() {
                                ui.painter().rect_filled(
                                    s_rect,
                                    18.0f32.min(clamped_radius),
                                    alpha_c(pal.text, 0.06),
                                );
                            }

                            let s_fg = if is_cur_sub {
                                pal.mauve
                            } else if resp.hovered() {
                                pal.text
                            } else {
                                pal.subtext1
                            };
                            let ic_pos = if compact {
                                s_rect.center()
                            } else {
                                Pos2::new(s_rect.min.x + 22.0, s_rect.center().y)
                            };
                            ui.painter().text(
                                ic_pos,
                                Align2::CENTER_CENTER,
                                sub.icon,
                                icon_font(16.0),
                                s_fg,
                            );
                            if !compact {
                                ui.painter().text(
                                    Pos2::new(s_rect.min.x + 42.0, s_rect.center().y),
                                    Align2::LEFT_CENTER,
                                    sub.title,
                                    body_font(12.5),
                                    s_fg,
                                );
                                if sub.is_group {
                                    ui.painter().text(
                                        Pos2::new(s_rect.max.x - 14.0, s_rect.center().y),
                                        Align2::CENTER_CENTER,
                                        if expanded_sub == Some(si) { "󰅃" } else { "󰅀" },
                                        icon_font(12.0),
                                        s_fg,
                                    );
                                }
                            }

                            if resp.clicked() {
                                action.select_tab = Some(ti);
                                if sub.is_group {
                                    action.select_sub = Some(sub.first_leaf);
                                } else {
                                    action.select_sub = Some(si);
                                }
                            }
                        }
                    });
                }
            }

            // Draw the animated sliding active pill at the reserved background shape slot
            if let Some(target) = active_row_rect {
                let x = anim.animate(pill_id.with("x"), target.min.x, dt, 0.20);
                let y = anim.animate(pill_id.with("y"), target.min.y, dt, 0.20);
                let w = anim.animate(pill_id.with("w"), target.width(), dt, 0.20);
                let h = anim.animate(pill_id.with("h"), target.height(), dt, 0.20);

                let moving = (y - target.min.y).abs() > 0.8 || (x - target.min.x).abs() > 0.8;
                let lift = anim.animate(
                    pill_id.with("lift"),
                    if moving { 1.0 } else { 0.0 },
                    dt,
                    0.22,
                );
                let pill_rect = Rect::from_center_size(
                    Pos2::new(x + w * 0.5, y + h * 0.5),
                    Vec2::new(w, h) * (1.0 + 0.03 * lift),
                );
                let pill_r = (pill_rect.height() * 0.5).min(clamped_radius);
                ui.painter().set(
                    pill_shape_idx,
                    egui::Shape::rect_filled(pill_rect, pill_r, alpha_c(pal.mauve, 0.16)),
                );
            }
        });

    (action, next_expanded_tab)
}
