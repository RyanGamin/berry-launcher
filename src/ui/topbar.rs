//! Floating Berry topbar: Luminous Glass Strawberry Block brand, mathematically
//! centered spring-gliding nav pill (`Home`, `Library`, `Discover`), Settings cog,
//! Player Account pill, compact frameless window controls, and drag-to-move.

use egui::{
    Align, Color32, CursorIcon, Id, Layout, Pos2, Rect, Sense, Stroke, Ui, Vec2, ViewportCommand,
};

use crate::gpu::{paint_liquid_glass, GlassKind};
use crate::ui::app::{BerryApp, Page, PageKind};
use crate::ui::icons::{self, Icon};
use crate::ui::widgets::{
    bold_font, glass_icon_button, glass_segments, hover_anim, paint_shadow_text, regular_font,
};

pub fn draw(app: &mut BerryApp, ui: &mut Ui, bar_rect: Rect) {
    let palette = app.current_palette;

    // Left: transparent strawberry icon and two-weight wordmark.
    let brand_rect = Rect::from_min_size(
        Pos2::new(bar_rect.min.x, bar_rect.center().y - 24.0),
        Vec2::new(222.0, 48.0),
    );
    let brand_resp = ui.interact(brand_rect, Id::new("berry_brand_btn"), Sense::click());
    if brand_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let bhov = hover_anim(ui.ctx(), brand_resp.id, brand_resp.hovered());
    let logo_rect = Rect::from_min_size(
        Pos2::new(brand_rect.min.x, brand_rect.center().y - 21.0 - bhov * 1.5),
        Vec2::splat(42.0),
    );
    ui.painter().image(
        app.art.logo.id(),
        logo_rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
    let berry_label = paint_shadow_text(
        ui.painter(),
        Pos2::new(logo_rect.max.x + 11.0, brand_rect.center().y),
        egui::Align2::LEFT_CENTER,
        "Berry",
        bold_font(26.0),
        Color32::from_rgb(255, 250, 253),
        135,
    );
    paint_shadow_text(
        ui.painter(),
        Pos2::new(
            logo_rect.max.x + 18.0 + berry_label.width(),
            brand_rect.center().y,
        ),
        egui::Align2::LEFT_CENTER,
        "Launcher",
        regular_font(26.0),
        Color32::from_rgb(255, 250, 253),
        135,
    );
    if brand_resp.clicked() {
        app.navigate(Page::Home);
    }

    // 3. Exact center: Floating spring-gliding nav pill (`Home | Library | Discover`)
    let nav_items = [
        ("Home", Some(Icon::Home)),
        ("Library", Some(Icon::Library)),
        ("Discover", Some(Icon::Compass)),
    ];
    let sel = match app.page_kind() {
        PageKind::Home => 0,
        PageKind::Library | PageKind::InstanceDetail => 1,
        PageKind::Discover | PageKind::ProjectDetail => 2,
    };
    let font = bold_font(14.5);
    let pad_x = 20.0;
    let gap = 5.0;
    let inner_pad = 5.0;
    let nav_w: f32 = nav_items
        .iter()
        .map(|(lbl, _)| {
            let g = ui
                .painter()
                .layout_no_wrap((*lbl).to_string(), font.clone(), Color32::WHITE);
            14.5 * 1.15 + 8.0 + g.size().x + pad_x * 2.0
        })
        .sum::<f32>()
        + gap * 2.0
        + inner_pad * 2.0;
    let nav_rect = Rect::from_center_size(bar_rect.center(), Vec2::new(nav_w, 50.0));
    ui.allocate_ui_at_rect(nav_rect, |ui| {
        if let Some(idx) = glass_segments(
            ui,
            Id::new("berry_top_nav"),
            &palette,
            &nav_items,
            sel,
            50.0,
            14.5,
            pad_x,
            None,
            0.28,
            true,
        ) {
            let target = match idx {
                0 => Page::Home,
                1 => Page::Library,
                _ => Page::Discover,
            };
            app.navigate(target);
        }
    });

    // 4. Right: Settings cog + Account pill + sleek glass window controls
    let right_rect = Rect::from_min_max(
        Pos2::new(nav_rect.max.x + 12.0, bar_rect.min.y),
        bar_rect.max,
    );
    let right_controls_left = ui
        .allocate_ui_at_rect(right_rect, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // Compact window controls (`—`, `□`, `×`) wrapped in a tiny frosted cluster
                let is_max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
                let wc_rect = ui
                    .allocate_exact_size(Vec2::new(108.0, 38.0), Sense::hover())
                    .0;
                paint_liquid_glass(
                    ui.painter(),
                    wc_rect,
                    19.0,
                    GlassKind::Panel,
                    0.0,
                    0.0,
                    1.0,
                    0.28,
                    0.78,
                );

                let btn_sz = Vec2::new(32.0, 30.0);
                let close_r = Rect::from_center_size(
                    Pos2::new(wc_rect.max.x - 19.0, wc_rect.center().y),
                    btn_sz,
                );
                let max_r = Rect::from_center_size(
                    Pos2::new(wc_rect.center().x, wc_rect.center().y),
                    btn_sz,
                );
                let min_r = Rect::from_center_size(
                    Pos2::new(wc_rect.min.x + 19.0, wc_rect.center().y),
                    btn_sz,
                );

                let min_resp = ui.interact(min_r, Id::new("wc_min"), Sense::click());
                let max_resp = ui.interact(max_r, Id::new("wc_max"), Sense::click());
                let close_resp = ui.interact(close_r, Id::new("wc_close"), Sense::click());
                for resp in [&min_resp, &max_resp, &close_resp] {
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                }
                let mh = hover_anim(ui.ctx(), min_resp.id, min_resp.hovered());
                let xh = hover_anim(ui.ctx(), max_resp.id, max_resp.hovered());
                let ch = hover_anim(ui.ctx(), close_resp.id, close_resp.hovered());
                if mh > 0.01 {
                    ui.painter().circle_filled(
                        min_r.center(),
                        13.0,
                        Color32::from_rgba_unmultiplied(255, 255, 255, (mh * 36.0) as u8),
                    );
                }
                if xh > 0.01 {
                    ui.painter().circle_filled(
                        max_r.center(),
                        13.0,
                        Color32::from_rgba_unmultiplied(255, 255, 255, (xh * 36.0) as u8),
                    );
                }
                if ch > 0.01 {
                    ui.painter().circle_filled(
                        close_r.center(),
                        13.0,
                        Color32::from_rgba_unmultiplied(255, 92, 128, (ch * 175.0) as u8),
                    );
                }
                let fg = Color32::from_rgba_unmultiplied(255, 250, 253, 232);
                ui.painter().line_segment(
                    [
                        min_r.center() + Vec2::new(-5.0, 0.5),
                        min_r.center() + Vec2::new(5.0, 0.5),
                    ],
                    Stroke::new(1.5_f32, fg),
                );
                let sq = Rect::from_center_size(max_r.center(), Vec2::splat(9.5));
                ui.painter().rect_stroke(
                    sq,
                    1.8,
                    Stroke::new(1.4_f32, fg),
                    egui::StrokeKind::Middle,
                );
                icons::draw(
                    ui.painter(),
                    Rect::from_center_size(close_r.center(), Vec2::splat(13.0)),
                    Icon::Close,
                    fg,
                    2.3,
                );
                if min_resp.clicked() {
                    ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
                }
                if max_resp.clicked() {
                    ui.ctx()
                        .send_viewport_cmd(ViewportCommand::Maximized(!is_max));
                }
                if close_resp.clicked() {
                    ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                }

                ui.add_space(12.0);

                // Account pill
                let acct = app.active_account().cloned();
                let name = acct
                    .as_ref()
                    .map(|a| a.username.clone())
                    .unwrap_or_else(|| "Sign in".to_string());
                let name_g = ui
                    .painter()
                    .layout_no_wrap(name, bold_font(14.0), Color32::WHITE);
                let pill_w = (42.0 + name_g.size().x.min(110.0) + 40.0).max(118.0);
                let (acct_rect, acct_resp) =
                    ui.allocate_exact_size(Vec2::new(pill_w, 48.0), Sense::click());
                if acct_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let ahov = hover_anim(ui.ctx(), acct_resp.id, acct_resp.hovered());
                paint_liquid_glass(
                    ui.painter(),
                    acct_rect.translate(Vec2::new(0.0, -ahov * 1.4)),
                    24.0,
                    GlassKind::Panel,
                    ahov,
                    0.0,
                    1.0,
                    0.30,
                    0.76,
                );
                let av_rect = Rect::from_min_size(
                    Pos2::new(
                        acct_rect.min.x + 8.0,
                        acct_rect.center().y - 16.0 - ahov * 1.4,
                    ),
                    Vec2::splat(32.0),
                );
                let mut drew_skin = false;
                if let Some(a) = &acct {
                    if let Some(skin_url) = &a.skin_url {
                        let key = format!("acct:{}", a.uuid);
                        if let Some(tex) = app.art.get_or_load(
                            &key,
                            skin_url,
                            &app.state.http,
                            app.rt.handle(),
                            &app.tx,
                            true,
                        ) {
                            ui.painter().image(
                                tex.id(),
                                av_rect,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                            drew_skin = true;
                        }
                    }
                }
                if !drew_skin {
                    ui.painter().rect_filled(
                        av_rect,
                        8.0,
                        palette.primary_c32().gamma_multiply(0.30),
                    );
                    icons::draw(
                        ui.painter(),
                        av_rect.shrink(6.0),
                        Icon::User,
                        Color32::WHITE,
                        2.0,
                    );
                }
                let tx_pos = Pos2::new(
                    av_rect.max.x + 9.0,
                    acct_rect.center().y - name_g.size().y * 0.5 - ahov * 1.4,
                );
                ui.painter()
                    .galley(tx_pos, name_g, Color32::from_rgb(255, 250, 253));
                let chev_r = Rect::from_center_size(
                    Pos2::new(acct_rect.max.x - 18.0, acct_rect.center().y - ahov * 1.4),
                    Vec2::splat(14.0),
                );
                icons::draw(
                    ui.painter(),
                    chev_r,
                    Icon::ChevronDown,
                    palette.soft_c32(0.88),
                    2.3,
                );
                if acct_resp.clicked() {
                    app.account_menu_open = !app.account_menu_open;
                }

                ui.add_space(10.0);

                // Settings cog circular glass button
                let settings = glass_icon_button(
                    ui,
                    Icon::Settings,
                    48.0,
                    24.0,
                    Color32::WHITE,
                    0.30,
                    "Settings",
                );
                if settings.clicked() {
                    app.settings_open = true;
                }
                settings.rect.min.x
            })
            .inner
        })
        .inner;

    // Keep native drag hitboxes out of the controls. A drag-only widget behind
    // the tabs can grab the pointer on press and cancel the tab's click.
    let drag_gaps = [
        (brand_rect.max.x, nav_rect.min.x),
        (nav_rect.max.x, right_controls_left),
    ];
    for (index, (left, right)) in drag_gaps.into_iter().enumerate() {
        let gap = Rect::from_min_max(
            Pos2::new(left + 4.0, bar_rect.min.y),
            Pos2::new(right - 4.0, bar_rect.max.y),
        );
        if gap.width() <= 0.0 {
            continue;
        }
        let response = ui.interact(
            gap,
            Id::new(("berry_topbar_drag", index)),
            Sense::click_and_drag(),
        );
        if response.drag_started_by(egui::PointerButton::Primary) {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if response.double_clicked_by(egui::PointerButton::Primary) {
            let is_max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::Maximized(!is_max));
        }
    }
}
