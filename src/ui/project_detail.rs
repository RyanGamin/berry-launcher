//! Project detail page (Modrinth / CurseForge) with versions & install CTA.

use egui::{Align, Align2, Color32, Layout, Pos2, Rect, ScrollArea, Sense, Ui, Vec2};
use pulldown_cmark::{Event, Parser, Tag, TagEnd};

use crate::gpu::{paint_liquid_glass, GlassKind};
use crate::ui::app::{BerryApp, Page};
use crate::ui::discover::format_downloads;
use crate::ui::icons::{self, Icon};
use crate::ui::widgets::{
    accent_cta_button, bold_font, glass_button, glass_chip, paint_shadow_text, regular_font,
};

pub fn draw(app: &mut BerryApp, ui: &mut Ui, rect: Rect, alpha: f32, offset_x: f32) {
    let palette = app.current_palette;
    let r = rect.translate(Vec2::new(offset_x, 0.0));
    ui.set_opacity(alpha);

    ui.allocate_ui_at_rect(r, |ui| {
        if glass_button(
            ui,
            "Back to Discover",
            Some(Icon::ChevronLeft),
            Vec2::new(166.0, 38.0),
            19.0,
            13.5,
            0.30,
            true,
        )
        .clicked()
        {
            app.navigate(Page::Discover);
        }
        ui.add_space(16.0);

        if app.project_detail_loading {
            let (lr, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 140.0), Sense::hover());
            paint_liquid_glass(
                ui.painter(),
                lr,
                24.0,
                GlassKind::Panel,
                0.0,
                0.0,
                alpha,
                0.30,
                0.78,
            );
            ui.painter().text(
                lr.center(),
                Align2::CENTER_CENTER,
                "Loading project…",
                bold_font(16.0),
                palette.soft_c32(0.9),
            );
            return;
        }

        let Some(proj) = app.project_detail.clone() else {
            let err = app
                .project_detail_error
                .clone()
                .unwrap_or_else(|| "Project not loaded.".into());
            let (er, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 120.0), Sense::hover());
            paint_liquid_glass(
                ui.painter(),
                er,
                24.0,
                GlassKind::Panel,
                0.0,
                0.0,
                alpha,
                0.36,
                0.78,
            );
            ui.painter().text(
                er.center(),
                Align2::CENTER_CENTER,
                err,
                regular_font(14.5),
                palette.soft_c32(0.9),
            );
            return;
        };

        // Header glass card
        let (hr, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 120.0), Sense::hover());
        paint_liquid_glass(
            ui.painter(),
            hr,
            24.0,
            GlassKind::Panel,
            0.0,
            0.0,
            alpha,
            0.30,
            0.78,
        );
        let ir = Rect::from_min_size(
            Pos2::new(hr.min.x + 22.0, hr.center().y - 38.0),
            Vec2::splat(76.0),
        );
        let mut drew = false;
        if let Some(url) = &proj.icon_url {
            if let Some(tex) = app.art.get_or_load(
                &format!("proj:{}", proj.id),
                url,
                &app.state.http,
                app.rt.handle(),
                &app.tx,
                false,
            ) {
                crate::ui::art::paint_squircle_icon(ui.painter(), tex.id(), ir, 0.0);
                drew = true;
            }
        }
        if !drew {
            ui.painter()
                .rect_filled(ir, 16.0, palette.primary_c32().gamma_multiply(0.24));
            icons::draw(
                ui.painter(),
                ir.shrink(20.0),
                Icon::Cube,
                Color32::WHITE,
                2.0,
            );
        }
        let title_x = ir.max.x + 18.0;
        let title = crate::ui::home::truncate_to_width(
            ui,
            &proj.title,
            bold_font(28.0),
            hr.max.x - 206.0 - title_x,
        );
        paint_shadow_text(
            ui.painter(),
            Pos2::new(title_x, hr.min.y + 22.0),
            Align2::LEFT_TOP,
            title,
            bold_font(28.0),
            Color32::WHITE,
            120,
        );
        ui.painter().text(
            Pos2::new(ir.max.x + 18.0, hr.min.y + 58.0),
            Align2::LEFT_TOP,
            format!(
                "{} · {} downloads · {} followers",
                super::discover::project_type_label(&proj.project_type),
                format_downloads(proj.downloads),
                format_downloads(proj.followers)
            ),
            regular_font(13.5),
            palette.soft_c32(0.84),
        );
        let act_r = Rect::from_min_size(
            Pos2::new(hr.max.x - 190.0, hr.center().y - 24.0),
            Vec2::new(168.0, 48.0),
        );
        let mut action_ui = ui.new_child(egui::UiBuilder::new().max_rect(act_r));
        {
            let ui = &mut action_ui;
            if accent_cta_button(
                ui,
                &palette,
                "Install",
                Some(Icon::Download),
                Vec2::new(168.0, 48.0),
                18.0,
                15.5,
                true,
            )
            .clicked()
            {
                app.open_install_dialog(
                    proj.id.clone(),
                    proj.title.clone(),
                    proj.project_type.clone(),
                );
            }
        }

        ui.add_space(18.0);

        ScrollArea::vertical()
            .id_salt("proj_scroll")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let body = if proj.body.trim().is_empty() {
                    &proj.description
                } else {
                    &proj.body
                };
                let width = ui.available_width();
                let (job, links) = description_layout(
                    body,
                    width - 44.0,
                    palette.soft_c32(0.94),
                    palette.primary_c32(),
                );
                let galley = ui.painter().layout_job(job);
                let (card, _) = ui
                    .allocate_exact_size(Vec2::new(width, galley.size().y + 72.0), Sense::hover());
                paint_liquid_glass(
                    ui.painter(),
                    card,
                    22.0,
                    GlassKind::Panel,
                    0.0,
                    0.0,
                    alpha,
                    0.30,
                    0.78,
                );
                ui.painter().text(
                    card.min + Vec2::new(22.0, 18.0),
                    Align2::LEFT_TOP,
                    "Overview",
                    bold_font(17.0),
                    Color32::WHITE,
                );

                let body_pos = card.min + Vec2::new(22.0, 48.0);
                let response = ui.interact(
                    Rect::from_min_size(body_pos, galley.size()),
                    ui.id().with("project_body"),
                    Sense::click(),
                );
                if let Some(pos) = response
                    .hover_pos()
                    .or_else(|| response.interact_pointer_pos())
                {
                    let cursor = galley.cursor_from_pos(pos - body_pos).ccursor.index;
                    if let Some((_, url)) = links.iter().find(|(range, _)| range.contains(&cursor))
                    {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        if response.clicked() {
                            if url::Url::parse(&url)
                                .is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
                            {
                                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                            }
                        }
                    }
                }
                ui.painter().galley(body_pos, galley, Color32::WHITE);

                ui.add_space(14.0);
                ui.label(
                    egui::RichText::new("Recent versions")
                        .font(bold_font(18.0))
                        .color(Color32::WHITE),
                );
                ui.add_space(8.0);

                let versions = app.project_detail_versions.clone();
                for ver in versions.iter().take(15) {
                    let (vr, _) = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 60.0), Sense::hover());
                    paint_liquid_glass(
                        ui.painter(),
                        vr,
                        16.0,
                        GlassKind::Panel,
                        0.0,
                        0.0,
                        alpha,
                        0.28,
                        0.74,
                    );
                    ui.painter().text(
                        Pos2::new(vr.min.x + 18.0, vr.center().y - 12.0),
                        Align2::LEFT_TOP,
                        &ver.name,
                        bold_font(14.5),
                        Color32::WHITE,
                    );
                    ui.painter().text(
                        Pos2::new(vr.min.x + 18.0, vr.center().y + 8.0),
                        Align2::LEFT_TOP,
                        format!(
                            "{} · MC {} · {}",
                            ver.version_number,
                            ver.game_versions.first().map(|s| s.as_str()).unwrap_or("—"),
                            ver.loaders.join(", ")
                        ),
                        regular_font(12.0),
                        palette.soft_c32(0.76),
                    );
                    let vr_act = Rect::from_min_size(
                        Pos2::new(vr.max.x - 196.0, vr.center().y - 16.0),
                        Vec2::new(180.0, 32.0),
                    );
                    let mut version_actions = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(vr_act)
                            .layout(Layout::right_to_left(Align::Center)),
                    );
                    {
                        let ui = &mut version_actions;
                        if glass_button(
                            ui,
                            "Install",
                            Some(Icon::Download),
                            Vec2::new(98.0, 32.0),
                            16.0,
                            12.5,
                            0.34,
                            true,
                        )
                        .clicked()
                        {
                            app.open_install_dialog_version(
                                proj.id.clone(),
                                proj.title.clone(),
                                proj.project_type.clone(),
                                Some(ver.id.clone()),
                            );
                        }
                        ui.add_space(6.0);
                        glass_chip(
                            ui,
                            &ver.version_type,
                            palette.primary_c32().gamma_multiply(0.24),
                            palette.soft_c32(0.95),
                        );
                    }
                    ui.add_space(8.0);
                }
                ui.add_space(18.0);
            });
    });
}

type DescriptionLink = (std::ops::Range<usize>, String);

fn description_layout(
    body: &str,
    width: f32,
    text_color: Color32,
    link_color: Color32,
) -> (egui::text::LayoutJob, Vec<DescriptionLink>) {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = width.max(1.0);
    let mut links = Vec::new();
    let mut link = None;
    let mut chars = 0;
    let mut bold = false;
    let mut italic = false;
    let mut heading = false;
    let mut gap = 0;
    let fmt = egui::TextFormat::simple(regular_font(14.0), text_color);

    let mut source = String::with_capacity(body.len());
    let mut copied = 0;
    for (event, range) in Parser::new(body).into_offset_iter() {
        if matches!(event, Event::Html(_) | Event::InlineHtml(_)) {
            source.push_str(&body[copied..range.start]);
            source.push_str(&html_to_text(&body[range.clone()]));
            copied = range.end;
        }
    }
    source.push_str(&body[copied..]);

    for event in Parser::new(&source) {
        let text = match event {
            Event::Start(Tag::Strong) => {
                bold = true;
                continue;
            }
            Event::End(TagEnd::Strong) => {
                bold = false;
                continue;
            }
            Event::Start(Tag::Emphasis) => {
                italic = true;
                continue;
            }
            Event::End(TagEnd::Emphasis) => {
                italic = false;
                continue;
            }
            Event::Start(Tag::Heading { .. }) => {
                heading = true;
                gap = 2;
                continue;
            }
            Event::End(TagEnd::Heading(_)) => {
                heading = false;
                gap = 2;
                continue;
            }
            Event::Start(Tag::Link { dest_url, .. }) => {
                link = reqwest::Url::parse(&dest_url)
                    .ok()
                    .filter(|url| matches!(url.scheme(), "http" | "https"))
                    .map(|url| url.to_string());
                continue;
            }
            Event::End(TagEnd::Link) => {
                link = None;
                continue;
            }
            Event::End(TagEnd::Paragraph | TagEnd::List(_) | TagEnd::CodeBlock) | Event::Rule => {
                gap = 2;
                continue;
            }
            Event::End(TagEnd::Item) | Event::HardBreak => {
                gap = gap.max(1);
                continue;
            }
            Event::Start(Tag::Item) => "•  ".into(),
            Event::SoftBreak => " ".into(),
            Event::Text(text) | Event::Code(text) => text,
            _ => continue,
        };
        if gap > 0 && !job.text.is_empty() {
            if text.trim().is_empty() {
                continue;
            }
            job.append(if gap == 2 { "\n\n" } else { "\n" }, 0.0, fmt.clone());
            chars += gap;
        }
        gap = 0;
        let mut format = fmt.clone();
        format.italics = italic;
        if heading || bold {
            format.font_id = bold_font(if heading { 19.0 } else { 14.0 });
        }
        let end = chars + text.chars().count();
        if let Some(url) = &link {
            format.color = link_color;
            format.underline = egui::Stroke::new(1.0, link_color);
            links.push((chars..end, url.clone()));
        }
        job.append(&text, 0.0, format);
        chars = end;
    }
    (job, links)
}

fn html_to_text(html: &str) -> String {
    let mut output = String::new();
    let mut rest = html;
    while let Some((text, tag_and_rest)) = rest.split_once('<') {
        output.push_str(text);
        let Some((tag, tail)) = tag_and_rest.split_once('>') else {
            output.push('<');
            output.push_str(tag_and_rest);
            return output;
        };
        let name = tag
            .trim_start_matches('/')
            .split(|c: char| c.is_whitespace() || c == '/')
            .next();
        if matches!(name, Some("p" | "div" | "br" | "li" | "h1" | "h2" | "h3"))
            && !output.ends_with('\n')
        {
            output.push('\n');
        }
        rest = tail;
    }
    output.push_str(rest);
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_description_renders_badges_and_links_without_markup() {
        let text = "**Intro** [![Join](https://example.com/badge.png)](https://example.com/join)\n\n---\n\n## Details";
        let (job, links) = description_layout(text, 600.0, Color32::WHITE, Color32::LIGHT_BLUE);
        assert_eq!(job.text, "Intro Join\n\nDetails");
        assert_eq!(links, vec![(6..10, "https://example.com/join".into())]);
    }
}
