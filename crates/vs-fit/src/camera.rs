//! Pinhole camera in computer-vision convention (x right, y down, z
//! forward), solved from key points. Square pixels, principal point at the
//! image centre, unknown focal length.

use glam::{DMat3, DQuat, DVec2, DVec3, Mat4};
use nalgebra::{DMatrix, Matrix3};
use serde::{Deserialize, Serialize};

use crate::lm;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PinholeCamera {
    /// World → camera rotation as an axis-angle vector.
    pub rot: [f64; 3],
    /// World → camera translation.
    pub t: [f64; 3],
    /// Focal length in pixels.
    pub focal: f64,
    pub width: u32,
    pub height: u32,
}

fn rotation(rv: [f64; 3]) -> DMat3 {
    let v = DVec3::from(rv);
    let a = v.length();
    if a < 1e-12 {
        DMat3::IDENTITY
    } else {
        DMat3::from_quat(DQuat::from_axis_angle(v / a, a))
    }
}

fn axis_angle(m: DMat3) -> [f64; 3] {
    let (axis, angle) = DQuat::from_mat3(&m).normalize().to_axis_angle();
    (axis * angle).to_array()
}

impl PinholeCamera {
    pub fn to_camera(&self, p: DVec3) -> DVec3 {
        rotation(self.rot) * p + DVec3::from(self.t)
    }

    /// Pixel position of a world point, or `None` behind the camera.
    pub fn project(&self, p: DVec3) -> Option<DVec2> {
        let c = self.to_camera(p);
        if c.z <= 1e-9 {
            return None;
        }
        Some(DVec2::new(
            self.width as f64 / 2.0 + self.focal * c.x / c.z,
            self.height as f64 / 2.0 + self.focal * c.y / c.z,
        ))
    }

    /// Camera position in world space.
    pub fn eye(&self) -> DVec3 {
        -(rotation(self.rot).transpose() * DVec3::from(self.t))
    }

    /// Vertical field of view in radians.
    pub fn fov_y(&self) -> f64 {
        2.0 * (self.height as f64 / 2.0 / self.focal).atan()
    }

    /// OpenGL/wgpu-style view matrix (camera looks down -Z, y up).
    pub fn view_matrix(&self) -> Mat4 {
        let r = rotation(self.rot);
        let t = DVec3::from(self.t);
        // Flip y and z: CV camera → GL camera.
        let flip = DVec3::new(1.0, -1.0, -1.0);
        let rows = [r.row(0) * flip.x, r.row(1) * flip.y, r.row(2) * flip.z];
        let tt = t * flip;
        Mat4::from_cols_array(&[
            rows[0].x as f32,
            rows[1].x as f32,
            rows[2].x as f32,
            0.0,
            rows[0].y as f32,
            rows[1].y as f32,
            rows[2].y as f32,
            0.0,
            rows[0].z as f32,
            rows[1].z as f32,
            rows[2].z as f32,
            0.0,
            tt.x as f32,
            tt.y as f32,
            tt.z as f32,
            1.0,
        ])
    }

    fn pack(&self) -> Vec<f64> {
        vec![
            self.rot[0],
            self.rot[1],
            self.rot[2],
            self.t[0],
            self.t[1],
            self.t[2],
            self.focal,
        ]
    }

    fn unpack(&self, p: &[f64]) -> Self {
        Self {
            rot: [p[0], p[1], p[2]],
            t: [p[3], p[4], p[5]],
            focal: p[6].abs(),
            ..*self
        }
    }
}

/// Mean and RMS reprojection error in pixels.
pub fn reprojection_error(cam: &PinholeCamera, world: &[DVec3], image: &[DVec2]) -> (f64, f64) {
    let errs: Vec<f64> = world
        .iter()
        .zip(image)
        .map(|(w, i)| cam.project(*w).map(|p| p.distance(*i)).unwrap_or(1e6))
        .collect();
    let mean = errs.iter().sum::<f64>() / errs.len() as f64;
    let rms = (errs.iter().map(|e| e * e).sum::<f64>() / errs.len() as f64).sqrt();
    (mean, rms)
}

/// Direct linear transform: a 3x4 projection matrix from >= 6 points.
fn dlt(world: &[DVec3], image: &[DVec2]) -> Option<[[f64; 4]; 3]> {
    // Normalise both point sets for conditioning.
    let n = world.len() as f64;
    let wc = world.iter().copied().sum::<DVec3>() / n;
    let ws = (world.iter().map(|p| p.distance(wc)).sum::<f64>() / n).max(1e-9) / 3f64.sqrt();
    let ic = image.iter().copied().sum::<DVec2>() / n;
    let is = (image.iter().map(|p| p.distance(ic)).sum::<f64>() / n).max(1e-9) / 2f64.sqrt();
    let mut a = DMatrix::<f64>::zeros(2 * world.len(), 12);
    for (k, (w, i)) in world.iter().zip(image).enumerate() {
        let x = (*w - wc) / ws;
        let u = (*i - ic) / is;
        let xh = [x.x, x.y, x.z, 1.0];
        for c in 0..4 {
            a[(2 * k, c)] = xh[c];
            a[(2 * k, 8 + c)] = -u.x * xh[c];
            a[(2 * k + 1, 4 + c)] = xh[c];
            a[(2 * k + 1, 8 + c)] = -u.y * xh[c];
        }
    }
    let svd = a.svd(false, true);
    let vt = svd.v_t?;
    let h = vt.row(vt.nrows() - 1);
    let pn = [
        [h[0], h[1], h[2], h[3]],
        [h[4], h[5], h[6], h[7]],
        [h[8], h[9], h[10], h[11]],
    ];
    // Undo normalisation: P = Ti^-1 * Pn * Tw.
    let ti_inv = [[is, 0.0, ic.x], [0.0, is, ic.y], [0.0, 0.0, 1.0]];
    let tw = [
        [1.0 / ws, 0.0, 0.0, -wc.x / ws],
        [0.0, 1.0 / ws, 0.0, -wc.y / ws],
        [0.0, 0.0, 1.0 / ws, -wc.z / ws],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let mut tmp = [[0.0; 4]; 3];
    for r in 0..3 {
        for c in 0..4 {
            tmp[r][c] = (0..4).map(|k| pn[r][k] * tw[k][c]).sum();
        }
    }
    let mut p = [[0.0; 4]; 3];
    for r in 0..3 {
        for c in 0..4 {
            p[r][c] = (0..3).map(|k| ti_inv[r][k] * tmp[k][c]).sum();
        }
    }
    Some(p)
}

/// Solve a camera from paired world points and pixel positions (>= 6 pairs,
/// not all coplanar). Returns the camera and its RMS reprojection error.
pub fn solve_camera(
    world: &[DVec3],
    image: &[DVec2],
    width: u32,
    height: u32,
) -> Option<(PinholeCamera, f64)> {
    if world.len() < 6 || world.len() != image.len() {
        return None;
    }
    let p = dlt(world, image)?;
    // Decompose M = K R with an RQ decomposition (via QR of the flipped transpose).
    let m = Matrix3::new(
        p[0][0], p[0][1], p[0][2], p[1][0], p[1][1], p[1][2], p[2][0], p[2][1], p[2][2],
    );
    let flip = Matrix3::new(0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0);
    let qr = (flip * m).transpose().qr();
    let (q, r) = (qr.q(), qr.r());
    let mut k = flip * r.transpose() * flip;
    let mut rot = flip * q.transpose();
    for i in 0..3 {
        if k[(i, i)] < 0.0 {
            for row in 0..3 {
                k[(row, i)] = -k[(row, i)];
            }
            for col in 0..3 {
                rot[(i, col)] = -rot[(i, col)];
            }
        }
    }
    let scale = k[(2, 2)];
    let k = k / scale;
    let mut t = k.try_inverse()? * nalgebra::Vector3::new(p[0][3], p[1][3], p[2][3]) / scale;
    if rot.determinant() < 0.0 {
        rot = -rot;
        t = -t;
    }
    let r3 = DMat3::from_cols_array(&[
        rot[(0, 0)],
        rot[(1, 0)],
        rot[(2, 0)],
        rot[(0, 1)],
        rot[(1, 1)],
        rot[(2, 1)],
        rot[(0, 2)],
        rot[(1, 2)],
        rot[(2, 2)],
    ]);
    let mut cam = PinholeCamera {
        rot: axis_angle(r3),
        t: [t.x, t.y, t.z],
        focal: ((k[(0, 0)] + k[(1, 1)]) / 2.0).abs(),
        width,
        height,
    };
    // Points must be in front; if not, the DLT picked the mirrored solution.
    if world.iter().filter(|w| cam.to_camera(**w).z < 0.0).count() > world.len() / 2 {
        let r = rotation(cam.rot);
        let flipped = DMat3::from_diagonal(DVec3::new(-1.0, -1.0, 1.0)) * r;
        cam.rot = axis_angle(flipped);
        cam.t = [-cam.t[0], -cam.t[1], cam.t[2]];
    }
    let refined = refine_camera(&cam, world, image);
    let (_, rms) = reprojection_error(&refined, world, image);
    Some((refined, rms))
}

/// Levenberg-Marquardt refinement of rotation, translation and focal length.
pub fn refine_camera(cam: &PinholeCamera, world: &[DVec3], image: &[DVec2]) -> PinholeCamera {
    let res = lm::minimize(
        &cam.pack(),
        |p| {
            let c = cam.unpack(p);
            world
                .iter()
                .zip(image)
                .flat_map(|(w, i)| match c.project(*w) {
                    Some(q) => [q.x - i.x, q.y - i.y],
                    None => [1e4, 1e4],
                })
                .collect()
        },
        200,
    );
    cam.unpack(&res.params)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn truth() -> PinholeCamera {
        // Looking at the origin from (12, -9, 5).
        let eye = DVec3::new(12.0, -9.0, 5.0);
        let f = (DVec3::ZERO - eye).normalize();
        let right = f.cross(DVec3::Z).normalize();
        let down = f.cross(right);
        let r = DMat3::from_cols(right, down, f).transpose();
        PinholeCamera {
            rot: axis_angle(r),
            t: (-(r * eye)).to_array(),
            focal: 1400.0,
            width: 1280,
            height: 800,
        }
    }

    fn points() -> Vec<DVec3> {
        vec![
            DVec3::new(2.2, 1.2, 0.0),
            DVec3::new(-2.2, 1.2, 0.0),
            DVec3::new(2.2, -1.2, 0.9),
            DVec3::new(-2.2, -1.2, 0.9),
            DVec3::new(-2.7, 0.0, 2.2),
            DVec3::new(1.0, 1.2, 3.0),
            DVec3::new(5.0, 0.0, 4.5),
            DVec3::new(7.5, 0.0, 1.0),
            DVec3::new(0.0, -1.27, 2.0),
        ]
    }

    #[test]
    fn recovers_a_known_camera() {
        let cam = truth();
        let world = points();
        let image: Vec<DVec2> = world.iter().map(|w| cam.project(*w).unwrap()).collect();
        let (solved, rms) = solve_camera(&world, &image, 1280, 800).unwrap();
        assert!(rms < 1e-3, "rms {rms}");
        assert!(
            (solved.focal - 1400.0).abs() < 0.5,
            "focal {}",
            solved.focal
        );
        assert!(solved.eye().distance(cam.eye()) < 1e-3);
    }

    #[test]
    fn tolerates_noisy_clicks() {
        let cam = truth();
        let world = points();
        let image: Vec<DVec2> = world
            .iter()
            .enumerate()
            .map(|(i, w)| {
                cam.project(*w).unwrap()
                    + DVec2::new(((i * 7) % 5) as f64 - 2.0, ((i * 3) % 5) as f64 - 2.0)
            })
            .collect();
        let (solved, rms) = solve_camera(&world, &image, 1280, 800).unwrap();
        assert!(rms < 3.0, "rms {rms}");
        assert!(solved.eye().distance(cam.eye()) < 0.5, "{:?}", solved.eye());
    }

    #[test]
    fn view_matrix_matches_projection() {
        let cam = truth();
        let p = DVec3::new(1.0, 0.5, 2.0);
        let px = cam.project(p).unwrap();
        let view = cam.view_matrix();
        let c = view.transform_point3(p.as_vec3());
        // GL camera looks down -Z with y up.
        let u = 640.0 + cam.focal as f32 * c.x / -c.z;
        let v = 400.0 - cam.focal as f32 * c.y / -c.z;
        assert!((u as f64 - px.x).abs() < 1e-2 && (v as f64 - px.y).abs() < 1e-2);
    }
}
