//! WebAssembly entry point for the app's 3D viewport.
//!
//! The app's UI is a web view, so the viewport runs the same `vs-render`
//! renderer in the page, on WebGPU where available and WebGL2 otherwise.
//! The scene comes from the Rust backend as JSON; posing, orbiting and
//! drawing all happen here with no round trip per frame.
//!
//! On non-wasm targets this crate is empty, so `cargo test --workspace`
//! still builds.

#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
pub use web::Viewport;
