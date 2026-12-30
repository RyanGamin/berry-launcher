//! Library tab — matching Berry liquid-glass collection view for all instances.

use egui::{
    Align, Align2, Color32, CursorIcon, Id, Layout, Pos2, Rect, ScrollArea, Sense, Ui, Vec2,
};

use crate::gpu::{paint_liquid_glass, GlassKind};
use crate::ui::app::BerryApp;
use crate::ui::art::paint_instance_icon;
use crate::ui::home::{format_playtime, truncate_to_width};
use crate::ui::icons::{self, Icon};
use crate::ui::widgets::{
    accent_cta_button, bold_font, glass_button, glass_icon_button, glass_segmented_control,
    glass_text_input, hover_anim, paint_shadow_text, regular_font,
};

pub fn draw(app: &mut BerryApp, ui: &mut Ui, rect: Rect, alpha: f32, offset_x: f32) {
    let palette = app.current_palette;
    let r = rect.translate(Vec2::new(offset_x, 0.0));
    ui.set_opacity(alpha);

    ui.allocate_ui_at_rect(r, |ui| {
        // Editorial header row
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("YOUR COLLECTION")
                        .font(bold_font(12.0))
                        .color(palette.kicker_c32()),
                );
                paint_shadow_text(
                    ui.painter(),
                    Pos2::new(r.min.x, r.min.y + 18.0),
                    Align2::LEFT_TOP,
                    "Library",
                    bold_font(44.0),
                    Color32::WHITE,
                    125,
                );
                ui.add_space(50.0);
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if accent_cta_button(
                    ui,
                    &palette,
                    "New instance",
                    Some(Icon::Plus),
                    Vec2::new(172.0, 44.0),
                    18.0,
                    14.5,
                    true,
                )
                .clicked()
                {
                    app.open_new_instance();
                }
                ui.add_space(10.0);
                if glass_button(
                    ui,
                    "Import",
                    Some(Icon::Download),
                    Vec2::new(118.0, 44.0),
                    18.0,
                    14.0,
                    0.30,
                    true,
                )
                .clicked()
                {
                    app.open_import_dialog();
                }
                ui.add_space(10.0);
                let view_items = [("", Some(Icon::Grid)), ("", Some(Icon::List))];
                let cur_v = if app.library_grid { 0 } else { 1 };
                if let Some(nv) = glass_segmented_control(
                    ui,
                    Id::new("lib_view_toggle"),
                    &palette,
                    &view_items,
                    cur_v,
                    44.0,
                    14.0,
                    12.0,
                    Some(36.0),
                    0.30,
                ) {
                    app.library_grid = nv == 0;
                }
            });
        });

        ui.add_space(10.0);

        // 3 compact stat glass pills
        let total_mods: usize = app.instances.iter().map(|i| i.mod_count).sum();
        let total_secs: u64 = app.instances.iter().map(|i| i.play_time_secs).sum();
        ui.horizontal(|ui| {
            for (ic, label, val) in [
                (Icon::Cube, "Instances", app.instances.len().to_string()),
                (Icon::Sparkles, "Mods installed", total_mods.to_string()),
                (Icon::Clock, "Time played", format_playtime(total_secs)),
            ] {
                let (sr, _) = ui.allocate_exact_size(Vec2::new(186.0, 52.0), Sense::hover());
                paint_liquid_glass(
                    ui.painter(),
                    sr,
                    18.0,
                    GlassKind::Panel,
                    0.0,
                    0.0,
                    alpha,
                    0.25,
                    0.72,
                );
                icons::draw(
                    ui.painter(),
                    Rect::from_center_size(
                        Pos2::new(sr.min.x + 24.0, sr.center().y),
                        Vec2::splat(18.0),
                    ),
                    ic,
                    palette.kicker_c32(),
                    2.0,
                );
                ui.painter().text(
                    Pos2::new(sr.min.x + 44.0, sr.min.y + 10.0),
                    Align2::LEFT_TOP,
                    label,
                    regular_font(11.5),
                    palette.soft_c32(0.76),
                );
                ui.painter().text(
                    Pos2::new(sr.min.x + 44.0, sr.min.y + 25.0),
                    Align2::LEFT_TOP,
                    val,
                    bold_font(16.0),
                    Color32::WHITE,
                );
                ui.add_space(10.0);
            }
        });

        ui.add_space(14.0);

        // Filter row: search + gliding loader filter pills
        ui.horizontal(|ui| {
            let sw = (r.width() - 480.0).max(200.0);
            glass_text_input(
                ui,
                Id::new("lib_search"),
                &mut app.library_search,
                "Search instances by name or version…",
                sw,
                44.0,
                Some(Icon::Search),
                &palette,
            );
            ui.add_space(12.0);
            let loader_items = [
                ("All", None),
                ("Vanilla", None),
                ("Fabric", None),
                ("Quilt", None),
                ("Forge", None),
                ("NeoForge", None),
            ];
            if let Some(nl) = glass_segmented_control(
                ui,
                Id::new("lib_loader_filter"),
                &palette,
                &loader_items,
                app.library_loader_filter,
                44.0,
                13.0,
                14.0,
                None,
                0.30,
            ) {
                app.library_loader_filter = nl;
            }
        });

        ui.add_space(16.0);

        // Filtered list
        let q = app.library_search.trim().to_lowercase();
        let wanted_loader = match app.library_loader_filter {
            1 => Some("vanilla"),
            2 => Some("fabric"),
            3 => Some("quilt"),
            4 => Some("forge"),
            5 => Some("neoforge"),
            _ => None,
        };
        let filtered: Vec<_> = app
            .instances
            .iter()
            .filter(|s| {
                if let Some(wl) = wanted_loader {
                    if s.loader.to_lowercase() != wl {
                        return false;
                    }
                }
                if !q.is_empty() {
                    return s.name.to_lowercase().contains(&q)
                        || s.game_version.to_lowercase().contains(&q)
                        || s.loader.to_lowercase().contains(&q);
                }
                true
            })
            .cloned()
            .collect();

        ScrollArea::vertical()
            .id_salt("lib_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if filtered.is_empty() {
                    let (er, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 120.0),
                        Sense::hover(),
                    );
                    paint_liquid_glass(
                        ui.painter(),
                        er,
                        22.0,
                        GlassKind::Panel,
                        0.0,
                        0.0,
                        alpha,
                        0.28,
                        0.72,
                    );
                    ui.painter().text(
                        er.center(),
                        Align2::CENTER_CENTER,
                        if app.instances.is_empty() {
                            "No instances yet — click New instance to begin."
                        } else {
                            "No instances match your filter."
                        },
                        regular_font(15.0),
                        palette.soft_c32(0.85),
                    );
                    return;
                }

                if app.library_grid {
                    let avail = ui.available_width();
                    let cols = if avail >= 1060.0 {
                        3
                    } else if avail >= 680.0 {
                        2
                    } else {
                        1
                    };
                    let gap = 16.0;
                    let cw = (avail - gap * (cols - 1) as f32) / cols as f32;
                    for chunk in filtered.chunks(cols) {
                        ui.horizontal(|ui| {
                            for (i, summary) in chunk.iter().enumerate() {
                                let (cr, resp) =
                                    ui.allocate_exact_size(Vec2::new(cw, 118.0), Sense::click());
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                let hov = hover_anim(ui.ctx(), resp.id, resp.hovered());
                                let dr = cr.translate(Vec2::new(0.0, -hov * 2.5));
                                paint_liquid_glass(
                                    ui.painter(),
                                    dr,
                                    22.0,
                                    GlassKind::HoverTile,
                                    hov,
                                    if app.running.contains(&summary.id) {
                                        1.0
                                    } else {
                                        0.0
                                    },
                                    alpha,
                                    0.26,
                                    0.72,
                                );
                                let blk = Rect::from_min_size(
                                    Pos2::new(dr.min.x + 18.0, dr.center().y - 34.0 - hov * 2.0),
                                    Vec2::splat(68.0),
                                );
                                paint_instance_icon(app, ui.painter(), summary, blk, 0.0);

                                let name_x = blk.max.x + 14.0;
                                let right_pad = 104.0;
                                let nt = truncate_to_width(
                                    ui,
                                    &summary.name,
                                    bold_font(17.5),
                                    (dr.max.x - name_x - right_pad).max(60.0),
                                );
                                paint_shadow_text(
                                    ui.painter(),
                                    Pos2::new(name_x, dr.min.y + 28.0),
                                    Align2::LEFT_TOP,
                                    nt,
                                    bold_font(17.5),
                                    Color32::WHITE,
                                    115,
                                );
                                ui.painter().text(
                                    Pos2::new(name_x, dr.min.y + 54.0),
                                    Align2::LEFT_TOP,
                                    format!("{} · {}", summary.game_version, summary.loader),
                                    regular_font(13.0),
                                    palette.soft_c32(0.86),
                                );
                                ui.painter().text(
                                    Pos2::new(name_x, dr.min.y + 74.0),
                                    Align2::LEFT_TOP,
                                    format!(
                                        "{} mods · {}",
                                        summary.mod_count,
                                        format_playtime(summary.play_time_secs)
                                    ),
                                    regular_font(12.0),
                                    palette.soft_c32(0.68),
                                );

                                // Quick actions
                                let play_r = Rect::from_center_size(
                                    Pos2::new(dr.max.x - 32.0, dr.center().y),
                                    Vec2::splat(40.0),
                                );
                                let scan_r = Rect::from_center_size(
                                    Pos2::new(dr.max.x - 78.0, dr.center().y),
                                    Vec2::splat(34.0),
                                );
                                let p_resp = ui.interact(
                                    play_r,
                                    ui.id().with(("lp", &summary.id)),
                                    Sense::click(),
                                );
                                let s_resp = ui.interact(
                                    scan_r,
                                    ui.id().with(("ls", &summary.id)),
                                    Sense::click(),
                                );
                                let ph = hover_anim(ui.ctx(), p_resp.id, p_resp.hovered());
                                ui.painter().circle_filled(
                                    play_r.center(),
                                    20.0,
                                    if ph > 0.05 {
                                        palette.primary_c32()
                                    } else {
                                        Color32::from_rgba_unmultiplied(255, 228, 244, 52)
                                    },
                                );
                                icons::draw(
                                    ui.painter(),
                                    Rect::from_center_size(
                                        play_r.center() + Vec2::new(1.0, 0.0),
                                        Vec2::splat(14.0),
                                    ),
                                    Icon::Play,
                                    if ph > 0.05 {
                                        palette.text_on_accent()
                                    } else {
                                        Color32::WHITE
                                    },
                                    2.0,
                                );
                                let sh = hover_anim(ui.ctx(), s_resp.id, s_resp.hovered());
                                ui.painter().circle_filled(
                                    scan_r.center(),
                                    17.0,
                                    Color32::from_rgba_unmultiplied(
                                        255,
                                        255,
                                        255,
                                        (28.0 + sh * 42.0) as u8,
                                    ),
                                );
                                icons::draw(
                                    ui.painter(),
                                    Rect::from_center_size(scan_r.center(), Vec2::splat(15.0)),
                                    Icon::Shield,
                                    palette.soft_c32(0.9),
                                    2.0,
                                );
                                if s_resp.hovered() {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                let s_resp = s_resp.on_hover_text("Security scan");

                                if p_resp.clicked() {
                                    app.launch_instance(&summary.id, None);
                                } else if s_resp.clicked() {
                                    app.run_scan(&summary.id);
                                } else if resp.clicked() {
                                    app.open_instance(&summary.id);
                                }
                                if i + 1 < chunk.len() {
                                    ui.add_space(gap);
                                }
                            }
                        });
                        ui.add_space(gap);
                    }
                } else {
                    for summary in &filtered {
                        let (lr, resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 72.0),
                            Sense::click(),
                        );
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        let hov = hover_anim(ui.ctx(), resp.id, resp.hovered());
                        paint_liquid_glass(
                            ui.painter(),
                            lr,
                            18.0,
                            GlassKind::HoverTile,
                            hov,
                            0.0,
                            alpha,
                            0.25,
                            0.72,
                        );
                        paint_instance_icon(
                            app,
                            ui.painter(),
                            summary,
                            Rect::from_min_size(
                                Pos2::new(lr.min.x + 14.0, lr.center().y - 24.0),
                                Vec2::splat(48.0),
                            ),
                            0.0,
                        );
                        ui.painter().text(
                            Pos2::new(lr.min.x + 76.0, lr.center().y - 11.0),
                            Align2::LEFT_TOP,
                            &summary.name,
                            bold_font(16.0),
                            Color32::WHITE,
                        );
                        ui.painter().text(
                            Pos2::new(lr.min.x + 76.0, lr.center().y + 10.0),
                            Align2::LEFT_TOP,
                            format!(
                                "{} · {} · {} mods",
                                summary.game_version, summary.loader, summary.mod_count
                            ),
                            regular_font(12.5),
                            palette.soft_c32(0.80),
                        );
                        let btn_r = Rect::from_min_size(
                            Pos2::new(lr.max.x - 166.0, lr.center().y - 18.0),
                            Vec2::new(150.0, 36.0),
                        );
                        ui.allocate_ui_at_rect(btn_r, |ui| {
                            ui.horizontal(|ui| {
                                if glass_icon_button(
                                    ui,
                                    Icon::Shield,
                                    36.0,
                                    18.0,
                                    palette.soft_c32(0.95),
                                    0.3,
                                    "Scan",
                                )
                                .clicked()
                                {
                                    app.run_scan(&summary.id);
                                }
                                ui.add_space(6.0);
                                if accent_cta_button(
                                    ui,
                                    &palette,
                                    "Play",
                                    Some(Icon::Play),
                                    Vec2::new(98.0, 36.0),
                                    18.0,
                                    13.5,
                                    true,
                                )
                                .clicked()
                                {
                                    app.launch_instance(&summary.id, None);
                                }
                            });
                        });
                        if resp.clicked() {
                            app.open_instance(&summary.id);
                        }
                        ui.add_space(10.0);
                    }
                }
                ui.add_space(18.0);
            });
    });
}
