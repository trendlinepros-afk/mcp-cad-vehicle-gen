//! wgpu renderer shared by the interactive viewport (a canvas in the app's
//! web view, via `vs-viewport-web`) and headless renders (golden-render
//! tests now, `render.view` and compare scoring later).

use std::collections::HashMap;

use glam::{Mat4, Vec3};
use vs_scene::Scene;
use wgpu::util::DeviceExt;

#[cfg(not(target_arch = "wasm32"))]
mod headless;
#[cfg(test)]
mod tests;
#[cfg(not(target_arch = "wasm32"))]
pub use headless::{render_to_rgba, HeadlessError};

pub const SAMPLES: u32 = 4;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const OBJECT_STRIDE: u64 = 256;

/// Orbit camera around a target, Z up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub target: Vec3,
    pub distance: f32,
    /// Radians around Z, 0 = looking from +X.
    pub yaw: f32,
    /// Radians above the horizon.
    pub pitch: f32,
    /// Vertical field of view, radians.
    pub fov: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            target: Vec3::new(1.5, 0.0, 1.5),
            distance: 14.0,
            yaw: 0.75,
            pitch: 0.28,
            fov: 32f32.to_radians(),
        }
    }
}

impl Camera {
    pub fn eye(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        self.target + self.distance * Vec3::new(cp * cy, cp * sy, sp)
    }

    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        let near = (self.distance * 0.02).max(0.05);
        let far = self.distance * 20.0 + 100.0;
        perspective_rh(self.fov, aspect.max(1e-3), near, far)
            * look_at_rh(self.eye(), self.target, Vec3::Z)
    }

    /// Aim at the centre of `bounds` and back off until it fits the view.
    pub fn frame(&mut self, bounds: (Vec3, Vec3), aspect: f32) {
        let (min, max) = bounds;
        self.target = (min + max) * 0.5;
        let radius = ((max - min).length() * 0.5).max(0.1);
        let half = (self.fov * 0.5).min((self.fov * 0.5).tan().atan2(1.0 / aspect.max(1e-3)));
        self.distance = radius / half.sin() * 1.05;
    }

    pub fn orbit(&mut self, d_yaw: f32, d_pitch: f32) {
        self.yaw = (self.yaw + d_yaw).rem_euclid(std::f32::consts::TAU);
        self.pitch = (self.pitch + d_pitch).clamp(-0.1, 1.5);
    }

    /// Move the target in the view plane by a fraction of the distance.
    pub fn pan(&mut self, dx: f32, dy: f32) {
        let forward = (self.target - self.eye()).normalize();
        let right = forward.cross(Vec3::Z).normalize_or_zero();
        let up = right.cross(forward);
        self.target += (-right * dx + up * dy) * self.distance;
    }

    pub fn zoom(&mut self, factor: f32) {
        self.distance = (self.distance * factor).clamp(0.5, 500.0);
    }
}

/// Right-handed perspective projection with depth in 0..1 (wgpu clip space).
pub fn perspective_rh(fov_y: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
    let f = 1.0 / (fov_y * 0.5).tan();
    let r = far / (near - far);
    Mat4::from_cols_array(&[
        f / aspect,
        0.0,
        0.0,
        0.0, //
        0.0,
        f,
        0.0,
        0.0, //
        0.0,
        0.0,
        r,
        -1.0, //
        0.0,
        0.0,
        r * near,
        0.0,
    ])
}

/// Right-handed orthographic projection with depth in 0..1.
pub fn ortho_rh(half_w: f32, half_h: f32, near: f32, far: f32) -> Mat4 {
    let r = 1.0 / (near - far);
    Mat4::from_cols_array(&[
        1.0 / half_w,
        0.0,
        0.0,
        0.0, //
        0.0,
        1.0 / half_h,
        0.0,
        0.0, //
        0.0,
        0.0,
        r,
        0.0, //
        0.0,
        0.0,
        near * r,
        1.0,
    ])
}

/// Right-handed view matrix looking from `eye` at `target`.
pub fn look_at_rh(eye: Vec3, target: Vec3, up: Vec3) -> Mat4 {
    let f = (target - eye).normalize();
    let s = f.cross(up).normalize();
    let u = s.cross(f);
    Mat4::from_cols_array(&[
        s.x,
        u.x,
        -f.x,
        0.0, //
        s.y,
        u.y,
        -f.y,
        0.0, //
        s.z,
        u.z,
        -f.z,
        0.0, //
        -s.dot(eye),
        -u.dot(eye),
        f.dot(eye),
        1.0,
    ])
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    light_view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
    key_dir: [f32; 4],
    options: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Object {
    model: [[f32; 4]; 4],
    base_color: [f32; 4],
    params: [f32; 4],
    /// x: machine condition (0 new .. 1 derelict), y: finish code,
    /// z: 1 once textured (weathering on), w: unused.
    extra: [f32; 4],
    /// Weathering layer strengths: chips, rust, dust, mud.
    layers: [f32; 4],
    /// fade, streaks.
    layers2: [f32; 4],
    _pad: [f32; 28], // to OBJECT_STRIDE bytes
}

/// Direction toward the key light (front-left, high), as in the catalog photos.
pub const KEY_DIR: Vec3 = Vec3::new(0.55, 0.62, 0.9);
/// A low evening sun: grazing light that shows facets, bad normals and flat
/// paint a soft studio hides.
pub const LOW_SUN_DIR: Vec3 = Vec3::new(0.62, 0.75, 0.24);

/// How the scene is lit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lighting {
    /// Soft studio: high key light, fill and rim.
    #[default]
    Studio,
    /// A low warm sun with a blue sky.
    LowSun,
}
const SHADOW_SIZE: u32 = 2048;

/// A pin marker drawn as a bright ball.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Marker {
    pub position: Vec3,
    /// Linear RGB.
    pub color: [f32; 3],
    pub radius: f32,
}

/// Baked maps for one surface: RGBA8, `size` square, row 0 at the top.
pub struct SurfaceMaps<'a> {
    pub size: u32,
    /// sRGB colour.
    pub albedo: &'a [u8],
    /// Tangent-space normal, OpenGL (+Y up).
    pub normal: &'a [u8],
    /// Occlusion, roughness, metal, glow.
    pub orm: &'a [u8],
}

struct GpuSurface {
    node: usize,
    /// Index of the surface within its node.
    surface: usize,
    material: usize,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct AoUniform {
    view_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    params: [f32; 4],
}

struct Ao {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    buffer: wgpu::Buffer,
}

struct Targets {
    size: (u32, u32),
    msaa: wgpu::TextureView,
    depth: wgpu::TextureView,
}

pub struct Renderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    color_format: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
    transparent_pipeline: wgpu::RenderPipeline,
    shadow_pipeline: wgpu::RenderPipeline,
    shadow_view: wgpu::TextureView,
    shadow_bind: wgpu::BindGroup,
    globals: wgpu::Buffer,
    globals_bind: wgpu::BindGroup,
    object_layout: wgpu::BindGroupLayout,
    objects: wgpu::Buffer,
    objects_bind: wgpu::BindGroup,
    object_capacity: u64,
    ground: GpuSurface,
    marker_mesh: GpuSurface,
    markers: Vec<Marker>,
    surfaces: Vec<GpuSurface>,
    scene: Option<Scene>,
    targets: Option<Targets>,
    pub clear_color: wgpu::Color,
    tex_layout: wgpu::BindGroupLayout,
    tex_sampler: wgpu::Sampler,
    default_tex: wgpu::BindGroup,
    /// Uploaded baked maps by texture key, and which surface uses which.
    textures: HashMap<u64, wgpu::BindGroup>,
    assigned: HashMap<(usize, usize), u64>,
    lighting: Lighting,
    ao: Option<Ao>,
}

/// Mip chain of an RGBA8 square image (box filter; colour averaged in
/// linear light when `srgb`).
fn mip_chain(data: &[u8], size: u32, srgb: bool) -> (Vec<u8>, u32) {
    let to_lin: Vec<f32> = (0..256)
        .map(|i| {
            let c = i as f32 / 255.0;
            if srgb {
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            } else {
                c
            }
        })
        .collect();
    let from_lin = |v: f32| -> u8 {
        let c = if srgb {
            if v <= 0.0031308 {
                v * 12.92
            } else {
                1.055 * v.powf(1.0 / 2.4) - 0.055
            }
        } else {
            v
        };
        (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
    };
    let mut all = data.to_vec();
    let mut level = data.to_vec();
    let (mut s, mut count) = (size, 1);
    while s > 1 {
        let n = (s / 2).max(1);
        let mut next = vec![0u8; (n * n * 4) as usize];
        for y in 0..n {
            for x in 0..n {
                for c in 0..4 {
                    let mut acc = 0.0;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let (sx, sy) = ((x * 2 + dx).min(s - 1), (y * 2 + dy).min(s - 1));
                        let v = level[((sy * s + sx) * 4 + c) as usize];
                        acc += if c < 3 {
                            to_lin[v as usize]
                        } else {
                            v as f32 / 255.0
                        };
                    }
                    let avg = acc / 4.0;
                    next[((y * n + x) * 4 + c) as usize] = if c < 3 {
                        from_lin(avg)
                    } else {
                        (avg * 255.0 + 0.5) as u8
                    };
                }
            }
        }
        all.extend_from_slice(&next);
        level = next;
        s = n;
        count += 1;
    }
    (all, count)
}

fn vertex_data(positions: &[[f32; 3]], normals: &[[f32; 3]], uvs: &[[f32; 2]]) -> Vec<[f32; 8]> {
    positions
        .iter()
        .zip(normals)
        .enumerate()
        .map(|(i, (p, n))| {
            let uv = uvs.get(i).copied().unwrap_or([0.0, 0.0]);
            [p[0], p[1], p[2], n[0], n[1], n[2], uv[0], uv[1]]
        })
        .collect()
}

fn vertex_buffer(
    device: &wgpu::Device,
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    uvs: &[[f32; 2]],
) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("vertices"),
        contents: bytemuck::cast_slice(&vertex_data(positions, normals, uvs)),
        usage: wgpu::BufferUsages::VERTEX,
    })
}

fn index_buffer(device: &wgpu::Device, indices: &[u32]) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("indices"),
        contents: bytemuck::cast_slice(indices),
        usage: wgpu::BufferUsages::INDEX,
    })
}

const VERTEX_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: 32,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2],
};

impl Renderer {
    pub fn new(
        device: wgpu::Device,
        queue: wgpu::Queue,
        color_format: wgpu::TextureFormat,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("studio"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let uniform_entry = |dynamic: bool, size: u64| wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: dynamic,
                min_binding_size: wgpu::BufferSize::new(size),
            },
            count: None,
        };
        let globals_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[uniform_entry(false, std::mem::size_of::<Globals>() as u64)],
        });
        let object_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("object"),
            entries: &[uniform_entry(true, 144)],
        });
        let shadow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });
        let tex_entry = |binding: u32, ty: wgpu::BindingType| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let tex2d = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let tex_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("surface maps"),
            entries: &[
                tex_entry(0, tex2d),
                tex_entry(1, tex2d),
                tex_entry(2, tex2d),
                tex_entry(
                    3,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
            ],
        });
        let tex_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("surface maps"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("studio"),
            bind_group_layouts: &[
                Some(&globals_layout),
                Some(&object_layout),
                Some(&shadow_layout),
                Some(&tex_layout),
            ],
            immediate_size: 0,
        });
        let shadow_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("shadow"),
                bind_group_layouts: &[Some(&globals_layout), Some(&object_layout)],
                immediate_size: 0,
            });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("studio"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(VERTEX_LAYOUT)],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: SAMPLES,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let transparent_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("studio-transparent"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(VERTEX_LAYOUT)],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: SAMPLES,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shadow"),
            layout: Some(&shadow_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_shadow"),
                compilation_options: Default::default(),
                buffers: &[Some(VERTEX_LAYOUT)],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 2.0,
                    clamp: 0.0,
                },
            }),
            multisample: Default::default(),
            fragment: None,
            multiview_mask: None,
            cache: None,
        });
        let shadow_view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("shadow map"),
                size: wgpu::Extent3d {
                    width: SHADOW_SIZE,
                    height: SHADOW_SIZE,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let shadow_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow"),
            layout: &shadow_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&shadow_sampler),
                },
            ],
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &globals_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            }],
        });
        // Ground disc.
        let n = 96;
        let mut positions = vec![[0.0, 0.0, 0.0]];
        for i in 0..=n {
            let a = std::f32::consts::TAU * i as f32 / n as f32;
            positions.push([a.cos(), a.sin(), 0.0]);
        }
        let normals = vec![[0.0, 0.0, 1.0]; positions.len()];
        let indices: Vec<u32> = (1..=n as u32).flat_map(|i| [0, i, i + 1]).collect();
        let ground = GpuSurface {
            node: usize::MAX,
            surface: 0,
            material: usize::MAX,
            vertices: vertex_buffer(&device, &positions, &normals, &[]),
            indices: index_buffer(&device, &indices),
            index_count: indices.len() as u32,
        };
        // Low-poly ball for markers.
        let (mut mp, mut mn, mut mi) = (Vec::new(), Vec::new(), Vec::new());
        let (seg, rings) = (16u32, 10u32);
        for r in 0..=rings {
            let phi = std::f32::consts::PI * r as f32 / rings as f32;
            for k in 0..=seg {
                let th = std::f32::consts::TAU * k as f32 / seg as f32;
                let n = [phi.sin() * th.cos(), phi.sin() * th.sin(), phi.cos()];
                mp.push(n);
                mn.push(n);
            }
        }
        for r in 0..rings {
            for k in 0..seg {
                let (a, b) = (r * (seg + 1) + k, r * (seg + 1) + k + 1);
                mi.extend([a, a + seg + 1, b, b, a + seg + 1, b + seg + 1]);
            }
        }
        let marker_mesh = GpuSurface {
            node: usize::MAX,
            surface: 0,
            material: usize::MAX,
            vertices: vertex_buffer(&device, &mp, &mn, &[]),
            indices: index_buffer(&device, &mi),
            index_count: mi.len() as u32,
        };
        let (objects, objects_bind) = Self::make_objects(&device, &object_layout, 64);
        let default_tex = Self::make_maps(
            &device,
            &queue,
            &tex_layout,
            &tex_sampler,
            &SurfaceMaps {
                size: 1,
                albedo: &[255, 255, 255, 255],
                normal: &[128, 128, 255, 255],
                orm: &[255, 128, 0, 0],
            },
        );
        Self {
            device,
            queue,
            color_format,
            pipeline,
            transparent_pipeline,
            shadow_pipeline,
            shadow_view,
            shadow_bind,
            globals,
            globals_bind,
            object_layout,
            objects,
            objects_bind,
            object_capacity: 64,
            ground,
            marker_mesh,
            markers: Vec::new(),
            lighting: Lighting::default(),
            ao: None,
            surfaces: Vec::new(),
            scene: None,
            targets: None,
            clear_color: wgpu::Color {
                r: 0.055,
                g: 0.062,
                b: 0.075,
                a: 1.0,
            },
            tex_layout,
            tex_sampler,
            default_tex,
            textures: HashMap::new(),
            assigned: HashMap::new(),
        }
    }

    fn make_maps(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        maps: &SurfaceMaps,
    ) -> wgpu::BindGroup {
        let make = |data: &[u8], srgb: bool, label: &str| {
            let (chain, levels) = mip_chain(data, maps.size, srgb);
            device
                .create_texture_with_data(
                    queue,
                    &wgpu::TextureDescriptor {
                        label: Some(label),
                        size: wgpu::Extent3d {
                            width: maps.size,
                            height: maps.size,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: levels,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: if srgb {
                            wgpu::TextureFormat::Rgba8UnormSrgb
                        } else {
                            wgpu::TextureFormat::Rgba8Unorm
                        },
                        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                        view_formats: &[],
                    },
                    wgpu::util::TextureDataOrder::LayerMajor,
                    &chain,
                )
                .create_view(&Default::default())
        };
        let (a, n, o) = (
            make(maps.albedo, true, "albedo"),
            make(maps.normal, false, "normal"),
            make(maps.orm, false, "orm"),
        );
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("surface maps"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&a),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&n),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&o),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }

    /// Upload baked maps under `key` (kept across scene changes).
    pub fn upload_texture(&mut self, key: u64, maps: &SurfaceMaps) -> Result<(), String> {
        let n = (maps.size as usize).pow(2) * 4;
        if maps.size == 0 || maps.albedo.len() != n || maps.normal.len() != n || maps.orm.len() != n
        {
            return Err("texture maps have the wrong size".into());
        }
        let bind = Self::make_maps(
            &self.device,
            &self.queue,
            &self.tex_layout,
            &self.tex_sampler,
            maps,
        );
        self.textures.insert(key, bind);
        Ok(())
    }

    pub fn has_texture(&self, key: u64) -> bool {
        self.textures.contains_key(&key)
    }

    /// Draw `node`'s surface number `surface` with the maps under `key`.
    pub fn assign_texture(&mut self, node: usize, surface: usize, key: u64) {
        self.assigned.insert((node, surface), key);
    }

    /// Back to untextured drawing (maps stay uploaded).
    pub fn clear_assignments(&mut self) {
        self.assigned.clear();
    }

    /// Drop all uploaded maps.
    pub fn forget_textures(&mut self) {
        self.assigned.clear();
        self.textures.clear();
    }

    fn maps_for(&self, s: &GpuSurface) -> Option<&wgpu::BindGroup> {
        if s.node == usize::MAX {
            return None;
        }
        self.assigned
            .get(&(s.node, s.surface))
            .and_then(|k| self.textures.get(k))
    }

    fn make_objects(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        capacity: u64,
    ) -> (wgpu::Buffer, wgpu::BindGroup) {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("objects"),
            size: capacity * OBJECT_STRIDE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("objects"),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &buffer,
                    offset: 0,
                    size: wgpu::BufferSize::new(OBJECT_STRIDE),
                }),
            }],
        });
        (buffer, bind)
    }

    fn ensure_objects(&mut self, needed: u64) {
        if needed > self.object_capacity {
            let capacity = needed.next_power_of_two();
            (self.objects, self.objects_bind) =
                Self::make_objects(&self.device, &self.object_layout, capacity);
            self.object_capacity = capacity;
        }
    }

    pub fn scene(&self) -> Option<&Scene> {
        self.scene.as_ref()
    }

    /// Markers (pins) drawn on top of the machine from the next frame.
    /// Ambient occlusion from the depth buffer over the finished picture
    /// (for still pictures; needs multisampled depth sampling).
    pub fn enable_ao(&mut self) {
        if self.ao.is_some() {
            return;
        }
        let shader = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("ao"),
                source: wgpu::ShaderSource::Wgsl(include_str!("ao.wgsl").into()),
            });
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("ao"),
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
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Depth,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: true,
                        },
                        count: None,
                    },
                ],
            });
        let pl = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("ao"),
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            });
        let pipeline = self
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("ao"),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: self.color_format,
                        // Multiply the picture by the occlusion.
                        blend: Some(wgpu::BlendState {
                            color: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::Dst,
                                dst_factor: wgpu::BlendFactor::Zero,
                                operation: wgpu::BlendOperation::Add,
                            },
                            alpha: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::Zero,
                                dst_factor: wgpu::BlendFactor::One,
                                operation: wgpu::BlendOperation::Add,
                            },
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            });
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ao"),
            size: std::mem::size_of::<AoUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.ao = Some(Ao {
            pipeline,
            layout,
            buffer,
        });
    }

    pub fn set_lighting(&mut self, lighting: Lighting) {
        self.lighting = lighting;
    }

    pub fn set_markers(&mut self, markers: Vec<Marker>) {
        self.markers = markers;
    }

    /// Upload a scene's meshes. Posing it later only updates transforms
    /// (and rebuilds the hose tubes, which bend with the pose).
    pub fn set_scene(&mut self, scene: Scene) {
        self.assigned.clear();
        self.surfaces = scene
            .nodes
            .iter()
            .enumerate()
            .flat_map(|(i, n)| n.surfaces.iter().enumerate().map(move |(si, s)| (i, si, s)))
            .filter(|(_, _, s)| !s.mesh.indices.is_empty())
            .map(|(node, surface, s)| GpuSurface {
                node,
                surface,
                material: s.material,
                vertices: vertex_buffer(
                    &self.device,
                    &s.mesh.positions,
                    &s.mesh.normals,
                    &s.mesh.uvs,
                ),
                indices: index_buffer(&self.device, &s.mesh.indices),
                index_count: s.mesh.indices.len() as u32,
            })
            .collect();
        self.ensure_objects(self.surfaces.len() as u64 + scene.materials.len() as u64 + 1);
        self.scene = Some(scene);
    }

    fn targets(&mut self, size: (u32, u32)) -> &Targets {
        if self.targets.as_ref().map(|t| t.size) != Some(size) {
            let make = |format, label| {
                self.device
                    .create_texture(&wgpu::TextureDescriptor {
                        label: Some(label),
                        size: wgpu::Extent3d {
                            width: size.0,
                            height: size.1,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: SAMPLES,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        // Only still pictures read the depth back; WebGL 2 has
                        // no multisampled textures, only attachments.
                        usage: if self.ao.is_some() {
                            wgpu::TextureUsages::RENDER_ATTACHMENT
                                | wgpu::TextureUsages::TEXTURE_BINDING
                        } else {
                            wgpu::TextureUsages::RENDER_ATTACHMENT
                        },
                        view_formats: &[],
                    })
                    .create_view(&Default::default())
            };
            self.targets = Some(Targets {
                size,
                msaa: make(self.color_format, "msaa"),
                depth: make(DEPTH, "depth"),
            });
        }
        self.targets.as_ref().unwrap()
    }

    /// Draw the scene at `pose` into `target` (a single-sample texture of
    /// `color_format` and `size`).
    pub fn render(
        &mut self,
        target: &wgpu::TextureView,
        size: (u32, u32),
        camera: &Camera,
        pose: &[f32],
    ) {
        let size = (size.0.max(1), size.1.max(1));
        let aspect = size.0 as f32 / size.1 as f32;
        let mut world = Vec::new();
        let mut bounds = (Vec3::splat(-3.0), Vec3::splat(3.0));
        let mut hoses: Vec<GpuSurface> = Vec::new();
        if let Some(s) = &self.scene {
            world = s.world_transforms(pose);
            if let Some(b) = s.bounds(pose) {
                bounds = b;
            }
            // Hoses bend with the pose: one merged buffer per material, in world space.
            let mut merged: Vec<(usize, vs_scene::MeshData)> = Vec::new();
            for (mat, m) in s.hose_meshes(&world) {
                let entry = match merged.iter_mut().find(|(k, _)| *k == mat) {
                    Some(e) => e,
                    None => {
                        merged.push((mat, Default::default()));
                        merged.last_mut().unwrap()
                    }
                };
                let base = entry.1.positions.len() as u32;
                entry.1.positions.extend(m.positions);
                entry.1.normals.extend(m.normals);
                entry.1.indices.extend(m.indices.iter().map(|i| i + base));
            }
            hoses = merged
                .into_iter()
                .map(|(material, m)| GpuSurface {
                    node: usize::MAX,
                    surface: 0,
                    material,
                    vertices: vertex_buffer(&self.device, &m.positions, &m.normals, &[]),
                    indices: index_buffer(&self.device, &m.indices),
                    index_count: m.indices.len() as u32,
                })
                .collect();
        }
        let extent = (bounds.1.truncate() - bounds.0.truncate())
            .length()
            .max(4.0);
        let ground_radius = extent * 1.6;
        let scale = (extent / 12.0).max(0.3);

        // Key-light shadow camera: orthographic, fitted round the machine.
        let center = (bounds.0 + bounds.1) * 0.5;
        let radius = ((bounds.1 - bounds.0).length() * 0.5).max(1.0) * 1.15;
        let key = match self.lighting {
            Lighting::Studio => KEY_DIR,
            Lighting::LowSun => LOW_SUN_DIR,
        }
        .normalize();
        let light_view_proj = ortho_rh(radius, radius, 0.1, radius * 4.0)
            * look_at_rh(center + key * radius * 2.0, center, Vec3::Z);

        let srgb_target = self.color_format.is_srgb();
        let globals = Globals {
            view_proj: camera.view_proj(aspect).to_cols_array_2d(),
            light_view_proj: light_view_proj.to_cols_array_2d(),
            camera_pos: camera.eye().extend(1.0).to_array(),
            key_dir: key
                .extend(if self.lighting == Lighting::LowSun {
                    1.0
                } else {
                    0.0
                })
                .to_array(),
            options: [
                if srgb_target { 0.0 } else { 1.0 },
                1.0,
                ground_radius,
                scale,
            ],
        };
        self.queue
            .write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));

        let mut objects = Vec::with_capacity(self.surfaces.len() + hoses.len() + 1);
        objects.push(Object {
            model: Mat4::from_scale(Vec3::new(ground_radius, ground_radius, 1.0))
                .to_cols_array_2d(),
            base_color: [0.3, 0.3, 0.31, 1.0],
            params: [1.0, 0.0, 1.0, 0.0],
            extra: [0.0; 4],
            layers: [0.0; 4],
            layers2: [0.0; 4],
            _pad: [0.0; 28],
        });
        if let Some(scene) = &self.scene {
            for s in self.surfaces.iter().chain(&hoses) {
                let m = &scene.materials[s.material];
                let model = if s.node == usize::MAX {
                    Mat4::IDENTITY
                } else {
                    world[s.node]
                };
                objects.push(Object {
                    model: model.to_cols_array_2d(),
                    base_color: [m.base_color[0], m.base_color[1], m.base_color[2], m.opacity],
                    params: [m.roughness, m.metallic, 0.0, m.wear],
                    extra: [
                        scene.condition,
                        m.finish.code(),
                        if scene.textured { 1.0 } else { 0.0 },
                        if self.maps_for(s).is_some() { 1.0 } else { 0.0 },
                    ],
                    layers: [m.layers.chips, m.layers.rust, m.layers.dust, m.layers.mud],
                    layers2: [m.layers.fade, m.layers.streaks, m.emissive, 0.0],
                    _pad: [0.0; 28],
                });
            }
        }
        let marker_base = objects.len();
        for m in &self.markers {
            objects.push(Object {
                model: (Mat4::from_translation(m.position)
                    * Mat4::from_scale(Vec3::splat(m.radius)))
                .to_cols_array_2d(),
                base_color: [m.color[0], m.color[1], m.color[2], 1.0],
                params: [1.0, 0.0, 2.0, 0.0],
                extra: [0.0; 4],
                layers: [0.0; 4],
                layers2: [0.0; 4],
                _pad: [0.0; 28],
            });
        }
        self.ensure_objects(objects.len() as u64);
        self.queue
            .write_buffer(&self.objects, 0, bytemuck::cast_slice(&objects));

        let clear = self.clear_color;
        let targets = self.targets(size);
        let (msaa, depth) = (targets.msaa.clone(), targets.depth.clone());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        let opacity: Vec<f32> = match &self.scene {
            Some(sc) => self
                .surfaces
                .iter()
                .chain(&hoses)
                .map(|s| sc.materials[s.material].opacity)
                .collect(),
            None => Vec::new(),
        };
        // Draw only opaque (`true`) or only see-through (`false`) surfaces.
        let draw_machine =
            |pass: &mut wgpu::RenderPass, surfaces: &[&GpuSurface], opaque: bool, maps: bool| {
                for (i, s) in surfaces.iter().enumerate() {
                    if (opacity[i] >= 0.999) != opaque {
                        continue;
                    }
                    if maps {
                        pass.set_bind_group(3, self.maps_for(s).unwrap_or(&self.default_tex), &[]);
                    }
                    pass.set_bind_group(
                        1,
                        &self.objects_bind,
                        &[((i + 1) as u64 * OBJECT_STRIDE) as u32],
                    );
                    pass.set_vertex_buffer(0, s.vertices.slice(..));
                    pass.set_index_buffer(s.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..s.index_count, 0, 0..1);
                }
            };
        let all: Vec<&GpuSurface> = self.surfaces.iter().chain(&hoses).collect();
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.shadow_pipeline);
            pass.set_bind_group(0, &self.globals_bind, &[]);
            draw_machine(&mut pass, &all, true, false);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("studio"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &msaa,
                    depth_slice: None,
                    resolve_target: Some(target),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: if self.ao.is_some() {
                            wgpu::StoreOp::Store
                        } else {
                            wgpu::StoreOp::Discard
                        },
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.globals_bind, &[]);
            pass.set_bind_group(2, &self.shadow_bind, &[]);
            // Opaque machine, then the fading ground, then glass on top.
            draw_machine(&mut pass, &all, true, true);
            pass.set_bind_group(3, &self.default_tex, &[]);
            pass.set_bind_group(1, &self.objects_bind, &[0]);
            pass.set_vertex_buffer(0, self.ground.vertices.slice(..));
            pass.set_index_buffer(self.ground.indices.slice(..), wgpu::IndexFormat::Uint32);
            // (Seen from below, the machine stands on glass.)
            if camera.eye().z > 0.0 {
                pass.draw_indexed(0..self.ground.index_count, 0, 0..1);
            }
            for i in 0..self.markers.len() {
                pass.set_bind_group(
                    1,
                    &self.objects_bind,
                    &[((marker_base + i) as u64 * OBJECT_STRIDE) as u32],
                );
                pass.set_vertex_buffer(0, self.marker_mesh.vertices.slice(..));
                pass.set_index_buffer(
                    self.marker_mesh.indices.slice(..),
                    wgpu::IndexFormat::Uint32,
                );
                pass.draw_indexed(0..self.marker_mesh.index_count, 0, 0..1);
            }
            pass.set_pipeline(&self.transparent_pipeline);
            draw_machine(&mut pass, &all, false, true);
        }
        if let Some(ao) = &self.ao {
            let vp = camera.view_proj(aspect);
            let u = AoUniform {
                view_proj: vp.to_cols_array_2d(),
                inv_view_proj: vp.inverse().to_cols_array_2d(),
                params: [0.3 * scale, 1.8, size.0 as f32, size.1 as f32],
            };
            self.queue
                .write_buffer(&ao.buffer, 0, bytemuck::bytes_of(&u));
            let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ao"),
                layout: &ao.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: ao.buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&depth),
                    },
                ],
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ao"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&ao.pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
    }
}
