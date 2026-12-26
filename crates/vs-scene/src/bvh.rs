//! Bounding-volume hierarchy over world-space triangles, for occlusion rays
//! (ambient occlusion while baking).

use glam::Vec3;

#[derive(Clone, Copy)]
struct Node {
    min: Vec3,
    max: Vec3,
    /// Leaf: first triangle and count; inner: left child (right = left + 1).
    start: u32,
    count: u32,
}

pub struct Bvh {
    nodes: Vec<Node>,
    tris: Vec<[Vec3; 3]>,
}

const LEAF: usize = 4;

impl Bvh {
    pub fn new(mut tris: Vec<[Vec3; 3]>) -> Self {
        let mut nodes = Vec::with_capacity(tris.len() * 2 / LEAF + 1);
        if tris.is_empty() {
            return Self { nodes, tris };
        }
        let mut centroids: Vec<Vec3> = tris.iter().map(|t| (t[0] + t[1] + t[2]) / 3.0).collect();
        nodes.push(Node {
            min: Vec3::ZERO,
            max: Vec3::ZERO,
            start: 0,
            count: tris.len() as u32,
        });
        let mut stack = vec![0usize];
        while let Some(ni) = stack.pop() {
            let (start, count) = (nodes[ni].start as usize, nodes[ni].count as usize);
            let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            let (mut clo, mut chi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            for i in start..start + count {
                for v in tris[i] {
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
                clo = clo.min(centroids[i]);
                chi = chi.max(centroids[i]);
            }
            nodes[ni].min = lo;
            nodes[ni].max = hi;
            if count <= LEAF {
                continue;
            }
            let ext = chi - clo;
            let axis = if ext.x >= ext.y && ext.x >= ext.z {
                0
            } else if ext.y >= ext.z {
                1
            } else {
                2
            };
            if ext[axis] < 1e-7 {
                continue;
            }
            let mid = clo[axis] + ext[axis] * 0.5;
            // Partition in place.
            let (mut i, mut j) = (start, start + count);
            while i < j {
                if centroids[i][axis] < mid {
                    i += 1;
                } else {
                    j -= 1;
                    tris.swap(i, j);
                    centroids.swap(i, j);
                }
            }
            let mut left_count = i - start;
            if left_count == 0 || left_count == count {
                left_count = count / 2;
            }
            let left = nodes.len();
            nodes.push(Node {
                min: Vec3::ZERO,
                max: Vec3::ZERO,
                start: start as u32,
                count: left_count as u32,
            });
            nodes.push(Node {
                min: Vec3::ZERO,
                max: Vec3::ZERO,
                start: (start + left_count) as u32,
                count: (count - left_count) as u32,
            });
            nodes[ni].start = left as u32;
            nodes[ni].count = 0;
            stack.push(left);
            stack.push(left + 1);
        }
        Self { nodes, tris }
    }

    fn hit_box(min: Vec3, max: Vec3, o: Vec3, inv: Vec3, tmax: f32) -> bool {
        let t0 = (min - o) * inv;
        let t1 = (max - o) * inv;
        let tmin = t0.min(t1).max_element().max(0.0);
        let tmx = t0.max(t1).min_element().min(tmax);
        tmin <= tmx
    }

    fn hit_tri(t: &[Vec3; 3], o: Vec3, d: Vec3, tmax: f32) -> bool {
        let e1 = t[1] - t[0];
        let e2 = t[2] - t[0];
        let p = d.cross(e2);
        let det = e1.dot(p);
        if det.abs() < 1e-12 {
            return false;
        }
        let inv = 1.0 / det;
        let s = o - t[0];
        let u = s.dot(p) * inv;
        if !(0.0..=1.0).contains(&u) {
            return false;
        }
        let q = s.cross(e1);
        let v = d.dot(q) * inv;
        if v < 0.0 || u + v > 1.0 {
            return false;
        }
        let tt = e2.dot(q) * inv;
        tt > 1e-5 && tt < tmax
    }

    /// How many triangles a ray from `o` along unit `d` crosses (to infinity).
    pub fn count_hits(&self, o: Vec3, d: Vec3) -> usize {
        if self.nodes.is_empty() {
            return 0;
        }
        let inv = Vec3::new(1.0 / d.x, 1.0 / d.y, 1.0 / d.z);
        let mut stack = [0u32; 64];
        let mut sp = 1;
        let mut n_hits = 0;
        while sp > 0 {
            sp -= 1;
            let n = self.nodes[stack[sp] as usize];
            if !Self::hit_box(n.min, n.max, o, inv, f32::MAX) {
                continue;
            }
            if n.count > 0 {
                for t in &self.tris[n.start as usize..(n.start + n.count) as usize] {
                    if Self::hit_tri(t, o, d, f32::MAX) {
                        n_hits += 1;
                    }
                }
            } else if sp + 2 <= stack.len() {
                stack[sp] = n.start;
                stack[sp + 1] = n.start + 1;
                sp += 2;
            }
        }
        n_hits
    }

    /// Is `p` inside the closed solid(s) (odd number of crossings)? Uses an
    /// oblique direction to avoid grazing edges.
    pub fn inside(&self, p: Vec3) -> bool {
        let odd = |d: Vec3| self.count_hits(p, d.normalize()) % 2 == 1;
        // A ray that grazes an edge miscounts, so a hit needs a second
        // direction to agree.
        odd(Vec3::new(0.5773, 0.6123, 0.5401))
            && (odd(Vec3::new(-0.4127, 0.3391, 0.8453)) || odd(Vec3::new(0.2719, -0.8011, -0.5333)))
    }

    /// The nearest surface within `r` of `p`: (distance, triangle normal).
    pub fn nearest_within(&self, p: Vec3, r: f32) -> Option<(f32, Vec3)> {
        if self.nodes.is_empty() {
            return None;
        }
        let mut best: Option<(f32, Vec3)> = None;
        let mut limit = r;
        let mut stack = [0u32; 64];
        let mut sp = 1;
        while sp > 0 {
            sp -= 1;
            let n = self.nodes[stack[sp] as usize];
            let gap = (n.min - p).max(p - n.max).max(Vec3::ZERO).length();
            if gap > limit {
                continue;
            }
            if n.count > 0 {
                for t in &self.tris[n.start as usize..(n.start + n.count) as usize] {
                    let d = crate::rules::point_triangle(p, t[0], t[1], t[2]);
                    if d <= limit {
                        limit = d;
                        best = Some((d, (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero()));
                    }
                }
            } else if sp + 2 <= stack.len() {
                stack[sp] = n.start;
                stack[sp + 1] = n.start + 1;
                sp += 2;
            }
        }
        best
    }

    /// Every surface a ray from `o` along unit `d` crosses within `tmax`:
    /// (distance, triangle normal).
    pub fn hits(&self, o: Vec3, d: Vec3, tmax: f32) -> Vec<(f32, Vec3)> {
        let mut out = Vec::new();
        if self.nodes.is_empty() {
            return out;
        }
        let inv = Vec3::new(1.0 / d.x, 1.0 / d.y, 1.0 / d.z);
        let mut stack = vec![0usize];
        while let Some(i) = stack.pop() {
            let n = self.nodes[i];
            if !Self::hit_box(n.min, n.max, o, inv, tmax) {
                continue;
            }
            if n.count == 0 {
                stack.extend([n.start as usize, n.start as usize + 1]);
                continue;
            }
            for t in &self.tris[n.start as usize..(n.start + n.count) as usize] {
                if Self::hit_tri(t, o, d, tmax) {
                    let m = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
                    out.push(((t[0] - o).dot(m) / d.dot(m), m));
                }
            }
        }
        out
    }

    /// Does a ray from `o` along unit `d` hit anything closer than `tmax`?
    pub fn occluded(&self, o: Vec3, d: Vec3, tmax: f32) -> bool {
        if self.nodes.is_empty() {
            return false;
        }
        let inv = Vec3::new(1.0 / d.x, 1.0 / d.y, 1.0 / d.z);
        let mut stack = [0u32; 64];
        let mut sp = 1;
        while sp > 0 {
            sp -= 1;
            let n = self.nodes[stack[sp] as usize];
            if !Self::hit_box(n.min, n.max, o, inv, tmax) {
                continue;
            }
            if n.count > 0 {
                for t in &self.tris[n.start as usize..(n.start + n.count) as usize] {
                    if Self::hit_tri(t, o, d, tmax) {
                        return true;
                    }
                }
            } else if sp + 2 <= stack.len() {
                stack[sp] = n.start;
                stack[sp + 1] = n.start + 1;
                sp += 2;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_occluders() {
        // A floor of many small triangles at z = 0.
        let mut tris = Vec::new();
        for i in 0..40 {
            for j in 0..40 {
                let (x, y) = (i as f32 * 0.1, j as f32 * 0.1);
                tris.push([
                    Vec3::new(x, y, 0.0),
                    Vec3::new(x + 0.1, y, 0.0),
                    Vec3::new(x, y + 0.1, 0.0),
                ]);
                tris.push([
                    Vec3::new(x + 0.1, y, 0.0),
                    Vec3::new(x + 0.1, y + 0.1, 0.0),
                    Vec3::new(x, y + 0.1, 0.0),
                ]);
            }
        }
        let b = Bvh::new(tris);
        assert!(b.occluded(Vec3::new(2.0, 2.0, 1.0), Vec3::NEG_Z, 5.0));
        assert!(!b.occluded(Vec3::new(2.0, 2.0, 1.0), Vec3::Z, 5.0));
        assert!(!b.occluded(Vec3::new(2.0, 2.0, 1.0), Vec3::NEG_Z, 0.5));
        assert!(!b.occluded(Vec3::new(9.0, 9.0, 1.0), Vec3::NEG_Z, 5.0));
    }
}
