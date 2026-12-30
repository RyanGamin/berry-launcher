//! All Berry Liquid Glass popups, modals, and floating overlays.
//!
//! Every dialog uses `widgets::glass_modal` — a single exact SDF rounded glass
//! contour with zero double-rounding, zero phantom scrollbars, and zero focus rings.

use egui::{
    Align, Align2, Color32, CursorIcon, Id, Layout, Pos2, Rect, ScrollArea, Sense, Stroke, Ui, Vec2,
};

use crate::appearance::{AccentTheme, GroveSky, LiquidGlassProfile};
use crate::core::auth::AccountKind;
use crate::core::scan::Severity;
use crate::core::skin::SkinVariant;
use crate::gpu::{paint_liquid_glass, GlassKind};
use crate::ui::app::{BerryApp, Page};
use crate::ui::art::{block_index_for_token, BLOCK_NAMES, BLOCK_TOKENS};
use crate::ui::icons::{self, Icon};
use crate::ui::widgets::{
    accent_cta_button, bold_font, glass_button, glass_chip, glass_modal, glass_segmented_control,
    glass_slider, glass_switch, glass_text_input, hover_anim, modal_header, mono_font,
    regular_font,
};

pub fn draw_all(app: &mut BerryApp, ctx: &egui::Context) {
    draw_account_menu(app, ctx);
    draw_settings_modal(app, ctx);
    draw_sign_in_modal(app, ctx);
    draw_skin_modal(app, ctx);
    draw_new_instance_modal(app, ctx);
    draw_import_modal(app, ctx);
    draw_install_modal(app, ctx);
    draw_scan_modal(app, ctx);
    draw_quick_menu_modal(app, ctx);
    draw_confirm_delete_modal(app, ctx);
    draw_progress_pill(app, ctx);
    draw_toasts(app, ctx);
}

fn draw_account_menu(app: &mut BerryApp, ctx: &egui::Context) {
    if !app.account_menu_open {
        return;
    }
    let palette = app.current_palette;
    let screen = ctx.screen_rect();
    let menu_rect = Rect::from_min_size(
        Pos2::new(screen.max.x - 284.0, 82.0),
        Vec2::new(248.0, (148.0 + app.accounts.len() as f32 * 44.0).min(380.0)),
    );
    let mut close = false;
    egui::Area::new(Id::new("berry_acct_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::ZERO)
        .show(ctx, |ui| {
            let hit = ui.interact(screen, Id::new("acct_menu_bg"), Sense::click());
            if hit.clicked() {
                if let Some(p) = hit.interact_pointer_pos() {
                    if !menu_rect.contains(p) {
                        close = true;
                    }
                }
            }
            paint_liquid_glass(
                ui.painter(),
                menu_rect,
                20.0,
                GlassKind::Dialog,
                0.0,
                0.0,
                1.0,
                0.48,
                0.84,
            );
            ui.allocate_ui_at_rect(menu_rect.shrink(14.0), |ui| {
                ui.label(
                    egui::RichText::new("ACCOUNTS")
                        .font(bold_font(11.0))
                        .color(palette.kicker_c32()),
                );
                ui.add_space(6.0);
                let accounts = app.accounts.clone();
                for acct in accounts {
                    let (rr, resp) = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::click());
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        ui.painter().rect_filled(
                            rr,
                            10.0,
                            Color32::from_rgba_unmultiplied(255, 255, 255, 26),
                        );
                    }
                    ui.painter().text(
                        Pos2::new(rr.min.x + 10.0, rr.center().y - 8.0),
                        Align2::LEFT_TOP,
                        &acct.username,
                        bold_font(13.5),
                        Color32::WHITE,
                    );
                    let tag = if acct.kind == AccountKind::Offline {
                        "Offline"
                    } else {
                        "Microsoft"
                    };
                    ui.painter().text(
                        Pos2::new(rr.min.x + 10.0, rr.center().y + 6.0),
                        Align2::LEFT_TOP,
                        tag,
                        regular_font(10.5),
                        palette.soft_c32(0.7),
                    );
                    if acct.active {
                        icons::draw(
                            ui.painter(),
                            Rect::from_center_size(
                                Pos2::new(rr.max.x - 16.0, rr.center().y),
                                Vec2::splat(14.0),
                            ),
                            Icon::Check,
                            palette.primary_c32(),
                            2.4,
                        );
                    }
                    if resp.clicked() {
                        app.set_active_account(&acct.uuid);
                        close = true;
                    }
                    ui.add_space(4.0);
                }
                ui.add_space(6.0);
                ui.painter().hline(
                    menu_rect.min.x + 14.0..=menu_rect.max.x - 14.0,
                    ui.cursor().min.y,
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 32)),
                );
                ui.add_space(8.0);
                if glass_button(
                    ui,
                    "Add account",
                    Some(Icon::Plus),
                    Vec2::new(ui.available_width(), 34.0),
                    12.0,
                    13.0,
                    0.25,
                    true,
                )
                .clicked()
                {
                    app.sign_in_open = true;
                    app.login_error = None;
                    close = true;
                }
                ui.add_space(6.0);
                if glass_button(
                    ui,
                    "Skin manager",
                    Some(Icon::User),
                    Vec2::new(ui.available_width(), 34.0),
                    12.0,
                    13.0,
                    0.25,
                    true,
                )
                .clicked()
                {
                    app.open_skin_dialog();
                    close = true;
                }
                if let Some(active) = app.active_account().cloned() {
                    ui.add_space(6.0);
                    if glass_button(
                        ui,
                        "Sign out",
                        Some(Icon::Trash),
                        Vec2::new(ui.available_width(), 34.0),
                        12.0,
                        13.0,
                        0.25,
                        true,
                    )
                    .clicked()
                    {
                        app.logout_account(&active.uuid);
                        close = true;
                    }
                }
            });
        });
    if close {
        app.account_menu_open = false;
    }
}

fn draw_settings_modal(app: &mut BerryApp, ctx: &egui::Context) {
    if !app.settings_open {
        return;
    }
    let palette = app.current_palette;
    let (_, close) = glass_modal(
        ctx,
        Id::new("berry_settings_modal"),
        &palette,
        Vec2::new(820.0, 610.0),
        0.30,
        |ui, inner, close| {
            if modal_header(
                ui,
                &palette,
                "Settings",
                Some("Configure Berry’s liquid glass, themes, parallax, and runtime."),
            ) {
                *close = true;
            }
            ui.add_space(16.0);

            let nav_w = 186.0;
            let body_h = (inner.max.y - ui.cursor().min.y - 60.0).max(200.0);
            ui.horizontal_top(|ui| {
                // Left category rail
                ui.allocate_ui_with_layout(
                    Vec2::new(nav_w, body_h),
                    Layout::top_down(Align::Min),
                    |ui| {
                        let cats = [
                            ("Appearance", Icon::Palette),
                            ("General", Icon::Sliders),
                            ("Java", Icon::Cpu),
                            ("Memory & JVM", Icon::Monitor),
                            ("Storage", Icon::Folder),
                            ("Updates", Icon::Refresh),
                            ("About", Icon::Info),
                        ];
                        for (i, (label, ic)) in cats.iter().enumerate() {
                            let active = app.settings_tab == i;
                            let (cr, resp) =
                                ui.allocate_exact_size(Vec2::new(nav_w, 42.0), Sense::click());
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            let hov = hover_anim(ui.ctx(), resp.id, resp.hovered());
                            if active {
                                paint_liquid_glass(
                                    ui.painter(),
                                    cr,
                                    14.0,
                                    GlassKind::Pill,
                                    0.0,
                                    1.0,
                                    1.0,
                                    0.0,
                                    0.45,
                                );
                            } else if hov > 0.01 {
                                ui.painter().rect_filled(
                                    cr,
                                    14.0,
                                    Color32::from_rgba_unmultiplied(
                                        255,
                                        255,
                                        255,
                                        (hov * 28.0) as u8,
                                    ),
                                );
                            }
                            let fg = if active {
                                palette.text_on_accent()
                            } else {
                                Color32::from_rgb(255, 245, 251)
                            };
                            icons::draw(
                                ui.painter(),
                                Rect::from_center_size(
                                    Pos2::new(cr.min.x + 20.0, cr.center().y),
                                    Vec2::splat(16.0),
                                ),
                                *ic,
                                fg,
                                2.0,
                            );
                            ui.painter().text(
                                Pos2::new(cr.min.x + 38.0, cr.center().y),
                                Align2::LEFT_CENTER,
                                *label,
                                bold_font(13.5),
                                fg,
                            );
                            if resp.clicked() {
                                app.settings_tab = i;
                            }
                            ui.add_space(5.0);
                        }
                    },
                );

                ui.add_space(18.0);

                // Right scrollable content pane (no phantom scrollbar!)
                let pane_w = (inner.width() - nav_w - 22.0).max(260.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(pane_w, body_h),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ScrollArea::vertical()
                            .id_salt(("settings_pane", app.settings_tab))
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.set_max_width(pane_w - 10.0);
                                match app.settings_tab {
                                    0 => draw_settings_appearance(app, ui),
                                    1 => draw_settings_general(app, ui),
                                    2 => draw_settings_java(app, ui),
                                    3 => draw_settings_memory(app, ui),
                                    4 => draw_settings_storage(app, ui),
                                    5 => draw_settings_updates(app, ui),
                                    _ => draw_settings_about(app, ui),
                                }
                            });
                    },
                );
            });

            ui.add_space(12.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if accent_cta_button(
                    ui,
                    &palette,
                    "Save launcher settings",
                    Some(Icon::Check),
                    Vec2::new(206.0, 42.0),
                    18.0,
                    13.5,
                    true,
                )
                .clicked()
                {
                    app.save_settings();
                }
                ui.add_space(12.0);
                ui.label(
                    egui::RichText::new("Appearance changes are saved automatically.")
                        .font(regular_font(12.0))
                        .color(palette.soft_c32(0.72)),
                );
            });
        },
    );
    if close {
        app.settings_open = false;
    }
}

fn draw_settings_appearance(app: &mut BerryApp, ui: &mut Ui) {
    let palette = app.current_palette;
    let mut changed = false;

    ui.label(
        egui::RichText::new("Accent theme & matching grove")
            .font(bold_font(15.5))
            .color(Color32::WHITE),
    );
    ui.add_space(2.0);
    ui.label(
        egui::RichText::new("Sets the accent color, petals, and Cherry Grove blossom landscape.")
            .font(regular_font(12.0))
            .color(palette.soft_c32(0.76)),
    );
    ui.add_space(10.0);

    ui.horizontal_wrapped(|ui| {
        for preset in AccentTheme::PRESETS {
            let active = app.appearance.accent == preset;
            let sw = preset.swatch();
            let g = ui.painter().layout_no_wrap(
                preset.label().to_string(),
                bold_font(13.0),
                Color32::WHITE,
            );
            let w = g.size().x + 42.0;
            let (sr, resp) = ui.allocate_exact_size(Vec2::new(w, 38.0), Sense::click());
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let bg = if active {
                palette.primary_c32().gamma_multiply(0.30)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 22)
            };
            ui.painter().rect_filled(sr, 19.0, bg);
            if active {
                ui.painter().rect_stroke(
                    sr,
                    19.0,
                    Stroke::new(1.5_f32, palette.primary_c32()),
                    egui::StrokeKind::Inside,
                );
            }
            ui.painter()
                .circle_filled(Pos2::new(sr.min.x + 18.0, sr.center().y), 8.0, sw);
            ui.painter().galley(
                Pos2::new(sr.min.x + 32.0, sr.center().y - g.size().y * 0.5),
                g,
                Color32::WHITE,
            );
            if resp.clicked() {
                app.set_accent(preset);
                changed = true;
            }
            ui.add_space(6.0);
        }
    });

    ui.add_space(10.0);
    // Custom RGB picker with live GPU hue-shifting of the Cherry Grove!
    let custom_active = matches!(app.appearance.accent, AccentTheme::Custom(_));
    let mut rgb = app.appearance.custom_rgb;
    ui.horizontal(|ui| {
        let mut color = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
        if ui.color_edit_button_srgba(&mut color).changed() {
            rgb = [color.r(), color.g(), color.b()];
            app.appearance.custom_rgb = rgb;
            app.set_accent(AccentTheme::Custom(rgb));
            changed = true;
        }
        let hex = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
        if glass_button(
            ui,
            &format!("Use custom color  {hex}"),
            Some(Icon::Sparkles),
            Vec2::new(228.0, 34.0),
            17.0,
            12.5,
            if custom_active { 0.45 } else { 0.25 },
            true,
        )
        .clicked()
        {
            app.set_accent(AccentTheme::Custom(rgb));
            changed = true;
        }
    });

    ui.add_space(18.0);
    ui.label(
        egui::RichText::new("Sky")
            .font(bold_font(15.5))
            .color(Color32::WHITE),
    );
    ui.add_space(6.0);
    let sky_options = GroveSky::ALL.map(|sky| (sky.label(), None));
    if let Some(index) = glass_segmented_control(
        ui,
        Id::new("grove_sky"),
        &palette,
        &sky_options,
        app.appearance.grove_sky as usize,
        38.0,
        13.0,
        15.0,
        None,
        0.26,
    ) {
        app.appearance.grove_sky = GroveSky::ALL[index];
        changed = true;
    }

    ui.add_space(18.0);
    ui.label(
        egui::RichText::new("Liquid Glass profile")
            .font(bold_font(15.5))
            .color(Color32::WHITE),
    );
    ui.add_space(6.0);
    let profiles = LiquidGlassProfile::ALL;
    let items = profiles.map(|profile| (profile.label(), None));
    let selected = profiles
        .iter()
        .position(|profile| *profile == app.appearance.glass_profile)
        .unwrap_or_default();
    if let Some(index) = glass_segmented_control(
        ui,
        Id::new("liquid_glass_profiles"),
        &palette,
        &items,
        selected,
        38.0,
        12.5,
        12.0,
        None,
        0.26,
    ) {
        app.appearance.glass_profile = profiles[index];
        changed = true;
    }

    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Tint glass to accent color")
                .font(bold_font(13.5))
                .color(Color32::WHITE),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            changed |= glass_switch(
                ui,
                Id::new("sw_glass_tint"),
                &mut app.appearance.tint_glass,
                &palette,
            );
        });
    });

    ui.add_space(8.0);
    egui::CollapsingHeader::new(
        egui::RichText::new("Advanced liquid glass settings")
            .font(bold_font(13.5))
            .color(Color32::WHITE),
    )
    .id_salt("advanced_liquid_glass")
    .default_open(false)
    .show(ui, |ui| {
        ui.add_space(6.0);
        // Tint slider
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Accent tint")
                    .font(bold_font(13.0))
                    .color(Color32::WHITE),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{:.0}%", app.appearance.tint))
                        .font(mono_font(12.0))
                        .color(palette.kicker_c32()),
                );
            });
        });
        if glass_slider(
            ui,
            Id::new("sl_tint"),
            &mut app.appearance.tint,
            0.0..=65.0,
            &palette,
        ) {
            changed = true;
        }
        ui.add_space(10.0);

        // Keep the stored range for existing appearance profiles.
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Optical diffusion")
                    .font(bold_font(13.0))
                    .color(Color32::WHITE),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let percent = (app.appearance.blur - 3.0) * (100.0 / 39.0);
                ui.label(
                    egui::RichText::new(format!("{percent:.0}%"))
                        .font(mono_font(12.0))
                        .color(palette.kicker_c32()),
                );
            });
        });
        if glass_slider(
            ui,
            Id::new("sl_blur"),
            &mut app.appearance.blur,
            3.0..=42.0,
            &palette,
        ) {
            changed = true;
        }
        ui.add_space(10.0);

        // Refraction slider
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Edge refraction")
                    .font(bold_font(13.0))
                    .color(Color32::WHITE),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{:.0}%", app.appearance.refraction))
                        .font(mono_font(12.0))
                        .color(palette.kicker_c32()),
                );
            });
        });
        if glass_slider(
            ui,
            Id::new("sl_ref"),
            &mut app.appearance.refraction,
            0.0..=150.0,
            &palette,
        ) {
            changed = true;
        }
    });

    ui.add_space(16.0);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new("Falling petals")
                    .font(bold_font(13.5))
                    .color(Color32::WHITE),
            );
            ui.label(
                egui::RichText::new("Drift GPU blossom petals behind & around glass.")
                    .font(regular_font(11.5))
                    .color(palette.soft_c32(0.72)),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if glass_switch(
                ui,
                Id::new("sw_petals"),
                &mut app.appearance.petals,
                &palette,
            ) {
                changed = true;
            }
        });
    });

    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new("3D parallax effect")
                    .font(bold_font(13.5))
                    .color(Color32::WHITE),
            );
            ui.label(
                egui::RichText::new("Depth-layered perspective tilt reacting to cursor & tabs.")
                    .font(regular_font(11.5))
                    .color(palette.soft_c32(0.72)),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if glass_switch(
                ui,
                Id::new("sw_parallax"),
                &mut app.appearance.parallax_3d,
                &palette,
            ) {
                changed = true;
            }
        });
    });
    if app.appearance.parallax_3d {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Parallax depth")
                    .font(bold_font(12.5))
                    .color(palette.soft_c32(0.9)),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{:.0}%", app.appearance.parallax_strength))
                        .font(mono_font(12.0))
                        .color(palette.kicker_c32()),
                );
            });
        });
        if glass_slider(
            ui,
            Id::new("sl_par"),
            &mut app.appearance.parallax_strength,
            0.0..=150.0,
            &palette,
        ) {
            changed = true;
        }
    }

    ui.add_space(14.0);
    if glass_button(
        ui,
        "Reset style",
        Some(Icon::RotateCcw),
        Vec2::new(138.0, 34.0),
        17.0,
        12.5,
        0.30,
        true,
    )
    .clicked()
    {
        app.appearance.reset_style();
        changed = true;
    }

    if changed {
        app.appearance.clamp();
        app.appearance.save(&app.state.paths);
        ui.ctx().request_repaint();
    }
}

fn draw_settings_general(app: &mut BerryApp, ui: &mut Ui) {
    let palette = app.current_palette;
    let Some(mut d) = app.settings_draft.clone() else {
        return;
    };
    for (lbl, desc, val) in [
        (
            "Show snapshots & betas",
            "Include unreleased versions in pickers.",
            &mut d.show_snapshots,
        ),
        (
            "Close launcher on game start",
            "Quit Berry once Minecraft launches.",
            &mut d.close_on_launch,
        ),
        (
            "Keep launcher open",
            "Stay open to watch live console output.",
            &mut d.keep_launcher_open,
        ),
    ] {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(lbl)
                        .font(bold_font(13.5))
                        .color(Color32::WHITE),
                );
                ui.label(
                    egui::RichText::new(desc)
                        .font(regular_font(11.5))
                        .color(palette.soft_c32(0.72)),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                glass_switch(ui, Id::new(("gen", lbl)), val, &palette);
            });
        });
        ui.add_space(14.0);
    }
    ui.label(
        egui::RichText::new("Concurrent downloads")
            .font(bold_font(13.5))
            .color(Color32::WHITE),
    );
    ui.add_space(4.0);
    let mut cd = d.concurrent_downloads.to_string();
    glass_text_input(
        ui,
        Id::new("set_conc"),
        &mut cd,
        "8",
        120.0,
        38.0,
        None,
        &palette,
    );
    if let Ok(v) = cd.trim().parse::<usize>() {
        d.concurrent_downloads = v.clamp(1, 32);
    }
    app.settings_draft = Some(d);
}

fn draw_settings_java(app: &mut BerryApp, ui: &mut Ui) {
    let palette = app.current_palette;
    if let Some(mut d) = app.settings_draft.clone() {
        ui.label(
            egui::RichText::new("Default Java executable")
                .font(bold_font(13.5))
                .color(Color32::WHITE),
        );
        ui.add_space(4.0);
        let mut jp = d.java_path.clone().unwrap_or_default();
        ui.horizontal(|ui| {
            glass_text_input(
                ui,
                Id::new("set_java_path"),
                &mut jp,
                "Auto-detect per version",
                330.0,
                38.0,
                None,
                &palette,
            );
            ui.add_space(8.0);
            if glass_button(
                ui,
                "Browse…",
                None,
                Vec2::new(98.0, 38.0),
                14.0,
                12.5,
                0.30,
                true,
            )
            .clicked()
            {
                app.pick_java_exe();
            }
        });
        d.java_path = if jp.trim().is_empty() { None } else { Some(jp) };
        app.settings_draft = Some(d);
    }

    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Install Mojang runtime")
                .font(bold_font(13.5))
                .color(Color32::WHITE),
        );
        ui.add_space(10.0);
        for major in [8u32, 16, 17, 21, 25] {
            if glass_button(
                ui,
                &format!("Java {major}"),
                None,
                Vec2::new(74.0, 32.0),
                14.0,
                12.0,
                0.30,
                !app.java_installing,
            )
            .clicked()
            {
                app.install_java(major);
            }
            ui.add_space(4.0);
        }
    });

    ui.add_space(16.0);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(format!("Detected runtimes ({})", app.java_runtimes.len()))
                .font(bold_font(13.5))
                .color(Color32::WHITE),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if glass_button(
                ui,
                "Refresh",
                Some(Icon::Refresh),
                Vec2::new(100.0, 30.0),
                15.0,
                12.0,
                0.30,
                true,
            )
            .clicked()
            {
                app.refresh_java();
            }
        });
    });
    ui.add_space(6.0);
    for rt in &app.java_runtimes {
        let (rr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 48.0), Sense::hover());
        paint_liquid_glass(
            ui.painter(),
            rr,
            12.0,
            GlassKind::SubtleInput,
            0.0,
            0.0,
            1.0,
            0.36,
            0.78,
        );
        ui.painter().text(
            Pos2::new(rr.min.x + 14.0, rr.center().y - 10.0),
            Align2::LEFT_TOP,
            format!("Java {} · {}", rt.major, rt.version),
            bold_font(13.0),
            Color32::WHITE,
        );
        ui.painter().text(
            Pos2::new(rr.min.x + 14.0, rr.center().y + 6.0),
            Align2::LEFT_TOP,
            &rt.path,
            mono_font(10.5),
            palette.soft_c32(0.72),
        );
        ui.add_space(6.0);
    }
}

fn draw_settings_memory(app: &mut BerryApp, ui: &mut Ui) {
    let palette = app.current_palette;
    let Some(mut d) = app.settings_draft.clone() else {
        return;
    };
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new("Default minimum (MB)")
                    .font(bold_font(13.0))
                    .color(Color32::WHITE),
            );
            ui.add_space(4.0);
            let mut s = d.default_memory_min.to_string();
            glass_text_input(
                ui,
                Id::new("set_mem_min"),
                &mut s,
                "1024",
                180.0,
                38.0,
                None,
                &palette,
            );
            if let Ok(v) = s.trim().parse::<u32>() {
                d.default_memory_min = v;
            }
        });
        ui.add_space(20.0);
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new("Default maximum (MB)")
                    .font(bold_font(13.0))
                    .color(Color32::WHITE),
            );
            ui.add_space(4.0);
            let mut s = d.default_memory_max.to_string();
            glass_text_input(
                ui,
                Id::new("set_mem_max"),
                &mut s,
                "4096",
                180.0,
                38.0,
                None,
                &palette,
            );
            if let Ok(v) = s.trim().parse::<u32>() {
                d.default_memory_max = v;
            }
        });
    });
    ui.add_space(16.0);
    ui.label(
        egui::RichText::new("Default JVM arguments (space-separated)")
            .font(bold_font(13.0))
            .color(Color32::WHITE),
    );
    ui.add_space(4.0);
    let mut args = d.default_jvm_args.join(" ");
    glass_text_input(
        ui,
        Id::new("set_jvm_args"),
        &mut args,
        "-Dfile.encoding=UTF-8",
        460.0,
        38.0,
        None,
        &palette,
    );
    d.default_jvm_args = args.split_whitespace().map(|s| s.to_string()).collect();
    app.settings_draft = Some(d);
}

fn draw_settings_storage(app: &mut BerryApp, ui: &mut Ui) {
    let palette = app.current_palette;
    ui.label(egui::RichText::new("Berry shares ~/.local/share/.aether so all existing Aether instances & accounts work seamlessly.").font(regular_font(12.5)).color(palette.soft_c32(0.8)));
    ui.add_space(12.0);
    let Some(info) = app.app_info.clone() else {
        return;
    };
    for (label, path) in [
        ("Data directory", info.data_dir),
        ("Instances", info.instances_dir),
        ("Java runtimes", info.java_dir),
        ("Cache", info.cache_dir),
    ] {
        let (rr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.0), Sense::hover());
        paint_liquid_glass(
            ui.painter(),
            rr,
            14.0,
            GlassKind::SubtleInput,
            0.0,
            0.0,
            1.0,
            0.36,
            0.78,
        );
        ui.painter().text(
            Pos2::new(rr.min.x + 14.0, rr.center().y - 10.0),
            Align2::LEFT_TOP,
            label,
            bold_font(13.5),
            Color32::WHITE,
        );
        ui.painter().text(
            Pos2::new(rr.min.x + 14.0, rr.center().y + 7.0),
            Align2::LEFT_TOP,
            &path,
            mono_font(11.0),
            palette.soft_c32(0.74),
        );
        let br = Rect::from_min_size(
            Pos2::new(rr.max.x - 100.0, rr.center().y - 15.0),
            Vec2::new(86.0, 30.0),
        );
        ui.allocate_ui_at_rect(br, |ui| {
            if glass_button(
                ui,
                "Open",
                Some(Icon::Folder),
                Vec2::new(86.0, 30.0),
                15.0,
                12.0,
                0.30,
                true,
            )
            .clicked()
            {
                app.reveal_path(&path);
            }
        });
        ui.add_space(8.0);
    }
}

fn draw_settings_updates(app: &mut BerryApp, ui: &mut Ui) {
    let palette = app.current_palette;
    ui.label(
        egui::RichText::new(format!(
            "Berry v{} · 100% Pure Rust Edition",
            env!("CARGO_PKG_VERSION")
        ))
        .font(bold_font(17.0))
        .color(Color32::WHITE),
    );
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new("Zero web components — native GPU-accelerated liquid glass powered by wgpu WGSL shaders and Aether's open-source Rust core. Automatic upstream self-updates are intentionally disabled so upstream Aether releases never overwrite Berry.")
            .font(regular_font(13.5))
            .color(palette.soft_c32(0.84)),
    );
    ui.add_space(12.0);
    if glass_button(
        ui,
        "Open Aether upstream",
        Some(Icon::ExternalLink),
        Vec2::new(210.0, 36.0),
        18.0,
        13.0,
        0.30,
        true,
    )
    .clicked()
    {
        app.open_url("https://github.com/EyeSaberYT/Aether");
    }
}

fn draw_settings_about(app: &mut BerryApp, ui: &mut Ui) {
    let palette = app.current_palette;
    ui.horizontal(|ui| {
        let lr = Rect::from_min_size(ui.cursor().min, Vec2::splat(64.0));
        ui.allocate_exact_size(Vec2::splat(64.0), Sense::hover());
        ui.painter().image(
            app.art.logo.id(),
            lr,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        ui.add_space(14.0);
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new("Berry")
                    .font(bold_font(26.0))
                    .color(Color32::WHITE),
            );
            ui.label(
                egui::RichText::new("Refractive Liquid Glass Cherry Grove Minecraft Launcher")
                    .font(regular_font(13.0))
                    .color(palette.soft_c32(0.8)),
            );
        });
    });
    ui.add_space(16.0);
    ui.label(
        egui::RichText::new(format!(
            "Version: {}   •   Platform: {} ({})   •   Renderer: Native wgpu Vulkan",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH
        ))
        .font(regular_font(13.0))
        .color(palette.soft_c32(0.86)),
    );
    ui.add_space(12.0);
    ui.label(
        egui::RichText::new(crate::MINECRAFT_DISCLAIMER)
            .font(bold_font(12.0))
            .color(Color32::WHITE),
    );
}

/// Clean, single-contour `Add an account` modal with browser sign-in as primary.
fn draw_sign_in_modal(app: &mut BerryApp, ctx: &egui::Context) {
    if !app.sign_in_open {
        return;
    }
    let palette = app.current_palette;
    let extra_err = if app.login_error.is_some() { 54.0 } else { 0.0 };
    let modal_h = if app.sign_in_tab == 1 {
        336.0 + extra_err
    } else if app.device_code.is_some() {
        590.0 + extra_err
    } else if app.sign_in_device_open {
        518.0 + extra_err
    } else {
        444.0 + extra_err
    };
    let (_, close) = glass_modal(
        ctx,
        Id::new("berry_sign_in_modal"),
        &palette,
        Vec2::new(470.0, modal_h),
        0.34,
        |ui, inner, close| {
            if modal_header(
                ui,
                &palette,
                "Add an account",
                Some("Sign in with Microsoft to play online, or create an offline profile."),
            ) {
                *close = true;
            }
            ui.add_space(16.0);

            let seg_items = [
                ("Microsoft", Some(Icon::Key)),
                ("Offline", Some(Icon::User)),
            ];
            let eq_w = (inner.width() - 15.0) * 0.5;
            if let Some(nt) = glass_segmented_control(
                ui,
                Id::new("signin_mode"),
                &palette,
                &seg_items,
                app.sign_in_tab,
                44.0,
                14.0,
                16.0,
                Some(eq_w),
                0.36,
            ) {
                app.sign_in_tab = nt;
                app.login_error = None;
            }
            ui.add_space(16.0);

            if app.sign_in_tab == 0 {
                ui.label(
                    egui::RichText::new(
                        "1. Open Microsoft sign-in in your browser and approve access.\n\
                         2. When it lands on a blank page, copy the address bar URL and paste it below.",
                    )
                    .font(regular_font(13.0))
                    .color(palette.soft_c32(0.86)),
                );
                ui.add_space(14.0);
                if accent_cta_button(
                    ui,
                    &palette,
                    "Open Microsoft sign-in",
                    Some(Icon::ExternalLink),
                    Vec2::new(ui.available_width(), 46.0),
                    18.0,
                    14.5,
                    !app.login_busy,
                )
                .clicked()
                {
                    app.login_error = None;
                    app.open_url(&crate::services::auth::legacy_url());
                }
                ui.add_space(12.0);
                let input_resp = glass_text_input(
                    ui,
                    Id::new("legacy_redirect_input"),
                    &mut app.legacy_redirect,
                    "Paste the redirect URL (contains code=…)",
                    ui.available_width(),
                    42.0,
                    Some(Icon::Key),
                    &palette,
                );
                let can_complete = !app.legacy_redirect.trim().is_empty() && !app.login_busy;
                let pressed_enter = input_resp.lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && can_complete;
                ui.add_space(10.0);
                let complete_label = if app.login_busy && app.device_code.is_none() {
                    "Signing in…"
                } else {
                    "Complete sign-in"
                };
                if glass_button(
                    ui,
                    complete_label,
                    Some(Icon::Check),
                    Vec2::new(ui.available_width(), 42.0),
                    16.0,
                    14.0,
                    0.34,
                    can_complete,
                )
                .clicked()
                    || pressed_enter
                {
                    app.start_legacy_microsoft_login();
                }

                ui.add_space(12.0);
                let div_y = ui.cursor().top();
                ui.painter().line_segment(
                    [
                        Pos2::new(inner.left(), div_y),
                        Pos2::new(inner.right(), div_y),
                    ],
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 26)),
                );
                ui.add_space(8.0);

                let toggle_label = if app.sign_in_device_open || app.device_code.is_some() {
                    "Hide device-code sign-in"
                } else {
                    "Have a custom Azure client ID? Use device-code sign-in"
                };
                let (tr, tresp) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
                let thov = tresp.hovered();
                ui.painter().text(
                    Pos2::new(tr.left(), tr.center().y),
                    Align2::LEFT_CENTER,
                    toggle_label,
                    regular_font(12.0),
                    palette.soft_c32(if thov { 0.96 } else { 0.68 }),
                );
                if tresp.clicked() {
                    app.sign_in_device_open = !app.sign_in_device_open;
                    if !app.sign_in_device_open {
                        app.device_code = None;
                    }
                }

                if app.sign_in_device_open || app.device_code.is_some() {
                    ui.add_space(10.0);
                    if let Some(info) = app.device_code.clone() {
                        ui.label(
                            egui::RichText::new("Enter this code in your browser:")
                                .font(regular_font(12.5))
                                .color(palette.soft_c32(0.86)),
                        );
                        ui.add_space(6.0);
                        let (cr, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 48.0),
                            Sense::hover(),
                        );
                        paint_liquid_glass(
                            ui.painter(),
                            cr,
                            14.0,
                            GlassKind::SubtleInput,
                            0.0,
                            1.0,
                            1.0,
                            0.42,
                            0.80,
                        );
                        ui.painter().text(
                            cr.center(),
                            Align2::CENTER_CENTER,
                            &info.user_code,
                            bold_font(22.0),
                            palette.kicker_c32(),
                        );
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if accent_cta_button(
                                ui,
                                &palette,
                                "Copy & Open Browser",
                                Some(Icon::ExternalLink),
                                Vec2::new(220.0, 38.0),
                                14.0,
                                13.0,
                                true,
                            )
                            .clicked()
                            {
                                ui.ctx().copy_text(info.user_code.clone());
                                app.open_url(&info.verification_uri);
                            }
                            ui.add_space(8.0);
                            if glass_button(
                                ui,
                                "Copy code",
                                Some(Icon::Copy),
                                Vec2::new(124.0, 38.0),
                                14.0,
                                13.0,
                                0.30,
                                true,
                            )
                            .clicked()
                            {
                                ui.ctx().copy_text(info.user_code.clone());
                                app.push_toast(crate::events::ToastKind::Info, "Code copied!");
                            }
                        });
                    } else {
                        let label = if app.login_busy {
                            "Waiting for device code…"
                        } else {
                            "Sign in with device code"
                        };
                        if glass_button(
                            ui,
                            label,
                            Some(Icon::Key),
                            Vec2::new(ui.available_width(), 40.0),
                            16.0,
                            13.5,
                            0.30,
                            !app.login_busy,
                        )
                        .clicked()
                        {
                            app.start_microsoft_login();
                        }
                    }
                }
            } else {
                ui.label(
                    egui::RichText::new("Username (3–16 characters, letters, numbers & _)")
                        .font(bold_font(12.5))
                        .color(palette.soft_c32(0.88)),
                );
                ui.add_space(6.0);
                glass_text_input(
                    ui,
                    Id::new("offline_user"),
                    &mut app.offline_username,
                    "Steve",
                    ui.available_width(),
                    44.0,
                    Some(Icon::User),
                    &palette,
                );
                ui.add_space(16.0);
                if accent_cta_button(
                    ui,
                    &palette,
                    "Create offline profile",
                    Some(Icon::Plus),
                    Vec2::new(ui.available_width(), 46.0),
                    18.0,
                    14.5,
                    !app.offline_username.trim().is_empty() && !app.login_busy,
                )
                .clicked()
                {
                    app.start_offline_login();
                }
            }

            if let Some(err) = &app.login_error {
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new(err)
                        .font(regular_font(12.5))
                        .color(Color32::from_rgb(255, 178, 190)),
                );
            }
        },
    );
    if close {
        app.sign_in_open = false;
        app.sign_in_device_open = false;
        app.device_code = None;
    }
}

fn draw_skin_modal(app: &mut BerryApp, ctx: &egui::Context) {
    if !app.skin_open {
        return;
    }
    let palette = app.current_palette;
    let (_, close) = glass_modal(
        ctx,
        Id::new("berry_skin_modal"),
        &palette,
        Vec2::new(430.0, 330.0),
        0.34,
        |ui, _, close| {
            if modal_header(
                ui,
                &palette,
                "Skin manager",
                Some("Upload a 64×64 or 64×32 PNG for your Microsoft account."),
            ) {
                *close = true;
            }
            ui.add_space(18.0);
            let items = [("Classic (4px)", None), ("Slim (3px)", None)];
            if let Some(nv) = glass_segmented_control(
                ui,
                Id::new("skin_var"),
                &palette,
                &items,
                app.skin_variant_idx,
                40.0,
                13.0,
                16.0,
                None,
                0.34,
            ) {
                app.skin_variant_idx = nv;
            }
            ui.add_space(16.0);
            if let Some(resp) = &app.skin_state {
                if let Some(acct) = &resp.account {
                    ui.horizontal(|ui| {
                        let av = Rect::from_min_size(ui.cursor().min, Vec2::splat(72.0));
                        ui.allocate_exact_size(Vec2::splat(72.0), Sense::hover());
                        if let Some(url) = &resp.skin.skin_url {
                            if let Some(tex) = app.art.get_or_load(
                                &format!("skin:{}", acct.uuid),
                                url,
                                &app.state.http,
                                app.rt.handle(),
                                &app.tx,
                                true,
                            ) {
                                ui.painter().image(
                                    tex.id(),
                                    av,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            }
                        }
                        ui.add_space(14.0);
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new(&acct.username)
                                    .font(bold_font(18.0))
                                    .color(Color32::WHITE),
                            );
                            ui.label(
                                egui::RichText::new(if acct.kind == AccountKind::Offline {
                                    "Offline profile"
                                } else {
                                    "Microsoft account"
                                })
                                .font(regular_font(12.5))
                                .color(palette.soft_c32(0.76)),
                            );
                        });
                    });
                } else {
                    ui.label(
                        egui::RichText::new("Sign in with a Microsoft account to upload skins.")
                            .font(regular_font(13.5))
                            .color(palette.soft_c32(0.84)),
                    );
                }
            }
            ui.add_space(20.0);
            let variant = if app.skin_variant_idx == 1 {
                SkinVariant::Slim
            } else {
                SkinVariant::Classic
            };
            if accent_cta_button(
                ui,
                &palette,
                "Choose PNG & Upload",
                Some(Icon::Upload),
                Vec2::new(ui.available_width(), 44.0),
                16.0,
                14.0,
                true,
            )
            .clicked()
            {
                app.pick_skin_upload(variant);
            }
        },
    );
    if close {
        app.skin_open = false;
    }
}

fn draw_new_instance_modal(app: &mut BerryApp, ctx: &egui::Context) {
    if !app.new_inst_open {
        return;
    }
    let palette = app.current_palette;
    let (_, close) = glass_modal(
        ctx,
        Id::new("berry_new_inst_modal"),
        &palette,
        Vec2::new(520.0, 480.0),
        0.34,
        |ui, _, close| {
            if modal_header(
                ui,
                &palette,
                "New instance",
                Some("Pick a version, mod loader, and Berry block icon."),
            ) {
                *close = true;
            }
            ui.add_space(16.0);
            ui.label(
                egui::RichText::new("Name")
                    .font(bold_font(12.5))
                    .color(palette.soft_c32(0.9)),
            );
            ui.add_space(4.0);
            glass_text_input(
                ui,
                Id::new("new_inst_name"),
                &mut app.new_inst_name,
                "Cherry Blossom SMP",
                ui.available_width(),
                42.0,
                None,
                &palette,
            );
            ui.add_space(14.0);

            ui.label(
                egui::RichText::new("Minecraft version")
                    .font(bold_font(12.5))
                    .color(palette.soft_c32(0.9)),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                glass_text_input(
                    ui,
                    Id::new("new_inst_ver"),
                    &mut app.new_inst_version,
                    "1.21.4",
                    190.0,
                    38.0,
                    Some(Icon::Cube),
                    &palette,
                );
                ui.add_space(10.0);
                if !app.mc_versions.is_empty() {
                    draw_version_picker(app, ui, &palette);
                }
            });
            ui.add_space(14.0);

            ui.label(
                egui::RichText::new("Loader")
                    .font(bold_font(12.5))
                    .color(palette.soft_c32(0.9)),
            );
            ui.add_space(6.0);
            let loaders = [
                ("Vanilla", None),
                ("Fabric", None),
                ("Quilt", None),
                ("Forge", None),
                ("NeoForge", None),
            ];
            if let Some(nl) = glass_segmented_control(
                ui,
                Id::new("new_inst_loader"),
                &palette,
                &loaders,
                app.new_inst_loader_idx,
                38.0,
                12.5,
                13.0,
                None,
                0.34,
            ) {
                app.new_inst_loader_idx = nl;
            }
            ui.add_space(14.0);

            ui.label(
                egui::RichText::new("Block icon")
                    .font(bold_font(12.5))
                    .color(palette.soft_c32(0.9)),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                for (i, tok) in BLOCK_TOKENS.iter().enumerate() {
                    let active = app.new_inst_icon.as_deref() == Some(*tok);
                    let (br, resp) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::click());
                    if active {
                        paint_liquid_glass(
                            ui.painter(),
                            br,
                            12.0,
                            GlassKind::Pill,
                            0.0,
                            1.0,
                            1.0,
                            0.0,
                            0.45,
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
                            0.70,
                        );
                    }
                    ui.painter().image(
                        app.art.block_texture(i).id(),
                        br.shrink(5.0),
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                    if resp.on_hover_text(BLOCK_NAMES[i]).clicked() {
                        app.new_inst_icon = Some((*tok).into());
                    }
                    ui.add_space(6.0);
                }
                if glass_button(
                    ui,
                    "Image…",
                    None,
                    Vec2::new(82.0, 38.0),
                    14.0,
                    12.0,
                    0.30,
                    true,
                )
                .clicked()
                {
                    app.pick_instance_icon(None);
                }
            });
            ui.add_space(24.0);

            let can = !app.new_inst_name.trim().is_empty()
                && !app.new_inst_version.trim().is_empty()
                && !app.new_inst_busy;
            let lbl = if app.new_inst_busy {
                "Creating…"
            } else {
                "Create instance"
            };
            if accent_cta_button(
                ui,
                &palette,
                lbl,
                Some(Icon::Plus),
                Vec2::new(ui.available_width(), 46.0),
                18.0,
                14.5,
                can,
            )
            .clicked()
            {
                app.create_new_instance();
            }
        },
    );
    if close {
        app.new_inst_open = false;
    }
}

fn draw_version_picker(
    app: &mut BerryApp,
    ui: &mut Ui,
    palette: &crate::appearance::AccentPalette,
) {
    let popup_id = ui.make_persistent_id("minecraft_versions");
    let response = glass_button(
        ui,
        "Browse versions",
        Some(Icon::ChevronDown),
        Vec2::new(200.0, 38.0),
        15.0,
        13.0,
        0.30,
        true,
    );
    if response.clicked() {
        ui.memory_mut(|memory| memory.toggle_popup(popup_id));
    }

    ui.scope(|ui| {
        ui.spacing_mut().menu_margin = egui::Margin::ZERO;
        let visuals = ui.visuals_mut();
        visuals.window_fill = Color32::TRANSPARENT;
        visuals.window_stroke = Stroke::NONE;
        visuals.popup_shadow = egui::Shadow::NONE;

        egui::popup::popup_below_widget(
            ui,
            popup_id,
            &response,
            egui::popup::PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                let versions = &app.mc_versions;
                let row_height = 30.0;
                let height = row_height * versions.len().min(7) as f32;
                let (rect, _) = ui.allocate_exact_size(
                    Vec2::new(response.rect.width(), height + 12.0),
                    Sense::hover(),
                );
                paint_liquid_glass(
                    ui.painter(),
                    rect,
                    15.0,
                    GlassKind::Dialog,
                    0.0,
                    0.0,
                    1.0,
                    0.48,
                    0.86,
                );
                let mut list = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(6.0)));
                list.spacing_mut().item_spacing.y = 0.0;
                ScrollArea::vertical()
                    .id_salt("version_list")
                    .max_height(height)
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show_rows(&mut list, row_height, versions.len(), |ui, rows| {
                        for version in &versions[rows] {
                            let (row, item) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), row_height),
                                Sense::click(),
                            );
                            let selected = app.new_inst_version == version.id;
                            if item.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            if selected || item.hovered() {
                                let opacity = if selected { 0.34 } else { 0.20 };
                                ui.painter().rect_filled(
                                    row,
                                    9.0,
                                    palette.primary_c32().gamma_multiply(opacity),
                                );
                            }
                            ui.painter().text(
                                Pos2::new(row.min.x + 10.0, row.center().y),
                                Align2::LEFT_CENTER,
                                &version.id,
                                regular_font(13.5),
                                Color32::WHITE,
                            );
                            if item.clicked() {
                                app.new_inst_version.clone_from(&version.id);
                                ui.memory_mut(|memory| memory.close_popup());
                            }
                        }
                    });
            },
        );
    });
}

fn draw_import_modal(app: &mut BerryApp, ctx: &egui::Context) {
    if !app.import_open {
        return;
    }
    let palette = app.current_palette;
    let (_, close) = glass_modal(
        ctx,
        Id::new("berry_import_modal"),
        &palette,
        Vec2::new(600.0, 480.0),
        0.34,
        |ui, _, close| {
            if modal_header(ui, &palette, "Import", Some("Bring in instances from Prism, MultiMC, CurseForge, Modrinth, or a .mrpack/.zip.")) {
            *close = true;
        }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if accent_cta_button(
                    ui,
                    &palette,
                    "Import .mrpack / .zip",
                    Some(Icon::Upload),
                    Vec2::new(204.0, 38.0),
                    16.0,
                    13.0,
                    true,
                )
                .clicked()
                {
                    app.pick_import_modpack();
                }
                ui.add_space(8.0);
                if glass_button(
                    ui,
                    "Scan launchers",
                    Some(Icon::Refresh),
                    Vec2::new(146.0, 38.0),
                    16.0,
                    13.0,
                    0.30,
                    true,
                )
                .clicked()
                {
                    app.scan_launchers();
                }
                ui.add_space(8.0);
                if glass_button(
                    ui,
                    "Browse folder…",
                    Some(Icon::Folder),
                    Vec2::new(146.0, 38.0),
                    16.0,
                    13.0,
                    0.30,
                    true,
                )
                .clicked()
                {
                    app.pick_import_folder();
                }
            });
            ui.add_space(14.0);
            ScrollArea::vertical().id_salt("import_scroll").max_height(260.0).show(ui, |ui| {
            if app.import_candidates.is_empty() {
                ui.label(egui::RichText::new("No candidates discovered yet — click Scan launchers or Import .mrpack.").font(regular_font(13.5)).color(palette.soft_c32(0.8)));
            } else {
                for (i, c) in app.import_candidates.iter().enumerate() {
                    let sel = app.import_selected.get(i).copied().unwrap_or(false);
                    let (cr, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 54.0), Sense::click());
                    paint_liquid_glass(ui.painter(), cr, 14.0, if sel { GlassKind::HoverTile } else { GlassKind::SubtleInput }, 0.0, if sel { 1.0 } else { 0.0 }, 1.0, 0.34, 0.78);
                    ui.painter().text(Pos2::new(cr.min.x + 14.0, cr.center().y - 11.0), Align2::LEFT_TOP, &c.name, bold_font(14.0), Color32::WHITE);
                    ui.painter().text(
                        Pos2::new(cr.min.x + 14.0, cr.center().y + 7.0),
                        Align2::LEFT_TOP,
                        format!("{:?} · MC {} · {:?}", c.source, c.game_version.as_deref().unwrap_or("unknown"), c.loader),
                        regular_font(11.5),
                        palette.soft_c32(0.75),
                    );
                    if resp.clicked() {
                        if let Some(s) = app.import_selected.get_mut(i) {
                            *s = !*s;
                        }
                    }
                    ui.add_space(6.0);
                }
            }
        });
            ui.add_space(12.0);
            let selected_count = app.import_selected.iter().filter(|b| **b).count();
            if accent_cta_button(
                ui,
                &palette,
                &format!("Import selected ({selected_count})"),
                Some(Icon::Download),
                Vec2::new(ui.available_width(), 44.0),
                18.0,
                14.0,
                selected_count > 0 && !app.import_busy,
            )
            .clicked()
            {
                app.run_import_selected();
            }
        },
    );
    if close {
        app.import_open = false;
    }
}

fn draw_install_modal(app: &mut BerryApp, ctx: &egui::Context) {
    let Some(req) = app.install_dialog.clone() else {
        return;
    };
    let palette = app.current_palette;
    let (_, close) = glass_modal(
        ctx,
        Id::new("berry_install_modal"),
        &palette,
        Vec2::new(450.0, 320.0),
        0.34,
        |ui, _, close| {
            if modal_header(
                ui,
                &palette,
                &format!("Install {}", req.title),
                Some(if req.project_type == "modpack" {
                    "Creates a new instance from this modpack."
                } else {
                    "Choose which instance to install into."
                }),
            ) {
                *close = true;
            }
            ui.add_space(16.0);
            if req.project_type == "modpack" {
                ui.label(
                    egui::RichText::new("Instance name")
                        .font(bold_font(12.5))
                        .color(palette.soft_c32(0.9)),
                );
                ui.add_space(4.0);
                glass_text_input(
                    ui,
                    Id::new("inst_pack_name"),
                    &mut app.install_pack_name,
                    &req.title,
                    ui.available_width(),
                    42.0,
                    None,
                    &palette,
                );
                ui.add_space(20.0);
                if accent_cta_button(
                    ui,
                    &palette,
                    "Create & Install Modpack",
                    Some(Icon::Download),
                    Vec2::new(ui.available_width(), 44.0),
                    18.0,
                    14.0,
                    true,
                )
                .clicked()
                {
                    app.confirm_install_modpack(
                        req.project_id.clone(),
                        req.version_id.clone(),
                        app.install_pack_name.clone(),
                    );
                    *close = true;
                }
            } else if app.instances.is_empty() {
                ui.label(
                    egui::RichText::new("Create an instance first before installing content.")
                        .font(regular_font(13.5))
                        .color(palette.soft_c32(0.84)),
                );
                ui.add_space(16.0);
                if accent_cta_button(
                    ui,
                    &palette,
                    "Create instance",
                    Some(Icon::Plus),
                    Vec2::new(ui.available_width(), 44.0),
                    18.0,
                    14.0,
                    true,
                )
                .clicked()
                {
                    app.open_new_instance();
                    *close = true;
                    ctx.request_repaint();
                }
            } else {
                ScrollArea::vertical()
                    .id_salt("install_pick_inst")
                    .max_height(145.0)
                    .show(ui, |ui| {
                        let insts = app.instances.clone();
                        for s in insts {
                            let sel = app.install_target_id.as_deref() == Some(s.id.as_str());
                            let (rr, resp) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 44.0),
                                Sense::click(),
                            );
                            paint_liquid_glass(
                                ui.painter(),
                                rr,
                                12.0,
                                if sel {
                                    GlassKind::HoverTile
                                } else {
                                    GlassKind::SubtleInput
                                },
                                0.0,
                                if sel { 1.0 } else { 0.0 },
                                1.0,
                                0.34,
                                0.78,
                            );
                            ui.painter().text(
                                Pos2::new(rr.min.x + 14.0, rr.center().y),
                                Align2::LEFT_CENTER,
                                format!("{}  ({} · {})", s.name, s.game_version, s.loader),
                                bold_font(13.5),
                                Color32::WHITE,
                            );
                            if resp.clicked() {
                                app.install_target_id = Some(s.id.clone());
                            }
                            ui.add_space(5.0);
                        }
                    });
                ui.add_space(14.0);
                if accent_cta_button(
                    ui,
                    &palette,
                    "Install",
                    Some(Icon::Download),
                    Vec2::new(ui.available_width(), 44.0),
                    18.0,
                    14.5,
                    app.install_target_id.is_some(),
                )
                .clicked()
                {
                    if let Some(tid) = app.install_target_id.clone() {
                        app.confirm_install_project(
                            tid,
                            req.project_id.clone(),
                            req.version_id.clone(),
                        );
                        *close = true;
                    }
                }
            }
        },
    );
    if close {
        app.install_dialog = None;
    }
}

fn draw_scan_modal(app: &mut BerryApp, ctx: &egui::Context) {
    if !app.scan_open {
        return;
    }
    let palette = app.current_palette;
    let (_, close) = glass_modal(
        ctx,
        Id::new("berry_scan_modal"),
        &palette,
        Vec2::new(620.0, 480.0),
        0.34,
        |ui, _, close| {
            if modal_header(
                ui,
                &palette,
                "Security scan",
                Some("Offline malware heuristics + Modrinth hash provenance."),
            ) {
                *close = true;
            }
            ui.add_space(14.0);
            if app.scan_loading {
                ui.label(
                    egui::RichText::new("Scanning instance archives…")
                        .font(bold_font(15.0))
                        .color(palette.kicker_c32()),
                );
                return;
            }
            if let Some(err) = &app.scan_error {
                ui.label(
                    egui::RichText::new(err)
                        .font(regular_font(13.5))
                        .color(Color32::from_rgb(255, 175, 185)),
                );
                return;
            }
            let Some(report) = app.scan_report.clone() else {
                return;
            };
            ui.horizontal(|ui| {
                glass_chip(
                    ui,
                    &format!("{} scanned", report.examined),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 34),
                    Color32::WHITE,
                );
                ui.add_space(6.0);
                glass_chip(
                    ui,
                    &format!("{} critical · {} warning", report.critical, report.warnings),
                    Color32::from_rgba_unmultiplied(255, 92, 120, 75),
                    Color32::from_rgb(255, 210, 220),
                );
                ui.add_space(6.0);
                glass_chip(
                    ui,
                    if report.provenance_checked {
                        "Provenance checked"
                    } else {
                        "Offline only"
                    },
                    palette.primary_c32().gamma_multiply(0.26),
                    palette.soft_c32(0.95),
                );
            });
            ui.add_space(12.0);
            ScrollArea::vertical()
                .id_salt("scan_scroll")
                .max_height(320.0)
                .show(ui, |ui| {
                    for f in &report.files {
                        let worst = f
                            .findings
                            .iter()
                            .map(|x| x.severity)
                            .max()
                            .unwrap_or(Severity::Info);
                        let col = match worst {
                            Severity::Critical => Color32::from_rgb(255, 122, 142),
                            Severity::Warning => Color32::from_rgb(255, 212, 124),
                            Severity::Info => palette.soft_c32(0.85),
                        };
                        let (fr, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 44.0 + f.findings.len() as f32 * 16.0),
                            Sense::hover(),
                        );
                        paint_liquid_glass(
                            ui.painter(),
                            fr,
                            12.0,
                            GlassKind::SubtleInput,
                            0.0,
                            0.0,
                            1.0,
                            0.36,
                            0.78,
                        );
                        ui.painter().text(
                            Pos2::new(fr.min.x + 12.0, fr.min.y + 8.0),
                            Align2::LEFT_TOP,
                            &f.file,
                            bold_font(13.0),
                            col,
                        );
                        ui.painter().text(
                            Pos2::new(fr.min.x + 12.0, fr.min.y + 24.0),
                            Align2::LEFT_TOP,
                            format!("{:?} · {} findings", f.provenance.status, f.findings.len()),
                            regular_font(11.0),
                            palette.soft_c32(0.7),
                        );
                        for (i, finding) in f.findings.iter().enumerate() {
                            ui.painter().text(
                                Pos2::new(fr.min.x + 18.0, fr.min.y + 42.0 + i as f32 * 16.0),
                                Align2::LEFT_TOP,
                                format!("• {}", finding.summary),
                                regular_font(11.0),
                                col,
                            );
                        }
                        ui.add_space(6.0);
                    }
                });
        },
    );
    if close {
        app.scan_open = false;
    }
}

fn draw_quick_menu_modal(app: &mut BerryApp, ctx: &egui::Context) {
    let Some(id) = app.quick_menu_id.clone() else {
        return;
    };
    let Some(summary) = app.instances.iter().find(|s| s.id == id).cloned() else {
        app.quick_menu_id = None;
        return;
    };
    let palette = app.current_palette;
    let (_, close) = glass_modal(
        ctx,
        Id::new("berry_quick_menu"),
        &palette,
        Vec2::new(390.0, 340.0),
        0.28,
        |ui, _, close| {
            if modal_header(
                ui,
                &palette,
                &summary.name,
                Some(&format!("MC {} · {}", summary.game_version, summary.loader)),
            ) {
                *close = true;
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let bi = block_index_for_token(summary.icon.as_deref(), &summary.id);
                let br = Rect::from_min_size(ui.cursor().min, Vec2::splat(52.0));
                ui.allocate_exact_size(Vec2::splat(52.0), Sense::hover());
                ui.painter().image(
                    app.art.block_texture(bi).id(),
                    br,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(format!("{} mods installed", summary.mod_count))
                            .font(bold_font(14.0))
                            .color(Color32::WHITE),
                    );
                    ui.label(
                        egui::RichText::new("Quick instance actions")
                            .font(regular_font(12.0))
                            .color(palette.soft_c32(0.75)),
                    );
                });
            });
            ui.add_space(14.0);
            for (lbl, ic, action) in [
                ("Open instance details", Icon::Settings, 0),
                ("Security scan", Icon::Shield, 1),
                ("Duplicate", Icon::Copy, 2),
                ("Open folder", Icon::Folder, 3),
                ("Delete instance", Icon::Trash, 4),
            ] {
                if glass_button(
                    ui,
                    lbl,
                    Some(ic),
                    Vec2::new(ui.available_width(), 36.0),
                    14.0,
                    13.0,
                    0.28,
                    true,
                )
                .clicked()
                {
                    match action {
                        0 => app.open_instance(&id),
                        1 => app.run_scan(&id),
                        2 => app.duplicate_instance(&id),
                        3 => {
                            let p = app
                                .state
                                .paths
                                .instance_dir(&id)
                                .to_string_lossy()
                                .to_string();
                            app.reveal_path(&p);
                        }
                        _ => app.confirm_delete_id = Some((id.clone(), summary.name.clone())),
                    }
                    *close = true;
                }
                ui.add_space(6.0);
            }
        },
    );
    if close {
        app.quick_menu_id = None;
    }
}

fn draw_confirm_delete_modal(app: &mut BerryApp, ctx: &egui::Context) {
    let Some((id, name)) = app.confirm_delete_id.clone() else {
        return;
    };
    let palette = app.current_palette;
    let (_, close) = glass_modal(
        ctx,
        Id::new("berry_confirm_delete"),
        &palette,
        Vec2::new(420.0, 220.0),
        0.36,
        |ui, _, close| {
            if modal_header(ui, &palette, "Delete instance?", Some(&name)) {
                *close = true;
            }
            ui.add_space(10.0);
            ui.label(egui::RichText::new("This removes the instance and its game files from Berry. This cannot be undone.").font(regular_font(13.5)).color(palette.soft_c32(0.86)));
            ui.add_space(20.0);
            ui.horizontal(|ui| {
                if glass_button(
                    ui,
                    "Cancel",
                    None,
                    Vec2::new(120.0, 40.0),
                    16.0,
                    13.5,
                    0.30,
                    true,
                )
                .clicked()
                {
                    *close = true;
                }
                ui.add_space(10.0);
                if accent_cta_button(
                    ui,
                    &palette,
                    "Delete permanently",
                    Some(Icon::Trash),
                    Vec2::new(200.0, 40.0),
                    16.0,
                    13.5,
                    true,
                )
                .clicked()
                {
                    app.delete_instance(&id, true);
                    if matches!(app.page, Page::InstanceDetail(ref cid) if cid == &id) {
                        app.navigate(Page::Library);
                    }
                    *close = true;
                }
            });
        },
    );
    if close {
        app.confirm_delete_id = None;
    }
}

fn draw_progress_pill(app: &mut BerryApp, ctx: &egui::Context) {
    let Some(p) = &app.active_progress else {
        return;
    };
    if p.finished {
        return;
    }
    let palette = app.current_palette;
    let screen = ctx.screen_rect();
    let pr = Rect::from_center_size(
        Pos2::new(screen.center().x, screen.max.y - 36.0),
        Vec2::new(390.0, 50.0),
    );
    egui::Area::new(Id::new("berry_progress_pill"))
        .order(egui::Order::Foreground)
        .fixed_pos(pr.min)
        .show(ctx, |ui| {
            paint_liquid_glass(
                ui.painter(),
                pr,
                25.0,
                GlassKind::Dialog,
                0.0,
                1.0,
                1.0,
                0.44,
                0.80,
            );
            let frac = if p.total > 0 {
                (p.current as f32 / p.total as f32).clamp(0.0, 1.0)
            } else {
                0.35
            };
            ui.painter().text(
                Pos2::new(pr.min.x + 20.0, pr.min.y + 11.0),
                Align2::LEFT_TOP,
                &p.label,
                bold_font(12.5),
                Color32::WHITE,
            );
            let bar = Rect::from_min_size(
                Pos2::new(pr.min.x + 20.0, pr.max.y - 14.0),
                Vec2::new(pr.width() - 40.0, 5.0),
            );
            ui.painter()
                .rect_filled(bar, 2.5, Color32::from_rgba_unmultiplied(255, 255, 255, 42));
            ui.painter().rect_filled(
                Rect::from_min_size(bar.min, Vec2::new(bar.width() * frac, 5.0)),
                2.5,
                palette.primary_c32(),
            );
        });
}

fn draw_toasts(app: &mut BerryApp, ctx: &egui::Context) {
    if app.toasts.is_empty() {
        return;
    }
    let palette = app.current_palette;
    let screen = ctx.screen_rect();
    let mut y = screen.max.y - 72.0;
    for toast in app.toasts.iter().rev().take(4) {
        let g =
            ctx.fonts(|f| f.layout_no_wrap(toast.message.clone(), bold_font(13.0), Color32::WHITE));
        let w = (g.size().x + 42.0).clamp(180.0, 420.0);
        let tr = Rect::from_min_size(Pos2::new(screen.max.x - w - 28.0, y), Vec2::new(w, 42.0));
        egui::Area::new(Id::new(("toast", toast.id)))
            .order(egui::Order::Tooltip)
            .fixed_pos(tr.min)
            .interactable(false)
            .show(ctx, |ui| {
                paint_liquid_glass(
                    ui.painter(),
                    tr,
                    21.0,
                    GlassKind::Dialog,
                    0.0,
                    0.0,
                    1.0,
                    0.50,
                    0.84,
                );
                let dot_col = match toast.kind {
                    crate::events::ToastKind::Error => Color32::from_rgb(255, 118, 138),
                    crate::events::ToastKind::Success => Color32::from_rgb(112, 240, 188),
                    crate::events::ToastKind::Info => palette.primary_c32(),
                };
                ui.painter()
                    .circle_filled(Pos2::new(tr.min.x + 18.0, tr.center().y), 4.5, dot_col);
                ui.painter().galley(
                    Pos2::new(tr.min.x + 30.0, tr.center().y - g.size().y * 0.5),
                    g,
                    Color32::WHITE,
                );
            });
        y -= 50.0;
    }
}
