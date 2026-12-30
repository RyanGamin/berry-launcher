//! Home screen — prototype-faithful editorial hero + 3-card Recent instances shelf.

use egui::{Align, Align2, Color32, CursorIcon, Layout, Pos2, Rect, Sense, Ui, Vec2};

use crate::gpu::{paint_liquid_glass, GlassKind};
use crate::ui::app::{BerryApp, Page};
use crate::ui::art::paint_instance_icon;
use crate::ui::icons::{self, Icon};
use crate::ui::widgets::{
    accent_cta_button, bold_font, clear_glass_button, glass_button, glass_icon_button, hover_anim,
    paint_shadow_text, regular_font,
};

pub fn draw(app: &mut BerryApp, ui: &mut Ui, rect: Rect, alpha: f32, offset_x: f32) {
    let palette = app.current_palette;
    let r = rect.translate(Vec2::new(offset_x, 0.0));
    ui.set_opacity(alpha);

    if app.instances.is_empty() {
        draw_empty_welcome(app, ui, r);
        return;
    }

    let featured_idx = app
        .featured_id
        .as_ref()
        .and_then(|id| app.instances.iter().position(|i| &i.id == id))
        .unwrap_or(0);
    let featured = app.instances[featured_idx].clone();
    let is_running = app.running.contains(&featured.id);

    let scale = (r.height() / 650.0).clamp(0.76, 1.12);
    let card_h = 114.0 * scale;
    let shelf_top = r.max.y - card_h;
    let shelf_header_y = shelf_top - 58.0 * scale;
    let title_size = if featured.name.chars().count() > 24 {
        54.0
    } else {
        72.0
    } * scale;
    let title = hero_title(
        ui,
        &featured.name,
        title_size,
        r.width() * 0.84,
        palette.primary_c32(),
    );
    let hero_h = 130.0 * scale + title.size().y;
    // Match the reference grid's larger gap above the hero and smaller gap before the shelf.
    let free_space = (shelf_header_y - r.min.y - hero_h).max(0.0);
    let hero_y = r.min.y + free_space * 0.71;
    let hero_x = r.min.x + 6.0;

    let kicker_text = if is_running {
        "RUNNING NOW"
    } else {
        "READY TO PLAY"
    };
    draw_kicker(
        ui,
        Pos2::new(hero_x, hero_y),
        kicker_text,
        palette.kicker_c32(),
        scale,
    );
    let title_pos = Pos2::new(hero_x, hero_y + 35.0 * scale);
    draw_hero_title(ui, title_pos, title.clone());

    // Metadata strip (version • loader • playtime • mod count)
    let meta_y = title_pos.y + title.size().y + 17.0 * scale;
    let mut mx = r.min.x + 6.0;
    let loader_label = match featured.loader.to_lowercase().as_str() {
        "fabric" => "Fabric",
        "quilt" => "Quilt",
        "forge" => "Forge",
        "neoforge" => "NeoForge",
        _ => "Vanilla",
    };
    let playtime_str = format_playtime(featured.play_time_secs);
    let mods_str = format!(
        "{} mod{}",
        featured.mod_count,
        if featured.mod_count == 1 { "" } else { "s" }
    );
    let items: [(Icon, String); 4] = [
        (Icon::Cube, featured.game_version.clone()),
        (Icon::Feather, loader_label.into()),
        (Icon::Clock, playtime_str),
        (Icon::Sparkles, mods_str),
    ];
    for (idx, (ic, txt)) in items.iter().enumerate() {
        icons::draw(
            ui.painter(),
            Rect::from_center_size(Pos2::new(mx + 8.0, meta_y), Vec2::splat(16.0)),
            *ic,
            palette.soft_c32(0.95),
            2.0,
        );
        let g = paint_shadow_text(
            ui.painter(),
            Pos2::new(mx + 22.0, meta_y),
            Align2::LEFT_CENTER,
            txt.clone(),
            regular_font(15.5),
            Color32::from_rgb(255, 250, 253),
            160,
        );
        mx += 22.0 + g.width();
        if idx + 1 < items.len() {
            ui.painter().circle_filled(
                Pos2::new(mx + 12.0, meta_y),
                2.3,
                Color32::from_rgb(255, 240, 246),
            );
            mx += 24.0;
        }
    }

    // Play CTA + `···` quick-actions menu button
    let act_rect = Rect::from_min_size(
        Pos2::new(hero_x, meta_y + 23.0 * scale),
        Vec2::new(340.0, 56.0 * scale),
    );
    ui.allocate_ui_at_rect(act_rect, |ui| {
        ui.horizontal(|ui| {
            let label = if is_running { "Running" } else { "Play now" };
            let ic = if is_running { Icon::Stop } else { Icon::Play };
            if accent_cta_button(
                ui,
                &palette,
                label,
                Some(ic),
                Vec2::new(200.0, 50.0) * scale,
                18.0 * scale,
                19.0 * scale,
                !is_running,
            )
            .clicked()
            {
                app.launch_instance(&featured.id, None);
            }
            ui.add_space(12.0);
            if glass_icon_button(
                ui,
                Icon::More,
                50.0 * scale,
                16.0 * scale,
                Color32::WHITE,
                0.34,
                "Instance actions",
            )
            .clicked()
            {
                app.quick_menu_id = Some(featured.id.clone());
            }
        });
    });

    // Shelf header: "Recent instances" + "+ New instance"
    let head_r = Rect::from_min_size(
        Pos2::new(hero_x, shelf_header_y),
        Vec2::new(r.width() - 6.0, 42.0),
    );
    ui.allocate_ui_at_rect(head_r, |ui| {
        ui.horizontal(|ui| {
            paint_shadow_text(
                ui.painter(),
                Pos2::new(head_r.min.x + 2.0, head_r.center().y),
                Align2::LEFT_CENTER,
                "Recent instances",
                bold_font(24.0),
                Color32::from_rgb(255, 250, 253),
                130,
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if glass_button(
                    ui,
                    "New instance",
                    Some(Icon::Plus),
                    Vec2::new(166.0, 42.0),
                    21.0,
                    14.5,
                    0.34,
                    true,
                )
                .clicked()
                {
                    app.open_new_instance();
                }
            });
        });
    });

    // 3-card glass shelf with procedural isometric Minecraft blocks
    let cards: Vec<_> = app.instances.iter().take(3).cloned().collect();
    let gap = 16.0;
    let card_w = (r.width() - gap * 2.0) / 3.0;

    for (i, summary) in cards.iter().enumerate() {
        let cr = Rect::from_min_size(
            Pos2::new(r.min.x + (card_w + gap) * i as f32, shelf_top),
            Vec2::new(card_w, card_h),
        );
        let chosen = summary.id == featured.id;
        let resp = ui.interact(
            cr,
            ui.id().with(("recent_card", &summary.id)),
            Sense::click(),
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let hov = hover_anim(ui.ctx(), resp.id, resp.hovered());
        let dr = cr.translate(Vec2::new(0.0, -hov * 3.0));

        paint_liquid_glass(
            ui.painter(),
            dr,
            22.0,
            GlassKind::HoverTile,
            hov,
            if chosen { 1.0 } else { 0.0 },
            alpha,
            0.26,
            0.70,
        );

        // The art has a little more travel than the card itself.
        let block_size = (card_h * 0.64).min(card_w * 0.24);
        let blk_rect = Rect::from_center_size(
            Pos2::new(
                dr.min.x + 18.0 + block_size * 0.5,
                dr.center().y - hov * 4.0,
            ),
            Vec2::splat(block_size * (1.0 + hov * 0.055)),
        );
        paint_instance_icon(app, ui.painter(), summary, blk_rect, -hov * 0.06);

        let qp_rect =
            Rect::from_center_size(Pos2::new(cr.max.x - 32.0, cr.center().y), Vec2::splat(40.0));
        let qp_resp = ui.interact(
            qp_rect,
            ui.id().with(("recent_play", &summary.id)),
            Sense::click(),
        );
        let play_hover = hover_anim(ui.ctx(), qp_resp.id, qp_resp.hovered());
        let play_center = qp_rect.center() + Vec2::new(0.0, -hov * 3.0);
        let resting = Color32::from_rgba_unmultiplied(255, 228, 244, 52);
        ui.painter().circle_filled(
            play_center,
            20.0 + play_hover * 2.0,
            resting.lerp_to_gamma(palette.primary_c32(), play_hover),
        );
        icons::draw(
            ui.painter(),
            Rect::from_center_size(
                play_center + Vec2::new(1.5 + play_hover * 1.5, 0.0),
                Vec2::splat(15.0),
            ),
            Icon::Play,
            Color32::WHITE.lerp_to_gamma(palette.text_on_accent(), play_hover),
            2.0,
        );

        // Instance name & version line
        let text_max_w = (qp_rect.min.x - blk_rect.max.x - 24.0).max(40.0);
        let name_pos = Pos2::new(blk_rect.max.x + 16.0, dr.center().y - 20.0);
        let name_txt = truncate_to_width(ui, &summary.name, bold_font(19.0), text_max_w);
        paint_shadow_text(
            ui.painter(),
            name_pos,
            Align2::LEFT_TOP,
            name_txt,
            bold_font(19.0),
            Color32::WHITE,
            120,
        );
        let sub = format!("{} · {}", summary.game_version, summary.loader);
        ui.painter().text(
            Pos2::new(blk_rect.max.x + 16.0, dr.center().y + 7.0),
            Align2::LEFT_TOP,
            sub,
            regular_font(13.5),
            palette.soft_c32(0.88),
        );

        if qp_resp.clicked() {
            app.launch_instance(&summary.id, None);
        } else if resp.double_clicked() {
            app.open_instance(&summary.id);
        } else if resp.clicked() {
            app.featured_id = Some(summary.id.clone());
        }
    }
}

fn hero_title(
    ui: &Ui,
    text: &str,
    size: f32,
    width: f32,
    accent: Color32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = width;
    job.wrap.max_rows = 2;
    job.wrap.break_anywhere = true;
    let (lead, last) = text.rsplit_once(' ').unwrap_or(("", text));
    if !lead.is_empty() {
        job.append(
            &format!("{lead} "),
            0.0,
            egui::TextFormat::simple(bold_font(size), Color32::WHITE),
        );
    }
    job.append(last, 0.0, egui::TextFormat::simple(bold_font(size), accent));
    ui.painter().layout_job(job)
}

fn draw_kicker(ui: &Ui, pos: Pos2, label: &str, tint: Color32, scale: f32) {
    icons::draw(
        ui.painter(),
        Rect::from_min_size(pos, Vec2::splat(22.0 * scale)),
        Icon::Flower,
        tint,
        1.8,
    );
    paint_shadow_text(
        ui.painter(),
        pos + Vec2::new(33.0, 11.0) * scale,
        Align2::LEFT_CENTER,
        label,
        bold_font(14.0 * scale),
        tint,
        150,
    );
}

fn draw_hero_title(ui: &Ui, pos: Pos2, galley: std::sync::Arc<egui::Galley>) {
    ui.painter().galley_with_override_text_color(
        pos + Vec2::new(0.0, 3.0),
        galley.clone(),
        Color32::from_rgba_unmultiplied(18, 6, 20, 155),
    );
    ui.painter().galley(pos, galley, Color32::WHITE);
}

fn draw_empty_welcome(app: &mut BerryApp, ui: &mut Ui, r: Rect) {
    let palette = app.current_palette;
    let scale = (r.height() / 650.0).clamp(0.78, 1.12);
    let x = r.min.x + 6.0;
    let kicker_y = r.min.y + r.height() * 0.30;
    draw_kicker(
        ui,
        Pos2::new(x, kicker_y),
        "WELCOME TO BERRY",
        palette.kicker_c32(),
        scale,
    );

    let title_pos = Pos2::new(x, kicker_y + 34.0 * scale);
    let title = hero_title(
        ui,
        "Your next world starts here.",
        68.0 * scale,
        r.width() * 0.87,
        palette.primary_c32(),
    );
    let desc_y = title_pos.y + title.size().y + 12.0 * scale;
    draw_hero_title(ui, title_pos, title);
    let description = ui.painter().layout(
        "Spin up a clean Minecraft instance or import your existing worlds from Prism, MultiMC, CurseForge, or Modrinth.".into(),
        regular_font(17.0 * scale),
        Color32::from_rgb(255, 239, 246),
        500.0 * scale,
    );
    let actions_y = desc_y + description.size().y + 24.0 * scale;
    ui.painter().galley_with_override_text_color(
        Pos2::new(x, desc_y + 2.0),
        description.clone(),
        Color32::from_rgba_unmultiplied(18, 6, 20, 180),
    );
    ui.painter()
        .galley(Pos2::new(x, desc_y), description, Color32::WHITE);

    let actions = Rect::from_min_max(Pos2::new(x, actions_y), r.max);
    ui.scope_builder(egui::UiBuilder::new().max_rect(actions), |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0 * scale;
            if accent_cta_button(
                ui,
                &palette,
                "New instance",
                Some(Icon::Plus),
                Vec2::new(177.0, 50.0) * scale,
                18.0 * scale,
                15.0 * scale,
                true,
            )
            .clicked()
            {
                app.open_new_instance();
            }
            if clear_glass_button(
                ui,
                "Import launcher",
                Icon::Download,
                Vec2::new(184.0, 50.0) * scale,
                18.0 * scale,
                15.0 * scale,
            )
            .clicked()
            {
                app.open_import_dialog();
            }
            if clear_glass_button(
                ui,
                "Discover",
                Icon::Compass,
                Vec2::new(142.0, 50.0) * scale,
                18.0 * scale,
                15.0 * scale,
            )
            .clicked()
            {
                app.navigate(Page::Discover);
            }
        });
    });
}

pub fn format_playtime(secs: u64) -> String {
    if secs < 60 {
        return "Just started".into();
    }
    let hours = secs / 3600;
    let mins = (secs % 3600) / 60;
    if hours > 0 {
        format!("{hours}h {mins}m")
    } else {
        format!("{mins}m")
    }
}

pub fn truncate_to_width(ui: &Ui, text: &str, font: egui::FontId, max_w: f32) -> String {
    let full = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE);
    if full.size().x <= max_w {
        return text.to_string();
    }
    let mut s = text.to_string();
    while !s.is_empty() {
        s.pop();
        let test = format!("{s}…");
        if ui
            .painter()
            .layout_no_wrap(test.clone(), font.clone(), Color32::WHITE)
            .size()
            .x
            <= max_w
        {
            return test;
        }
    }
    "…".into()
}
