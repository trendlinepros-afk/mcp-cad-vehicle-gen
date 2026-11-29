use glam::{Vec3, Vec4};
use vs_render::{Camera, Marker, Renderer};
use vs_scene::Scene;
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

#[wasm_bindgen]
pub struct Viewport {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
    camera: Camera,
    pose: Vec<f32>,
    backend: String,
    /// Camera fly-to in progress: (from, to, t 0..1).
    flight: Option<(Camera, Camera, f32)>,
    /// Pins as (node, local point, linear colour), drawn as balls.
    pins: Vec<(usize, Vec3, [f32; 3])>,
}

fn err(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

#[wasm_bindgen]
impl Viewport {
    /// Create a viewport drawing into `canvas` (sized in device pixels).
    pub async fn create(canvas: HtmlCanvasElement) -> Result<Viewport, JsError> {
        console_error_panic_hook::set_once();
        let (width, height) = (canvas.width().max(1), canvas.height().max(1));
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::BROWSER_WEBGPU | wgpu::Backends::GL;
        let instance = wgpu::util::new_instance_with_webgpu_detection(desc).await;
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
            .map_err(err)?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                force_fallback_adapter: false,
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .map_err(err)?;
        let backend = format!("{:?}", adapter.get_info().backend);
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("viewport"),
                required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                    .using_resolution(adapter.limits()),
                ..Default::default()
            })
            .await
            .map_err(err)?;
        let config = surface
            .get_default_config(&adapter, width, height)
            .ok_or_else(|| JsError::new("canvas surface is not supported by this adapter"))?;
        surface.configure(&device, &config);
        let renderer = Renderer::new(device, queue, config.format);
        Ok(Viewport {
            surface,
            config,
            renderer,
            camera: Camera::default(),
            pose: Vec::new(),
            backend,
            flight: None,
            pins: Vec::new(),
        })
    }

    /// Graphics backend in use ("BrowserWebGpu" or "Gl").
    pub fn backend(&self) -> String {
        self.backend.clone()
    }

    /// Replace the scene (JSON from the backend), reset the pose and frame it.
    pub fn set_scene_json(&mut self, json: &str) -> Result<(), JsError> {
        let scene: Scene = serde_json::from_str(json).map_err(err)?;
        scene.validate().map_err(|e| JsError::new(&e))?;
        let keep_pose = self
            .renderer
            .scene()
            .is_some_and(|old| old.nodes.len() == scene.nodes.len());
        if !keep_pose {
            self.pose = scene.default_pose();
        }
        let first = self.renderer.scene().is_none_or(|s| s.nodes.is_empty());
        self.renderer.set_scene(scene);
        if first {
            self.frame_all();
        }
        Ok(())
    }

    /// Upload baked maps (RGBA8 squares) under a texture key (hex).
    pub fn upload_texture(
        &mut self,
        key: &str,
        size: u32,
        albedo: &[u8],
        normal: &[u8],
        orm: &[u8],
    ) -> Result<(), JsError> {
        let key = u64::from_str_radix(key, 16).map_err(err)?;
        self.renderer
            .upload_texture(
                key,
                &vs_render::SurfaceMaps {
                    size,
                    albedo,
                    normal,
                    orm,
                },
            )
            .map_err(|e| JsError::new(&e))
    }

    pub fn has_texture(&self, key: &str) -> bool {
        u64::from_str_radix(key, 16).is_ok_and(|k| self.renderer.has_texture(k))
    }

    /// Draw a node's surface with uploaded maps.
    pub fn assign_texture(&mut self, node: usize, surface: usize, key: &str) {
        if let Ok(k) = u64::from_str_radix(key, 16) {
            self.renderer.assign_texture(node, surface, k);
        }
    }

    pub fn clear_textures(&mut self) {
        self.renderer.forget_textures();
    }

    /// Movable joints as JSON: `[{node, name, min, max, default}]`.
    pub fn joints_json(&self) -> String {
        let joints = self
            .renderer
            .scene()
            .map(|s| s.joints())
            .unwrap_or_default();
        serde_json::to_string(&joints).unwrap_or_else(|_| "[]".into())
    }

    pub fn joint_value(&self, node: usize) -> f32 {
        self.pose.get(node).copied().unwrap_or(0.0)
    }

    pub fn set_joint(&mut self, node: usize, value: f32) {
        if let Some(v) = self.pose.get_mut(node) {
            *v = value;
        }
    }

    pub fn reset_pose(&mut self) {
        if let Some(s) = self.renderer.scene() {
            self.pose = s.default_pose();
        }
    }

    pub fn triangle_count(&self) -> usize {
        self.renderer
            .scene()
            .map(|s| s.triangle_count())
            .unwrap_or(0)
    }

    /// Orbit by a drag of (dx, dy) device pixels.
    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.flight = None;
        self.camera.orbit(-dx * 0.006, dy * 0.006);
    }

    /// Pan by a drag of (dx, dy) device pixels.
    pub fn pan(&mut self, dx: f32, dy: f32) {
        let scale = 2.0 * (self.camera.fov * 0.5).tan() / self.config.height as f32;
        self.camera.pan(dx * scale, dy * scale);
    }

    /// Zoom by a wheel delta (positive = away).
    pub fn zoom(&mut self, delta: f32) {
        self.camera.zoom((delta * 0.0015).exp());
    }

    /// Fit the posed machine in view.
    pub fn frame_all(&mut self) {
        if let Some(b) = self.renderer.scene().and_then(|s| s.bounds(&self.pose)) {
            let aspect = self.config.width as f32 / self.config.height as f32;
            self.camera.frame(b, aspect);
        }
    }

    /// Set a standard view: "front", "side", "top" or "three_quarter".
    pub fn set_view(&mut self, name: &str) {
        let (yaw, pitch) = match name {
            "front" => (0.0, 0.08),
            "side" => (std::f32::consts::FRAC_PI_2, 0.05),
            "top" => (0.0, 1.5),
            _ => (0.75, 0.28),
        };
        self.camera.yaw = yaw;
        self.camera.pitch = pitch;
        self.frame_all();
    }

    /// Match the canvas size in device pixels.
    pub fn resize(&mut self, width: u32, height: u32) {
        let (w, h) = (width.max(1), height.max(1));
        if (w, h) != (self.config.width, self.config.height) {
            self.config.width = w;
            self.config.height = h;
            self.surface.configure(&self.renderer.device, &self.config);
        }
    }

    fn aspect(&self) -> f32 {
        self.config.width as f32 / self.config.height.max(1) as f32
    }

    /// What's under a canvas pixel (device pixels): JSON
    /// `{node, part, point, local, normal}` or `null`.
    pub fn pick(&self, x: f32, y: f32) -> String {
        let Some(scene) = self.renderer.scene() else {
            return "null".into();
        };
        let inv = self.camera.view_proj(self.aspect()).inverse();
        let ndc_x = 2.0 * x / self.config.width as f32 - 1.0;
        let ndc_y = 1.0 - 2.0 * y / self.config.height as f32;
        let near = inv * Vec4::new(ndc_x, ndc_y, 0.0, 1.0);
        let far = inv * Vec4::new(ndc_x, ndc_y, 1.0, 1.0);
        let (near, far) = (near.truncate() / near.w, far.truncate() / far.w);
        let world = scene.world_transforms(&self.pose);
        match scene.raycast(&world, near, far - near) {
            Some(hit) => serde_json::json!({
                "node": hit.node,
                "part": scene.nodes[hit.node].name,
                "point": hit.point,
                "local": hit.local,
                "normal": hit.normal,
            })
            .to_string(),
            None => "null".into(),
        }
    }

    /// Screen position (device pixels) of a point on a part: `[x, y, depth]`,
    /// depth > 1 or < 0 when it's off screen / behind the camera.
    pub fn screen_of(&self, node: usize, lx: f32, ly: f32, lz: f32) -> Vec<f32> {
        let Some(scene) = self.renderer.scene() else {
            return vec![-1.0, -1.0, -1.0];
        };
        let world = scene.world_transforms(&self.pose);
        let Some(m) = world.get(node) else {
            return vec![-1.0, -1.0, -1.0];
        };
        let p = self.camera.view_proj(self.aspect())
            * m.transform_point3(Vec3::new(lx, ly, lz)).extend(1.0);
        if p.w <= 0.0 {
            return vec![-1.0, -1.0, -1.0];
        }
        let n = p.truncate() / p.w;
        vec![
            (n.x + 1.0) * 0.5 * self.config.width as f32,
            (1.0 - n.y) * 0.5 * self.config.height as f32,
            n.z,
        ]
    }

    /// Node index of a part by name (pins store part names).
    pub fn node_index(&self, name: &str) -> i32 {
        self.renderer
            .scene()
            .and_then(|s| s.nodes.iter().position(|n| n.name == name))
            .map(|i| i as i32)
            .unwrap_or(-1)
    }

    /// Show pins as balls: JSON `[{node, local:[x,y,z], color:[r,g,b]}]`.
    pub fn set_pins_json(&mut self, json: &str) -> Result<(), JsError> {
        #[derive(serde::Deserialize)]
        struct P {
            node: usize,
            local: [f32; 3],
            color: [f32; 3],
        }
        let pins: Vec<P> = serde_json::from_str(json).map_err(err)?;
        self.pins = pins
            .into_iter()
            .map(|p| (p.node, Vec3::from(p.local), p.color))
            .collect();
        Ok(())
    }

    /// Fly the camera to look at a point on a part from `distance` metres.
    pub fn fly_to(&mut self, node: usize, lx: f32, ly: f32, lz: f32, distance: f32) {
        let Some(scene) = self.renderer.scene() else {
            return;
        };
        let world = scene.world_transforms(&self.pose);
        let Some(m) = world.get(node) else { return };
        let mut to = self.camera;
        to.target = m.transform_point3(Vec3::new(lx, ly, lz));
        to.distance = distance.max(0.5);
        self.flight = Some((self.camera, to, 0.0));
    }

    /// Current camera as JSON `{target, distance, yaw, pitch}`.
    pub fn camera_json(&self) -> String {
        serde_json::json!({
            "target": self.camera.target.to_array(),
            "distance": self.camera.distance,
            "yaw": self.camera.yaw,
            "pitch": self.camera.pitch,
        })
        .to_string()
    }

    /// Advance animations by `dt` seconds; true while something is moving.
    pub fn tick(&mut self, dt: f32) -> bool {
        let Some((from, to, t)) = self.flight else {
            return false;
        };
        let t = (t + dt / 0.6).min(1.0);
        let e = t * t * (3.0 - 2.0 * t);
        self.camera.target = from.target.lerp(to.target, e);
        self.camera.distance = from.distance + (to.distance - from.distance) * e;
        self.flight = if t >= 1.0 { None } else { Some((from, to, t)) };
        true
    }

    /// Draw one frame.
    pub fn render(&mut self) -> Result<(), JsError> {
        if let Some(scene) = self.renderer.scene() {
            let world = scene.world_transforms(&self.pose);
            let extent = scene
                .bounds(&self.pose)
                .map(|(a, b)| (b - a).length())
                .unwrap_or(5.0);
            let markers = self
                .pins
                .iter()
                .filter_map(|(node, local, color)| {
                    world.get(*node).map(|m| Marker {
                        position: m.transform_point3(*local),
                        color: *color,
                        radius: (extent * 0.006).max(0.03).min(self.camera.distance * 0.012),
                    })
                })
                .collect();
            self.renderer.set_markers(markers);
        }
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.renderer.device, &self.config);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(())
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err(JsError::new("surface validation error"))
            }
        };
        let view = frame.texture.create_view(&Default::default());
        self.renderer.render(
            &view,
            (self.config.width, self.config.height),
            &self.camera,
            &self.pose,
        );
        self.renderer.queue.present(frame);
        Ok(())
    }
}
