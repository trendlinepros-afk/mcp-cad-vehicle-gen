//! Small dense Levenberg-Marquardt with numeric Jacobians.

use nalgebra::{DMatrix, DVector};

pub struct LmResult {
    pub params: Vec<f64>,
    pub cost: f64,
    pub iterations: usize,
}

/// Minimise `sum(residuals(p)^2)` starting from `p0`.
pub fn minimize(p0: &[f64], residuals: impl Fn(&[f64]) -> Vec<f64>, max_iter: usize) -> LmResult {
    let n = p0.len();
    let mut p = p0.to_vec();
    let mut r = DVector::from_vec(residuals(&p));
    let mut cost = r.norm_squared();
    let mut lambda = 1e-3;
    let mut it = 0;
    while it < max_iter {
        it += 1;
        let m = r.len();
        let mut j = DMatrix::zeros(m, n);
        for k in 0..n {
            let h = 1e-6 * p[k].abs().max(1e-3);
            let mut q = p.clone();
            q[k] += h;
            let rk = DVector::from_vec(residuals(&q));
            j.set_column(k, &((rk - &r) / h));
        }
        let jt = j.transpose();
        let jtj = &jt * &j;
        let g = &jt * &r;
        let mut improved = false;
        for _ in 0..12 {
            let mut a = jtj.clone();
            for d in 0..n {
                a[(d, d)] += lambda * (jtj[(d, d)].abs() + 1e-9);
            }
            let Some(step) = a.lu().solve(&(-&g)) else {
                lambda *= 10.0;
                continue;
            };
            let q: Vec<f64> = p.iter().zip(step.iter()).map(|(a, b)| a + b).collect();
            let rq = DVector::from_vec(residuals(&q));
            let cq = rq.norm_squared();
            if cq.is_finite() && cq < cost {
                let gain = (cost - cq) / cost.max(1e-30);
                p = q;
                r = rq;
                cost = cq;
                lambda = (lambda * 0.3).max(1e-12);
                improved = true;
                if gain < 1e-12 {
                    return LmResult {
                        params: p,
                        cost,
                        iterations: it,
                    };
                }
                break;
            }
            lambda *= 10.0;
        }
        if !improved {
            break;
        }
    }
    LmResult {
        params: p,
        cost,
        iterations: it,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn fits_a_line() {
        let xs = [0.0, 1.0, 2.0, 3.0];
        let ys = [1.0, 3.0, 5.0, 7.0];
        let r = super::minimize(
            &[0.0, 0.0],
            |p| {
                xs.iter()
                    .zip(ys)
                    .map(|(x, y)| p[0] * x + p[1] - y)
                    .collect()
            },
            50,
        );
        assert!((r.params[0] - 2.0).abs() < 1e-6 && (r.params[1] - 1.0).abs() < 1e-6);
    }
}
