//! Crisp vector icons rendered natively via `egui::Painter`.

use std::f32::consts::TAU;

use egui::{Color32, Painter, Pos2, Rect, Stroke, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Home,
    Library,
    Compass,
    Settings,
    ChevronDown,
    ChevronRight,
    ChevronLeft,
    Plus,
    Play,
    Stop,
    More,
    Close,
    Check,
    Search,
    Edit,
    Copy,
    Trash,
    Palette,
    Sliders,
    Cpu,
    Monitor,
    Folder,
    Refresh,
    Info,
    Download,
    Upload,
    ExternalLink,
    Key,
    User,
    Shield,
    Server,
    Globe,
    Camera,
    Terminal,
    Cube,
    Feather,
    Clock,
    Flower,
    Grid,
    List,
    Sparkles,
    RotateCcw,
}

pub fn draw(painter: &Painter, rect: Rect, icon: Icon, color: Color32, stroke_w: f32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) / 24.0;
    let p = |x: f32, y: f32| Pos2::new(c.x + (x - 12.0) * s, c.y + (y - 12.0) * s);
    let st = Stroke::new((stroke_w * s).max(1.1), color);

    match icon {
        Icon::Home => {
            painter.line(vec![p(3.0, 10.5), p(12.0, 3.0), p(21.0, 10.5)], st);
            painter.line(
                vec![p(5.0, 9.5), p(5.0, 20.0), p(19.0, 20.0), p(19.0, 9.5)],
                st,
            );
            painter.line(
                vec![p(9.5, 20.0), p(9.5, 14.5), p(14.5, 14.5), p(14.5, 20.0)],
                st,
            );
        }
        Icon::Library => {
            painter.rect_stroke(
                Rect::from_min_max(p(3.5, 3.5), p(7.5, 20.5)),
                1.0 * s,
                st,
                egui::StrokeKind::Middle,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(9.5, 3.5), p(13.5, 20.5)),
                1.0 * s,
                st,
                egui::StrokeKind::Middle,
            );
            painter.add(egui::Shape::closed_line(
                vec![p(15.2, 5.0), p(18.8, 4.0), p(21.5, 19.6), p(17.9, 20.5)],
                st,
            ));
        }
        Icon::Compass => {
            painter.circle_stroke(c, 9.2 * s, st);
            painter.add(egui::Shape::closed_line(
                vec![p(16.2, 7.8), p(13.5, 13.5), p(7.8, 16.2), p(10.5, 10.5)],
                st,
            ));
        }
        Icon::Settings => {
            painter.circle_stroke(c, 3.3 * s, st);
            let mut pts = Vec::with_capacity(24);
            for i in 0..24 {
                let a = i as f32 / 24.0 * TAU;
                let r = if (i % 4) < 2 { 9.2 } else { 7.0 };
                pts.push(Pos2::new(c.x + a.cos() * r * s, c.y + a.sin() * r * s));
            }
            painter.add(egui::Shape::closed_line(pts, st));
        }
        Icon::ChevronDown => {
            painter.line(vec![p(5.5, 9.0), p(12.0, 15.5), p(18.5, 9.0)], st);
        }
        Icon::ChevronRight => {
            painter.line(vec![p(9.0, 5.5), p(15.5, 12.0), p(9.0, 18.5)], st);
        }
        Icon::ChevronLeft => {
            painter.line(vec![p(15.0, 5.5), p(8.5, 12.0), p(15.0, 18.5)], st);
        }
        Icon::Plus => {
            painter.line_segment([p(12.0, 4.5), p(12.0, 19.5)], st);
            painter.line_segment([p(4.5, 12.0), p(19.5, 12.0)], st);
        }
        Icon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![p(6.2, 4.0), p(20.0, 12.0), p(6.2, 20.0)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Stop => {
            painter.rect_filled(
                Rect::from_min_max(p(6.0, 6.0), p(18.0, 18.0)),
                2.2 * s,
                color,
            );
        }
        Icon::More => {
            for x in [5.0, 12.0, 19.0] {
                painter.circle_filled(p(x, 12.0), 2.1 * s, color);
            }
        }
        Icon::Close => {
            painter.line_segment([p(6.0, 6.0), p(18.0, 18.0)], st);
            painter.line_segment([p(18.0, 6.0), p(6.0, 18.0)], st);
        }
        Icon::Check => {
            painter.line(vec![p(4.5, 12.5), p(9.8, 17.8), p(19.8, 6.5)], st);
        }
        Icon::Search => {
            painter.circle_stroke(p(10.8, 10.8), 6.8 * s, st);
            painter.line_segment([p(16.0, 16.0), p(20.5, 20.5)], st);
        }
        Icon::Edit => {
            painter.line(
                vec![
                    p(4.0, 20.0),
                    p(5.0, 15.2),
                    p(16.5, 3.8),
                    p(20.2, 7.5),
                    p(8.8, 19.0),
                    p(4.0, 20.0),
                ],
                st,
            );
            painter.line_segment([p(13.8, 6.5), p(17.5, 10.2)], st);
        }
        Icon::Copy => {
            painter.rect_stroke(
                Rect::from_min_max(p(8.5, 8.5), p(20.5, 20.5)),
                2.0 * s,
                st,
                egui::StrokeKind::Middle,
            );
            painter.line(
                vec![
                    p(6.0, 15.5),
                    p(4.0, 15.5),
                    p(4.0, 4.0),
                    p(15.5, 4.0),
                    p(15.5, 6.0),
                ],
                st,
            );
        }
        Icon::Trash => {
            painter.line_segment([p(3.5, 6.5), p(20.5, 6.5)], st);
            painter.line(
                vec![p(9.0, 6.5), p(9.0, 3.5), p(15.0, 3.5), p(15.0, 6.5)],
                st,
            );
            painter.line(
                vec![p(5.5, 6.5), p(6.8, 20.5), p(17.2, 20.5), p(18.5, 6.5)],
                st,
            );
            painter.line_segment([p(10.0, 10.5), p(10.0, 16.5)], st);
            painter.line_segment([p(14.0, 10.5), p(14.0, 16.5)], st);
        }
        Icon::Palette => {
            painter.circle_stroke(c, 9.0 * s, st);
            for (x, y) in [(8.5, 9.5), (12.5, 7.5), (16.2, 10.5), (9.5, 14.5)] {
                painter.circle_filled(p(x, y), 1.45 * s, color);
            }
        }
        Icon::Sliders => {
            for (y, kx) in [(6.5, 9.0), (12.0, 15.5), (17.5, 10.5)] {
                painter.line_segment([p(4.0, y), p(20.0, y)], st);
                painter.circle_filled(p(kx, y), 2.2 * s, color);
            }
        }
        Icon::Cpu => {
            painter.rect_stroke(
                Rect::from_min_max(p(6.5, 6.5), p(17.5, 17.5)),
                2.0 * s,
                st,
                egui::StrokeKind::Middle,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(9.8, 9.8), p(14.2, 14.2)),
                0.8 * s,
                st,
                egui::StrokeKind::Middle,
            );
            for v in [9.0, 12.0, 15.0] {
                painter.line_segment([p(v, 3.0), p(v, 6.5)], st);
                painter.line_segment([p(v, 17.5), p(v, 21.0)], st);
                painter.line_segment([p(3.0, v), p(6.5, v)], st);
                painter.line_segment([p(17.5, v), p(21.0, v)], st);
            }
        }
        Icon::Monitor => {
            painter.rect_stroke(
                Rect::from_min_max(p(3.0, 4.5), p(21.0, 16.0)),
                2.0 * s,
                st,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([p(12.0, 16.0), p(12.0, 20.0)], st);
            painter.line_segment([p(8.0, 20.0), p(16.0, 20.0)], st);
        }
        Icon::Folder => {
            painter.add(egui::Shape::closed_line(
                vec![
                    p(3.0, 6.0),
                    p(9.5, 6.0),
                    p(11.5, 8.5),
                    p(21.0, 8.5),
                    p(21.0, 19.0),
                    p(3.0, 19.0),
                ],
                st,
            ));
        }
        Icon::Refresh => {
            let mut pts = Vec::new();
            for i in 0..=18 {
                let a = -0.3 + i as f32 / 18.0 * (TAU * 0.78);
                pts.push(Pos2::new(c.x + a.cos() * 8.0 * s, c.y + a.sin() * 8.0 * s));
            }
            painter.line(pts, st);
            painter.line(vec![p(16.5, 3.5), p(19.6, 8.5), p(14.5, 9.8)], st);
        }
        Icon::Info => {
            painter.circle_stroke(c, 9.0 * s, st);
            painter.circle_filled(p(12.0, 7.6), 1.3 * s, color);
            painter.line_segment([p(12.0, 11.0), p(12.0, 16.8)], st);
        }
        Icon::Download => {
            painter.line_segment([p(12.0, 4.0), p(12.0, 15.5)], st);
            painter.line(vec![p(7.0, 11.0), p(12.0, 16.0), p(17.0, 11.0)], st);
            painter.line_segment([p(4.5, 19.5), p(19.5, 19.5)], st);
        }
        Icon::Upload => {
            painter.line_segment([p(12.0, 16.0), p(12.0, 4.5)], st);
            painter.line(vec![p(7.0, 9.5), p(12.0, 4.5), p(17.0, 9.5)], st);
            painter.line_segment([p(4.5, 19.5), p(19.5, 19.5)], st);
        }
        Icon::ExternalLink => {
            painter.line(
                vec![
                    p(11.0, 5.5),
                    p(4.5, 5.5),
                    p(4.5, 19.5),
                    p(18.5, 19.5),
                    p(18.5, 13.0),
                ],
                st,
            );
            painter.line_segment([p(12.0, 12.0), p(20.0, 4.0)], st);
            painter.line(vec![p(14.5, 4.0), p(20.0, 4.0), p(20.0, 9.5)], st);
        }
        Icon::Key => {
            painter.circle_stroke(p(8.2, 13.5), 4.2 * s, st);
            painter.line_segment([p(11.2, 10.5), p(19.8, 4.2)], st);
            painter.line_segment([p(16.8, 6.4), p(19.2, 9.0)], st);
        }
        Icon::User => {
            painter.circle_stroke(p(12.0, 8.2), 3.8 * s, st);
            let mut pts = Vec::new();
            for i in 0..=12 {
                let a = std::f32::consts::PI + i as f32 / 12.0 * std::f32::consts::PI;
                pts.push(Pos2::new(
                    c.x + a.cos() * 7.2 * s,
                    p(12.0, 20.0).y + a.sin() * 5.2 * s,
                ));
            }
            painter.line(pts, st);
        }
        Icon::Shield => {
            painter.add(egui::Shape::closed_line(
                vec![
                    p(12.0, 3.0),
                    p(20.0, 6.2),
                    p(19.2, 13.2),
                    p(12.0, 21.0),
                    p(4.8, 13.2),
                    p(4.0, 6.2),
                ],
                st,
            ));
        }
        Icon::Server => {
            painter.rect_stroke(
                Rect::from_min_max(p(3.5, 4.0), p(20.5, 10.5)),
                2.0 * s,
                st,
                egui::StrokeKind::Middle,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(3.5, 13.5), p(20.5, 20.0)),
                2.0 * s,
                st,
                egui::StrokeKind::Middle,
            );
            painter.circle_filled(p(7.5, 7.25), 1.2 * s, color);
            painter.circle_filled(p(7.5, 16.75), 1.2 * s, color);
        }
        Icon::Globe => {
            painter.circle_stroke(c, 9.0 * s, st);
            painter.line_segment([p(3.0, 12.0), p(21.0, 12.0)], st);
            let mut left = Vec::new();
            let mut right = Vec::new();
            for i in 0..=12 {
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 / 12.0 * std::f32::consts::PI;
                left.push(Pos2::new(c.x - a.cos() * 4.2 * s, c.y + a.sin() * 9.0 * s));
                right.push(Pos2::new(c.x + a.cos() * 4.2 * s, c.y + a.sin() * 9.0 * s));
            }
            painter.line(left, st);
            painter.line(right, st);
        }
        Icon::Camera => {
            painter.rect_stroke(
                Rect::from_min_max(p(3.0, 7.0), p(21.0, 19.0)),
                2.4 * s,
                st,
                egui::StrokeKind::Middle,
            );
            painter.line(
                vec![p(8.0, 7.0), p(9.8, 4.5), p(14.2, 4.5), p(16.0, 7.0)],
                st,
            );
            painter.circle_stroke(p(12.0, 13.0), 3.4 * s, st);
        }
        Icon::Terminal => {
            painter.rect_stroke(
                Rect::from_min_max(p(3.0, 4.5), p(21.0, 19.5)),
                2.2 * s,
                st,
                egui::StrokeKind::Middle,
            );
            painter.line(vec![p(6.8, 9.2), p(10.5, 12.0), p(6.8, 14.8)], st);
            painter.line_segment([p(12.5, 14.8), p(17.0, 14.8)], st);
        }
        Icon::Cube => {
            let top = p(12.0, 3.0);
            let l = p(4.0, 7.5);
            let r = p(20.0, 7.5);
            let m = p(12.0, 12.0);
            let b = p(12.0, 21.0);
            let bl = p(4.0, 16.5);
            let br = p(20.0, 16.5);
            painter.add(egui::Shape::closed_line(vec![top, r, br, b, bl, l], st));
            painter.line(vec![l, m, r], st);
            painter.line_segment([m, b], st);
        }
        Icon::Feather => {
            painter.line(vec![p(4.0, 20.0), p(19.5, 4.5)], st);
            painter.add(egui::Shape::closed_line(
                vec![
                    p(19.5, 4.5),
                    p(13.0, 4.8),
                    p(6.5, 11.3),
                    p(7.0, 17.0),
                    p(12.7, 17.5),
                    p(19.2, 11.0),
                ],
                st,
            ));
        }
        Icon::Clock => {
            painter.circle_stroke(c, 9.0 * s, st);
            painter.line(vec![p(12.0, 6.8), p(12.0, 12.0), p(15.8, 14.2)], st);
        }
        Icon::Flower => {
            for i in 0..5 {
                let a = i as f32 / 5.0 * TAU - std::f32::consts::FRAC_PI_2;
                let pc = Pos2::new(c.x + a.cos() * 5.6 * s, c.y + a.sin() * 5.6 * s);
                painter.circle_filled(pc, 4.0 * s, color);
            }
            painter.circle_filled(c, 2.6 * s, Color32::from_rgb(255, 240, 246));
        }
        Icon::Grid => {
            for (x0, y0) in [(4.0, 4.0), (13.2, 4.0), (4.0, 13.2), (13.2, 13.2)] {
                painter.rect_stroke(
                    Rect::from_min_max(p(x0, y0), p(x0 + 6.8, y0 + 6.8)),
                    1.6 * s,
                    st,
                    egui::StrokeKind::Middle,
                );
            }
        }
        Icon::List => {
            for y in [6.5, 12.0, 17.5] {
                painter.circle_filled(p(5.2, y), 1.4 * s, color);
                painter.line_segment([p(9.0, y), p(20.0, y)], st);
            }
        }
        Icon::Sparkles => {
            let draw_star = |pos: Pos2, rad: f32| {
                let mut pts = Vec::new();
                for i in 0..8 {
                    let a = i as f32 / 8.0 * TAU - std::f32::consts::FRAC_PI_2;
                    let r = if i % 2 == 0 { rad } else { rad * 0.34 };
                    pts.push(Pos2::new(pos.x + a.cos() * r, pos.y + a.sin() * r));
                }
                painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
            };
            draw_star(p(11.0, 12.0), 7.5 * s);
            draw_star(p(18.5, 6.2), 3.4 * s);
        }
        Icon::RotateCcw => {
            let mut pts = Vec::new();
            for i in 0..=18 {
                let a = std::f32::consts::PI + 0.4 - i as f32 / 18.0 * (TAU * 0.78);
                pts.push(Pos2::new(c.x + a.cos() * 7.8 * s, c.y + a.sin() * 7.8 * s));
            }
            painter.line(pts, st);
            painter.line(vec![p(7.5, 4.0), p(4.5, 8.8), p(9.6, 10.0)], st);
        }
    }
    let _ = Vec2::ZERO;
}
