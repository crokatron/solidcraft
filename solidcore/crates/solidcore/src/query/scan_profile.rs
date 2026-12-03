//! Conservative recognition of closed circular scan contours. Open gaps and
//! corners fall back to the caller's polyline fitting; no gaps are completed here.
trait Metrics {
    fn dot(self, o: Self) -> f64;
    fn len(self) -> f64;
    fn len2(self) -> f64;
    fn dist(self, o: Self) -> f64;
}
impl Metrics for Vec2 {
    fn dot(self, o: Self) -> f64 {
        self.x * o.x + self.y * o.y
    }
    fn len(self) -> f64 {
        crate::math::det::hypot(self.x, self.y)
    }
    fn len2(self) -> f64 {
        self.dot(self)
    }
    fn dist(self, o: Self) -> f64 {
        (self - o).len()
    }
}
use cad_values::Vec2;

/// A full-circle fit with residuals measured against the complete input contour.
#[derive(Clone, Debug)]
pub struct CircleFit {
    /// Circle center in the input contour's coordinate system.
    pub center: Vec2,
    /// Positive radius in the input coordinate units.
    pub radius: f64,
    /// Maximum radial error over the complete source polyline, including segment interiors.
    pub max_error: f64,
    /// RMS radial error at the distinct input vertices.
    pub rms_error: f64,
    /// Number of distinct input vertices used to measure the RMS residual.
    pub sampled_points: usize,
}

/// Fit a full ordered ring (last point repeats first). Accept only a full single
/// winding, locally consistent direction, well-conditioned fit and max error no
/// greater than tolerance. No inlier trimming hides outliers. Work is linear.
pub fn circle_contour(points: &[Vec2], tolerance: f64) -> Option<CircleFit> {
    if !tolerance.is_finite() || tolerance <= 0. || points.len() < 13 || points.len() > 1_000_001 {
        return None;
    }
    if points.iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
        return None;
    }
    let (&first, &last) = (points.first()?, points.last()?);
    let n = points.len() - 1;
    let ring = points.get(..n)?;
    let origin = ring
        .iter()
        .fold(Vec2::ZERO, |sum, p| sum + (*p - first) / n as f64)
        + first;
    let scale = ring
        .iter()
        .map(|p| (*p - origin).len())
        .fold(0.0_f64, f64::max);
    if !scale.is_finite() || scale <= 1e-12 || first.dist(last) > scale * 1e-12 {
        return None;
    }
    let normalized: Vec<_> = ring.iter().map(|p| (*p - origin) / scale).collect();
    let mut system = [[0.0_f64; 4]; 3];
    for p in &normalized {
        let row = [p.x, p.y, 1.];
        let rhs = -(p.x * p.x + p.y * p.y);
        for (system_row, coefficient) in system.iter_mut().zip(row) {
            for (cell, other) in system_row.iter_mut().take(3).zip(row) {
                *cell += coefficient * other / n as f64;
            }
            *system_row.last_mut()? += coefficient * rhs / n as f64;
        }
    }
    for column in 0..3 {
        let mut pivot = column;
        for candidate in column..3 {
            if system
                .get(candidate)?
                .get(column)?
                .abs()
                .total_cmp(&system.get(pivot)?.get(column)?.abs())
                .is_ge()
            {
                pivot = candidate;
            }
        }
        if system.get(pivot)?.get(column)?.abs() < 1e-10 {
            return None;
        }
        let pivot_row = *system.get(pivot)?;
        let column_row = *system.get(column)?;
        *system.get_mut(column)? = pivot_row;
        *system.get_mut(pivot)? = column_row;
        let diagonal = *system.get(column)?.get(column)?;
        for value in system.get_mut(column)?.get_mut(column..)? {
            *value /= diagonal;
        }
        let pivot_row = *system.get(column)?;
        for (index, row) in system.iter_mut().enumerate() {
            if index != column {
                let factor = *row.get(column)?;
                for (value, pivot) in row
                    .get_mut(column..)?
                    .iter_mut()
                    .zip(pivot_row.get(column..)?)
                {
                    *value -= factor * pivot;
                }
            }
        }
    }
    let center = Vec2::new(-system[0][3] / 2., -system[1][3] / 2.);
    let radius_sq = center.len2() - system[2][3];
    if !radius_sq.is_finite() || radius_sq <= 1e-12 {
        return None;
    }
    let radius = radius_sq.sqrt();
    let mut maximum = 0.0_f64;
    let mut squares = 0.0_f64;
    let mut winding = 0.0_f64;
    let mut direction = 0.0_f64;
    for i in 0..n {
        let a = *normalized.get(i)? - center;
        let b = *normalized.get((i + 1) % n)? - center;
        let error = (a.len() - radius).abs();
        maximum = maximum.max(error);
        squares += error * error;
        // The nearest point of the source segment to the centre is its radial
        // minimum. Its radial maximum lies at an endpoint: this measures corners
        // and straight spans, not merely their vertices on a fitted circle.
        let d = b - a;
        let length = d.len2();
        if length <= 1e-24 {
            return None;
        }
        let t = (-a.dot(d) / length).clamp(0., 1.);
        maximum = maximum.max(((a + d * t).len() - radius).abs());
        let angle = crate::math::det::atan2(a.x * b.y - a.y * b.x, a.dot(b));
        if angle.abs() < 1e-12 || angle.abs() > std::f64::consts::FRAC_PI_4 {
            return None;
        }
        if direction == 0. {
            direction = angle.signum();
        } else if angle * direction <= 0. {
            return None;
        }
        winding += angle;
    }
    if (winding.abs() - std::f64::consts::TAU).abs() > 1e-6 || maximum * scale > tolerance {
        return None;
    }
    Some(CircleFit {
        center: origin + center * scale,
        radius: radius * scale,
        max_error: maximum * scale,
        rms_error: (squares / n as f64).sqrt() * scale,
        sampled_points: n,
    })
}
