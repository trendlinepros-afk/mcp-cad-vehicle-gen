//! Photo matching for the fitting loop.
//!
//! - [`camera`]: a pinhole camera solved from 2-D/3-D key-point pairs (DLT,
//!   then Levenberg-Marquardt on rotation, position and focal length);
//! - [`mask`]: machine/background masks from photos and renders, and the
//!   silhouette IoU between them;
//! - [`overlay`]: side-by-side and blended comparison images.

pub mod camera;
pub mod lm;
pub mod mask;
pub mod overlay;

pub use camera::{solve_camera, PinholeCamera};
pub use mask::{iou, photo_mask, Mask};
