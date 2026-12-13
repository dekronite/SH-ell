use super::anim::AnimBank;
use super::widgets::{alpha_c, body_font, icon_font};
use crate::search::{SearchEntry, SearchTabGroup, prepare_query, search_grouped};
use crate::theme::ThemePalette;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, Id, Key, Pos2, Rect, Sense, Stroke, StrokeKind, Ui,
    Vec2, text::LayoutJob,
};

pub struct SearchPick {
    pub tab_index: usize,
    pub sub_index: usize,
    pub setting_id: String,
    pub close_search: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn render_search_overlay(
    ui: &mut Ui,
    anim: &mut AnimBank,
    pal: &ThemePalette,
    radius: f32,
    dt: f32,
    overlay_rect: Rect,
    search_active: bool,
    query: &mut String,
    selected_idx: &mut usize,
    entries: &[SearchEntry],
    focus_search_input: &mut bool,
) -> Option<SearchPick> {
    let reveal = anim.animate(
        Id::new("search_overlay_reveal"),
        if search_active { 1.0 } else { 0.0 },
        dt,
        0.22,
    );
    if !search_active && reveal <= 0.01 {
        return None;
    }

    let r_u8 = radius.round() as u8;
    ui.painter().rect_filled(
        overlay_rect,
        CornerRadius {
            nw: 0,
            sw: 0,
            ne: r_u8,
            se: r_u8,
        },
        alpha_c(pal.base, 0.96 * reveal),
    );

    let mut pick = None;
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(overlay_rect.shrink(12.0))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.multiply_opacity(reveal);
    child.spacing_mut().item_spacing.y = 10.0;

    // Header Search Input
    let header_offset_y = -10.0 * (1.0 - reveal);
    child.add_space(header_offset_y.max(0.0));

    egui::Frame::new()
        .fill(alpha_c(pal.surface0, 0.65))
        .stroke(Stroke::new(1.0, alpha_c(pal.surface2, 0.45)))
        .corner_radius(CornerRadius::same(radius.min(12.0).round() as u8))
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(&mut child, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("󰍉")
                        .font(icon_font(16.0))
                        .color(pal.subtext0),
                );
                let te = ui.add(
                    egui::TextEdit::singleline(query)
                        .id_source("guide_search_input")
                        .hint_text(
                            egui::RichText::new("Search settings...")
                                .font(body_font(12.5))
                                .color(pal.subtext0),
                        )
                        .font(body_font(12.5))
                        .text_color(pal.text)
                        .frame(false)
                        .desired_width(ui.available_width() - 32.0),
                );
                if *focus_search_input {
                    te.request_focus();
                    *focus_search_input = false;
                }
                if te.changed() {
                    *selected_idx = 0;
                }
                if !query.is_empty() {
                    let clr = ui.add(
                        egui::Button::new(
                            egui::RichText::new("󰅖")
                                .font(icon_font(14.0))
                                .color(pal.subtext0),
                        )
                        .frame(false),
                    );
                    if clr.clicked() {
                        query.clear();
                        *selected_idx = 0;
                    }
                }
            });
        });

    if query.trim().is_empty() {
        child.add_space(24.0);
        child.vertical_centered(|ui| {
            ui.label(
                egui::RichText::new("Type to search settings... (Ctrl+K or /)")
                    .font(body_font(12.5))
                    .color(pal.subtext0),
            );
        });
        return None;
    }

    let (groups, flat) = search_grouped(entries, query);
    if flat.is_empty() {
        child.add_space(24.0);
        child.vertical_centered(|ui| {
            ui.label(
                egui::RichText::new("No settings found")
                    .font(body_font(12.5))
                    .color(pal.subtext0),
            );
        });
        return None;
    }

    if *selected_idx >= flat.len() {
        *selected_idx = 0;
    }

    // Keyboard navigation while search is open
    child.input(|i| {
        if i.key_pressed(Key::ArrowDown) {
            *selected_idx = (*selected_idx + 1).min(flat.len() - 1);
        } else if i.key_pressed(Key::ArrowUp) {
            *selected_idx = selected_idx.saturating_sub(1);
        } else if i.key_pressed(Key::Enter)
            && let Some(&entry_idx) = flat.get(*selected_idx)
        {
            let e = &entries[entry_idx];
            pick = Some(SearchPick {
                tab_index: e.tab_index,
                sub_index: e.subtab_index.unwrap_or(0),
                setting_id: e.id.clone(),
                close_search: true,
            });
        }
    });
    if pick.is_some() {
        return pick;
    }

    let pq = prepare_query(query);
    let selected_entry_idx = flat[*selected_idx];

    egui::ScrollArea::vertical()
        .id_salt("search_results_scroll")
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            for tg in &groups {
                if let Some(p) = render_tab_group(
                    ui,
                    pal,
                    radius,
                    tg,
                    entries,
                    selected_entry_idx,
                    &pq.highlight_tokens,
                ) {
                    pick = Some(p);
                }
            }
        });

    pick
}

fn render_tab_group(
    ui: &mut Ui,
    pal: &ThemePalette,
    radius: f32,
    tg: &SearchTabGroup,
    entries: &[SearchEntry],
    selected_entry_idx: usize,
    hl_tokens: &[String],
) -> Option<SearchPick> {
    let mut pick = None;
    let cr = radius.min(12.0);
    let (hdr_rect, hdr_resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
    if hdr_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter()
            .rect_filled(hdr_rect, cr, alpha_c(pal.surface1, 0.5));
    }
    ui.painter().text(
        Pos2::new(hdr_rect.min.x + 24.0, hdr_rect.center().y),
        Align2::CENTER_CENTER,
        &tg.icon,
        icon_font(16.0),
        alpha_c(pal.subtext0, 0.65),
    );
    ui.painter().text(
        Pos2::new(hdr_rect.min.x + 48.0, hdr_rect.center().y),
        Align2::LEFT_CENTER,
        &tg.title,
        body_font(13.0),
        if hdr_resp.hovered() {
            pal.text
        } else {
            pal.subtext0
        },
    );
    if hdr_resp.clicked() {
        return Some(SearchPick {
            tab_index: tg.tab_index,
            sub_index: 0,
            setting_id: String::new(),
            close_search: true,
        });
    }

    if tg.direct_items.is_empty() && tg.subgroups.is_empty() {
        return None;
    }

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (bar_r, _) = ui.allocate_exact_size(Vec2::new(20.0, 0.0), Sense::hover());
        let body_resp = ui.vertical(|ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;

            for hit in &tg.direct_items {
                if let Some(p) = render_result_row(
                    ui,
                    pal,
                    cr,
                    &entries[hit.entry_idx],
                    hit.entry_idx == selected_entry_idx,
                    hl_tokens,
                ) {
                    pick = Some(p);
                }
            }

            for sg in &tg.subgroups {
                let (sh_r, sh_resp) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click());
                if sh_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    ui.painter()
                        .rect_filled(sh_r, cr, alpha_c(pal.surface1, 0.5));
                }
                ui.painter().text(
                    Pos2::new(sh_r.min.x + 20.0, sh_r.center().y),
                    Align2::CENTER_CENTER,
                    &sg.icon,
                    icon_font(13.0),
                    alpha_c(pal.subtext0, 0.65),
                );
                ui.painter().text(
                    Pos2::new(sh_r.min.x + 40.0, sh_r.center().y),
                    Align2::LEFT_CENTER,
                    &sg.title,
                    body_font(12.0),
                    if sh_resp.hovered() {
                        pal.text
                    } else {
                        pal.subtext0
                    },
                );
                if sh_resp.clicked() {
                    pick = Some(SearchPick {
                        tab_index: tg.tab_index,
                        sub_index: sg.sub_index,
                        setting_id: String::new(),
                        close_search: true,
                    });
                }

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (sbar_r, _) = ui.allocate_exact_size(Vec2::new(20.0, 0.0), Sense::hover());
                    let sbody = ui.vertical(|ui| {
                        ui.set_min_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 4.0;
                        for hit in &sg.items {
                            if let Some(p) = render_result_row(
                                ui,
                                pal,
                                cr,
                                &entries[hit.entry_idx],
                                hit.entry_idx == selected_entry_idx,
                                hl_tokens,
                            ) {
                                pick = Some(p);
                            }
                        }
                    });
                    let line_x = sbar_r.center().x;
                    ui.painter().rect_filled(
                        Rect::from_min_max(
                            Pos2::new(line_x - 1.0, sbody.response.rect.min.y + 2.0),
                            Pos2::new(line_x + 1.0, sbody.response.rect.max.y - 2.0),
                        ),
                        1.0,
                        alpha_c(pal.surface2, 0.7),
                    );
                });
            }
        });

        let line_x = bar_r.center().x;
        ui.painter().rect_filled(
            Rect::from_min_max(
                Pos2::new(line_x - 1.0, body_resp.response.rect.min.y + 2.0),
                Pos2::new(line_x + 1.0, body_resp.response.rect.max.y - 2.0),
            ),
            1.0,
            alpha_c(pal.surface2, 0.7),
        );
    });

    pick
}

fn render_result_row(
    ui: &mut Ui,
    pal: &ThemePalette,
    cr: f32,
    entry: &SearchEntry,
    is_selected: bool,
    hl_tokens: &[String],
) -> Option<SearchPick> {
    let h = if entry.desc.is_empty() { 38.0 } else { 48.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let bg = if is_selected {
        alpha_c(pal.mauve, 0.16)
    } else if resp.hovered() {
        alpha_c(pal.surface1, 0.6)
    } else {
        alpha_c(pal.surface0, 0.35)
    };
    ui.painter().rect_filled(rect, cr, bg);
    if is_selected {
        ui.painter().rect_stroke(
            rect,
            cr,
            Stroke::new(1.0, alpha_c(pal.mauve, 0.5)),
            StrokeKind::Inside,
        );
    }

    let left_offset = if is_selected { 12.0 } else { 8.0 };
    ui.painter().text(
        Pos2::new(rect.min.x + left_offset + 14.0, rect.center().y),
        Align2::CENTER_CENTER,
        &entry.icon,
        icon_font(14.0),
        if is_selected { pal.mauve } else { pal.subtext0 },
    );

    let title_str = if entry.section.is_empty() {
        entry.title.clone()
    } else {
        format!("{} › {}", entry.section, entry.title)
    };

    let title_job = build_highlight_job(
        &title_str,
        body_font(12.0),
        if is_selected { pal.mauve } else { pal.text },
        pal.mauve,
        if is_selected { None } else { Some(hl_tokens) },
    );
    let title_galley = ui.painter().layout_job(title_job);
    let text_x = rect.min.x + left_offset + 34.0;
    if entry.desc.is_empty() {
        ui.painter().galley(
            Pos2::new(text_x, rect.center().y - title_galley.size().y * 0.5),
            title_galley,
            Color32::TRANSPARENT,
        );
    } else {
        ui.painter().galley(
            Pos2::new(text_x, rect.min.y + 8.0),
            title_galley,
            Color32::TRANSPARENT,
        );
        let desc_job = build_highlight_job(
            &entry.desc,
            body_font(10.0),
            pal.subtext0,
            pal.mauve,
            if is_selected { None } else { Some(hl_tokens) },
        );
        let desc_galley = ui.painter().layout_job(desc_job);
        ui.painter().galley(
            Pos2::new(text_x, rect.min.y + 26.0),
            desc_galley,
            Color32::TRANSPARENT,
        );
    }

    if resp.clicked() {
        Some(SearchPick {
            tab_index: entry.tab_index,
            sub_index: entry.subtab_index.unwrap_or(0),
            setting_id: entry.id.clone(),
            close_search: true,
        })
    } else {
        None
    }
}

fn build_highlight_job(
    text: &str,
    font: egui::FontId,
    base_col: Color32,
    hl_col: Color32,
    tokens: Option<&[String]>,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    let Some(toks) = tokens.filter(|t| !t.is_empty()) else {
        job.append(
            text,
            0.0,
            egui::TextFormat {
                font_id: font,
                color: base_col,
                ..Default::default()
            },
        );
        return job;
    };

    let lower = text.to_lowercase();
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for tok in toks {
        let mut start = 0;
        while let Some(pos) = lower[start..].find(tok.as_str()) {
            let abs = start + pos;
            let end = abs + tok.len();
            if text.is_char_boundary(abs) && text.is_char_boundary(end) {
                ranges.push((abs, end));
            }
            start = abs + tok.len().max(1);
        }
    }
    if ranges.is_empty() {
        job.append(
            text,
            0.0,
            egui::TextFormat {
                font_id: font,
                color: base_col,
                ..Default::default()
            },
        );
        return job;
    }

    ranges.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.cmp(&a.1)));
    let mut merged: Vec<(usize, usize)> = vec![ranges[0]];
    for r in ranges.into_iter().skip(1) {
        let last = merged.last_mut().unwrap();
        if r.0 <= last.1 {
            last.1 = last.1.max(r.1);
        } else {
            merged.push(r);
        }
    }

    let mut pos = 0;
    for (s, e) in merged {
        if s > pos {
            job.append(
                &text[pos..s],
                0.0,
                egui::TextFormat {
                    font_id: font.clone(),
                    color: base_col,
                    ..Default::default()
                },
            );
        }
        job.append(
            &text[s..e],
            0.0,
            egui::TextFormat {
                font_id: font.clone(),
                color: hl_col,
                ..Default::default()
            },
        );
        pos = e;
    }
    if pos < text.len() {
        job.append(
            &text[pos..],
            0.0,
            egui::TextFormat {
                font_id: font,
                color: base_col,
                ..Default::default()
            },
        );
    }
    job
}
