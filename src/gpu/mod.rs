//! Custom multi-pass `wgpu` Liquid Glass, Petals & 3D Parallax Engine.
//!
//! All passes are pure Rust + WGSL executed inside `egui_wgpu`'s native Vulkan render graph.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use bytemuck::{Pod, Zeroable};
use egui::Rect;
use egui_wgpu::{Callback, CallbackResources, CallbackTrait, RenderState, ScreenDescriptor};

use crate::appearance::{AccentPalette, GroveSky, LiquidGlassProfile};

const GROVE_FILES: [&str; 5] = ["berry.jpg", "rose.jpg", "lilac.jpg", "sky.jpg", "mint.jpg"];

/// Abstract landscape for source builds without a local art pack.
fn default_backdrop(theme: usize) -> image::RgbaImage {
    let accents = [
        [201., 91., 145.],
        [201., 80., 108.],
        [150., 114., 212.],
        [68., 169., 219.],
        [67., 176., 142.],
    ];
    let accent = accents[theme];
    image::RgbaImage::from_fn(960, 600, |column, row| {
        let x = column as f32 / 960.0;
        let y = row as f32 / 600.0;
        let hill = |height: f32, scale: f32, phase: f32| {
            height
                + scale
                    * ((x * 11.0 + phase).sin()
                        + 0.4 * (x * 24.0 - phase).sin()
                        + 0.13 * (x * 49.0).cos())
        };
        let distant = hill(0.52, 0.068, 0.3);
        let middle = hill(0.64, 0.085, 2.1);
        let near = hill(0.83, 0.074, 0.8);
        let sky = ((distant - y) * 600.0 + 0.5).clamp(0.0, 1.0);
        let top = [49.0, 71.0, 132.0];
        let horizon = [170.0, 199.0, 221.0];
        let shade = if y > near {
            0.21
        } else if y > middle {
            0.35
        } else {
            0.55
        };
        let light = (y * 1.8).clamp(0.0, 1.0);
        let rgb = std::array::from_fn::<_, 3, _>(|i| {
            let air = top[i] + (horizon[i] - top[i]) * light;
            (air * sky + (accent[i] * shade + 14.0) * (1.0 - sky)) as u8
        });
        image::Rgba([rgb[0], rgb[1], rgb[2], (sky * 255.0) as u8])
    })
}

fn local_backdrops() -> Option<Vec<image::RgbaImage>> {
    let mask = image::open(crate::appearance::local_art(
        "backgrounds/grove-sky-mask.png",
    )?)
    .ok()?
    .into_luma8();
    GROVE_FILES
        .iter()
        .map(|name| {
            let mut image = image::open(crate::appearance::local_art(&format!(
                "backgrounds/{name}"
            ))?)
            .ok()?
            .into_rgba8();
            if image.dimensions() != mask.dimensions() {
                return None;
            }
            for (pixel, coverage) in image.pixels_mut().zip(mask.as_raw()) {
                pixel[3] = *coverage;
            }
            Some(image)
        })
        .collect()
}

const BACKDROP_WGSL: &str = include_str!("shaders/backdrop.wgsl");
const PETALS_WGSL: &str = include_str!("shaders/petals.wgsl");
const LIQUID_GLASS_WGSL: &str = include_str!("shaders/liquid_glass.wgsl");

const BACK_PETAL_COUNT: usize = 28;
const FRONT_PETAL_COUNT: usize = 10;

static NEXT_GLASS_SLOT: AtomicU64 = AtomicU64::new(1);

pub fn next_glass_slot() -> u64 {
    NEXT_GLASS_SLOT.fetch_add(1, Ordering::Relaxed)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum GlassKind {
    Panel = 0,
    Pill = 1,
    AccentCta = 2,
    Dialog = 3,
    SubtleInput = 4,
    HoverTile = 5,
    ClearAction = 6,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct BackdropUniforms {
    pub resolution: [f32; 2],
    pub parallax_offset: [f32; 2],
    pub tab_pan: f32,
    pub parallax_enabled: f32,
    pub bg_blend: f32,
    pub tint_strength: f32,
    pub page_scrim: f32,
    pub hue_shift_rad: f32,
    pub sat_mul: f32,
    pub custom_mode: f32,
    pub bg_aspect: f32,
    pub time: f32,
    pub is_srgb_surface: f32,
    pub grove_sky: u32,
    pub accent_primary: [f32; 4],
    pub scrim_tint: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct PetalUniforms {
    pub resolution: [f32; 2],
    pub parallax_offset: [f32; 2],
    pub petal_a: [f32; 4],
    pub petal_b: [f32; 4],
    pub time: f32,
    pub is_srgb_surface: f32,
    pub opacity_mul: f32,
    pub _pad: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct PetalInstance {
    pub pos_size: [f32; 4], // x, y (0..1), size_px, depth
    pub motion: [f32; 4],   // angle, spin, hue_mix, alpha
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct GlassGlobals {
    pub resolution: [f32; 2],
    pub pixels_per_point: f32,
    pub is_srgb_surface: f32,
    pub refraction_mul: f32,
    pub diffusion: f32,
    pub tint: f32,
    pub profile_blur: f32,
    pub accent_primary: [f32; 4],
    // RGB is the theme tint; alpha is 1 when the glass should use that tint.
    pub glass_tint: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct GlassParams {
    pub rect_px: [f32; 4],
    pub style: [f32; 4],  // radius_px, kind, hover, active
    pub opts: [f32; 4],   // opacity, tint, diffusion mix, smooth union width
    pub optics: [f32; 4], // bevel width, lens depth, IOR, dispersion
    pub companion_px: [f32; 4],
}

#[derive(Clone, Copy)]
struct PetalSeed {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    size: f32,
    depth: f32,
    phase: f32,
    spin: f32,
    hue_mix: f32,
    alpha: f32,
}

fn make_petal_seeds(count: usize, front: bool) -> Vec<PetalSeed> {
    let mut s: u64 = if front {
        0x9E37_79B9_7F4A_7C15
    } else {
        0xD1B5_4A32_D192_ED03
    };
    let mut rnd = || -> f32 {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        ((s >> 40) as f32) / ((1u64 << 24) as f32)
    };
    (0..count)
        .map(|_| PetalSeed {
            x: rnd(),
            y: rnd(),
            vx: -0.012 - rnd() * 0.022,
            vy: 0.028 + rnd() * 0.044,
            size: if front {
                6.5 + rnd() * 6.0
            } else {
                4.2 + rnd() * 5.2
            },
            depth: if front {
                1.05 + rnd() * 0.42
            } else {
                0.34 + rnd() * 0.48
            },
            phase: rnd() * std::f32::consts::TAU,
            spin: 0.55 + rnd() * 1.45,
            hue_mix: rnd(),
            alpha: if front {
                0.28 + rnd() * 0.24
            } else {
                0.46 + rnd() * 0.38
            },
        })
        .collect()
}

/// Shared scene parameters passed to `BackdropCallback` each frame.
#[derive(Clone, Copy, Debug)]
pub struct FrameSceneParams {
    pub time: f32,
    pub prev_bg: usize,
    pub curr_bg: usize,
    pub bg_blend: f32,
    pub parallax_offset: [f32; 2],
    pub tab_pan: f32,
    pub parallax_enabled: bool,
    pub tint_strength: f32,
    pub blur_px: f32,
    pub grove_sky: GroveSky,
    pub glass_profile: LiquidGlassProfile,
    pub tint_glass: bool,
    pub refraction_mul: f32,
    pub page_scrim: f32,
    pub petals_enabled: bool,
    pub custom_mode: bool,
    pub hue_shift_rad: f32,
    pub sat_mul: f32,
    pub palette: AccentPalette,
}

struct OffscreenTargets {
    width: u32,
    height: u32,
    scene: wgpu::TextureView,
    backdrop_copy: wgpu::Texture,
    backdrop_view: wgpu::TextureView,
    blit_bg: wgpu::BindGroup,
    glass_bg: wgpu::BindGroup,
}

pub struct GpuResources {
    surface_format: wgpu::TextureFormat,
    is_srgb_surface: bool,
    pixels_per_point: f32,
    sampler: wgpu::Sampler,
    bg_views: Vec<wgpu::TextureView>,
    bg_aspect: f32,

    backdrop_bgl: wgpu::BindGroupLayout,
    backdrop_uniform_buf: wgpu::Buffer,
    scene_pipeline: wgpu::RenderPipeline,
    blit_pipeline: wgpu::RenderPipeline,
    window_corner_pipeline: wgpu::RenderPipeline,

    petal_uniform_buf_back: wgpu::Buffer,
    petal_uniform_buf_front: wgpu::Buffer,
    petal_bg_back: wgpu::BindGroup,
    petal_bg_front: wgpu::BindGroup,
    petal_pipeline_scene: wgpu::RenderPipeline,
    petal_pipeline_surface: wgpu::RenderPipeline,
    back_petal_buf: wgpu::Buffer,
    front_petal_buf: wgpu::Buffer,
    back_seeds: Vec<PetalSeed>,
    front_seeds: Vec<PetalSeed>,

    glass_bgl: wgpu::BindGroupLayout,
    glass_pipeline: wgpu::RenderPipeline,
    glass_globals_buf: wgpu::Buffer,
    glass_storage_buf: wgpu::Buffer,
    glass_storage_cap: usize,
    staging: wgpu::util::StagingBelt,
    glass_instances: Vec<GlassParams>,
    glass_slots: HashMap<u64, u32>,

    targets: Option<OffscreenTargets>,
    last_prev_bg: usize,
    last_curr_bg: usize,
    cached_scene_bg: Option<wgpu::BindGroup>,
}

fn create_target(device: &wgpu::Device, w: u32, h: u32, label: &str) -> wgpu::TextureView {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: w.max(1),
            height: h.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}

fn upload_bg_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    img: &image::RgbaImage,
    label: &str,
) -> (wgpu::TextureView, f32) {
    let (w, h) = img.dimensions();
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        img.as_raw(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * w),
            rows_per_image: Some(h),
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    (
        tex.create_view(&wgpu::TextureViewDescriptor::default()),
        w as f32 / h.max(1) as f32,
    )
}

pub fn init(render_state: &RenderState) {
    let device = &render_state.device;
    let queue = &render_state.queue;
    let surface_format = render_state.target_format;
    let is_srgb_surface = surface_format.is_srgb();

    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("berry_linear_sampler"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });

    let backgrounds =
        local_backdrops().unwrap_or_else(|| (0..GROVE_FILES.len()).map(default_backdrop).collect());
    let mut bg_views = Vec::with_capacity(backgrounds.len());
    let mut bg_aspect = 1.6;
    for (i, image) in backgrounds.iter().enumerate() {
        let (view, aspect) = upload_bg_texture(device, queue, image, &format!("berry_bg_{i}"));
        bg_aspect = aspect;
        bg_views.push(view);
    }

    // ---- Backdrop pipelines ------------------------------------------------
    let backdrop_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("backdrop_wgsl"),
        source: wgpu::ShaderSource::Wgsl(BACKDROP_WGSL.into()),
    });
    let backdrop_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("backdrop_bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
        ],
    });
    let backdrop_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("backdrop_pl"),
        bind_group_layouts: &[&backdrop_bgl],
        push_constant_ranges: &[],
    });
    let scene_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("backdrop_scene_pipeline"),
        layout: Some(&backdrop_layout),
        vertex: wgpu::VertexState {
            module: &backdrop_shader,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &backdrop_shader,
            entry_point: Some("fs_scene"),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba8Unorm,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    });
    let blit_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("backdrop_blit_pipeline"),
        layout: Some(&backdrop_layout),
        vertex: wgpu::VertexState {
            module: &backdrop_shader,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &backdrop_shader,
            entry_point: Some("fs_blit"),
            targets: &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    });
    let backdrop_uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("backdrop_uniforms"),
        size: std::mem::size_of::<BackdropUniforms>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let retain_coverage = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::SrcAlpha,
        operation: wgpu::BlendOperation::Add,
    };
    let window_corner_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("window_corner_mask"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &backdrop_shader,
            entry_point: Some("vs_mask_corner"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &backdrop_shader,
            entry_point: Some("fs_mask_corner"),
            targets: &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend: Some(wgpu::BlendState {
                    color: retain_coverage,
                    alpha: retain_coverage,
                }),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    });

    // ---- Petal pipelines ---------------------------------------------------
    let petal_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("petals_wgsl"),
        source: wgpu::ShaderSource::Wgsl(PETALS_WGSL.into()),
    });
    let petal_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("petal_bgl"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let petal_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("petal_pl"),
        bind_group_layouts: &[&petal_bgl],
        push_constant_ranges: &[],
    });
    let petal_vbuf_layout = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<PetalInstance>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &[
            wgpu::VertexAttribute {
                offset: 0,
                shader_location: 0,
                format: wgpu::VertexFormat::Float32x4,
            },
            wgpu::VertexAttribute {
                offset: 16,
                shader_location: 1,
                format: wgpu::VertexFormat::Float32x4,
            },
        ],
    };
    let make_petal_pipe = |format: wgpu::TextureFormat, label: &str| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&petal_layout),
            vertex: wgpu::VertexState {
                module: &petal_shader,
                entry_point: Some("vs_main"),
                buffers: std::slice::from_ref(&petal_vbuf_layout),
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &petal_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        })
    };
    let petal_pipeline_scene = make_petal_pipe(wgpu::TextureFormat::Rgba8Unorm, "petal_scene");
    let petal_pipeline_surface = make_petal_pipe(surface_format, "petal_surface");

    let petal_uniform_buf_back = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("petal_u_back"),
        size: std::mem::size_of::<PetalUniforms>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let petal_uniform_buf_front = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("petal_u_front"),
        size: std::mem::size_of::<PetalUniforms>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let petal_bg_back = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("petal_bg_back"),
        layout: &petal_bgl,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: petal_uniform_buf_back.as_entire_binding(),
        }],
    });
    let petal_bg_front = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("petal_bg_front"),
        layout: &petal_bgl,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: petal_uniform_buf_front.as_entire_binding(),
        }],
    });
    let back_petal_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("back_petal_vbuf"),
        size: (BACK_PETAL_COUNT * std::mem::size_of::<PetalInstance>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let front_petal_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("front_petal_vbuf"),
        size: (FRONT_PETAL_COUNT * std::mem::size_of::<PetalInstance>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    // ---- Liquid Glass pipeline ---------------------------------------------
    let glass_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("liquid_glass_wgsl"),
        source: wgpu::ShaderSource::Wgsl(LIQUID_GLASS_WGSL.into()),
    });
    let glass_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("glass_bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });
    let glass_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("glass_pl"),
        bind_group_layouts: &[&glass_bgl],
        push_constant_ranges: &[],
    });
    let glass_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("liquid_glass_pipeline"),
        layout: Some(&glass_layout),
        vertex: wgpu::VertexState {
            module: &glass_shader,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &glass_shader,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    });
    let glass_globals_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("glass_globals"),
        size: std::mem::size_of::<GlassGlobals>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let glass_storage_cap = 512usize;
    let glass_storage_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("glass_instances"),
        size: (glass_storage_cap * std::mem::size_of::<GlassParams>()) as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let resources = GpuResources {
        surface_format,
        is_srgb_surface,
        pixels_per_point: 1.0,
        sampler,
        bg_views,
        bg_aspect,
        backdrop_bgl,
        backdrop_uniform_buf,
        scene_pipeline,
        blit_pipeline,
        window_corner_pipeline,
        petal_uniform_buf_back,
        petal_uniform_buf_front,
        petal_bg_back,
        petal_bg_front,
        petal_pipeline_scene,
        petal_pipeline_surface,
        back_petal_buf,
        front_petal_buf,
        back_seeds: make_petal_seeds(BACK_PETAL_COUNT, false),
        front_seeds: make_petal_seeds(FRONT_PETAL_COUNT, true),
        glass_bgl,
        glass_pipeline,
        glass_globals_buf,
        glass_storage_buf,
        glass_storage_cap,
        staging: wgpu::util::StagingBelt::new(64 * 1024),
        glass_instances: Vec::with_capacity(glass_storage_cap),
        glass_slots: HashMap::with_capacity(glass_storage_cap),
        targets: None,
        last_prev_bg: usize::MAX,
        last_curr_bg: usize::MAX,
        cached_scene_bg: None,
    };

    render_state
        .renderer
        .write()
        .callback_resources
        .insert(resources);
    log::info!(
        "Berry wgpu liquid glass engine initialized (format={:?}, srgb={})",
        surface_format,
        is_srgb_surface
    );
}

impl GpuResources {
    fn ensure_targets(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        let needs_rebuild = match &self.targets {
            Some(t) => t.width != width || t.height != height,
            None => true,
        };
        if !needs_rebuild {
            return;
        }
        let scene = create_target(device, width, height, "berry_scene");
        let sampling_format = self.surface_format.add_srgb_suffix();
        let backdrop_copy = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("berry_live_backdrop"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.surface_format,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[sampling_format],
        });
        let backdrop_view = backdrop_copy.create_view(&wgpu::TextureViewDescriptor {
            format: Some(sampling_format),
            ..Default::default()
        });

        let blit_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("berry_blit_bg"),
            layout: &self.backdrop_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.backdrop_uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&scene),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&scene),
                },
            ],
        });

        let glass_bg = self.make_glass_bg(device, &backdrop_view);

        self.targets = Some(OffscreenTargets {
            width,
            height,
            scene,
            backdrop_copy,
            backdrop_view,
            blit_bg,
            glass_bg,
        });
    }

    fn make_glass_bg(
        &self,
        device: &wgpu::Device,
        backdrop: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("berry_glass_bg"),
            layout: &self.glass_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.glass_globals_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(backdrop),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: self.glass_storage_buf.as_entire_binding(),
                },
            ],
        })
    }

    fn ensure_scene_bg(&mut self, device: &wgpu::Device, prev_bg: usize, curr_bg: usize) {
        let p = prev_bg.min(self.bg_views.len() - 1);
        let c = curr_bg.min(self.bg_views.len() - 1);
        if self.cached_scene_bg.is_some() && self.last_prev_bg == p && self.last_curr_bg == c {
            return;
        }
        self.last_prev_bg = p;
        self.last_curr_bg = c;
        self.cached_scene_bg = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("berry_scene_bg"),
            layout: &self.backdrop_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.backdrop_uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&self.bg_views[p]),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&self.bg_views[c]),
                },
            ],
        }));
    }

    fn compute_petals<const N: usize>(
        seeds: &[PetalSeed],
        time: f32,
        ppp: f32,
    ) -> [PetalInstance; N] {
        std::array::from_fn(|i| {
            let s = seeds[i];
            let x =
                (s.x + s.vx * time + (time * 0.45 + s.phase).sin() * 0.025).rem_euclid(1.16) - 0.08;
            let y = (s.y + s.vy * time).rem_euclid(1.16) - 0.08;
            let angle = s.phase + time * s.spin * 0.72;
            PetalInstance {
                pos_size: [x, y, s.size * ppp, s.depth],
                motion: [angle, s.spin, s.hue_mix, s.alpha],
            }
        })
    }
}

fn upload(
    belt: &mut wgpu::util::StagingBelt,
    encoder: &mut wgpu::CommandEncoder,
    device: &wgpu::Device,
    buffer: &wgpu::Buffer,
    bytes: &[u8],
) {
    let Some(size) = wgpu::BufferSize::new(bytes.len() as u64) else {
        return;
    };
    belt.write_buffer(encoder, buffer, 0, size, device)
        .copy_from_slice(bytes);
}

pub struct BackdropCallback {
    pub scene: FrameSceneParams,
}

impl CallbackTrait for BackdropCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        _queue: &wgpu::Queue,
        screen_descriptor: &ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(res) = callback_resources.get_mut::<GpuResources>() else {
            return vec![];
        };
        let w = screen_descriptor.size_in_pixels[0].max(1);
        let h = screen_descriptor.size_in_pixels[1].max(1);
        let ppp = screen_descriptor.pixels_per_point.max(0.5);

        res.pixels_per_point = ppp;
        res.glass_instances.clear();
        res.glass_slots.clear();
        res.ensure_targets(device, w, h);
        res.ensure_scene_bg(device, self.scene.prev_bg, self.scene.curr_bg);

        res.staging.recall();
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("berry_backdrop_encoder"),
        });

        let p = &self.scene.palette;
        let bu = BackdropUniforms {
            resolution: [w as f32, h as f32],
            parallax_offset: self.scene.parallax_offset,
            tab_pan: self.scene.tab_pan,
            parallax_enabled: if self.scene.parallax_enabled {
                1.0
            } else {
                0.0
            },
            bg_blend: self.scene.bg_blend.clamp(0.0, 1.0),
            tint_strength: (self.scene.tint_strength / 100.0).clamp(0.0, 0.65),
            page_scrim: self.scene.page_scrim.clamp(0.0, 1.0),
            hue_shift_rad: self.scene.hue_shift_rad,
            sat_mul: self.scene.sat_mul,
            custom_mode: if self.scene.custom_mode { 1.0 } else { 0.0 },
            bg_aspect: res.bg_aspect,
            time: self.scene.time,
            is_srgb_surface: if res.is_srgb_surface { 1.0 } else { 0.0 },
            grove_sky: self.scene.grove_sky as u32,
            accent_primary: [p.primary[0], p.primary[1], p.primary[2], 1.0],
            scrim_tint: [p.scrim_tint[0], p.scrim_tint[1], p.scrim_tint[2], 1.0],
        };
        upload(
            &mut res.staging,
            &mut encoder,
            device,
            &res.backdrop_uniform_buf,
            bytemuck::bytes_of(&bu),
        );

        // Petals
        let back_u = PetalUniforms {
            resolution: [w as f32, h as f32],
            parallax_offset: if self.scene.parallax_enabled {
                self.scene.parallax_offset
            } else {
                [0.0, 0.0]
            },
            petal_a: [p.petal_a[0], p.petal_a[1], p.petal_a[2], 1.0],
            petal_b: [p.petal_b[0], p.petal_b[1], p.petal_b[2], 1.0],
            time: self.scene.time,
            is_srgb_surface: 0.0,
            opacity_mul: if self.scene.petals_enabled { 0.85 } else { 0.0 },
            _pad: 0.0,
        };
        let front_u = PetalUniforms {
            is_srgb_surface: if res.is_srgb_surface { 1.0 } else { 0.0 },
            opacity_mul: if self.scene.petals_enabled && self.scene.parallax_enabled {
                0.45
            } else {
                0.0
            },
            ..back_u
        };
        upload(
            &mut res.staging,
            &mut encoder,
            device,
            &res.petal_uniform_buf_back,
            bytemuck::bytes_of(&back_u),
        );
        upload(
            &mut res.staging,
            &mut encoder,
            device,
            &res.petal_uniform_buf_front,
            bytemuck::bytes_of(&front_u),
        );

        if self.scene.petals_enabled {
            let back = GpuResources::compute_petals::<BACK_PETAL_COUNT>(
                &res.back_seeds,
                self.scene.time,
                ppp,
            );
            upload(
                &mut res.staging,
                &mut encoder,
                device,
                &res.back_petal_buf,
                bytemuck::cast_slice(&back),
            );
            let front = GpuResources::compute_petals::<FRONT_PETAL_COUNT>(
                &res.front_seeds,
                self.scene.time,
                ppp,
            );
            upload(
                &mut res.staging,
                &mut encoder,
                device,
                &res.front_petal_buf,
                bytemuck::cast_slice(&front),
            );
        }

        let diffusion = ((self.scene.blur_px - 3.0) / 39.0).clamp(0.0, 1.0);
        let gg = GlassGlobals {
            resolution: [w as f32, h as f32],
            pixels_per_point: ppp,
            is_srgb_surface: if res.is_srgb_surface { 1.0 } else { 0.0 },
            refraction_mul: self.scene.refraction_mul.clamp(0.0, 2.0),
            diffusion,
            tint: self.scene.tint_strength / 100.0,
            profile_blur: self.scene.glass_profile.blur_radius(diffusion),
            accent_primary: [p.primary[0], p.primary[1], p.primary[2], 1.0],
            glass_tint: [
                p.glass_tint[0],
                p.glass_tint[1],
                p.glass_tint[2],
                if self.scene.tint_glass { 1.0 } else { 0.0 },
            ],
        };
        upload(
            &mut res.staging,
            &mut encoder,
            device,
            &res.glass_globals_buf,
            bytemuck::bytes_of(&gg),
        );

        let targets = res.targets.as_ref().unwrap();
        let scene_bg = res.cached_scene_bg.as_ref().unwrap();

        // Pass 1: Scene backdrop
        {
            let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("berry_scene_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.scene,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            rp.set_pipeline(&res.scene_pipeline);
            rp.set_bind_group(0, scene_bg, &[]);
            rp.draw(0..3, 0..1);

            if self.scene.petals_enabled {
                rp.set_pipeline(&res.petal_pipeline_scene);
                rp.set_bind_group(0, &res.petal_bg_back, &[]);
                rp.set_vertex_buffer(0, res.back_petal_buf.slice(..));
                rp.draw(0..6, 0..BACK_PETAL_COUNT as u32);
            }
        }

        vec![encoder.finish()]
    }

    fn finish_prepare(
        &self,
        device: &wgpu::Device,
        _queue: &wgpu::Queue,
        egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(res) = callback_resources.get_mut::<GpuResources>() else {
            return vec![];
        };
        if res.glass_instances.len() > res.glass_storage_cap {
            let new_cap = (res.glass_instances.len() * 2).next_power_of_two();
            res.glass_storage_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("glass_instances_grown"),
                size: (new_cap * std::mem::size_of::<GlassParams>()) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            res.glass_storage_cap = new_cap;
            if let Some(t) = &res.targets {
                let new_bg = res.make_glass_bg(device, &t.backdrop_view);
                if let Some(t_mut) = &mut res.targets {
                    t_mut.glass_bg = new_bg;
                }
            }
        }
        upload(
            &mut res.staging,
            egui_encoder,
            device,
            &res.glass_storage_buf,
            bytemuck::cast_slice(&res.glass_instances),
        );
        res.staging.finish();
        vec![]
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &CallbackResources,
    ) {
        let Some(res) = callback_resources.get::<GpuResources>() else {
            return;
        };
        let Some(targets) = &res.targets else {
            return;
        };
        render_pass.set_pipeline(&res.blit_pipeline);
        render_pass.set_bind_group(0, &targets.blit_bg, &[]);
        render_pass.draw(0..3, 0..1);
    }
}

pub struct LiquidGlassCallback {
    pub slot_id: u64,
    pub rect_pts: Rect,
    pub radius_pts: f32,
    pub kind: GlassKind,
    pub hover: f32,
    pub active: f32,
    pub opacity: f32,
    pub tint_override: f32,
    pub diffusion_mix: f32,
    pub companion: Option<Rect>,
}

impl CallbackTrait for LiquidGlassCallback {
    fn backdrop_region(&self, info: egui::PaintCallbackInfo) -> Option<Rect> {
        // Covers the maximum ray displacement, diffusion and bilinear footprint.
        Some(info.viewport.intersect(info.clip_rect).expand(28.0))
    }

    fn capture_backdrop(
        &self,
        region: Rect,
        encoder: &mut wgpu::CommandEncoder,
        source: &wgpu::Texture,
        resources: &CallbackResources,
    ) {
        let Some(res) = resources.get::<GpuResources>() else {
            return;
        };
        let Some(targets) = &res.targets else {
            return;
        };
        let ppp = res.pixels_per_point;
        let min_x = ((region.min.x * ppp).floor() as u32).min(targets.width);
        let min_y = ((region.min.y * ppp).floor() as u32).min(targets.height);
        let max_x = ((region.max.x * ppp).ceil() as u32).min(targets.width);
        let max_y = ((region.max.y * ppp).ceil() as u32).min(targets.height);
        if min_x >= max_x || min_y >= max_y {
            return;
        }
        let origin = wgpu::Origin3d {
            x: min_x,
            y: min_y,
            z: 0,
        };
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                origin,
                ..source.as_image_copy()
            },
            wgpu::TexelCopyTextureInfo {
                origin,
                ..targets.backdrop_copy.as_image_copy()
            },
            wgpu::Extent3d {
                width: max_x - min_x,
                height: max_y - min_y,
                depth_or_array_layers: 1,
            },
        );
    }

    fn prepare(
        &self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        screen_descriptor: &ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(res) = callback_resources.get_mut::<GpuResources>() {
            let ppp = screen_descriptor.pixels_per_point.max(0.5);
            let idx = res.glass_instances.len() as u32;
            let to_pixels = |r: Rect| [r.min.x * ppp, r.min.y * ppp, r.max.x * ppp, r.max.y * ppp];
            let short_side = self.rect_pts.width().min(self.rect_pts.height());
            let bevel = (self.radius_pts * 0.6 + 7.0)
                .min(short_side * 0.45)
                .min(32.0);
            let depth_scale = if self.kind == GlassKind::ClearAction {
                0.79
            } else {
                0.60
            };
            let depth = (short_side * depth_scale).clamp(12.0, 39.0);
            res.glass_instances.push(GlassParams {
                rect_px: to_pixels(self.rect_pts),
                style: [
                    self.radius_pts * ppp,
                    self.kind as u32 as f32,
                    self.hover,
                    self.active,
                ],
                opts: [
                    self.opacity,
                    self.tint_override,
                    self.diffusion_mix,
                    if self.companion.is_some() {
                        9.0 * ppp
                    } else {
                        0.0
                    },
                ],
                optics: [bevel * ppp, depth * ppp, 1.49, 0.012],
                companion_px: self.companion.map(to_pixels).unwrap_or([0.0; 4]),
            });
            res.glass_slots.insert(self.slot_id, idx);
        }
        vec![]
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &CallbackResources,
    ) {
        let Some(res) = callback_resources.get::<GpuResources>() else {
            return;
        };
        let Some(targets) = &res.targets else {
            return;
        };
        let Some(&idx) = res.glass_slots.get(&self.slot_id) else {
            return;
        };
        render_pass.set_pipeline(&res.glass_pipeline);
        render_pass.set_bind_group(0, &targets.glass_bg, &[]);
        render_pass.draw(0..6, idx..idx + 1);
    }
}

pub struct ForegroundPetalsCallback {
    pub enabled: bool,
}

impl CallbackTrait for ForegroundPetalsCallback {
    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &CallbackResources,
    ) {
        if !self.enabled {
            return;
        }
        let Some(res) = callback_resources.get::<GpuResources>() else {
            return;
        };
        render_pass.set_pipeline(&res.petal_pipeline_surface);
        render_pass.set_bind_group(0, &res.petal_bg_front, &[]);
        render_pass.set_vertex_buffer(0, res.front_petal_buf.slice(..));
        render_pass.draw(0..6, 0..FRONT_PETAL_COUNT as u32);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn paint_liquid_glass(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    kind: GlassKind,
    hover: f32,
    active: f32,
    opacity: f32,
    tint_override: f32,
    diffusion_mix: f32,
) {
    paint_lens(
        painter,
        rect,
        radius,
        kind,
        hover,
        active,
        opacity,
        tint_override,
        diffusion_mix,
        None,
    );
}

pub fn paint_liquid_pill(painter: &egui::Painter, rect: Rect, companion: Option<Rect>) {
    paint_lens(
        painter,
        rect,
        rect.height() * 0.5,
        GlassKind::Pill,
        0.0,
        1.0,
        1.0,
        0.0,
        0.42,
        companion,
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_lens(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    kind: GlassKind,
    hover: f32,
    active: f32,
    opacity: f32,
    tint_override: f32,
    diffusion_mix: f32,
    companion: Option<Rect>,
) {
    let opacity = opacity.min(painter.opacity());
    if rect.width() < 2.0 || rect.height() < 2.0 || opacity <= 0.01 {
        return;
    }
    let cb = LiquidGlassCallback {
        slot_id: next_glass_slot(),
        rect_pts: rect,
        radius_pts: radius,
        kind,
        hover,
        active,
        opacity,
        tint_override,
        diffusion_mix,
        companion,
    };
    let padded = companion.map_or(rect, |part| rect.union(part)).expand(3.0);
    painter.add(Callback::new_paint_callback(padded, cb));
}

pub fn paint_backdrop(painter: &egui::Painter, screen: Rect, scene: FrameSceneParams) {
    painter.add(Callback::new_paint_callback(
        screen,
        BackdropCallback { scene },
    ));
}

struct WindowCornerCallback(u32);

impl CallbackTrait for WindowCornerCallback {
    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &CallbackResources,
    ) {
        if let Some(resources) = callback_resources.get::<GpuResources>() {
            render_pass.set_pipeline(&resources.window_corner_pipeline);
            render_pass.draw(0..3, self.0..self.0 + 1);
        }
    }
}

pub fn mask_window_corners(painter: &egui::Painter, screen: Rect) {
    let size = egui::Vec2::splat(
        78.0_f32
            .min(screen.width() * 0.5)
            .min(screen.height() * 0.5),
    );
    for (corner, origin) in [
        screen.min,
        egui::pos2(screen.max.x - size.x, screen.min.y),
        egui::pos2(screen.min.x, screen.max.y - size.y),
        screen.max - size,
    ]
    .into_iter()
    .enumerate()
    {
        painter.add(Callback::new_paint_callback(
            Rect::from_min_size(origin, size),
            WindowCornerCallback(corner as u32),
        ));
    }
}

pub fn paint_foreground_petals(painter: &egui::Painter, screen: Rect, enabled: bool) {
    if enabled {
        painter.add(Callback::new_paint_callback(
            screen,
            ForegroundPetalsCallback { enabled },
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_struct_alignments_are_16_byte_multiple() {
        assert_eq!(std::mem::size_of::<BackdropUniforms>() % 16, 0);
        assert_eq!(std::mem::size_of::<PetalUniforms>() % 16, 0);
        assert_eq!(std::mem::size_of::<PetalInstance>() % 16, 0);
        assert_eq!(std::mem::size_of::<GlassGlobals>() % 16, 0);
        assert_eq!(std::mem::size_of::<GlassParams>() % 16, 0);
    }

    #[test]
    fn procedural_backdrops_have_sky_and_terrain() {
        for theme in 0..GROVE_FILES.len() {
            let image = default_backdrop(theme);
            assert_eq!(image.get_pixel(480, 0)[3], 255);
            assert_eq!(image.get_pixel(480, 599)[3], 0);
        }
    }
}
