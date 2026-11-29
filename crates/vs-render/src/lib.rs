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
    camera_pos: [f32; 4],
    options: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Object {
    model: [[f32; 4]; 4],
    base_color: [f32; 4],
    params: [f32; 4],
    _pad: [f32; 40], // to OBJECT_STRIDE bytes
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
    globals: wgpu::Buffer,
    globals_bind: wgpu::BindGroup,
    object_layout: wgpu::BindGroupLayout,
    objects: wgpu::Buffer,
    objects_bind: wgpu::BindGroup,
    object_capacity: u64,
    ground: GpuSurface,
    surfaces: Vec<GpuSurface>,
    scene: Option<Scene>,
    targets: Option<Targets>,
    pub clear_color: wgpu::Color,
}

fn vertex_buffer(
    device: &wgpu::Device,
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
) -> wgpu::Buffer {
    let data: Vec<[f32; 6]> = positions
        .iter()
        .zip(normals)
        .map(|(p, n)| [p[0], p[1], p[2], n[0], n[1], n[2]])
        .collect();
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("vertices"),
        contents: bytemuck::cast_slice(&data),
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
            entries: &[uniform_entry(true, 96)],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("studio"),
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
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 24,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
                })],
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
        let (objects, objects_bind) = Self::make_objects(&device, &object_layout, 64);
        Self {
            device,
            queue,
            color_format,
            pipeline,
            globals,
            globals_bind,
            object_layout,
            objects,
            objects_bind,
            object_capacity: 64,
            ground,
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

    pub fn scene(&self) -> Option<&Scene> {
        self.scene.as_ref()
    }

    /// Upload a scene's meshes. Posing it later only updates transforms.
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
        let needed = self.surfaces.len() as u64 + 1;
        if needed > self.object_capacity {
            let capacity = needed.next_power_of_two();
            (self.objects, self.objects_bind) =
                Self::make_objects(&self.device, &self.object_layout, capacity);
            self.object_capacity = capacity;
        }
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
        let (world, ground_radius) = match &self.scene {
            Some(s) => {
                let world = s.world_transforms(pose);
                let r = s
                    .bounds(pose)
                    .map(|(min, max)| (max.truncate() - min.truncate()).length().max(4.0) * 1.6)
                    .unwrap_or(10.0);
                (world, r)
            }
            None => (Vec::new(), 10.0),
        };
        let srgb_target = self.color_format.is_srgb();
        let globals = Globals {
            view_proj: camera.view_proj(aspect).to_cols_array_2d(),
            camera_pos: camera.eye().extend(1.0).to_array(),
            options: [if srgb_target { 0.0 } else { 1.0 }, 1.0, ground_radius, 0.0],
        };
        self.queue
            .write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));

        let mut objects = Vec::with_capacity(self.surfaces.len() + 1);
        objects.push(Object {
            model: Mat4::from_scale(Vec3::new(ground_radius, ground_radius, 1.0))
                .to_cols_array_2d(),
            base_color: [0.32, 0.33, 0.35, 1.0],
            params: [1.0, 0.0, 1.0, 0.0],
            _pad: [0.0; 40],
        });
        if let Some(scene) = &self.scene {
            for s in &self.surfaces {
                let m = &scene.materials[s.material];
                objects.push(Object {
                    model: world[s.node].to_cols_array_2d(),
                    base_color: [m.base_color[0], m.base_color[1], m.base_color[2], 1.0],
                    params: [m.roughness, m.metallic, 0.0, 0.0],
                    _pad: [0.0; 40],
                });
            }
        }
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
            // Machine first, then the translucent ground on top of the depth buffer.
            for (i, s) in self.surfaces.iter().enumerate() {
                pass.set_bind_group(
                    1,
                    &self.objects_bind,
                    &[((i + 1) as u64 * OBJECT_STRIDE) as u32],
                );
                pass.set_vertex_buffer(0, s.vertices.slice(..));
                pass.set_index_buffer(s.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..s.index_count, 0, 0..1);
            }
            pass.set_bind_group(1, &self.objects_bind, &[0]);
            pass.set_vertex_buffer(0, self.ground.vertices.slice(..));
            pass.set_index_buffer(self.ground.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.ground.index_count, 0, 0..1);
        }
        self.queue.submit([encoder.finish()]);
    }
}
