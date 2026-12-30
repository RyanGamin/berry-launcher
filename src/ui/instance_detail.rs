//! Instance detail screen with gliding sub-tabs:
//! Overview, Content, Servers, Worlds, Screenshots, Console, Settings.

use egui::{Align, Align2, Color32, Id, Layout, Pos2, Rect, ScrollArea, Sense, Ui, Vec2};

use crate::core::instance::{LoaderKind, QuickPlay};
use crate::core::servers::ServerEntry;
use crate::gpu::{paint_liquid_glass, GlassKind};
use crate::ui::app::{BerryApp, Page};
use crate::ui::art::{block_index_for_token, BLOCK_NAMES, BLOCK_TOKENS};
use crate::ui::home::format_playtime;
use crate::ui::icons::Icon;
use crate::ui::widgets::{
    accent_cta_button, bold_font, glass_button, glass_chip, glass_icon_button,
    glass_segmented_control, glass_switch, glass_text_input, mono_font, paint_shadow_text,
    regular_font,
};

pub fn draw(app: &mut BerryApp, ui: &mut Ui, rect: Rect, alpha: f32, offset_x: f32) {
    let palette = app.current_palette;
    let r = rect.translate(Vec2::new(offset_x, 0.0));
    ui.set_opacity(alpha);

    let Some(inst) = app.detail_instance.clone() else {
        ui.allocate_ui_at_rect(r, |ui| {
            if glass_button(
                ui,
                "Back to Library",
                Some(Icon::ChevronLeft),
                Vec2::new(160.0, 38.0),
                19.0,
                13.5,
                0.3,
                true,
            )
            .clicked()
            {
                app.navigate(Page::Library);
            }
            ui.add_space(20.0);
            ui.label(
                egui::RichText::new("Loading instance…")
                    .font(bold_font(16.0))
                    .color(Color32::WHITE),
            );
        });
        return;
    };

    let is_running = app.running.contains(&inst.id);

    ui.allocate_ui_at_rect(r, |ui| {
        // Breadcrumb + action strip
        ui.horizontal(|ui| {
            if glass_button(
                ui,
                "Library",
                Some(Icon::ChevronLeft),
                Vec2::new(108.0, 36.0),
                18.0,
                13.0,
                0.30,
                true,
            )
            .clicked()
            {
                app.navigate(Page::Library);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if accent_cta_button(
                    ui,
                    &palette,
                    if is_running { "Running" } else { "Play" },
                    Some(if is_running { Icon::Stop } else { Icon::Play }),
                    Vec2::new(136.0, 42.0),
                    18.0,
                    15.0,
                    !is_running,
                )
                .clicked()
                {
                    app.launch_instance(&inst.id, None);
                }
                ui.add_space(8.0);
                if glass_icon_button(
                    ui,
                    Icon::Trash,
                    40.0,
                    16.0,
                    Color32::from_rgb(255, 168, 186),
                    0.34,
                    "Delete instance",
                )
                .clicked()
                {
                    app.confirm_delete_id = Some((inst.id.clone(), inst.name.clone()));
                }
                ui.add_space(6.0);
                if glass_icon_button(
                    ui,
                    Icon::Copy,
                    40.0,
                    16.0,
                    Color32::WHITE,
                    0.34,
                    "Duplicate instance",
                )
                .clicked()
                {
                    app.duplicate_instance(&inst.id);
                }
                ui.add_space(6.0);
                if glass_icon_button(
                    ui,
                    Icon::Upload,
                    40.0,
                    16.0,
                    Color32::WHITE,
                    0.34,
                    "Export .mrpack",
                )
                .clicked()
                {
                    app.pick_export_modpack(&inst.id);
                }
                ui.add_space(6.0);
                if glass_icon_button(
                    ui,
                    Icon::Shield,
                    40.0,
                    16.0,
                    Color32::WHITE,
                    0.34,
                    "Security scan",
                )
                .clicked()
                {
                    app.run_scan(&inst.id);
                }
                ui.add_space(6.0);
                if glass_icon_button(
                    ui,
                    Icon::Folder,
                    40.0,
                    16.0,
                    Color32::WHITE,
                    0.34,
                    "Open folder",
                )
                .clicked()
                {
                    if let Some(p) = app.detail_paths.get("game").cloned() {
                        app.reveal_path(&p);
                    }
                }
            });
        });

        ui.add_space(12.0);

        // Header banner
        let (hr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 92.0), Sense::hover());
        paint_liquid_glass(
            ui.painter(),
            hr,
            22.0,
            GlassKind::Panel,
            0.0,
            0.0,
            alpha,
            0.28,
            0.74,
        );
        let bi = block_index_for_token(inst.icon.as_deref(), &inst.id);
        ui.painter().image(
            app.art.block_texture(bi).id(),
            Rect::from_min_size(
                Pos2::new(hr.min.x + 18.0, hr.center().y - 32.0),
                Vec2::splat(64.0),
            ),
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        paint_shadow_text(
            ui.painter(),
            Pos2::new(hr.min.x + 96.0, hr.min.y + 19.0),
            Align2::LEFT_TOP,
            inst.name.clone(),
            bold_font(26.0),
            Color32::WHITE,
            120,
        );
        ui.painter().text(
            Pos2::new(hr.min.x + 96.0, hr.min.y + 52.0),
            Align2::LEFT_TOP,
            format!(
                "MC {} · {} · {} · {}",
                inst.game_version,
                inst.loader.as_str(),
                inst.loader_version.as_deref().unwrap_or("default"),
                format_playtime(inst.play_time_secs)
            ),
            regular_font(13.0),
            palette.soft_c32(0.84),
        );

        // Updates chip if available
        if !app.detail_updates.is_empty() {
            let ur = Rect::from_min_size(
                Pos2::new(hr.max.x - 210.0, hr.center().y - 18.0),
                Vec2::new(190.0, 36.0),
            );
            ui.allocate_ui_at_rect(ur, |ui| {
                let lbl = format!("Update all ({})", app.detail_updates.len());
                if accent_cta_button(
                    ui,
                    &palette,
                    &lbl,
                    Some(Icon::Refresh),
                    Vec2::new(190.0, 36.0),
                    18.0,
                    13.0,
                    true,
                )
                .clicked()
                {
                    app.update_all_projects(&inst.id);
                }
            });
        } else {
            let ur = Rect::from_min_size(
                Pos2::new(hr.max.x - 166.0, hr.center().y - 17.0),
                Vec2::new(146.0, 34.0),
            );
            ui.allocate_ui_at_rect(ur, |ui| {
                if glass_button(
                    ui,
                    "Check updates",
                    Some(Icon::Refresh),
                    Vec2::new(146.0, 34.0),
                    17.0,
                    12.5,
                    0.30,
                    !app.detail_updates_loading,
                )
                .clicked()
                {
                    app.check_instance_updates(&inst.id);
                }
            });
        }

        ui.add_space(12.0);

        // Gliding sub-tabs
        let tabs = [
            ("Overview", None),
            ("Content", None),
            ("Servers", None),
            ("Worlds", None),
            ("Screenshots", None),
            ("Console", None),
            ("Settings", None),
        ];
        if let Some(nt) = glass_segmented_control(
            ui,
            Id::new("inst_subtabs"),
            &palette,
            &tabs,
            app.detail_tab,
            42.0,
            13.0,
            14.0,
            None,
            0.30,
        ) {
            app.detail_tab = nt;
            app.on_detail_tab_selected(&inst.id, nt);
        }

        ui.add_space(14.0);

        ScrollArea::vertical()
            .id_salt(("inst_tab_scroll", app.detail_tab))
            .auto_shrink([false, false])
            .show(ui, |ui| match app.detail_tab {
                0 => draw_overview(app, ui, &inst, alpha),
                1 => draw_content(app, ui, &inst, alpha),
                2 => draw_servers(app, ui, &inst, alpha),
                3 => draw_worlds(app, ui, &inst, alpha),
                4 => draw_screenshots(app, ui, &inst, alpha),
                5 => draw_console(app, ui, &inst, alpha),
                _ => draw_settings(app, ui, alpha),
            });
    });
}

fn draw_overview(
    app: &mut BerryApp,
    ui: &mut Ui,
    inst: &crate::core::instance::Instance,
    alpha: f32,
) {
    let palette = app.current_palette;
    let (cr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 120.0), Sense::hover());
    paint_liquid_glass(
        ui.painter(),
        cr,
        20.0,
        GlassKind::Panel,
        0.0,
        0.0,
        alpha,
        0.28,
        0.74,
    );
    ui.painter().text(
        Pos2::new(cr.min.x + 20.0, cr.min.y + 18.0),
        Align2::LEFT_TOP,
        "Instance Overview",
        bold_font(17.0),
        Color32::WHITE,
    );
    let stats = format!(
        "Content files: {}   •   Tracked projects: {}   •   Memory: {} – {} MB",
        app.detail_content.len(),
        inst.installed_projects.len(),
        inst.settings.memory_min,
        inst.settings.memory_max
    );
    ui.painter().text(
        Pos2::new(cr.min.x + 20.0, cr.min.y + 48.0),
        Align2::LEFT_TOP,
        stats,
        regular_font(14.0),
        palette.soft_c32(0.88),
    );
    if let Some(notes) = &inst.notes {
        ui.painter().text(
            Pos2::new(cr.min.x + 20.0, cr.min.y + 76.0),
            Align2::LEFT_TOP,
            notes,
            regular_font(13.0),
            palette.soft_c32(0.75),
        );
    }

    ui.add_space(12.0);
    ui.horizontal(|ui| {
        if glass_button(
            ui,
            "Preview launch command",
            Some(Icon::Terminal),
            Vec2::new(226.0, 38.0),
            19.0,
            13.0,
            0.30,
            true,
        )
        .clicked()
        {
            app.preview_launch_command(&inst.id);
        }
        ui.add_space(10.0);
        if glass_button(
            ui,
            "Open mods folder",
            Some(Icon::Folder),
            Vec2::new(178.0, 38.0),
            19.0,
            13.0,
            0.30,
            true,
        )
        .clicked()
        {
            if let Some(p) = app.detail_paths.get("mods").cloned() {
                app.reveal_path(&p);
            }
        }
    });
    if let Some(cmd) = &app.detail_launch_preview {
        ui.add_space(10.0);
        let (pr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 90.0), Sense::hover());
        paint_liquid_glass(
            ui.painter(),
            pr,
            16.0,
            GlassKind::SubtleInput,
            0.0,
            0.0,
            alpha,
            0.42,
            0.80,
        );
        ui.allocate_ui_at_rect(pr.shrink(14.0), |ui| {
            ui.label(
                egui::RichText::new(cmd)
                    .font(mono_font(11.5))
                    .color(palette.soft_c32(0.88)),
            );
        });
    }
}

fn draw_content(
    app: &mut BerryApp,
    ui: &mut Ui,
    inst: &crate::core::instance::Instance,
    alpha: f32,
) {
    let palette = app.current_palette;
    ui.horizontal(|ui| {
        let kinds = [
            ("All", None),
            ("Mods", None),
            ("Packs", None),
            ("Shaders", None),
            ("Data", None),
        ];
        if let Some(nk) = glass_segmented_control(
            ui,
            Id::new("content_kind"),
            &palette,
            &kinds,
            app.detail_content_filter,
            36.0,
            12.5,
            12.0,
            None,
            0.30,
        ) {
            app.detail_content_filter = nk;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if accent_cta_button(
                ui,
                &palette,
                "Add files",
                Some(Icon::Plus),
                Vec2::new(124.0, 36.0),
                18.0,
                13.0,
                true,
            )
            .clicked()
            {
                let folder = match app.detail_content_filter {
                    2 => "resourcepacks",
                    3 => "shaderpacks",
                    4 => "datapacks",
                    _ => "mods",
                };
                app.pick_import_content_files(&inst.id, folder);
            }
        });
    });
    ui.add_space(10.0);

    let want = match app.detail_content_filter {
        1 => Some("mod"),
        2 => Some("resourcepack"),
        3 => Some("shader"),
        4 => Some("datapack"),
        _ => None,
    };
    let entries: Vec<_> = app
        .detail_content
        .iter()
        .filter(|e| want.map(|w| e.kind == w).unwrap_or(true))
        .cloned()
        .collect();

    if entries.is_empty() {
        let (er, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 96.0), Sense::hover());
        paint_liquid_glass(
            ui.painter(),
            er,
            18.0,
            GlassKind::Panel,
            0.0,
            0.0,
            alpha,
            0.28,
            0.74,
        );
        ui.painter().text(
            er.center(),
            Align2::CENTER_CENTER,
            "No files here yet — drop .jar/.zip files or click Add files.",
            regular_font(14.0),
            palette.soft_c32(0.84),
        );
        return;
    }

    for entry in entries {
        let (er, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 56.0), Sense::hover());
        paint_liquid_glass(
            ui.painter(),
            er,
            16.0,
            GlassKind::Panel,
            0.0,
            0.0,
            alpha,
            0.26,
            0.72,
        );
        let title = entry.title.clone().unwrap_or_else(|| entry.name.clone());
        ui.painter().text(
            Pos2::new(er.min.x + 18.0, er.center().y - 11.0),
            Align2::LEFT_TOP,
            title,
            bold_font(14.0),
            if entry.enabled {
                Color32::WHITE
            } else {
                palette.soft_c32(0.48)
            },
        );
        ui.painter().text(
            Pos2::new(er.min.x + 18.0, er.center().y + 8.0),
            Align2::LEFT_TOP,
            format!("{} · {:.1} KB", entry.kind, entry.size as f64 / 1024.0),
            regular_font(11.5),
            palette.soft_c32(0.72),
        );
        let ctl_r = Rect::from_min_size(
            Pos2::new(er.max.x - 108.0, er.center().y - 14.0),
            Vec2::new(92.0, 28.0),
        );
        ui.allocate_ui_at_rect(ctl_r, |ui| {
            ui.horizontal(|ui| {
                let mut en = entry.enabled;
                if glass_switch(ui, Id::new(("toggle", &entry.path)), &mut en, &palette) {
                    app.toggle_content_file(&inst.id, &entry.path, en);
                }
                ui.add_space(6.0);
                if glass_icon_button(
                    ui,
                    Icon::Trash,
                    28.0,
                    14.0,
                    Color32::from_rgb(255, 168, 186),
                    0.30,
                    "Delete",
                )
                .clicked()
                {
                    app.delete_content_file(&inst.id, &entry.path);
                }
            });
        });
        ui.add_space(8.0);
    }
}

fn draw_servers(
    app: &mut BerryApp,
    ui: &mut Ui,
    inst: &crate::core::instance::Instance,
    alpha: f32,
) {
    let palette = app.current_palette;
    ui.horizontal(|ui| {
        glass_text_input(
            ui,
            Id::new("srv_name"),
            &mut app.new_server_name,
            "Server name",
            200.0,
            38.0,
            Some(Icon::Server),
            &palette,
        );
        ui.add_space(8.0);
        glass_text_input(
            ui,
            Id::new("srv_ip"),
            &mut app.new_server_ip,
            "play.example.com",
            240.0,
            38.0,
            Some(Icon::Globe),
            &palette,
        );
        ui.add_space(8.0);
        if accent_cta_button(
            ui,
            &palette,
            "Add server",
            Some(Icon::Plus),
            Vec2::new(132.0, 38.0),
            18.0,
            13.0,
            !app.new_server_ip.trim().is_empty(),
        )
        .clicked()
        {
            let mut list = app.detail_servers.clone();
            list.push(ServerEntry {
                name: if app.new_server_name.trim().is_empty() {
                    app.new_server_ip.trim().into()
                } else {
                    app.new_server_name.trim().into()
                },
                address: app.new_server_ip.trim().into(),
                icon: None,
                hidden: false,
                accept_textures: false,
            });
            app.new_server_name.clear();
            app.new_server_ip.clear();
            app.save_servers(&inst.id, list);
        }
    });
    ui.add_space(12.0);
    if app.detail_servers.is_empty() {
        ui.label(
            egui::RichText::new("No saved multiplayer servers yet.")
                .font(regular_font(14.0))
                .color(palette.soft_c32(0.8)),
        );
        return;
    }
    let servers = app.detail_servers.clone();
    for (idx, srv) in servers.iter().enumerate() {
        let (sr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 60.0), Sense::hover());
        paint_liquid_glass(
            ui.painter(),
            sr,
            16.0,
            GlassKind::Panel,
            0.0,
            0.0,
            alpha,
            0.28,
            0.74,
        );
        ui.painter().text(
            Pos2::new(sr.min.x + 18.0, sr.center().y - 12.0),
            Align2::LEFT_TOP,
            &srv.name,
            bold_font(15.0),
            Color32::WHITE,
        );
        ui.painter().text(
            Pos2::new(sr.min.x + 18.0, sr.center().y + 8.0),
            Align2::LEFT_TOP,
            &srv.address,
            mono_font(12.0),
            palette.soft_c32(0.76),
        );
        let act = Rect::from_min_size(
            Pos2::new(sr.max.x - 160.0, sr.center().y - 16.0),
            Vec2::new(146.0, 32.0),
        );
        ui.allocate_ui_at_rect(act, |ui| {
            ui.horizontal(|ui| {
                if accent_cta_button(
                    ui,
                    &palette,
                    "Join",
                    Some(Icon::Play),
                    Vec2::new(90.0, 32.0),
                    16.0,
                    12.5,
                    true,
                )
                .clicked()
                {
                    app.launch_instance(
                        &inst.id,
                        Some(QuickPlay::Multiplayer {
                            address: srv.address.clone(),
                        }),
                    );
                }
                ui.add_space(6.0);
                if glass_icon_button(
                    ui,
                    Icon::Trash,
                    32.0,
                    16.0,
                    Color32::from_rgb(255, 168, 186),
                    0.30,
                    "Remove",
                )
                .clicked()
                {
                    let mut next = servers.clone();
                    next.remove(idx);
                    app.save_servers(&inst.id, next);
                }
            });
        });
        ui.add_space(8.0);
    }
}

fn draw_worlds(
    app: &mut BerryApp,
    ui: &mut Ui,
    inst: &crate::core::instance::Instance,
    alpha: f32,
) {
    let palette = app.current_palette;
    let Some(ov) = app.detail_worlds.clone() else {
        ui.label(
            egui::RichText::new("Loading worlds…")
                .font(regular_font(14.0))
                .color(palette.soft_c32(0.8)),
        );
        return;
    };
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Worlds")
                .font(bold_font(17.0))
                .color(Color32::WHITE),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if glass_button(
                ui,
                "Open saves",
                Some(Icon::Folder),
                Vec2::new(132.0, 34.0),
                17.0,
                12.5,
                0.30,
                true,
            )
            .clicked()
            {
                app.reveal_path(&ov.saves_path);
            }
        });
    });
    ui.add_space(8.0);
    if ov.worlds.is_empty() {
        ui.label(
            egui::RichText::new("No worlds found yet.")
                .font(regular_font(13.5))
                .color(palette.soft_c32(0.75)),
        );
    } else {
        for w in &ov.worlds {
            let (wr, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 58.0), Sense::hover());
            paint_liquid_glass(
                ui.painter(),
                wr,
                16.0,
                GlassKind::Panel,
                0.0,
                0.0,
                alpha,
                0.28,
                0.74,
            );
            ui.painter().text(
                Pos2::new(wr.min.x + 18.0, wr.center().y - 11.0),
                Align2::LEFT_TOP,
                &w.name,
                bold_font(15.0),
                Color32::WHITE,
            );
            ui.painter().text(
                Pos2::new(wr.min.x + 18.0, wr.center().y + 8.0),
                Align2::LEFT_TOP,
                format!("{:.1} MB", w.size as f64 / (1024.0 * 1024.0)),
                regular_font(12.0),
                palette.soft_c32(0.74),
            );
            let br = Rect::from_min_size(
                Pos2::new(wr.max.x - 134.0, wr.center().y - 16.0),
                Vec2::new(118.0, 32.0),
            );
            ui.allocate_ui_at_rect(br, |ui| {
                if accent_cta_button(
                    ui,
                    &palette,
                    "Backup",
                    Some(Icon::Download),
                    Vec2::new(118.0, 32.0),
                    16.0,
                    12.5,
                    true,
                )
                .clicked()
                {
                    app.create_world_backup(&inst.id, &w.name);
                }
            });
            ui.add_space(8.0);
        }
    }
    if !ov.backups.is_empty() {
        ui.add_space(14.0);
        ui.label(
            egui::RichText::new("Backups")
                .font(bold_font(17.0))
                .color(Color32::WHITE),
        );
        ui.add_space(8.0);
        for b in &ov.backups {
            let (br, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.0), Sense::hover());
            paint_liquid_glass(
                ui.painter(),
                br,
                16.0,
                GlassKind::Panel,
                0.0,
                0.0,
                alpha,
                0.26,
                0.72,
            );
            ui.painter().text(
                Pos2::new(br.min.x + 18.0, br.center().y - 10.0),
                Align2::LEFT_TOP,
                &b.name,
                bold_font(13.5),
                Color32::WHITE,
            );
            ui.painter().text(
                Pos2::new(br.min.x + 18.0, br.center().y + 8.0),
                Align2::LEFT_TOP,
                format!("{:.1} MB", b.size as f64 / (1024.0 * 1024.0)),
                regular_font(11.5),
                palette.soft_c32(0.72),
            );
            let act = Rect::from_min_size(
                Pos2::new(br.max.x - 148.0, br.center().y - 15.0),
                Vec2::new(134.0, 30.0),
            );
            ui.allocate_ui_at_rect(act, |ui| {
                ui.horizontal(|ui| {
                    if glass_button(
                        ui,
                        "Restore",
                        None,
                        Vec2::new(90.0, 30.0),
                        15.0,
                        12.0,
                        0.30,
                        true,
                    )
                    .clicked()
                    {
                        app.restore_world_backup(&inst.id, &b.name);
                    }
                    ui.add_space(6.0);
                    if glass_icon_button(
                        ui,
                        Icon::Trash,
                        30.0,
                        15.0,
                        Color32::from_rgb(255, 168, 186),
                        0.30,
                        "Delete",
                    )
                    .clicked()
                    {
                        app.delete_world_backup(&inst.id, &b.name);
                    }
                });
            });
            ui.add_space(8.0);
        }
    }
}

fn draw_screenshots(
    app: &mut BerryApp,
    ui: &mut Ui,
    inst: &crate::core::instance::Instance,
    alpha: f32,
) {
    let palette = app.current_palette;
    let Some(sf) = app.detail_screenshots.clone() else {
        ui.label(
            egui::RichText::new("Loading screenshots…")
                .font(regular_font(14.0))
                .color(palette.soft_c32(0.8)),
        );
        return;
    };
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(format!("{} screenshots", sf.screenshots.len()))
                .font(bold_font(16.0))
                .color(Color32::WHITE),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if glass_button(
                ui,
                "Open folder",
                Some(Icon::Folder),
                Vec2::new(130.0, 34.0),
                17.0,
                12.5,
                0.30,
                true,
            )
            .clicked()
            {
                app.reveal_path(&sf.path);
            }
        });
    });
    ui.add_space(10.0);
    if sf.screenshots.is_empty() {
        ui.label(
            egui::RichText::new("Press F2 in game to take a screenshot.")
                .font(regular_font(13.5))
                .color(palette.soft_c32(0.75)),
        );
        return;
    }
    let gap = 12.0;
    let cw = ((ui.available_width() - gap * 2.0) / 3.0).max(160.0);
    for chunk in sf.screenshots.chunks(3) {
        ui.horizontal(|ui| {
            for (i, sc) in chunk.iter().enumerate() {
                let (cr, _) = ui.allocate_exact_size(Vec2::new(cw, 150.0), Sense::hover());
                paint_liquid_glass(
                    ui.painter(),
                    cr,
                    16.0,
                    GlassKind::Panel,
                    0.0,
                    0.0,
                    alpha,
                    0.28,
                    0.72,
                );
                let img_r = cr.shrink(6.0);
                if let Some(tex) = app.art.get_or_load(
                    &format!("shot:{}", sc.path),
                    &sc.path,
                    &app.state.http,
                    app.rt.handle(),
                    &app.tx,
                    false,
                ) {
                    ui.painter().image(
                        tex.id(),
                        img_r,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                let del_r = Rect::from_min_size(
                    Pos2::new(cr.max.x - 36.0, cr.min.y + 10.0),
                    Vec2::splat(26.0),
                );
                ui.allocate_ui_at_rect(del_r, |ui| {
                    if glass_icon_button(
                        ui,
                        Icon::Trash,
                        26.0,
                        13.0,
                        Color32::from_rgb(255, 168, 186),
                        0.55,
                        "Delete",
                    )
                    .clicked()
                    {
                        app.delete_screenshot(&inst.id, &sc.name);
                    }
                });
                if i + 1 < chunk.len() {
                    ui.add_space(gap);
                }
            }
        });
        ui.add_space(gap);
    }
}

fn draw_console(
    app: &mut BerryApp,
    ui: &mut Ui,
    inst: &crate::core::instance::Instance,
    alpha: f32,
) {
    let palette = app.current_palette;
    ui.horizontal(|ui| {
        if glass_button(
            ui,
            "Refresh log",
            Some(Icon::Refresh),
            Vec2::new(134.0, 34.0),
            17.0,
            12.5,
            0.30,
            true,
        )
        .clicked()
        {
            app.load_logs(&inst.id);
        }
        ui.add_space(8.0);
        if glass_button(
            ui,
            "Clear live buffer",
            Some(Icon::Trash),
            Vec2::new(146.0, 34.0),
            17.0,
            12.5,
            0.30,
            true,
        )
        .clicked()
        {
            app.console_lines.remove(&inst.id);
        }
    });
    ui.add_space(10.0);
    let (cr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 340.0), Sense::hover());
    paint_liquid_glass(
        ui.painter(),
        cr,
        18.0,
        GlassKind::SubtleInput,
        0.0,
        0.0,
        alpha,
        0.56,
        0.85,
    );
    ui.allocate_ui_at_rect(cr.shrink(14.0), |ui| {
        ScrollArea::vertical()
            .id_salt("console_scroll")
            .stick_to_bottom(true)
            .show(ui, |ui| {
                let lines = app.console_lines.get(&inst.id);
                if let Some(lines) = lines {
                    if lines.is_empty() {
                        ui.label(
                            egui::RichText::new("No console output yet.")
                                .font(mono_font(12.0))
                                .color(palette.soft_c32(0.7)),
                        );
                    } else {
                        for (is_err, line) in lines {
                            let col = if *is_err || line.contains("ERROR") {
                                Color32::from_rgb(255, 165, 178)
                            } else if line.contains("WARN") {
                                Color32::from_rgb(255, 224, 150)
                            } else {
                                palette.soft_c32(0.88)
                            };
                            ui.label(egui::RichText::new(line).font(mono_font(11.5)).color(col));
                        }
                    }
                } else {
                    ui.label(
                        egui::RichText::new("Launch this instance or click Refresh log.")
                            .font(mono_font(12.0))
                            .color(palette.soft_c32(0.7)),
                    );
                }
            });
    });
}

fn draw_settings(app: &mut BerryApp, ui: &mut Ui, alpha: f32) {
    let palette = app.current_palette;
    let Some(mut draft) = app.detail_draft.clone() else {
        return;
    };

    let (cr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 390.0), Sense::hover());
    paint_liquid_glass(
        ui.painter(),
        cr,
        20.0,
        GlassKind::Panel,
        0.0,
        0.0,
        alpha,
        0.30,
        0.78,
    );
    ui.allocate_ui_at_rect(cr.shrink(22.0), |ui| {
        ui.label(
            egui::RichText::new("Name")
                .font(bold_font(13.0))
                .color(palette.soft_c32(0.9)),
        );
        ui.add_space(4.0);
        glass_text_input(
            ui,
            Id::new("inst_edit_name"),
            &mut draft.name,
            "Instance name",
            360.0,
            40.0,
            None,
            &palette,
        );
        ui.add_space(12.0);

        ui.label(
            egui::RichText::new("Icon block")
                .font(bold_font(13.0))
                .color(palette.soft_c32(0.9)),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            for (i, tok) in BLOCK_TOKENS.iter().enumerate() {
                let selected = draft.icon.as_deref() == Some(*tok);
                let (br, resp) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::click());
                if selected {
                    paint_liquid_glass(
                        ui.painter(),
                        br,
                        12.0,
                        GlassKind::Pill,
                        0.0,
                        1.0,
                        1.0,
                        0.0,
                        0.5,
                    );
                } else {
                    paint_liquid_glass(
                        ui.painter(),
                        br,
                        12.0,
                        GlassKind::Panel,
                        0.0,
                        0.0,
                        1.0,
                        0.25,
                        0.7,
                    );
                }
                ui.painter().image(
                    app.art.block_texture(i).id(),
                    br.shrink(5.0),
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                if resp.on_hover_text(BLOCK_NAMES[i]).clicked() {
                    draft.icon = Some((*tok).into());
                }
                ui.add_space(6.0);
            }
            if glass_button(
                ui,
                "Custom image…",
                None,
                Vec2::new(136.0, 40.0),
                16.0,
                12.5,
                0.30,
                true,
            )
            .clicked()
            {
                app.pick_instance_icon(Some(draft.id.clone()));
            }
        });
        ui.add_space(14.0);

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("Min memory (MB)")
                        .font(bold_font(12.5))
                        .color(palette.soft_c32(0.88)),
                );
                ui.add_space(4.0);
                let mut s = draft.settings.memory_min.to_string();
                glass_text_input(
                    ui,
                    Id::new("inst_mem_min"),
                    &mut s,
                    "1024",
                    150.0,
                    38.0,
                    None,
                    &palette,
                );
                if let Ok(v) = s.trim().parse::<u32>() {
                    draft.settings.memory_min = v;
                }
            });
            ui.add_space(16.0);
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("Max memory (MB)")
                        .font(bold_font(12.5))
                        .color(palette.soft_c32(0.88)),
                );
                ui.add_space(4.0);
                let mut s = draft.settings.memory_max.to_string();
                glass_text_input(
                    ui,
                    Id::new("inst_mem_max"),
                    &mut s,
                    "4096",
                    150.0,
                    38.0,
                    None,
                    &palette,
                );
                if let Ok(v) = s.trim().parse::<u32>() {
                    draft.settings.memory_max = v;
                }
            });
            ui.add_space(20.0);
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("Loader")
                        .font(bold_font(12.5))
                        .color(palette.soft_c32(0.88)),
                );
                ui.add_space(8.0);
                glass_chip(
                    ui,
                    draft.loader.as_str(),
                    palette.primary_c32().gamma_multiply(0.28),
                    Color32::WHITE,
                );
                let _ = LoaderKind::Vanilla;
            });
        });

        ui.add_space(14.0);
        ui.label(
            egui::RichText::new("Custom Java path (optional)")
                .font(bold_font(12.5))
                .color(palette.soft_c32(0.88)),
        );
        ui.add_space(4.0);
        let mut jp = draft.settings.java_path.clone().unwrap_or_default();
        glass_text_input(
            ui,
            Id::new("inst_java_path"),
            &mut jp,
            "Auto-detect",
            420.0,
            38.0,
            None,
            &palette,
        );
        draft.settings.java_path = if jp.trim().is_empty() { None } else { Some(jp) };

        ui.add_space(20.0);
        if accent_cta_button(
            ui,
            &palette,
            "Save instance settings",
            Some(Icon::Check),
            Vec2::new(220.0, 44.0),
            18.0,
            14.0,
            true,
        )
        .clicked()
        {
            app.save_instance_update(draft.clone());
        }
    });
    app.detail_draft = Some(draft);
}
