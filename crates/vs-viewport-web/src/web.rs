use vs_render::{Camera, Renderer};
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
        let first = self.renderer.scene().is_none();
        self.renderer.set_scene(scene);
        if first {
            self.frame_all();
        }
        Ok(())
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

    /// Draw one frame.
    pub fn render(&mut self) -> Result<(), JsError> {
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
