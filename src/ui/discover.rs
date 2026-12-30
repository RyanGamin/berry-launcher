//! Discover tab — matching Berry liquid-glass Modrinth & CurseForge browser.

use std::collections::HashSet;

use egui::{
    Align, Align2, Color32, CursorIcon, Event, Id, Layout, MouseWheelUnit, Pos2, Rect, ScrollArea,
    Sense, Ui, Vec2,
};

use crate::api::modrinth::{SearchHit, SearchResponse};
use crate::gpu::{paint_liquid_glass, GlassKind};
use crate::ui::app::BerryApp;
use crate::ui::home::truncate_to_width;
use crate::ui::icons::{self, Icon};
use crate::ui::motion::{EasedScroll, POINT_SCROLL_MULTIPLIER};
use crate::ui::widgets::{
    accent_cta_button, bold_font, glass_button, glass_chip, glass_segmented_control,
    glass_text_input, hover_anim, paint_shadow_text, regular_font,
};

pub const PROJECT_TYPES: [(&str, &str); 5] = [
    ("Mods", "mod"),
    ("Modpacks", "modpack"),
    ("Resource Packs", "resourcepack"),
    ("Shaders", "shader"),
    ("Data Packs", "datapack"),
];

pub const RESULT_BATCH_SIZE: u32 = 20;

#[derive(Default)]
pub struct Feed {
    pub hits: Vec<SearchHit>,
    pub loading: bool,
    pub error: Option<String>,
    pub next_offset: Option<u32>,
    pub scroll: EasedScroll,
    pub seq: u64,
    seen: HashSet<String>,
}

impl Feed {
    pub fn reset(&mut self) {
        self.hits.clear();
        self.seen.clear();
        self.next_offset = Some(0);
        self.scroll.snap(0.0);
    }

    pub fn receive(&mut self, seq: u64, offset: u32, result: Result<SearchResponse, String>) {
        if seq != self.seq {
            return;
        }
        self.loading = false;
        let reply = match result {
            Ok(reply) => reply,
            Err(message) => {
                self.error = Some(message);
                return;
            }
        };
        let count = reply.hits.len() as u32;
        let next = offset.saturating_add(count);
        self.next_offset =
            (count > 0 && reply.offset == offset && next < reply.total_hits).then_some(next);
        self.hits.extend(
            reply
                .hits
                .into_iter()
                .filter(|hit| self.seen.insert(hit.project_id.clone())),
        );
    }
}

pub fn draw(app: &mut BerryApp, ui: &mut Ui, rect: Rect, alpha: f32, offset_x: f32) {
    let palette = app.current_palette;
    let r = rect.translate(Vec2::new(offset_x, 0.0));
    ui.set_opacity(alpha);

    if !app.discover_initialized && ui.is_enabled() {
        app.restart_discover();
    }

    ui.allocate_ui_at_rect(r, |ui| {
        // Editorial header + gliding Modrinth / CurseForge source switcher
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("MODRINTH & CURSEFORGE")
                        .font(bold_font(12.0))
                        .color(palette.kicker_c32()),
                );
                paint_shadow_text(
                    ui.painter(),
                    Pos2::new(r.min.x, r.min.y + 18.0),
                    Align2::LEFT_TOP,
                    "Discover",
                    bold_font(44.0),
                    Color32::WHITE,
                    125,
                );
                ui.add_space(50.0);
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let src_items = [("Modrinth", None), ("CurseForge", None)];
                let sel_src = if app.discover_source == "curseforge" {
                    1
                } else {
                    0
                };
                if let Some(ns) = glass_segmented_control(
                    ui,
                    Id::new("disc_source"),
                    &palette,
                    &src_items,
                    sel_src,
                    44.0,
                    14.0,
                    18.0,
                    None,
                    0.30,
                ) {
                    app.discover_source = if ns == 1 {
                        "curseforge".into()
                    } else {
                        "modrinth".into()
                    };
                    app.restart_discover();
                }
            });
        });

        ui.add_space(8.0);

        // Search input + Search button + project type pills
        let mut submit = false;
        ui.horizontal(|ui| {
            let sw = (r.width() - 130.0).max(200.0);
            let resp = glass_text_input(
                ui,
                Id::new("disc_search"),
                &mut app.discover_query,
                "Search mods, modpacks, shaders, resource packs…",
                sw,
                46.0,
                Some(Icon::Search),
                &palette,
            );
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                submit = true;
            }
            ui.add_space(10.0);
            if accent_cta_button(
                ui,
                &palette,
                "Search",
                None,
                Vec2::new(112.0, 46.0),
                16.0,
                14.5,
                true,
            )
            .clicked()
            {
                submit = true;
            }
        });
        if submit {
            app.restart_discover();
        }

        ui.add_space(12.0);

        ui.horizontal(|ui| {
            let type_items: Vec<(&str, Option<Icon>)> =
                PROJECT_TYPES.iter().map(|(l, _)| (*l, None)).collect();
            if let Some(nt) = glass_segmented_control(
                ui,
                Id::new("disc_type"),
                &palette,
                &type_items,
                app.discover_type_idx,
                40.0,
                13.0,
                14.0,
                None,
                0.30,
            ) {
                app.discover_type_idx = nt;
                app.restart_discover();
            }
            ui.add_space(10.0);
            // Sort pill selector
            let sort_items = [
                ("Relevance", None),
                ("Downloads", None),
                ("Updated", None),
                ("Newest", None),
            ];
            if let Some(ns) = glass_segmented_control(
                ui,
                Id::new("disc_sort"),
                &palette,
                &sort_items,
                app.discover_sort_idx,
                40.0,
                12.5,
                11.0,
                None,
                0.30,
            ) {
                app.discover_sort_idx = ns;
                app.restart_discover();
            }
        });

        ui.add_space(14.0);

        let height = (r.max.y - ui.cursor().min.y).max(1.0);
        draw_results(app, ui, alpha, height);
    });
}

fn draw_results(app: &mut BerryApp, ui: &mut Ui, alpha: f32, height: f32) {
    const CARD_HEIGHT: f32 = 114.0;
    const GAP: f32 = 14.0;
    let count = app.discover_feed.hits.len();
    let cols = if ui.available_width() >= 1060.0 { 2 } else { 1 };
    let card_rows = count.div_ceil(cols);
    let footer = count == 0 || app.discover_feed.next_offset.is_some();
    let rows = card_rows + usize::from(footer);
    let max_offset = (rows as f32 * (CARD_HEIGHT + GAP) - GAP - height).max(0.0);
    let bounds = Rect::from_min_size(ui.cursor().min, Vec2::new(ui.available_width(), height));

    let mut direct = 0.0;
    let mut eased = 0.0;
    let interactive = ui.is_enabled();
    if interactive && ui.rect_contains_pointer(bounds) {
        let keyboard = !ui.ctx().wants_keyboard_input();
        let line_scroll_speed = ui.ctx().options(|options| options.line_scroll_speed);
        ui.ctx().input_mut(|input| {
            // Use native deltas so the default ScrollArea easing never runs on top of ours.
            input.smooth_scroll_delta = Vec2::ZERO;
            for event in &input.events {
                if let Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                } = event
                {
                    if modifiers.shift || modifiers.command || modifiers.ctrl || modifiers.mac_cmd {
                        continue;
                    }
                    match unit {
                        MouseWheelUnit::Point if delta.y.abs() <= 8.0 * POINT_SCROLL_MULTIPLIER => {
                            direct -= delta.y;
                        }
                        MouseWheelUnit::Point => eased -= delta.y,
                        MouseWheelUnit::Line => eased -= delta.y * line_scroll_speed,
                        MouseWheelUnit::Page => eased -= delta.y * height,
                    }
                }
            }
            if keyboard && input.consume_key(egui::Modifiers::NONE, egui::Key::PageDown) {
                eased += height * 0.9;
            }
            if keyboard && input.consume_key(egui::Modifiers::NONE, egui::Key::PageUp) {
                eased -= height * 0.9;
            }
        });
    }
    let dt = ui.input(|input| input.unstable_dt);
    if interactive
        && app
            .discover_feed
            .scroll
            .advance(direct, eased, max_offset, dt)
    {
        ui.ctx().request_repaint();
    }
    let animated_offset = app.discover_feed.scroll.offset;

    let response = ui
        .scope(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(GAP);
            ScrollArea::vertical()
                .id_salt("disc_scroll")
                .max_height(height)
                .auto_shrink([false, false])
                .drag_to_scroll(false)
                .vertical_scroll_offset(animated_offset)
                .show_rows(ui, CARD_HEIGHT, rows, |ui, visible_rows| {
                    let width = (ui.available_width() - GAP * (cols - 1) as f32) / cols as f32;
                    for row in visible_rows {
                        if row == card_rows {
                            draw_feed_status(app, ui);
                            continue;
                        }
                        ui.horizontal(|ui| {
                            for index in row * cols..((row + 1) * cols).min(count) {
                                let hit = app.discover_feed.hits[index].clone();
                                ui.push_id(&hit.project_id, |ui| {
                                    draw_card(app, ui, &hit, width, alpha)
                                });
                            }
                        });
                    }
                })
        })
        .inner;

    if interactive {
        let actual_offset = response.state.offset.y;
        if (actual_offset - animated_offset).abs() > 0.5 {
            // A scrollbar drag is authoritative and cancels the current animation.
            app.discover_feed.scroll.snap(actual_offset);
        }
        let remaining = response.content_size.y - response.inner_rect.height() - actual_offset;
        if app.discover_feed.error.is_none()
            && app.discover_feed.next_offset.is_some()
            && remaining < height * 0.65
        {
            app.load_more_discover();
        }
    }
}

fn draw_feed_status(app: &mut BerryApp, ui: &mut Ui) {
    let palette = app.current_palette;
    if let Some(error) = app.discover_feed.error.as_deref() {
        ui.label(
            egui::RichText::new(format!("Couldn’t load projects. {error}"))
                .color(palette.soft_c32(0.90)),
        );
        if glass_button(
            ui,
            "Retry",
            Some(Icon::Refresh),
            Vec2::new(104.0, 32.0),
            15.0,
            13.0,
            0.3,
            true,
        )
        .clicked()
        {
            app.load_more_discover();
        }
    } else if app.discover_feed.loading || app.discover_feed.next_offset.is_some() {
        ui.label(egui::RichText::new("Loading projects…").color(palette.soft_c32(0.85)));
    } else {
        ui.label(egui::RichText::new("No projects found.").color(palette.soft_c32(0.85)));
    }
}

fn draw_card(app: &mut BerryApp, ui: &mut Ui, hit: &SearchHit, cw: f32, alpha: f32) {
    let palette = app.current_palette;
    let (cr, resp) = ui.allocate_exact_size(Vec2::new(cw, 114.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let hov = hover_anim(ui.ctx(), resp.id, resp.hovered());
    let dr = cr.translate(Vec2::new(0.0, -hov * 2.0));
    paint_liquid_glass(
        ui.painter(),
        dr,
        20.0,
        GlassKind::HoverTile,
        hov,
        0.0,
        alpha,
        0.28,
        0.74,
    );

    let ir = Rect::from_min_size(
        Pos2::new(dr.min.x + 16.0, dr.center().y - 34.0),
        Vec2::splat(68.0),
    );
    let mut drew_icon = false;
    if let Some(url) = &hit.icon_url {
        if !url.is_empty() {
            if let Some(tex) = app.art.get_or_load(
                &format!("proj:{}", hit.project_id),
                url,
                &app.state.http,
                app.rt.handle(),
                &app.tx,
                false,
            ) {
                crate::ui::art::paint_squircle_icon(ui.painter(), tex.id(), ir, 0.0);
                drew_icon = true;
            }
        }
    }
    if !drew_icon {
        ui.painter()
            .rect_filled(ir, 14.0, palette.primary_c32().gamma_multiply(0.22));
        icons::draw(
            ui.painter(),
            ir.shrink(18.0),
            Icon::Cube,
            palette.soft_c32(0.85),
            2.0,
        );
    }

    let tx = ir.max.x + 14.0;
    let tw = (dr.max.x - tx - 108.0).max(80.0);
    let title = truncate_to_width(ui, &hit.title, bold_font(16.5), tw);
    paint_shadow_text(
        ui.painter(),
        Pos2::new(tx, dr.min.y + 18.0),
        Align2::LEFT_TOP,
        title,
        bold_font(16.5),
        Color32::WHITE,
        110,
    );
    let desc = truncate_to_width(ui, &hit.description, regular_font(12.5), tw + 80.0);
    ui.painter().text(
        Pos2::new(tx, dr.min.y + 44.0),
        Align2::LEFT_TOP,
        desc,
        regular_font(12.5),
        palette.soft_c32(0.84),
    );
    let dl = format_downloads(hit.downloads);
    let meta = format!("by {} · {dl} downloads", hit.author);
    ui.painter().text(
        Pos2::new(tx, dr.min.y + 74.0),
        Align2::LEFT_TOP,
        truncate_to_width(ui, &meta, regular_font(11.5), tw),
        regular_font(11.5),
        palette.soft_c32(0.68),
    );

    // Small type chip & Install action
    let br = Rect::from_min_size(
        Pos2::new(dr.max.x - 98.0, dr.min.y + 18.0),
        Vec2::new(84.0, 26.0),
    );
    {
        let mut content = ui.new_child(egui::UiBuilder::new().max_rect(br));
        let ui = &mut content;
        glass_chip(
            ui,
            project_type_label(&hit.project_type),
            palette.primary_c32().gamma_multiply(0.26),
            palette.soft_c32(0.95),
        );
    }
    let btn_r = Rect::from_min_size(
        Pos2::new(dr.max.x - 98.0, dr.max.y - 44.0),
        Vec2::new(84.0, 30.0),
    );
    {
        let mut content = ui.new_child(egui::UiBuilder::new().max_rect(btn_r));
        let ui = &mut content;
        if accent_cta_button(
            ui,
            &palette,
            "Install",
            None,
            Vec2::new(84.0, 30.0),
            15.0,
            12.5,
            true,
        )
        .clicked()
        {
            app.open_install_dialog(
                hit.project_id.clone(),
                hit.title.clone(),
                hit.project_type.clone(),
            );
        }
    }

    if resp.clicked() {
        app.open_project_detail(&hit.project_id);
    }
}

pub fn project_type_label(project_type: &str) -> &str {
    if project_type == "mod" {
        "MOD"
    } else {
        project_type
    }
}

pub fn format_downloads(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feed_appends_unique_results_and_ignores_an_old_search() {
        fn batch(offset: u32, ids: &[&str]) -> Result<SearchResponse, String> {
            Ok(SearchResponse {
                hits: ids
                    .iter()
                    .map(|id| {
                        serde_json::from_value(serde_json::json!({
                            "project_id": id, "project_type": "mod", "slug": id,
                            "title": id, "author": "", "description": ""
                        }))
                        .unwrap()
                    })
                    .collect(),
                offset,
                limit: 2,
                total_hits: 4,
            })
        }

        let mut feed = Feed {
            seq: 1,
            ..Feed::default()
        };
        feed.reset();
        feed.receive(1, 0, batch(0, &["a", "b"]));
        assert_eq!(feed.next_offset, Some(2));
        feed.seq = 2;
        feed.receive(2, 2, Err("network failure".into()));
        assert_eq!(feed.next_offset, Some(2));
        assert_eq!(feed.hits.len(), 2);
        feed.seq = 3;
        feed.receive(3, 2, batch(2, &["b", "c"]));
        assert_eq!(feed.hits.len(), 3);
        assert_eq!(feed.hits[2].project_id, "c");
        assert_eq!(feed.next_offset, None);

        feed.reset();
        feed.seq = 4;
        feed.loading = true;
        feed.receive(3, 2, batch(2, &["b", "c"]));
        assert!(feed.hits.is_empty());
        assert!(feed.loading);
    }
}
