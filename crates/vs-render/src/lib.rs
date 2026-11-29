//! wgpu renderer shared by the interactive viewport (a canvas in the app's
//! web view, via `vs-viewport-web`) and headless renders (golden-render
//! tests now, `render.view` and compare scoring later).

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
const SHADOW_SIZE: u32 = 2048;

/// A pin marker drawn as a bright ball.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Marker {
    pub position: Vec3,
    /// Linear RGB.
    pub color: [f32; 3],
    pub radius: f32,
}

struct GpuSurface {
    node: usize,
    material: usize,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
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
}

fn vertex_data(positions: &[[f32; 3]], normals: &[[f32; 3]]) -> Vec<[f32; 6]> {
    positions
        .iter()
        .zip(normals)
        .map(|(p, n)| [p[0], p[1], p[2], n[0], n[1], n[2]])
        .collect()
}

fn vertex_buffer(
    device: &wgpu::Device,
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("vertices"),
        contents: bytemuck::cast_slice(&vertex_data(positions, normals)),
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
    array_stride: 24,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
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
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("studio"),
            bind_group_layouts: &[
                Some(&globals_layout),
                Some(&object_layout),
                Some(&shadow_layout),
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
            material: usize::MAX,
            vertices: vertex_buffer(&device, &positions, &normals),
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
            material: usize::MAX,
            vertices: vertex_buffer(&device, &mp, &mn),
            indices: index_buffer(&device, &mi),
            index_count: mi.len() as u32,
        };
        let (objects, objects_bind) = Self::make_objects(&device, &object_layout, 64);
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
            surfaces: Vec::new(),
            scene: None,
            targets: None,
            clear_color: wgpu::Color {
                r: 0.055,
                g: 0.062,
                b: 0.075,
                a: 1.0,
            },
        }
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
    pub fn set_markers(&mut self, markers: Vec<Marker>) {
        self.markers = markers;
    }

    /// Upload a scene's meshes. Posing it later only updates transforms
    /// (and rebuilds the hose tubes, which bend with the pose).
    pub fn set_scene(&mut self, scene: Scene) {
        self.surfaces = scene
            .nodes
            .iter()
            .enumerate()
            .flat_map(|(i, n)| n.surfaces.iter().map(move |s| (i, s)))
            .filter(|(_, s)| !s.mesh.indices.is_empty())
            .map(|(node, s)| GpuSurface {
                node,
                material: s.material,
                vertices: vertex_buffer(&self.device, &s.mesh.positions, &s.mesh.normals),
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
                        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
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
                    material,
                    vertices: vertex_buffer(&self.device, &m.positions, &m.normals),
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
        let key = KEY_DIR.normalize();
        let light_view_proj = ortho_rh(radius, radius, 0.1, radius * 4.0)
            * look_at_rh(center + key * radius * 2.0, center, Vec3::Z);

        let srgb_target = self.color_format.is_srgb();
        let globals = Globals {
            view_proj: camera.view_proj(aspect).to_cols_array_2d(),
            light_view_proj: light_view_proj.to_cols_array_2d(),
            camera_pos: camera.eye().extend(1.0).to_array(),
            key_dir: key.extend(0.0).to_array(),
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
                        0.0,
                    ],
                    layers: [m.layers.chips, m.layers.rust, m.layers.dust, m.layers.mud],
                    layers2: [m.layers.fade, m.layers.streaks, 0.0, 0.0],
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
        let draw_machine = |pass: &mut wgpu::RenderPass, surfaces: &[&GpuSurface], opaque: bool| {
            for (i, s) in surfaces.iter().enumerate() {
                if (opacity[i] >= 0.999) != opaque {
                    continue;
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
            draw_machine(&mut pass, &all, true);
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
                        store: wgpu::StoreOp::Discard,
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
            draw_machine(&mut pass, &all, true);
            pass.set_bind_group(1, &self.objects_bind, &[0]);
            pass.set_vertex_buffer(0, self.ground.vertices.slice(..));
            pass.set_index_buffer(self.ground.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.ground.index_count, 0, 0..1);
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
            draw_machine(&mut pass, &all, false);
        }
        self.queue.submit([encoder.finish()]);
    }
}
