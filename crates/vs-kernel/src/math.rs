use serde::{Deserialize, Serialize};

pub type Vec3 = [f64; 3];

/// Rigid transform: rotate about the origin by a unit quaternion, then translate.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    /// Quaternion as [x, y, z, w].
    pub rotation: [f64; 4],
    pub translation: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Transform {
    pub const IDENTITY: Self = Self {
        rotation: [0.0, 0.0, 0.0, 1.0],
        translation: [0.0; 3],
    };

    pub fn translation(t: Vec3) -> Self {
        Self {
            translation: t,
            ..Self::IDENTITY
        }
    }

    /// Rotation of `angle` radians about the unit `axis`.
    pub fn rotation(axis: Vec3, angle: f64) -> Self {
        let len = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
        let (s, c) = (angle / 2.0).sin_cos();
        let k = if len > 0.0 { s / len } else { 0.0 };
        Self {
            rotation: [axis[0] * k, axis[1] * k, axis[2] * k, c],
            translation: [0.0; 3],
        }
    }

    pub fn apply_vector(&self, v: Vec3) -> Vec3 {
        let [qx, qy, qz, qw] = self.rotation;
        // t = 2 * cross(q.xyz, v); v' = v + w*t + cross(q.xyz, t)
        let t = [
            2.0 * (qy * v[2] - qz * v[1]),
            2.0 * (qz * v[0] - qx * v[2]),
            2.0 * (qx * v[1] - qy * v[0]),
        ];
        [
            v[0] + qw * t[0] + (qy * t[2] - qz * t[1]),
            v[1] + qw * t[1] + (qz * t[0] - qx * t[2]),
            v[2] + qw * t[2] + (qx * t[1] - qy * t[0]),
        ]
    }

    pub fn apply_point(&self, p: Vec3) -> Vec3 {
        let r = self.apply_vector(p);
        [
            r[0] + self.translation[0],
            r[1] + self.translation[1],
            r[2] + self.translation[2],
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub fn from_points<I: IntoIterator<Item = Vec3>>(points: I) -> Option<Self> {
        let mut it = points.into_iter();
        let first = it.next()?;
        let mut b = Aabb {
            min: first,
            max: first,
        };
        for p in it {
            for (i, &v) in p.iter().enumerate() {
                b.min[i] = b.min[i].min(v);
                b.max[i] = b.max[i].max(v);
            }
        }
        Some(b)
    }

    pub fn size(&self) -> Vec3 {
        [
            self.max[0] - self.min[0],
            self.max[1] - self.min[1],
            self.max[2] - self.min[2],
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec3, b: Vec3) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9)
    }

    #[test]
    fn quarter_turn_about_z() {
        let t = Transform::rotation([0.0, 0.0, 1.0], std::f64::consts::FRAC_PI_2);
        assert!(close(t.apply_point([1.0, 0.0, 0.0]), [0.0, 1.0, 0.0]));
    }

    #[test]
    fn translation_moves_points_not_vectors() {
        let t = Transform::translation([1.0, 2.0, 3.0]);
        assert!(close(t.apply_point([0.0; 3]), [1.0, 2.0, 3.0]));
        assert!(close(t.apply_vector([1.0, 0.0, 0.0]), [1.0, 0.0, 0.0]));
    }
}
