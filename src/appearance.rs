//! Berry visual appearance preferences & live interpolated accent palette.
//!
//! Persisted separately at `<aether_root>/berry_appearance.json` so Aether's
//! own `config.json` stays untouched and 100% compatible.

use std::path::Path;

use egui::Color32;
use serde::{Deserialize, Serialize};

use crate::core::paths::AppPaths;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", content = "rgb", rename_all = "lowercase")]
pub enum AccentTheme {
    Berry,
    Rose,
    Lilac,
    Sky,
    Mint,
    Custom([u8; 3]),
}

impl Default for AccentTheme {
    fn default() -> Self {
        Self::Berry
    }
}

impl AccentTheme {
    pub const PRESETS: [Self; 5] = [Self::Berry, Self::Rose, Self::Lilac, Self::Sky, Self::Mint];

    pub fn label(self) -> &'static str {
        match self {
            Self::Berry => "Berry pink",
            Self::Rose => "Rose",
            Self::Lilac => "Lilac",
            Self::Sky => "Sky",
            Self::Mint => "Mint",
            Self::Custom(_) => "Custom",
        }
    }

    /// Texture slot index in `GpuResources::bg_textures`.
    pub fn bg_index(self) -> usize {
        match self {
            Self::Berry => 0,
            Self::Rose => 1,
            Self::Lilac => 2,
            Self::Sky => 3,
            Self::Mint => 4,
            Self::Custom(_) => 0, // Custom hue-shifts the base Cherry Grove on GPU!
        }
    }

    pub fn swatch(self) -> Color32 {
        match self {
            Self::Berry => Color32::from_rgb(255, 142, 196),
            Self::Rose => Color32::from_rgb(255, 98, 128),
            Self::Lilac => Color32::from_rgb(198, 152, 255),
            Self::Sky => Color32::from_rgb(122, 200, 255),
            Self::Mint => Color32::from_rgb(104, 232, 188),
            Self::Custom([r, g, b]) => Color32::from_rgb(r, g, b),
        }
    }

    /// Target hue delta (degrees) and saturation multiplier for real-time WGSL
    /// selective blossom shift when `Custom` is selected.
    pub fn custom_hue_shift_rad(self) -> (f32, f32) {
        match self {
            Self::Custom([r, g, b]) => {
                let (h, s, _v) = rgb_to_hsv(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
                let delta_deg = ((h - 332.0 + 540.0) % 360.0) - 180.0;
                (delta_deg.to_radians(), (0.85 + s * 0.55).clamp(0.85, 1.45))
            }
            _ => (0.0, 1.0),
        }
    }

    pub fn palette(self) -> AccentPalette {
        match self {
            Self::Berry => AccentPalette {
                primary: [1.00, 0.56, 0.77],
                soft: [1.00, 0.85, 0.93],
                deep: [0.31, 0.08, 0.21],
                glass_tint: [0.22, 0.07, 0.17],
                kicker: [1.00, 0.70, 0.83],
                glow: [1.00, 0.45, 0.74],
                petal_a: [1.00, 0.76, 0.88],
                petal_b: [1.00, 0.54, 0.76],
                rim: [1.00, 0.88, 0.95],
                scrim_tint: [0.16, 0.05, 0.15],
            },
            Self::Rose => AccentPalette {
                primary: [1.00, 0.39, 0.50],
                soft: [1.00, 0.83, 0.87],
                deep: [0.34, 0.06, 0.13],
                glass_tint: [0.24, 0.05, 0.10],
                kicker: [1.00, 0.62, 0.69],
                glow: [1.00, 0.27, 0.42],
                petal_a: [1.00, 0.70, 0.76],
                petal_b: [0.98, 0.36, 0.48],
                rim: [1.00, 0.85, 0.88],
                scrim_tint: [0.18, 0.04, 0.09],
            },
            Self::Lilac => AccentPalette {
                primary: [0.78, 0.60, 1.00],
                soft: [0.92, 0.85, 1.00],
                deep: [0.19, 0.10, 0.36],
                glass_tint: [0.14, 0.08, 0.26],
                kicker: [0.85, 0.72, 1.00],
                glow: [0.70, 0.46, 1.00],
                petal_a: [0.90, 0.80, 1.00],
                petal_b: [0.72, 0.50, 0.98],
                rim: [0.93, 0.88, 1.00],
                scrim_tint: [0.11, 0.06, 0.22],
            },
            Self::Sky => AccentPalette {
                primary: [0.48, 0.79, 1.00],
                soft: [0.84, 0.94, 1.00],
                deep: [0.06, 0.19, 0.34],
                glass_tint: [0.05, 0.14, 0.26],
                kicker: [0.64, 0.87, 1.00],
                glow: [0.32, 0.71, 1.00],
                petal_a: [0.82, 0.94, 1.00],
                petal_b: [0.48, 0.80, 1.00],
                rim: [0.86, 0.95, 1.00],
                scrim_tint: [0.04, 0.11, 0.21],
            },
            Self::Mint => AccentPalette {
                primary: [0.41, 0.91, 0.74],
                soft: [0.82, 0.98, 0.92],
                deep: [0.05, 0.24, 0.20],
                glass_tint: [0.04, 0.17, 0.14],
                kicker: [0.60, 0.95, 0.82],
                glow: [0.24, 0.88, 0.67],
                petal_a: [0.82, 0.98, 0.92],
                petal_b: [0.42, 0.90, 0.74],
                rim: [0.85, 0.98, 0.94],
                scrim_tint: [0.03, 0.14, 0.12],
            },
            Self::Custom([r, g, b]) => {
                let pr = r as f32 / 255.0;
                let pg = g as f32 / 255.0;
                let pb = b as f32 / 255.0;
                let (h, s, v) = rgb_to_hsv(pr, pg, pb);
                let primary = hsv_to_rgb(h, s.clamp(0.32, 0.95), v.clamp(0.70, 1.0));
                let soft = hsv_to_rgb(h, (s * 0.35).clamp(0.10, 0.35), 0.99);
                let deep = hsv_to_rgb(h, (s * 0.85).clamp(0.35, 0.80), 0.30);
                let glass_tint = hsv_to_rgb(h, (s * 0.72).clamp(0.25, 0.65), 0.22);
                let kicker = hsv_to_rgb(h, (s * 0.65).clamp(0.24, 0.68), 0.99);
                let glow = hsv_to_rgb(h, (s * 1.05).clamp(0.45, 0.98), 0.98);
                let rim = hsv_to_rgb(h, (s * 0.28).clamp(0.08, 0.30), 0.99);
                let scrim_tint = hsv_to_rgb(h, (s * 0.72).clamp(0.24, 0.65), 0.16);
                AccentPalette {
                    primary,
                    soft,
                    deep,
                    glass_tint,
                    kicker,
                    glow,
                    petal_a: soft,
                    petal_b: primary,
                    rim,
                    scrim_tint,
                }
            }
        }
    }
}

/// Linear-feel RGB 0..1 palette smoothly animated between theme switches.
#[derive(Debug, Clone, Copy)]
pub struct AccentPalette {
    pub primary: [f32; 3],
    pub soft: [f32; 3],
    pub deep: [f32; 3],
    pub glass_tint: [f32; 3],
    pub kicker: [f32; 3],
    pub glow: [f32; 3],
    pub petal_a: [f32; 3],
    pub petal_b: [f32; 3],
    pub rim: [f32; 3],
    pub scrim_tint: [f32; 3],
}

impl AccentPalette {
    pub fn lerp(self, target: Self, t: f32) -> Self {
        let l = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] {
            [
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
                a[2] + (b[2] - a[2]) * t,
            ]
        };
        Self {
            primary: l(self.primary, target.primary),
            soft: l(self.soft, target.soft),
            deep: l(self.deep, target.deep),
            glass_tint: l(self.glass_tint, target.glass_tint),
            kicker: l(self.kicker, target.kicker),
            glow: l(self.glow, target.glow),
            petal_a: l(self.petal_a, target.petal_a),
            petal_b: l(self.petal_b, target.petal_b),
            rim: l(self.rim, target.rim),
            scrim_tint: l(self.scrim_tint, target.scrim_tint),
        }
    }

    pub fn c32(rgb: [f32; 3], alpha: f32) -> Color32 {
        Color32::from_rgba_unmultiplied(
            (rgb[0].clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
            (rgb[1].clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
            (rgb[2].clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
            (alpha.clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
        )
    }

    pub fn primary_c32(&self) -> Color32 {
        Self::c32(self.primary, 1.0)
    }

    pub fn soft_c32(&self, alpha: f32) -> Color32 {
        Self::c32(self.soft, alpha)
    }

    pub fn kicker_c32(&self) -> Color32 {
        Self::c32(self.kicker, 1.0)
    }

    pub fn glow_c32(&self, alpha: f32) -> Color32 {
        Self::c32(self.glow, alpha)
    }

    /// Auto-contrast dark or bright text drawn atop filled accent CTAs & pills.
    pub fn text_on_accent(&self) -> Color32 {
        let lum = 0.2126 * self.primary[0] + 0.7152 * self.primary[1] + 0.0722 * self.primary[2];
        if lum > 0.42 {
            Self::c32(self.deep, 1.0)
        } else {
            Color32::from_rgb(255, 250, 253)
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LiquidGlassProfile {
    #[default]
    LiquidVisibility,
    TrueLiquidGlass,
    ExtraReadability,
}

impl LiquidGlassProfile {
    pub const ALL: [Self; 3] = [
        Self::LiquidVisibility,
        Self::TrueLiquidGlass,
        Self::ExtraReadability,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::LiquidVisibility => "Liquid Visibility",
            Self::TrueLiquidGlass => "True liquid glass",
            Self::ExtraReadability => "Extra readability",
        }
    }

    pub fn blur_radius(self, diffusion: f32) -> f32 {
        match self {
            Self::LiquidVisibility => 8.0 + 8.0 * diffusion,
            Self::TrueLiquidGlass => 0.0,
            Self::ExtraReadability => 15.0 + 9.0 * diffusion,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[repr(u32)]
pub enum GroveSky {
    #[default]
    Day,
    Sunset,
    Night,
}

impl GroveSky {
    pub const ALL: [Self; 3] = [Self::Day, Self::Sunset, Self::Night];

    pub fn label(self) -> &'static str {
        match self {
            Self::Day => "Day",
            Self::Sunset => "Sunset",
            Self::Night => "Night",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BerryAppearance {
    pub accent: AccentTheme,
    pub custom_rgb: [u8; 3],
    pub glass_profile: LiquidGlassProfile,
    pub tint_glass: bool,
    pub grove_sky: GroveSky,
    /// Accent atmospheric tint percentage (0..=65).
    pub tint: f32,
    /// Optical diffusion using the legacy saved range (3..=42).
    pub blur: f32,
    /// Physical liquid-glass edge refraction strength % (0..=150).
    pub refraction: f32,
    /// Falling cherry blossom petals toggle.
    pub petals: bool,
    /// Optional 3D parallax depth & perspective toggle.
    pub parallax_3d: bool,
    /// 3D parallax strength % (0..=150).
    pub parallax_strength: f32,
}

impl Default for BerryAppearance {
    fn default() -> Self {
        Self {
            accent: AccentTheme::Berry,
            custom_rgb: [255, 142, 196],
            glass_profile: LiquidGlassProfile::default(),
            tint_glass: true,
            grove_sky: GroveSky::Day,
            tint: 26.0,
            blur: 20.0,
            refraction: 100.0,
            petals: true,
            parallax_3d: true,
            parallax_strength: 100.0,
        }
    }
}

impl BerryAppearance {
    pub fn file_path(paths: &AppPaths) -> std::path::PathBuf {
        paths.root.join("berry_appearance.json")
    }

    pub fn load(paths: &AppPaths) -> Self {
        let path = Self::file_path(paths);
        Self::load_from(&path)
    }

    pub fn load_from(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str::<Self>(&s).ok())
            .map(|mut a| {
                a.clamp();
                a
            })
            .unwrap_or_default()
    }

    pub fn save(&self, paths: &AppPaths) {
        let path = Self::file_path(paths);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }

    pub fn clamp(&mut self) {
        self.tint = self.tint.clamp(0.0, 65.0);
        self.blur = self.blur.clamp(3.0, 42.0);
        self.refraction = self.refraction.clamp(0.0, 150.0);
        self.parallax_strength = self.parallax_strength.clamp(0.0, 150.0);
    }

    pub fn reset_style(&mut self) {
        let keep_accent = self.accent;
        let keep_custom = self.custom_rgb;
        *self = Self::default();
        self.accent = keep_accent;
        self.custom_rgb = keep_custom;
    }
}

pub fn rgb_to_hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    let h = if d < 1e-6 {
        0.0
    } else if (mx - r).abs() < 1e-6 {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if (mx - g).abs() < 1e-6 {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let s = if mx < 1e-6 { 0.0 } else { d / mx };
    (h, s, mx)
}

pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [f32; 3] {
    let c = v * s;
    let hp = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (hp.rem_euclid(2.0) - 1.0).abs());
    let (r1, g1, b1) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [
        (r1 + m).clamp(0.0, 1.0),
        (g1 + m).clamp(0.0, 1.0),
        (b1 + m).clamp(0.0, 1.0),
    ]
}

/// User-owned artwork is opt-in and stays outside the distributable build.
pub(crate) fn local_art(relative: &str) -> Option<std::path::PathBuf> {
    std::env::var_os("BERRY_ART_DIR")
        .filter(|value| !value.is_empty())
        .map(|dir| std::path::PathBuf::from(dir).join(relative))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_contrast_and_lerp() {
        let b = AccentTheme::Berry.palette();
        let m = AccentTheme::Mint.palette();
        let mid = b.lerp(m, 0.5);
        assert!(mid.primary[0] > 0.4 && mid.primary[0] < 1.0);
        // Bright pastel accents get dark crisp text.
        assert!(b.text_on_accent().r() < 120);
        assert!(m.text_on_accent().r() < 120);
        let dark_custom = AccentTheme::Custom([28, 12, 60]).palette();
        assert!(dark_custom.text_on_accent().r() > 200);
    }

    #[test]
    fn custom_hue_shift_is_finite() {
        let (delta, sat) = AccentTheme::Custom([80, 220, 255]).custom_hue_shift_rad();
        assert!(delta.is_finite());
        assert!(sat >= 0.85 && sat <= 1.45);
    }

    #[test]
    fn appearance_roundtrip_and_clamp() {
        let mut a = BerryAppearance {
            accent: AccentTheme::Lilac,
            tint: 999.0,
            blur: -4.0,
            refraction: 200.0,
            parallax_3d: false,
            parallax_strength: 500.0,
            ..Default::default()
        };
        a.clamp();
        assert_eq!(a.tint, 65.0);
        assert_eq!(a.blur, 3.0);
        assert_eq!(a.refraction, 150.0);
        assert_eq!(a.parallax_strength, 150.0);
        let json = serde_json::to_string(&a).unwrap();
        let parsed: BerryAppearance = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.accent, AccentTheme::Lilac);
        assert!(!parsed.parallax_3d);
    }

    #[test]
    fn existing_appearance_files_get_default_profile_and_accent_tint() {
        let mut appearance: BerryAppearance =
            serde_json::from_str(r#"{"blur":28,"refraction":82}"#).unwrap();
        assert_eq!(
            appearance.glass_profile,
            LiquidGlassProfile::LiquidVisibility
        );
        assert!(appearance.tint_glass);
        assert_eq!(appearance.grove_sky, GroveSky::Day);
        assert_eq!(appearance.blur, 28.0);
        assert_eq!(appearance.refraction, 82.0);

        appearance.glass_profile = LiquidGlassProfile::TrueLiquidGlass;
        appearance.tint_glass = false;
        appearance.grove_sky = GroveSky::Sunset;
        let saved = serde_json::to_string(&appearance).unwrap();
        let restored: BerryAppearance = serde_json::from_str(&saved).unwrap();
        assert_eq!(restored.glass_profile, LiquidGlassProfile::TrueLiquidGlass);
        assert!(!restored.tint_glass);
        assert_eq!(restored.grove_sky, GroveSky::Sunset);
    }
}
