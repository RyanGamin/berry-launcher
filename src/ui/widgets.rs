//! Berry Liquid Glass widget kit.
//!
//! Every surface renders through our custom WGSL `LiquidGlassCallback` SDF shader
//! with zero `egui` frame borders or focus outline rings — eliminating double-rounding
//! artifacts completely.

use egui::{
    Align, Align2, Color32, CursorIcon, FontFamily, FontId, Id, LayerId, Layout, Order, Pos2, Rect,
    Sense, Stroke, Ui, UiBuilder, Vec2,
};

use crate::appearance::AccentPalette;
use crate::gpu::{paint_liquid_glass, paint_liquid_pill, GlassKind};
use crate::ui::icons::{self, Icon};
use crate::ui::motion::Spring1D;

pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("DMSansBold".into()))
}

pub fn regular_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn mono_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

/// Crisp drop-shadowed white headline text legible over vibrant glass & sky.
pub fn paint_shadow_text(
    painter: &egui::Painter,
    pos: Pos2,
    align: Align2,
    text: impl Into<String>,
    font: FontId,
    color: Color32,
    shadow_alpha: u8,
) -> Rect {
    let s = text.into();
    let shadow = Color32::from_rgba_unmultiplied(18, 6, 20, shadow_alpha);
    painter.text(pos + Vec2::new(0.0, 2.0), align, &s, font.clone(), shadow);
    painter.text(pos, align, s, font, color)
}

pub fn muted_text(palette: &AccentPalette, alpha: f32) -> Color32 {
    palette.soft_c32(alpha)
}

/// Smoothly hover-animated float `0.0..=1.0` stored per widget ID.
pub fn hover_anim(ctx: &egui::Context, id: Id, active: bool) -> f32 {
    let key = id.with("hover_spring");
    let dt = ctx.input(|i| i.unstable_dt).min(1.0 / 30.0);
    let mut spring = ctx
        .data(|d| d.get_temp::<Spring1D>(key))
        .unwrap_or_else(|| Spring1D::new(0.0, 450.0, 30.0));
    spring.target = if active { 1.0 } else { 0.0 };
    if spring.update(dt) {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(key, spring));
    spring.value.clamp(0.0, 1.0)
}

fn button_pose(rect: Rect, response: &egui::Response, hover: f32, enabled: bool) -> Rect {
    let target = if enabled && response.is_pointer_button_down_on() {
        1.0
    } else {
        0.0
    };
    let press = response
        .ctx
        .animate_value_with_time(response.id.with("press"), target, 0.075);
    let center = rect.center() + Vec2::new(0.0, -2.5 * hover + 3.5 * press);
    let size = rect.size() * (1.0 + 0.025 * hover - 0.065 * press);
    Rect::from_center_size(center, size)
}

/// Luminous refractive primary CTA (`Play`, `Save changes`, `Sign in`, `+ New instance`).
pub fn accent_cta_button(
    ui: &mut Ui,
    palette: &AccentPalette,
    label: &str,
    icon: Option<Icon>,
    size: Vec2,
    radius: f32,
    font_size: f32,
    enabled: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(
        size,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if resp.hovered() && enabled {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let hov = if enabled {
        hover_anim(ui.ctx(), resp.id, resp.hovered())
    } else {
        0.0
    };
    let draw_rect = button_pose(rect, &resp, hov, enabled);

    paint_liquid_glass(
        ui.painter(),
        draw_rect,
        radius,
        GlassKind::AccentCta,
        hov,
        if enabled { 1.0 } else { 0.3 },
        if enabled { 1.0 } else { 0.55 },
        0.0,
        0.48,
    );

    let fg = palette.text_on_accent();
    let fg = if enabled { fg } else { fg.gamma_multiply(0.6) };
    let font = bold_font(font_size);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), fg);
    let icon_sz = if icon.is_some() {
        font_size * 1.05
    } else {
        0.0
    };
    let gap = if icon.is_some() { 9.0 } else { 0.0 };
    let total_w = icon_sz + gap + galley.size().x;
    let start_x = draw_rect.center().x - total_w * 0.5;
    if let Some(ic) = icon {
        let ir = Rect::from_center_size(
            Pos2::new(start_x + icon_sz * 0.5, draw_rect.center().y),
            Vec2::splat(icon_sz),
        );
        icons::draw(ui.painter(), ir, ic, fg, 2.2);
    }
    ui.painter().galley(
        Pos2::new(
            start_x + icon_sz + gap,
            draw_rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        fg,
    );
    resp
}

/// Secondary transparent frosted glass button with optional icon.
pub fn glass_button(
    ui: &mut Ui,
    label: &str,
    icon: Option<Icon>,
    size: Vec2,
    radius: f32,
    font_size: f32,
    tint: f32,
    enabled: bool,
) -> egui::Response {
    secondary_glass_button(
        ui,
        label,
        icon,
        size,
        radius,
        font_size,
        tint,
        enabled,
        GlassKind::Panel,
    )
}

pub fn clear_glass_button(
    ui: &mut Ui,
    label: &str,
    icon: Icon,
    size: Vec2,
    radius: f32,
    font_size: f32,
) -> egui::Response {
    secondary_glass_button(
        ui,
        label,
        Some(icon),
        size,
        radius,
        font_size,
        0.0,
        true,
        GlassKind::ClearAction,
    )
}

#[allow(clippy::too_many_arguments)]
fn secondary_glass_button(
    ui: &mut Ui,
    label: &str,
    icon: Option<Icon>,
    size: Vec2,
    radius: f32,
    font_size: f32,
    tint: f32,
    enabled: bool,
    kind: GlassKind,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(
        size,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if resp.hovered() && enabled {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let hov = if enabled {
        hover_anim(ui.ctx(), resp.id, resp.hovered())
    } else {
        0.0
    };
    let draw_rect = button_pose(rect, &resp, hov, enabled);

    paint_liquid_glass(
        ui.painter(),
        draw_rect,
        radius,
        kind,
        hov,
        0.0,
        if enabled { 1.0 } else { 0.5 },
        tint,
        0.72,
    );

    let fg = if enabled {
        Color32::from_rgb(255, 250, 253)
    } else {
        Color32::from_rgba_unmultiplied(255, 250, 253, 140)
    };
    let font = bold_font(font_size);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, fg);
    let icon_sz = if icon.is_some() {
        font_size * 1.08
    } else {
        0.0
    };
    let gap = if icon.is_some() && !label.is_empty() {
        8.0
    } else {
        0.0
    };
    let total_w = icon_sz + gap + galley.size().x;
    let start_x = draw_rect.center().x - total_w * 0.5;
    if let Some(ic) = icon {
        let ir = Rect::from_center_size(
            Pos2::new(start_x + icon_sz * 0.5, draw_rect.center().y),
            Vec2::splat(icon_sz),
        );
        icons::draw(ui.painter(), ir, ic, fg, 2.0);
    }
    if !label.is_empty() {
        ui.painter().galley(
            Pos2::new(
                start_x + icon_sz + gap,
                draw_rect.center().y - galley.size().y * 0.5,
            ),
            galley,
            fg,
        );
    }
    resp
}

/// Circular or rounded-square frosted glass icon button (zero focus outline ring!).
pub fn glass_icon_button(
    ui: &mut Ui,
    icon: Icon,
    diameter: f32,
    radius: f32,
    icon_color: Color32,
    tint: f32,
    tooltip: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let hov = hover_anim(ui.ctx(), resp.id, resp.hovered());
    let draw_rect = button_pose(rect, &resp, hov, true);

    paint_liquid_glass(
        ui.painter(),
        draw_rect,
        radius,
        GlassKind::Panel,
        hov,
        0.0,
        1.0,
        tint,
        0.72,
    );
    let ir = Rect::from_center_size(draw_rect.center(), Vec2::splat(diameter * 0.44));
    icons::draw(ui.painter(), ir, icon, icon_color, 2.1);
    if !tooltip.is_empty() {
        resp.on_hover_text(tooltip)
    } else {
        resp
    }
}

/// Spring-gliding liquid-glass segmented tab bar (used for topbar nav,
/// Library loader filters, Discover source/type pills, and Sign-In switcher).
pub fn glass_segmented_control(
    ui: &mut Ui,
    id: Id,
    palette: &AccentPalette,
    items: &[(&str, Option<Icon>)],
    selected: usize,
    height: f32,
    font_size: f32,
    pad_x: f32,
    equal_width: Option<f32>,
    tint_track: f32,
) -> Option<usize> {
    glass_segments(
        ui,
        id,
        palette,
        items,
        selected,
        height,
        font_size,
        pad_x,
        equal_width,
        tint_track,
        false,
    )
}

pub fn glass_segments(
    ui: &mut Ui,
    id: Id,
    palette: &AccentPalette,
    items: &[(&str, Option<Icon>)],
    selected: usize,
    height: f32,
    font_size: f32,
    pad_x: f32,
    equal_width: Option<f32>,
    tint_track: f32,
    select_on_press: bool,
) -> Option<usize> {
    let font = bold_font(font_size);
    let mut widths = Vec::with_capacity(items.len());
    for (label, icon) in items {
        let g = ui
            .painter()
            .layout_no_wrap((*label).to_string(), font.clone(), Color32::WHITE);
        let iw = if icon.is_some() {
            font_size * 1.15 + 8.0
        } else {
            0.0
        };
        let w = equal_width.unwrap_or_else(|| iw + g.size().x + pad_x * 2.0);
        widths.push(w);
    }
    let gap = 5.0;
    let inner_pad = 5.0;
    let total_w: f32 =
        widths.iter().sum::<f32>() + gap * (items.len().saturating_sub(1) as f32) + inner_pad * 2.0;
    let (track_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, height), Sense::hover());

    // Single outer frosted track
    paint_liquid_glass(
        ui.painter(),
        track_rect,
        height * 0.5,
        GlassKind::Panel,
        0.0,
        0.0,
        1.0,
        tint_track,
        0.78,
    );

    // Compute target pill rect
    let mut x = track_rect.min.x + inner_pad;
    let mut item_rects = Vec::with_capacity(items.len());
    for w in &widths {
        item_rects.push(Rect::from_min_size(
            Pos2::new(x, track_rect.min.y + inner_pad),
            Vec2::new(*w, height - inner_pad * 2.0),
        ));
        x += *w + gap;
    }

    let sel_rect = item_rects[selected.min(item_rects.len().saturating_sub(1))];
    let dt = ui.input(|i| i.unstable_dt).clamp(0.0, 0.05);
    let (mut sx, mut sw) = ui.ctx().data_mut(|d| {
        (
            d.get_temp::<Spring1D>(id.with("px"))
                .unwrap_or_else(|| Spring1D::new(sel_rect.min.x - track_rect.min.x, 430.0, 38.0)),
            d.get_temp::<Spring1D>(id.with("pw"))
                .unwrap_or_else(|| Spring1D::new(sel_rect.width(), 430.0, 38.0)),
        )
    });
    sx.target = sel_rect.min.x - track_rect.min.x;
    sw.target = sel_rect.width();
    let moving_x = sx.update(dt);
    let moving_w = sw.update(dt);
    if moving_x || moving_w {
        ui.ctx().request_repaint();
    }
    ui.ctx().data_mut(|d| {
        d.insert_temp(id.with("px"), sx);
        d.insert_temp(id.with("pw"), sw);
    });

    let pill_rect = Rect::from_min_size(
        Pos2::new(track_rect.min.x + sx.value, track_rect.min.y + inner_pad),
        Vec2::new(sw.value.max(12.0), height - inner_pad * 2.0),
    );
    // A smaller rear volume lags the spring. The shader joins it to the pill
    // before deriving normals, so the seam participates in the same optics.
    let stretch = (sx.velocity.abs() / 1200.0).clamp(0.0, 1.0);
    let companion = (stretch > 0.04)
        .then(|| {
            let half_width = pill_rect.width() * 0.5;
            let height = pill_rect.height() * (0.28 + 0.23 * stretch);
            let x = pill_rect.center().x
                - sx.velocity.signum() * (half_width - height * 0.5 + 8.0 * stretch);
            Rect::from_center_size(
                Pos2::new(x, pill_rect.center().y),
                Vec2::new(height * 1.5, height),
            )
            .intersect(track_rect)
        })
        .filter(|rect| rect.is_positive());
    paint_liquid_pill(ui.painter(), pill_rect, companion);

    let mut clicked = None;
    let primary_press = select_on_press && ui.input(|input| input.pointer.primary_pressed());
    for (i, ((label, icon), r)) in items.iter().zip(item_rects.iter()).enumerate() {
        let resp = ui.interact(*r, id.with(("seg", i)), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if resp.clicked() || (primary_press && ui.is_enabled() && ui.rect_contains_pointer(*r)) {
            clicked = Some(i);
        }
        let is_sel = i == selected;
        let hov = hover_anim(ui.ctx(), resp.id, resp.hovered() && !is_sel);
        if hov > 0.01 && !is_sel {
            ui.painter().rect_filled(
                r.shrink((1.0 - hov) * 4.0).translate(Vec2::new(0.0, -hov)),
                r.height() * 0.5,
                palette.glow_c32(hov * 0.20),
            );
        }
        let fg = if is_sel {
            palette.text_on_accent()
        } else {
            Color32::from_rgba_unmultiplied(255, 250, 253, (215.0 + hov * 40.0) as u8)
        };
        let g = ui
            .painter()
            .layout_no_wrap((*label).to_string(), font.clone(), fg);
        let iw = if icon.is_some() {
            font_size * 1.15
        } else {
            0.0
        };
        let igap = if icon.is_some() { 7.0 } else { 0.0 };
        let tw = iw + igap + g.size().x;
        let ox = r.center().x - tw * 0.5;
        if let Some(ic) = icon {
            let ir = Rect::from_center_size(
                Pos2::new(ox + iw * 0.5, r.center().y - hov * 2.0),
                Vec2::splat(iw * (1.0 + hov * 0.08)),
            );
            icons::draw(ui.painter(), ir, *ic, fg, 2.0);
        }
        ui.painter().galley(
            Pos2::new(ox + iw + igap, r.center().y - g.size().y * 0.5),
            g,
            fg,
        );
    }

    clicked
}

/// Recessed single-contour glass text input (zero default egui strokes!).
pub fn glass_text_input(
    ui: &mut Ui,
    id: Id,
    text: &mut String,
    placeholder: &str,
    width: f32,
    height: f32,
    icon: Option<Icon>,
    palette: &AccentPalette,
) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let has_focus = ui.memory(|m| m.has_focus(id));
    let active =
        ui.ctx()
            .animate_value_with_time(id.with("foc"), if has_focus { 1.0 } else { 0.0 }, 0.16);
    paint_liquid_glass(
        ui.painter(),
        rect,
        (height * 0.34).min(16.0),
        GlassKind::SubtleInput,
        0.0,
        active,
        1.0,
        0.42,
        0.82,
    );

    let left_pad = if icon.is_some() { 38.0 } else { 14.0 };
    if let Some(ic) = icon {
        let ir = Rect::from_center_size(
            Pos2::new(rect.min.x + 20.0, rect.center().y),
            Vec2::splat(16.0),
        );
        icons::draw(ui.painter(), ir, ic, palette.soft_c32(0.80), 2.0);
    }

    let inner = Rect::from_min_max(
        Pos2::new(rect.min.x + left_pad, rect.min.y + 4.0),
        Pos2::new(rect.max.x - 12.0, rect.max.y - 4.0),
    );
    ui.put(
        inner,
        egui::TextEdit::singleline(text)
            .id(id)
            .frame(false)
            .text_color(Color32::from_rgb(255, 250, 253))
            .font(regular_font(14.5))
            .hint_text(
                egui::RichText::new(placeholder)
                    .color(palette.soft_c32(0.58))
                    .font(regular_font(14.5)),
            )
            .desired_width(inner.width())
            .vertical_align(Align::Center),
    )
}

/// Sleek accent-glowing range slider matching Berry's prototype sliders.
pub fn glass_slider(
    ui: &mut Ui,
    id: Id,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    palette: &AccentPalette,
) -> bool {
    let w = ui.available_width().max(120.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click_and_drag());
    let min = *range.start();
    let max = *range.end();
    let mut changed = false;
    if (resp.dragged() || resp.clicked()) && max > min {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t =
                ((pos.x - (rect.min.x + 10.0)) / (rect.width() - 20.0).max(1.0)).clamp(0.0, 1.0);
            let next = min + t * (max - min);
            if (next - *value).abs() > 0.01 {
                *value = next;
                changed = true;
            }
        }
    }
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let t = if max > min {
        ((*value - min) / (max - min)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let track_r = Rect::from_min_max(
        Pos2::new(rect.min.x + 4.0, rect.center().y - 4.0),
        Pos2::new(rect.max.x - 4.0, rect.center().y + 4.0),
    );
    ui.painter().rect_filled(
        track_r,
        4.0,
        Color32::from_rgba_unmultiplied(255, 255, 255, 42),
    );
    let knob_x = rect.min.x + 10.0 + t * (rect.width() - 20.0);
    let fill_r = Rect::from_min_max(track_r.min, Pos2::new(knob_x, track_r.max.y));
    ui.painter().rect_filled(fill_r, 4.0, palette.primary_c32());

    let hov = hover_anim(ui.ctx(), id, resp.hovered() || resp.dragged());
    let kr = 8.5 + hov * 2.0;
    let kc = Pos2::new(knob_x, rect.center().y);
    ui.painter()
        .circle_filled(kc, kr + 4.0, palette.glow_c32(0.28 + hov * 0.22));
    ui.painter()
        .circle_filled(kc, kr, Color32::from_rgb(255, 250, 253));
    ui.painter()
        .circle_stroke(kc, kr, Stroke::new(1.8_f32, palette.primary_c32()));
    changed
}

/// Smooth spring-animated glass toggle switch.
pub fn glass_switch(ui: &mut Ui, id: Id, on: &mut bool, palette: &AccentPalette) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(46.0, 26.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let mut changed = false;
    if resp.clicked() {
        *on = !*on;
        changed = true;
    }
    let t = ui
        .ctx()
        .animate_value_with_time(id.with("sw"), if *on { 1.0 } else { 0.0 }, 0.22);
    let off_col = Color32::from_rgba_unmultiplied(255, 255, 255, 46);
    let on_col = palette.primary_c32();
    let track = Color32::from_rgba_unmultiplied(
        (off_col.r() as f32 + (on_col.r() as f32 - off_col.r() as f32) * t) as u8,
        (off_col.g() as f32 + (on_col.g() as f32 - off_col.g() as f32) * t) as u8,
        (off_col.b() as f32 + (on_col.b() as f32 - off_col.b() as f32) * t) as u8,
        (110.0 + 145.0 * t) as u8,
    );
    ui.painter().rect_filled(rect, 13.0, track);
    ui.painter().rect_stroke(
        rect,
        13.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 80)),
        egui::StrokeKind::Inside,
    );
    let kx = rect.min.x + 13.0 + t * 20.0;
    let kc = Pos2::new(kx, rect.center().y);
    if t > 0.1 {
        ui.painter()
            .circle_filled(kc, 12.0, palette.glow_c32(0.32 * t));
    }
    ui.painter()
        .circle_filled(kc, 9.5, Color32::from_rgb(255, 251, 254));
    changed
}

/// Clean single-contour Liquid Glass Modal (ZERO double rounding, ZERO phantom
/// scrollbars, ZERO black scrollbar corners!).
pub fn glass_modal<R>(
    ctx: &egui::Context,
    id: Id,
    palette: &AccentPalette,
    size: Vec2,
    dim_alpha: f32,
    body: impl FnOnce(&mut Ui, Rect, &mut bool) -> R,
) -> (Option<R>, bool) {
    let mut close_requested = false;
    let screen = ctx.screen_rect();
    let open_t = ctx.animate_value_with_time(id.with("open"), 1.0, 0.28);
    let ease = 1.0 - (1.0 - open_t).powf(3.0);

    // Subtle frosted backdrop scrim (click outside closes)
    let scrim_layer = LayerId::new(Order::Middle, id.with("scrim"));
    let scrim_p = ctx.layer_painter(scrim_layer);
    let sc_rgb = palette.scrim_tint;
    scrim_p.rect_filled(
        screen,
        0.0,
        Color32::from_rgba_unmultiplied(
            (sc_rgb[0] * 140.0) as u8,
            (sc_rgb[1] * 110.0) as u8,
            (sc_rgb[2] * 165.0) as u8,
            (dim_alpha * 255.0 * ease) as u8,
        ),
    );

    // Catch clicks outside the modal box
    let modal_w = size.x.min(screen.width() - 48.0).max(280.0);
    let modal_h = size.y.min(screen.height() - 48.0).max(160.0);
    let scale = 0.96 + 0.04 * ease;
    let offset_y = (1.0 - ease) * 14.0;
    let modal_rect = Rect::from_center_size(
        screen.center() + Vec2::new(0.0, offset_y),
        Vec2::new(modal_w, modal_h) * scale,
    );

    if ctx.input(|i| i.key_pressed(egui::Key::Escape))
        && !ctx.memory(|memory| memory.any_popup_open())
    {
        close_requested = true;
    }

    let mut out = None;
    egui::Area::new(id.with("area"))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .sense(Sense::hover())
        .show(ctx, |ui| {
            // The centered child does not size the Area. Keep its input layer
            // active over the same region as the backdrop.
            ui.set_min_size(screen.size());
            // Invisible scrim click catcher
            let scrim_resp = ui.interact(screen, id.with("scrim_hit"), Sense::click());
            if scrim_resp.clicked() {
                if let Some(pos) = scrim_resp.interact_pointer_pos() {
                    if !modal_rect.contains(pos) {
                        close_requested = true;
                    }
                }
            }
            // Single exact refractive glass surface!
            paint_liquid_glass(
                ui.painter(),
                modal_rect,
                26.0,
                GlassKind::Dialog,
                0.0,
                0.0,
                ease,
                0.48,
                0.86,
            );

            let pad = 26.0;
            let inner = modal_rect.shrink(pad);
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(inner)
                    .layout(Layout::top_down(Align::Min)),
            );
            child.set_opacity(ease);
            out = Some(body(&mut child, inner, &mut close_requested));
        });
    (out, close_requested)
}

/// Modal header row with crisp title, optional subtitle, and clean `X` circle button.
pub fn modal_header(
    ui: &mut Ui,
    palette: &AccentPalette,
    title: &str,
    subtitle: Option<&str>,
) -> bool {
    let mut close = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(title)
                    .font(bold_font(22.0))
                    .color(Color32::from_rgb(255, 250, 253)),
            );
            if let Some(sub) = subtitle {
                ui.add_space(2.0);
                ui.label(
                    egui::RichText::new(sub)
                        .font(regular_font(12.5))
                        .color(palette.soft_c32(0.80)),
                );
            }
        });
        ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
            if glass_icon_button(ui, Icon::Close, 34.0, 17.0, Color32::WHITE, 0.34, "Close")
                .clicked()
            {
                close = true;
            }
        });
    });
    close
}

/// Minimal inline glass badge / chip (never double-bordered).
pub fn glass_chip(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) {
    let g = ui
        .painter()
        .layout_no_wrap(text.to_string(), bold_font(11.0), fg);
    let size = Vec2::new(g.size().x + 16.0, 22.0);
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(r, 11.0, bg);
    ui.painter().galley(
        Pos2::new(
            r.center().x - g.size().x * 0.5,
            r.center().y - g.size().y * 0.5,
        ),
        g,
        fg,
    );
}
