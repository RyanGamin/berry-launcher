//! Procedural instance blocks, Berry branding, and remote/local artwork.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use egui::{Color32, ColorImage, Context, IconData, TextureHandle, TextureOptions};
use image::{imageops::FilterType, Rgba, RgbaImage};

use crate::core::launch::InstanceSummary;
use crate::events::{BackendEvent, EventTx};
use crate::ui::app::BerryApp;

fn launcher_icon(size: u32) -> RgbaImage {
    if let Some(path) = crate::appearance::local_art("berry-icon.png") {
        if let Ok(image) = image::open(path) {
            return image
                .resize_exact(size, size, FilterType::Lanczos3)
                .to_rgba8();
        }
    }
    let mut mark = RgbaImage::new(16, 16);
    for (y, row) in include_str!("../../assets/berry-mark.txt")
        .lines()
        .enumerate()
    {
        for (x, pixel) in row.bytes().enumerate() {
            let color = match pixel {
                b'l' => [131, 237, 175, 255],
                b'p' => [255, 159, 189, 255],
                b'r' => [239, 78, 132, 255],
                b's' => [255, 225, 163, 255],
                b'd' => [173, 36, 92, 255],
                _ => [0; 4],
            };
            mark.put_pixel(x as u32, y as u32, Rgba(color));
        }
    }
    image::imageops::resize(&mark, size, size, FilterType::Nearest)
}

pub fn paint_squircle_icon(
    painter: &egui::Painter,
    texture: egui::TextureId,
    rect: egui::Rect,
    rotation: f32,
) {
    // The corner equation is the same fourth-order superellipse as the window.
    // Use a transparent mesh fringe to keep the textured silhouette antialiased.
    const SEGMENTS: u32 = 10;
    let radius = rect.width().min(rect.height()) * 0.33;
    let fringe = 0.5 / painter.ctx().pixels_per_point();
    let mut mesh = egui::Mesh::with_texture(texture);
    let vertex = |pos: egui::Pos2, color| {
        let uv = (pos - rect.min) / rect.size();
        egui::epaint::Vertex {
            pos,
            uv: egui::pos2(uv.x.clamp(0.0, 1.0), uv.y.clamp(0.0, 1.0)),
            color,
        }
    };
    mesh.vertices.push(vertex(rect.center(), Color32::WHITE));

    let corners = [
        (rect.right_top(), egui::vec2(1.0, -1.0)),
        (rect.right_bottom(), egui::vec2(1.0, 1.0)),
        (rect.left_bottom(), egui::vec2(-1.0, 1.0)),
        (rect.left_top(), egui::vec2(-1.0, -1.0)),
    ];
    for (index, (corner, sign)) in corners.into_iter().enumerate() {
        let center = corner - sign * radius;
        for step in 0..=SEGMENTS {
            let quarter_turn = step as f32 / SEGMENTS as f32;
            let angle = (index as f32 - 1.0 + quarter_turn) * std::f32::consts::FRAC_PI_2;
            let (y, x) = angle.sin_cos();
            let offset = egui::vec2(x.abs().sqrt().copysign(x), y.abs().sqrt().copysign(y));
            let normal = egui::vec2(offset.x.powi(3), offset.y.powi(3)).normalized();
            let edge = center + offset * radius;
            mesh.vertices
                .push(vertex(edge - normal * fringe, Color32::WHITE));
            mesh.vertices
                .push(vertex(edge + normal * fringe, Color32::TRANSPARENT));
        }
    }
    let perimeter = 4 * (SEGMENTS + 1);
    for index in 0..perimeter {
        let inner = 1 + index * 2;
        let next = 1 + ((index + 1) % perimeter) * 2;
        mesh.add_triangle(0, inner, next);
        mesh.add_triangle(inner, inner + 1, next);
        mesh.add_triangle(next, inner + 1, next + 1);
    }
    if rotation != 0.0 {
        mesh.rotate(egui::emath::Rot2::from_angle(rotation), rect.center());
    }
    painter.add(egui::Shape::mesh(mesh));
}

pub fn paint_instance_icon(
    app: &mut BerryApp,
    painter: &egui::Painter,
    instance: &InstanceSummary,
    rect: egui::Rect,
    rotation: f32,
) {
    let custom = instance.icon.as_deref().filter(|icon| {
        !icon.starts_with("berry:") && (icon.starts_with("http") || Path::new(icon).is_file())
    });
    let custom_texture = custom.and_then(|icon| {
        app.art
            .get_or_load(
                &format!(
                    "{}:{}",
                    if icon.starts_with("https://") {
                        "inst"
                    } else {
                        "instance-icon"
                    },
                    instance.id
                ),
                icon,
                &app.state.http,
                app.rt.handle(),
                &app.tx,
                false,
            )
            .map(TextureHandle::id)
    });
    let (texture, rect) = match custom_texture {
        Some(texture) => (texture, rect.shrink(4.0)),
        None => {
            let index = block_index_for_token(instance.icon.as_deref(), &instance.id);
            (app.art.block_texture(index).id(), rect)
        }
    };
    paint_squircle_icon(painter, texture, rect, rotation);
}

pub const BLOCK_NAMES: [&str; 6] = [
    "Cherry", "Meadow", "Amethyst", "Honey", "Glacier", "Crimson",
];

pub const BLOCK_TOKENS: [&str; 6] = [
    "berry:cherry",
    "berry:meadow",
    "berry:amethyst",
    "berry:honey",
    "berry:glacier",
    "berry:crimson",
];

pub fn block_index_for_token(icon: Option<&str>, seed: &str) -> usize {
    if let Some(s) = icon {
        if let Some(idx) = BLOCK_TOKENS.iter().position(|t| *t == s) {
            return idx;
        }
    }
    let mut h: u32 = 2166136261;
    for b in seed.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(16777619);
    }
    (h as usize) % 6
}

pub fn load_window_icon() -> IconData {
    let img = launcher_icon(128);
    let (width, height) = img.dimensions();
    IconData {
        rgba: img.into_raw(),
        width,
        height,
    }
}

pub struct ArtAssets {
    pub logo: TextureHandle,
    pub blocks: [TextureHandle; 6],
    pub remote: HashMap<String, TextureHandle>,
    pub loading: HashSet<String>,
    pub failed: HashSet<String>,
}

fn key_is_local(key: &str) -> bool {
    key.starts_with("shot:") || key.starts_with("instance-icon:")
}

impl ArtAssets {
    pub fn load(ctx: &Context) -> Self {
        let logo_img = launcher_icon(192);
        let (lw, lh) = logo_img.dimensions();
        let logo = ctx.load_texture(
            "berry_logo",
            ColorImage::from_rgba_unmultiplied([lw as usize, lh as usize], &logo_img),
            TextureOptions::LINEAR,
        );

        let blocks = std::array::from_fn(|i| {
            let rgba = render_isometric_block(i, 128);
            let (w, h) = rgba.dimensions();
            ctx.load_texture(
                format!("berry_block_{i}"),
                ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba),
                TextureOptions::LINEAR,
            )
        });

        Self {
            logo,
            blocks,
            remote: HashMap::new(),
            loading: HashSet::new(),
            failed: HashSet::new(),
        }
    }

    pub fn block_texture(&self, idx: usize) -> &TextureHandle {
        &self.blocks[idx % 6]
    }

    pub fn insert_loaded(&mut self, ctx: &Context, key: String, w: u32, h: u32, rgba: Vec<u8>) {
        self.loading.remove(&key);
        let opts = if key.starts_with("skinhead:") {
            TextureOptions::NEAREST
        } else {
            TextureOptions::LINEAR
        };
        let tex = ctx.load_texture(
            &key,
            ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba),
            opts,
        );
        self.remote.insert(key, tex);
    }

    pub fn mark_failed(&mut self, key: String) {
        self.loading.remove(&key);
        self.failed.insert(key);
    }

    /// Fetch or decode a remote image URL or local file path on the Tokio runtime.
    pub fn get_or_load(
        &mut self,
        key: &str,
        url_or_path: &str,
        http: &reqwest::Client,
        rt: &tokio::runtime::Handle,
        tx: &EventTx,
        crop_skin_head: bool,
    ) -> Option<&TextureHandle> {
        let full_key = if crop_skin_head {
            format!("skinhead:{key}")
        } else {
            key.to_string()
        };
        if self.remote.contains_key(&full_key) {
            return self.remote.get(&full_key);
        }
        if self.loading.contains(&full_key) || self.failed.contains(&full_key) {
            return None;
        }
        self.loading.insert(full_key.clone());

        let src = url_or_path.to_string();
        let http = http.clone();
        let tx = tx.clone();
        let fk = full_key.clone();
        rt.spawn(async move {
            const IMAGE_LIMIT: u64 = 16 * 1024 * 1024;
            let local = key_is_local(&fk);
            let bytes = async {
                if local {
                    let file = tokio::fs::File::open(&src).await.ok()?;
                    use tokio::io::AsyncReadExt;
                    let mut bytes = Vec::new();
                    file.take(IMAGE_LIMIT + 1)
                        .read_to_end(&mut bytes)
                        .await
                        .ok()?;
                    return (bytes.len() as u64 <= IMAGE_LIMIT).then_some(bytes);
                }
                let url = url::Url::parse(&src).ok()?;
                if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some()
                {
                    return None;
                }
                let mut response = http
                    .get(url)
                    .timeout(std::time::Duration::from_secs(12))
                    .send()
                    .await
                    .ok()?
                    .error_for_status()
                    .ok()?;
                let mut bytes = Vec::new();
                while let Some(chunk) = response.chunk().await.ok()? {
                    if (bytes.len() + chunk.len()) as u64 > IMAGE_LIMIT {
                        return None;
                    }
                    bytes.extend_from_slice(&chunk);
                }
                Some(bytes)
            }
            .await;
            let Some(bytes) = bytes else {
                tx.send(BackendEvent::ImageFailed { key: fk });
                return;
            };

            let decoded = tokio::task::spawn_blocking(move || {
                let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
                    .with_guessed_format()
                    .ok()?;
                let mut limits = image::Limits::default();
                limits.max_image_width = Some(8192);
                limits.max_image_height = Some(8192);
                limits.max_alloc = Some(128 * 1024 * 1024);
                reader.limits(limits);
                let img = reader.decode().ok()?;
                let out = if crop_skin_head {
                    extract_skin_head(&img.to_rgba8())
                } else {
                    let resized = if img.width() > 256 || img.height() > 256 {
                        img.thumbnail(256, 256)
                    } else {
                        img
                    };
                    resized.to_rgba8()
                };
                let (w, h) = out.dimensions();
                Some((w, h, out.into_raw()))
            })
            .await
            .ok()
            .flatten();

            match decoded {
                Some((width, height, rgba)) => {
                    tx.send(BackendEvent::ImageLoaded {
                        key: fk,
                        width,
                        height,
                        rgba,
                    });
                }
                None => tx.send(BackendEvent::ImageFailed { key: fk }),
            }
        });
        None
    }
}

/// Crop the 8×8 face + 8×8 hat overlay from a standard Minecraft skin sheet.
pub fn extract_skin_head(skin: &RgbaImage) -> RgbaImage {
    if skin.width() < 64 || skin.height() < 32 {
        return image::imageops::resize(skin, 64, 64, FilterType::Nearest);
    }
    let mut head = RgbaImage::new(8, 8);
    for y in 0..8 {
        for x in 0..8 {
            let base = *skin.get_pixel(8 + x, 8 + y);
            let hat = *skin.get_pixel(40 + x, 8 + y);
            let ha = hat[3] as f32 / 255.0;
            let out = Rgba([
                ((hat[0] as f32 * ha + base[0] as f32 * (1.0 - ha)).round()) as u8,
                ((hat[1] as f32 * ha + base[1] as f32 * (1.0 - ha)).round()) as u8,
                ((hat[2] as f32 * ha + base[2] as f32 * (1.0 - ha)).round()) as u8,
                255,
            ]);
            head.put_pixel(x, y, out);
        }
    }
    image::imageops::resize(&head, 64, 64, FilterType::Nearest)
}

/// Deterministic PRNG matching the look & palettes of `berry.zip`'s isometric blocks.
fn render_isometric_block(kind: usize, size: u32) -> RgbaImage {
    let mut img = RgbaImage::new(size, size);
    let mut rng_state: u64 = 0x517cc1b727220a95u64.wrapping_add((kind as u64) * 99991);
    let mut rnd = || -> f32 {
        rng_state = rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((rng_state >> 32) as u32) as f32 / (u32::MAX as f32)
    };
    let pick = |pal: &[Color32], r: f32| -> Color32 {
        pal[((r * pal.len() as f32) as usize).min(pal.len() - 1)]
    };
    let hex = |v: u32| {
        Color32::from_rgb(
            ((v >> 16) & 255) as u8,
            ((v >> 8) & 255) as u8,
            (v & 255) as u8,
        )
    };

    let palettes: [Vec<Color32>; 6] = [
        vec![
            hex(0xfc9ec5),
            hex(0xef7fb6),
            hex(0xffcedd),
            hex(0xffb4cc),
            hex(0xffdeec),
            hex(0xda5f9b),
            hex(0xfff0f3),
            hex(0xfd93ae),
        ],
        vec![
            hex(0x9ac54d),
            hex(0xb2cb50),
            hex(0xc6d766),
            hex(0xa5c442),
            hex(0x82ac38),
            hex(0x95b532),
            hex(0xbbd158),
            hex(0x6f9828),
        ],
        vec![
            hex(0x9153da),
            hex(0x874cce),
            hex(0xb379ea),
            hex(0xc385fd),
            hex(0x8541c7),
            hex(0xdaabff),
            hex(0x7032a4),
            hex(0xac73ed),
        ],
        vec![
            hex(0xffbb3b),
            hex(0xee9c32),
            hex(0xffd156),
            hex(0xffe093),
            hex(0xffbc62),
            hex(0xfa9141),
            hex(0xffc058),
        ],
        vec![
            hex(0x7bc7fe),
            hex(0xc8ecff),
            hex(0x79deee),
            hex(0xaae4ff),
            hex(0xa1ceff),
            hex(0x89d4ff),
            hex(0x5cb6f4),
        ],
        vec![
            hex(0x661a3f),
            hex(0xdc4041),
            hex(0xa22237),
            hex(0xf35941),
            hex(0xff9760),
            hex(0x85304b),
            hex(0x6e2334),
        ],
    ];
    let dirt = [
        hex(0xa57855),
        hex(0x8e5a40),
        hex(0xb58058),
        hex(0x92674f),
        hex(0x633d35),
        hex(0x815942),
        hex(0x72442e),
        hex(0xb88665),
    ];
    let stems = [
        hex(0x944c54),
        hex(0x793f45),
        hex(0x789343),
        hex(0xbac869),
        hex(0xd89a92),
        hex(0xa03f68),
    ];

    let n = 16usize;
    let mut make_tex = |side: bool| -> Vec<Vec<Color32>> {
        let mut grid = vec![vec![palettes[kind][0]; n]; n];
        for y in 0..n {
            for x in 0..n {
                let mut col = pick(&palettes[kind], rnd());
                if y > 0 && rnd() < 0.21 {
                    col = grid[y - 1][x];
                }
                if x > 0 && rnd() < 0.23 {
                    col = grid[y][x - 1];
                }
                if kind == 1 && side && (y as f32) > 2.0 + rnd() * 3.0 {
                    col = pick(&dirt, rnd());
                }
                if kind == 0 && side && (rnd() < 0.11 || (y as f32) > 13.0 + rnd() * 2.0) {
                    col = pick(&stems, rnd());
                }
                if kind == 3 && side && y % 5 == 0 {
                    col = hex(0xe68a30);
                }
                if kind == 2 && rnd() < 0.09 {
                    col = hex(0xecbdff);
                }
                grid[y][x] = col;
            }
        }
        if kind == 0 {
            for _ in 0..7 {
                let x = (rnd() * n as f32) as usize % n;
                let y = (rnd() * if side { 13.0 } else { 15.0 }) as usize % n;
                grid[y][x] = hex(0xffce81);
                if x > 0 {
                    grid[y][x - 1] = hex(0xffdaeb);
                }
                if x + 1 < n {
                    grid[y][x + 1] = hex(0xffbcd7);
                }
                if y > 0 {
                    grid[y - 1][x] = hex(0xffe3f5);
                }
                if y + 1 < n {
                    grid[y + 1][x] = hex(0xff96bc);
                }
            }
        }
        grid
    };

    let tex_top = make_tex(false);
    let tex_left = make_tex(true);
    let tex_right = make_tex(true);

    // Isometric cube vertices in normalized 0..104 coordinates
    let scale = size as f32 / 104.0;
    let crystal = kind == 2;
    let t = if crystal { 24.0 } else { 6.0 };
    let h = if crystal { 20.0 } else { 22.0 };
    let top = (52.0 * scale, t * scale);
    let l = (8.0 * scale, (t + h) * scale);
    let r = (96.0 * scale, (t + h) * scale);
    let f = (52.0 * scale, (t + 2.0 * h) * scale);
    let b = (52.0 * scale, 100.0 * scale);
    let bl = (8.0 * scale, (100.0 - h) * scale);

    // Inverse-map every pixel through the 3 affine faces for razor-sharp rendering!
    let sample_face = |px: f32,
                       py: f32,
                       a: (f32, f32),
                       b_pt: (f32, f32),
                       c: (f32, f32),
                       tex: &[Vec<Color32>],
                       tint: [f32; 3],
                       light: f32|
     -> Option<Rgba<u8>> {
        let ux = b_pt.0 - a.0;
        let uy = b_pt.1 - a.1;
        let vx = c.0 - a.0;
        let vy = c.1 - a.1;
        let det = ux * vy - uy * vx;
        if det.abs() < 1e-5 {
            return None;
        }
        let dx = px - a.0;
        let dy = py - a.1;
        let u = (dx * vy - dy * vx) / det;
        let v = (ux * dy - uy * dx) / det;
        if u >= 0.0 && u <= 1.0 && v >= 0.0 && v <= 1.0 {
            let tx = ((u * n as f32) as usize).min(n - 1);
            let ty = ((v * n as f32) as usize).min(n - 1);
            let col = tex[ty][tx];
            let grad = (1.0 - v * 0.22) * light;
            let cr = (col.r() as f32 * grad + tint[0] * 255.0 * 0.14).clamp(0.0, 255.0) as u8;
            let cg = (col.g() as f32 * grad + tint[1] * 255.0 * 0.14).clamp(0.0, 255.0) as u8;
            let cb = (col.b() as f32 * grad + tint[2] * 255.0 * 0.14).clamp(0.0, 255.0) as u8;
            Some(Rgba([cr, cg, cb, 255]))
        } else {
            None
        }
    };

    for y in 0..size {
        for x in 0..size {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let p = sample_face(px, py, top, r, l, &tex_top, [1.0, 0.96, 0.90], 1.08)
                .or_else(|| sample_face(px, py, l, f, bl, &tex_left, [0.35, 0.12, 0.30], 0.86))
                .or_else(|| sample_face(px, py, f, r, b, &tex_right, [0.10, 0.04, 0.16], 0.62));
            if let Some(rgba) = p {
                img.put_pixel(x, y, rgba);
            }
        }
    }

    // Add glowing amethyst crystal cluster atop block 2!
    if crystal {
        let draw_tri =
            |img: &mut RgbaImage, p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), col: Rgba<u8>| {
                let min_x = p0.0.min(p1.0).min(p2.0).floor().max(0.0) as u32;
                let max_x = p0.0.max(p1.0).max(p2.0).ceil().min((size - 1) as f32) as u32;
                let min_y = p0.1.min(p1.1).min(p2.1).floor().max(0.0) as u32;
                let max_y = p0.1.max(p1.1).max(p2.1).ceil().min((size - 1) as f32) as u32;
                let edge = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| {
                    (c.0 - a.0) * (b.1 - a.1) - (c.1 - a.1) * (b.0 - a.0)
                };
                let area = edge(p0, p1, p2);
                if area.abs() < 1e-4 {
                    return;
                }
                for y in min_y..=max_y {
                    for x in min_x..=max_x {
                        let pt = (x as f32 + 0.5, y as f32 + 0.5);
                        let w0 = edge(p1, p2, pt) / area;
                        let w1 = edge(p2, p0, pt) / area;
                        let w2 = edge(p0, p1, pt) / area;
                        if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
                            img.put_pixel(x, y, col);
                        }
                    }
                }
            };
        let mut draw_gem = |cx: f32, cy: f32, w: f32, gh: f32, rot: f32| {
            let tf = |dx: f32, dy: f32| -> (f32, f32) {
                let rx = dx * rot.cos() - dy * rot.sin();
                let ry = dx * rot.sin() + dy * rot.cos();
                ((cx + rx) * scale, (cy + ry) * scale)
            };
            let a = tf(0.0, -gh);
            let bl = tf(-w * 0.5, -gh * 0.68);
            let mid = tf(0.0, -gh * 0.56);
            let br = tf(w * 0.5, -gh * 0.68);
            let e = tf(w * 0.38, 0.0);
            let fl = tf(-w * 0.38, 0.0);
            let g = tf(0.0, 2.0);
            draw_tri(&mut img, a, bl, mid, Rgba([252, 231, 255, 255]));
            draw_tri(&mut img, a, mid, br, Rgba([222, 162, 255, 255]));
            draw_tri(&mut img, bl, mid, g, Rgba([193, 131, 255, 255]));
            draw_tri(&mut img, bl, g, fl, Rgba([193, 131, 255, 255]));
            draw_tri(&mut img, mid, br, e, Rgba([132, 73, 217, 255]));
            draw_tri(&mut img, mid, e, g, Rgba([132, 73, 217, 255]));
        };
        draw_gem(49.0, 42.0, 18.0, 36.0, 0.12);
        draw_gem(42.0, 46.0, 13.0, 23.0, -0.68);
        draw_gem(57.0, 47.0, 13.0, 25.0, 0.72);
    }

    img
}
