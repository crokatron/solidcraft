//! Neutral scan fitting and editing geometry. Inputs contain no document or UI state.
use crate::Vec3;
/// A column-major rigid placement, acting on column vectors.
pub type Mat = [[f64; 4]; 4];
/// Geometry refusal without application-specific diagnostics or state.
pub type GeometryResult<T> = Result<T, &'static str>;
/// Compact source facet ranges, total selection count and bounded world overlay.
pub type FacetSelection = (Vec<[u32; 2]>, usize, Vec<[[f64; 3]; 3]>);
/// Local patch positions, indexed facets and stable source digest.
pub type SelectedPatch = (Vec<[f64; 3]>, Vec<[u32; 3]>, String);
const IDENTITY: Mat = [
    [1., 0., 0., 0.],
    [0., 1., 0., 0.],
    [0., 0., 1., 0.],
    [0., 0., 0., 1.],
];
fn v(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}
fn a(p: Vec3) -> [f64; 3] {
    [p.x, p.y, p.z]
}
trait Metrics {
    fn len(self) -> f64;
    fn len2(self) -> f64;
    fn dist(self, p: Self) -> f64;
    fn normalized(self) -> Option<Self>
    where
        Self: Sized;
    fn lerp(self, p: Self, t: f64) -> Self;
    fn is_finite(&self) -> bool;
    fn min(self, p: Self) -> Self;
    fn max(self, p: Self) -> Self;
}
impl Metrics for Vec3 {
    fn len(self) -> f64 {
        self.len2().sqrt()
    }
    fn len2(self) -> f64 {
        self.dot(self)
    }
    fn dist(self, p: Self) -> f64 {
        (self - p).len()
    }
    fn normalized(self) -> Option<Self> {
        let n = self.len();
        (n > 1e-9 && n.is_finite()).then(|| self / n)
    }
    fn lerp(self, p: Self, t: f64) -> Self {
        self + (p - self) * t
    }
    fn is_finite(&self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
    fn min(self, p: Self) -> Self {
        Self::new(self.x.min(p.x), self.y.min(p.y), self.z.min(p.z))
    }
    fn max(self, p: Self) -> Self {
        Self::new(self.x.max(p.x), self.y.max(p.y), self.z.max(p.z))
    }
}
fn reserved<T>(capacity: usize) -> GeometryResult<Vec<T>> {
    let mut output = Vec::new();
    output
        .try_reserve_exact(capacity)
        .map_err(|_| "cannot reserve scan geometry output")?;
    Ok(output)
}
fn records<T: bytemuck::Pod, const N: usize>(data: &[T]) -> GeometryResult<&[[T; N]]>
where
    [T; N]: bytemuck::Pod,
{
    bytemuck::try_cast_slice(data).map_err(|_| "invalid scan record buffer")
}
fn records_mut<T: bytemuck::Pod, const N: usize>(data: &mut [T]) -> GeometryResult<&mut [[T; N]]>
where
    [T; N]: bytemuck::Pod,
{
    bytemuck::try_cast_slice_mut(data).map_err(|_| "invalid scan record buffer")
}
fn patch_valid(positions: &[f64], indices: &[u32], region: &[u32]) -> GeometryResult<()> {
    if positions.len() % 3 != 0
        || indices.len() % 3 != 0
        || region.is_empty()
        || positions.iter().any(|x| !x.is_finite())
        || indices.iter().any(|&i| i as usize >= positions.len() / 3)
        || region.iter().any(|&i| i as usize >= indices.len() / 3)
    {
        return Err("invalid finite triangle patch");
    }
    Ok(())
}

fn checked_point(positions: &[f64], index: u32) -> GeometryResult<Vec3> {
    records::<_, 3>(positions)?
        .get(index as usize)
        .copied()
        .map(v)
        .ok_or("invalid source vertex")
}
fn checked_triangle(positions: &[f64], indices: &[u32], index: usize) -> GeometryResult<[Vec3; 3]> {
    let [a, b, c] = *records::<_, 3>(indices)?
        .get(index)
        .ok_or("invalid source facet")?;
    Ok([
        checked_point(positions, a)?,
        checked_point(positions, b)?,
        checked_point(positions, c)?,
    ])
}
/// Eigenvalues in ascending order and corresponding orthonormal covariance directions.
pub fn principal_axes(mut a: [[f64; 3]; 3]) -> GeometryResult<([f64; 3], [[f64; 3]; 3])> {
    let mut axes = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    for _ in 0..32 {
        let (p, q, _) = [(0, 1, a[0][1]), (0, 2, a[0][2]), (1, 2, a[1][2])]
            .into_iter()
            .max_by(|x, y| x.2.abs().total_cmp(&y.2.abs()))
            .ok_or("empty eigensystem")?;
        let (pp, qq, pq) = (cell3(&a, p, p)?, cell3(&a, q, q)?, cell3(&a, p, q)?);
        if pq.abs() <= f64::EPSILON * (a[0][0] + a[1][1] + a[2][2]).abs() {
            break;
        }
        let (sin, cos) = crate::math::det::sin_cos(0.5 * crate::math::det::atan2(2. * pq, qq - pp));
        for k in 0..3 {
            if k != p && k != q {
                let (kp, kq) = (cell3(&a, k, p)?, cell3(&a, k, q)?);
                let np = cos * kp - sin * kq;
                let nq = sin * kp + cos * kq;
                put3(&mut a, k, p, np)?;
                put3(&mut a, p, k, np)?;
                put3(&mut a, k, q, nq)?;
                put3(&mut a, q, k, nq)?;
            }
            let (u, v) = (cell3(&axes, k, p)?, cell3(&axes, k, q)?);
            put3(&mut axes, k, p, cos * u - sin * v)?;
            put3(&mut axes, k, q, sin * u + cos * v)?;
        }
        put3(
            &mut a,
            p,
            p,
            cos * cos * pp - 2. * sin * cos * pq + sin * sin * qq,
        )?;
        put3(
            &mut a,
            q,
            q,
            sin * sin * pp + 2. * sin * cos * pq + cos * cos * qq,
        )?;
        put3(&mut a, p, q, 0.)?;
        put3(&mut a, q, p, 0.)?;
    }
    let mut ordered = [
        (a[0][0], [axes[0][0], axes[1][0], axes[2][0]]),
        (a[1][1], [axes[0][1], axes[1][1], axes[2][1]]),
        (a[2][2], [axes[0][2], axes[1][2], axes[2][2]]),
    ];
    ordered.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok((ordered.map(|v| v.0), ordered.map(|v| v.1)))
}
fn cell3(a: &[[f64; 3]; 3], r: usize, c: usize) -> GeometryResult<f64> {
    a.get(r)
        .and_then(|r| r.get(c))
        .copied()
        .ok_or("invalid matrix coordinate")
}
fn put3(a: &mut [[f64; 3]; 3], r: usize, c: usize, v: f64) -> GeometryResult<()> {
    *a.get_mut(r)
        .and_then(|r| r.get_mut(c))
        .ok_or("invalid matrix coordinate")? = v;
    Ok(())
}

struct Round {
    cut: [usize; 2],
    arc: [Vec3; 3],
}
/// Trimmed segment ends and an exact three-point circular tangent arc.
#[derive(Clone, Debug)]
/// Trim endpoints and circular arc of a spatial line fillet.
pub struct Fillet {
    /// Endpoint indices to replace on the two input lines.
    pub cut: [usize; 2],
    /// Arc start, interior point, and end in input coordinates.
    pub arc: [[f64; 3]; 3],
}
fn fillet_vectors(a: [Vec3; 2], b: [Vec3; 2], radius: f64) -> GeometryResult<Round> {
    let unit = |p: [Vec3; 2]| (p[1] - p[0]).normalized().ok_or("zero length line");
    let (x, y) = (unit(a)?, unit(b)?);
    let n = x.cross(y);
    let n2 = n.len2();
    if n2 < 1e-16 {
        return Err("parallel or collinear lines have no fillet corner");
    }
    let between = b[0] - a[0];
    let pa = a[0] + x * (between.cross(y).dot(n) / n2);
    let pb = b[0] + y * (between.cross(x).dot(n) / n2);
    let tol = 1e-8 + 1e-10 * a[0].dist(a[1]).max(b[0].dist(b[1]));
    if pa.dist(pb) > tol {
        return Err("skew lines do not meet in a common plane");
    }
    let corner = pa.lerp(pb, 0.5);
    // Keep the end farther from the virtual intersection. A tied interior intersection
    // has no unique corner; picking a joined pair disambiguates it.
    let near = |p: [Vec3; 2]| -> GeometryResult<usize> {
        let d = [p[0].dist(corner), p[1].dist(corner)];
        if (d[0] - d[1]).abs() <= tol {
            return Err(
                "the crossing has two equally near ends; split the lines at the intended corner first",
            );
        }
        Ok(usize::from(d[1] < d[0]))
    };
    let cut = [near(a)?, near(b)?];
    let far = [
        *a.get(1 - cut[0]).ok_or("invalid fillet end")?,
        *b.get(1 - cut[1]).ok_or("invalid fillet end")?,
    ];
    let u = (far[0] - corner).normalized().ok_or("degenerate corner")?;
    let v = (far[1] - corner).normalized().ok_or("degenerate corner")?;
    let half = 0.5 * crate::math::det::atan2(u.cross(v).len(), u.dot(v));
    let bis = (u + v).normalized().ok_or("straight corner")?;
    let setback = radius / crate::math::det::tan(half);
    for (seg, d, cut, far) in [(a, u, cut[0], far[0]), (b, v, cut[1], far[1])] {
        let least = (*seg.get(cut).ok_or("invalid fillet end")? - corner).dot(d);
        if setback < least - tol || setback >= far.dist(corner) - tol {
            return Err("radius does not fit the lengths of both line segments");
        }
    }
    let mid = corner
        + bis
            * (radius * (crate::math::det::cos(half) * crate::math::det::cos(half))
                / (crate::math::det::sin(half) * (1. + crate::math::det::sin(half))));
    Ok(Round {
        cut,
        arc: [corner + u * setback, mid, corner + v * setback],
    })
}
/// Construct a circular fillet for two finite spatial segments; refuse skew/ambiguous corners.
/// Tangent circular fillet between two intersecting, nonparallel 3D line segments.
pub fn fillet(a0: [[f64; 3]; 2], b0: [[f64; 3]; 2], radius: f64) -> GeometryResult<Fillet> {
    if !a0.iter().chain(&b0).flatten().all(|x| x.is_finite()) || !radius.is_finite() || radius <= 0.
    {
        return Err("invalid finite fillet input");
    }
    let f = fillet_vectors(a0.map(v), b0.map(v), radius)?;
    Ok(Fillet {
        cut: f.cut,
        arc: f.arc.map(a),
    })
}

/// Uniform-area plane fit, with vertex maximum and integrated-area RMS residual.
#[derive(Clone, Debug)]
/// Area-weighted plane and measured residuals at source vertices.
pub struct PlaneFit {
    /// Origin in the input coordinate frame.
    pub origin: [f64; 3],
    /// Unit normal defining the positive side.
    pub normal: [f64; 3],
    /// Measured root-mean-square source-vertex residual in model units.
    pub rms: f64,
    /// Maximum measured source-vertex residual in model units.
    pub maximum: f64,
}
/// Fit a connected triangle patch without altering its buffers.
pub fn fit_plane(positions: &[f64], indices: &[u32], region: &[u32]) -> GeometryResult<PlaneFit> {
    patch_valid(positions, indices, region)?;
    let face = |i| checked_triangle(positions, indices, i);
    let [u, v, w] = face(*region.first().ok_or("empty region")? as usize)?;
    let seed_normal = (v - u).cross(w - u);
    let mut area = 0.;
    let mut centroid = Vec3::ZERO;
    for &i in region {
        let [a, b, c] = face(i as usize)?;
        let weight = (b - a).cross(c - a).len();
        centroid += ((a - u) + (b - u) + (c - u)) * (weight / 3.);
        area += weight;
    }
    if !area.is_finite() || area <= 0. {
        return Err("region has no finite area");
    }
    centroid = u + centroid * (1. / area);
    let mut covariance = [[0.; 3]; 3];
    for &i in region {
        let [a, b, c] = face(i as usize)?;
        let weight = (b - a).cross(c - a).len() / (12. * area);
        let offsets = [a - centroid, b - centroid, c - centroid];
        // Exact second moments of uniform area on a triangle.
        for v in [
            offsets[0],
            offsets[1],
            offsets[2],
            offsets[0] + offsets[1] + offsets[2],
        ] {
            let coords = [v.x, v.y, v.z];
            for (row, &j) in covariance.iter_mut().zip(&coords) {
                for (cell, &k) in row.iter_mut().zip(&coords) {
                    *cell += weight * j * k;
                }
            }
        }
    }
    let [x, y, z] = principal_axes(covariance)?.1[0];
    let mut normal = Vec3::new(x, y, z);
    if normal.dot(seed_normal) < 0. {
        normal = -normal;
    }
    let mut maximum = 0.0_f64;
    let mut variance = 0.;
    for &i in region {
        let [a, b, c] = face(i as usize)?;
        let [u, v, w] = [a, b, c].map(|p| (p - centroid).dot(normal));
        maximum = maximum.max(u.abs()).max(v.abs()).max(w.abs());
        variance += (b - a).cross(c - a).len() / area
            * (u * u + v * v + w * w + crate::math::det::powi(u + v + w, 2))
            / 12.;
    }
    let rms = variance.sqrt();
    Ok(PlaneFit {
        origin: a(centroid),
        normal: a(normal),
        rms,
        maximum,
    })
}

struct LocalPlane {
    x: Vec3,
    y: Vec3,
}
fn plane_axes(origin: Vec3, n: Vec3) -> Option<LocalPlane> {
    let n = n.normalized()?;
    let cand = if n.dot(Vec3::Z).abs() > 0.9 {
        Vec3::X
    } else {
        Vec3::Z.cross(n)
    };
    let x = (cand - n * cand.dot(n)).normalized()?;
    let x = x.normalized()?;
    let n = x.cross(n.cross(x)).normalized()?;
    let y = n.cross(x).normalized()?;
    origin.is_finite().then_some(LocalPlane { x, y })
}
/// Area-weighted cylinder fit and radial vertex residuals.
#[derive(Clone, Debug)]
/// Axis, bounded extent and measured radial residuals of a cylinder.
pub struct CylinderFit {
    /// Center of the lower bounded cylinder cross section.
    pub base: [f64; 3],
    /// Unit cylinder direction from lower to upper extent.
    pub axis: [f64; 3],
    /// Cylinder radius in model units.
    pub radius: f64,
    /// Bounded axial extent in model units.
    pub height: f64,
    /// Measured root-mean-square source-vertex residual in model units.
    pub rms: f64,
    /// Maximum measured source-vertex residual in model units.
    pub maximum: f64,
}
/// Fit a cylindrical side patch; reject flat or unstable normal spreads.
pub fn fit_cylinder(
    positions: &[f64],
    indices: &[u32],
    patch: &[u32],
) -> GeometryResult<CylinderFit> {
    patch_valid(positions, indices, patch)?;
    let face = |i: u32| checked_triangle(positions, indices, i as usize);
    // Facet normals on a cylinder lie in a plane perpendicular to its axis.
    let mut moments = [[0.; 3]; 3];
    let mut weight = 0.;
    let reference = face(*patch.first().ok_or("empty patch")?)?[0];
    let mut center = Vec3::ZERO;
    for &i in patch {
        let [a, b, c] = face(i)?;
        let cross = (b - a).cross(c - a);
        let area = cross.len();
        if area <= 0. {
            continue;
        }
        center += ((a - reference) + (b - reference) + (c - reference)) * (area / 3.);
        weight += area;
        let n = [cross.x, cross.y, cross.z];
        for (row, &j) in moments.iter_mut().zip(&n) {
            for (cell, &k) in row.iter_mut().zip(&n) {
                *cell += j * k / area;
            }
        }
    }
    let (values, axes) = principal_axes(moments)?;
    if weight <= 0. || values[1] < weight * 0.002 || values[0] > values[1] * 0.12 {
        return Err(
            "Pick a curved cylindrical side patch with a wider spread of normals. Adjust the region angle to exclude caps or adjacent faces.",
        );
    }
    center = reference + center * (1. / weight);
    let [x, y, z] = axes[0];
    let axis = Vec3::new(x, y, z);
    let plane = plane_axes(center, axis).ok_or("invalid cylinder axis")?;
    let mut xx = 0.;
    let mut yy = 0.;
    let mut xy = 0.;
    let mut xr = 0.;
    let mut yr = 0.;
    let mut r2 = 0.;
    // The area-weighted vertex centroid above centers the 2D circle normal equations.
    for &i in patch {
        let f = face(i)?;
        let w = (f[1] - f[0]).cross(f[2] - f[0]).len() / (3. * weight);
        for point in f {
            let p = point - center;
            let u = p.dot(plane.x);
            let v = p.dot(plane.y);
            let r = u * u + v * v;
            xx += w * u * u;
            yy += w * v * v;
            xy += w * u * v;
            xr += w * u * r;
            yr += w * v * r;
            r2 += w * r;
        }
    }
    let det = xx * yy - xy * xy;
    if det.partial_cmp(&(f64::EPSILON * crate::math::det::powi(xx + yy, 2)))
        != Some(std::cmp::Ordering::Greater)
    {
        return Err("circular cross-section could not be resolved");
    }
    let cx = (yy * xr - xy * yr) / (2. * det);
    let cy = (xx * yr - xy * xr) / (2. * det);
    let radius = (r2 + cx * cx + cy * cy).sqrt();
    let origin = center + plane.x * cx + plane.y * cy;
    let mut low = f64::INFINITY;
    let mut high = f64::NEG_INFINITY;
    let mut variance = 0.;
    let mut maximum = 0.0_f64;
    for &i in patch {
        let f = face(i)?;
        let w = (f[1] - f[0]).cross(f[2] - f[0]).len() / (3. * weight);
        for point in f {
            let p = point - origin;
            let h = p.dot(axis);
            let deviation = (p - axis * h).len() - radius;
            low = low.min(h);
            high = high.max(h);
            maximum = maximum.max(deviation.abs());
            variance += w * deviation * deviation;
        }
    }
    let rms = variance.sqrt();
    let height = high - low;
    if !(radius.is_finite() && height > 1e-9 && radius > 1e-9 && rms <= radius * 0.1) {
        return Err("selected patch does not define a stable cylinder");
    }
    Ok(CylinderFit {
        base: a(origin + axis * low),
        axis: a(axis),
        radius,
        height,
        rms,
        maximum,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-8, "{a} != {b}");
    }
    #[test]
    fn translated_plane_keeps_exact_area_centroid_and_residual() {
        let p = [2., 3., 7., 4., 3., 7., 4., 8., 7., 2., 8., 7.];
        let f = fit_plane(&p, &[0, 1, 2, 0, 2, 3], &[0, 1]).unwrap();
        for (x, y) in f.origin.into_iter().zip([3., 5.5, 7.]) {
            close(x, y);
        }
        close(f.normal[2], 1.);
        close(f.rms, 0.);
        close(f.maximum, 0.);
        assert!(fit_plane(&p, &[0, 1, 99], &[0]).is_err());
    }
    #[test]
    fn translated_fillet_matches_hand_geometry_and_refuses_skew() {
        let f = fillet(
            [[10., 20., 30.], [20., 20., 30.]],
            [[10., 20., 30.], [10., 30., 30.]],
            2.,
        )
        .unwrap();
        assert_eq!(f.cut, [0, 0]);
        for (actual, expected) in f.arc.into_iter().zip([
            [12., 20., 30.],
            [12. - 2.0_f64.sqrt(), 22. - 2.0_f64.sqrt(), 30.],
            [10., 22., 30.],
        ]) {
            for (x, y) in actual.into_iter().zip(expected) {
                close(x, y);
            }
        }
        assert!(fillet(
            [[10., 20., 30.], [20., 20., 30.]],
            [[10., 20., 31.], [10., 30., 31.]],
            2.
        )
        .is_err());
    }
    #[test]
    fn cylindrical_patch_retains_radius_height_and_radial_metrics() {
        let n = 16usize;
        let mut p = Vec::new();
        for z in [0., 10.] {
            for i in 0..n {
                let t = std::f64::consts::TAU * i as f64 / n as f64;
                p.extend([
                    5. * crate::math::det::cos(t),
                    5. * crate::math::det::sin(t),
                    z,
                ]);
            }
        }
        let mut f = Vec::new();
        for i in 0..n {
            let j = (i + 1) % n;
            f.extend([
                i as u32,
                j as u32,
                (n + j) as u32,
                i as u32,
                (n + j) as u32,
                (n + i) as u32,
            ]);
        }
        let fit = fit_cylinder(&p, &f, &(0..(2 * n) as u32).collect::<Vec<_>>()).unwrap();
        close(fit.radius, 5.);
        close(fit.height, 10.);
        close(fit.rms, 0.);
        close(fit.maximum, 0.);
    }
}

fn linear_determinant(m: &Mat) -> f64 {
    v([m[0][0], m[0][1], m[0][2]])
        .dot(v([m[1][0], m[1][1], m[1][2]]).cross(v([m[2][0], m[2][1], m[2][2]])))
}
fn mat_mul(a: &Mat, b: &Mat) -> Mat {
    let mut r = [[0.; 4]; 4];
    for (col, bcol) in r.iter_mut().zip(b) {
        for ((((cell, &a0), &a1), &a2), &a3) in
            col.iter_mut().zip(&a[0]).zip(&a[1]).zip(&a[2]).zip(&a[3])
        {
            *cell = 0. + a0 * bcol[0] + a1 * bcol[1] + a2 * bcol[2] + a3 * bcol[3];
        }
    }
    r
}

fn apply_point(m: &Mat, p: Vec3) -> Vec3 {
    Vec3::new(
        m[0][0] * p.x + m[1][0] * p.y + m[2][0] * p.z + m[3][0],
        m[0][1] * p.x + m[1][1] * p.y + m[2][1] * p.z + m[3][1],
        m[0][2] * p.x + m[1][2] * p.y + m[2][2] * p.z + m[3][2],
    )
}
fn apply_vector(m: &Mat, v: Vec3) -> Vec3 {
    Vec3::new(
        m[0][0] * v.x + m[1][0] * v.y + m[2][0] * v.z,
        m[0][1] * v.x + m[1][1] * v.y + m[2][1] * v.z,
        m[0][2] * v.x + m[1][2] * v.y + m[2][2] * v.z,
    )
}
fn mat_inverse(m: &Mat) -> Option<Mat> {
    let det = linear_determinant(m);
    if det.abs() < 1e-14 || !det.is_finite() {
        return None;
    }
    let mut out = [
        [
            (m[1][1] * m[2][2] - m[2][1] * m[1][2]) / det,
            -(m[0][1] * m[2][2] - m[2][1] * m[0][2]) / det,
            (m[0][1] * m[1][2] - m[1][1] * m[0][2]) / det,
            0.,
        ],
        [
            -(m[1][0] * m[2][2] - m[2][0] * m[1][2]) / det,
            (m[0][0] * m[2][2] - m[2][0] * m[0][2]) / det,
            -(m[0][0] * m[1][2] - m[1][0] * m[0][2]) / det,
            0.,
        ],
        [
            (m[1][0] * m[2][1] - m[2][0] * m[1][1]) / det,
            -(m[0][0] * m[2][1] - m[2][0] * m[0][1]) / det,
            (m[0][0] * m[1][1] - m[1][0] * m[0][1]) / det,
            0.,
        ],
        [0., 0., 0., 1.],
    ];
    let t = Vec3::new(m[3][0], m[3][1], m[3][2]);
    let it = apply_vector(&out, t);
    out[3] = [-it.x, -it.y, -it.z, 1.];
    Some(out)
}

fn rigid(translate: Vec3, origin: Vec3, axis: Vec3, angle: f64) -> Mat {
    let k = axis.normalized().unwrap_or(Vec3::Z);
    let (s, c) = crate::math::det::sin_cos(angle);
    let t = 1.0 - c;
    let r = [
        [
            t * k.x * k.x + c,
            t * k.x * k.y + s * k.z,
            t * k.x * k.z - s * k.y,
        ],
        [
            t * k.x * k.y - s * k.z,
            t * k.y * k.y + c,
            t * k.y * k.z + s * k.x,
        ],
        [
            t * k.x * k.z + s * k.y,
            t * k.y * k.z - s * k.x,
            t * k.z * k.z + c,
        ],
    ];
    let mut m = IDENTITY;
    for (mc, rc) in m.iter_mut().zip(r) {
        for (target, source) in mc.iter_mut().zip(rc) {
            *target = source;
        }
    }
    let ro = apply_vector(&m, origin);
    let tr = origin - ro + translate;
    m[3] = [tr.x, tr.y, tr.z, 1.0];
    m
}
fn rotation_deviation(m: &Mat) -> f64 {
    if !m.iter().flatten().all(|v| v.is_finite()) {
        return f64::INFINITY;
    }
    let axes = [
        Vec3::new(m[0][0], m[0][1], m[0][2]),
        Vec3::new(m[1][0], m[1][1], m[1][2]),
        Vec3::new(m[2][0], m[2][1], m[2][2]),
    ];
    let lengths = axes.map(|v| v.dot(v).sqrt());
    if lengths.iter().any(|l| !l.is_finite() || *l <= 0.) {
        return f64::INFINITY;
    }
    let mut worst = lengths.iter().map(|l| (l - 1.).abs()).fold(0., f64::max);
    for (a, b, la, lb) in [
        (axes[0], axes[1], lengths[0], lengths[1]),
        (axes[0], axes[2], lengths[0], lengths[2]),
        (axes[1], axes[2], lengths[1], lengths[2]),
    ] {
        worst = worst.max((a.dot(b) / (la * lb)).abs());
    }
    worst
}
fn is_placement(m: &Mat) -> bool {
    let [x, y, z] = [
        Vec3::new(m[0][0], m[0][1], m[0][2]),
        Vec3::new(m[1][0], m[1][1], m[1][2]),
        Vec3::new(m[2][0], m[2][1], m[2][2]),
    ];
    m.iter().flatten().all(|v| v.is_finite())
        && m[3][..3].iter().all(|v| v.abs() <= 1e9)
        && rotation_deviation(m) < 1e-5
        && x.cross(y).dot(z) > 0.
        && [m[0][3], m[1][3], m[2][3]].iter().all(|v| v.abs() < 1e-9)
        && (m[3][3] - 1.).abs() < 1e-9
}
fn coord(p: Vec3, k: usize) -> f64 {
    match k {
        0 => p.x,
        1 => p.y,
        _ => p.z,
    }
}

fn build(points: &mut [Vec3], depth: usize) {
    if points.len() < 2 {
        return;
    }
    let (left, _, right) = points.select_nth_unstable_by(points.len() / 2, |a, b| {
        coord(*a, depth % 3).total_cmp(&coord(*b, depth % 3))
    });
    build(left, depth + 1);
    build(right, depth + 1);
}
fn nearest(points: &[Vec3], p: Vec3, depth: usize, best: &mut (f64, Vec3)) {
    if points.is_empty() {
        return;
    }
    let (left, rest) = points.split_at(points.len() / 2);
    let Some((node, right)) = rest.split_first() else {
        return;
    };
    let distance = (*node - p).len2();
    if distance < best.0 {
        *best = (distance, *node);
    }
    let off = coord(p, depth % 3) - coord(*node, depth % 3);
    let (near, far) = if off <= 0. {
        (left, right)
    } else {
        (right, left)
    };
    nearest(near, p, depth + 1, best);
    if off * off < best.0 {
        nearest(far, p, depth + 1, best);
    }
}
type Match = (f64, Vec3, Vec3);
fn matches(points: &[Vec3], target: &[Vec3], m: &Mat) -> (Vec<Match>, f64) {
    let mut pairs: Vec<_> = points
        .iter()
        .map(|&p| {
            let p = apply_point(m, p);
            let mut hit = (f64::INFINITY, Vec3::ZERO);
            nearest(target, p, 0, &mut hit);
            (hit.0, p, hit.1)
        })
        .collect();
    // Trim the largest residuals on scans with enough samples for partial overlap.
    if pairs.len() >= 30 {
        let keep = pairs.len() * 9 / 10;
        pairs.select_nth_unstable_by(keep, |a, b| a.0.total_cmp(&b.0));
        pairs.truncate(keep);
    }
    let rms = (pairs.iter().map(|r| r.0).sum::<f64>() / pairs.len() as f64).sqrt();
    (pairs, rms)
}
fn step(pairs: &[Match]) -> GeometryResult<Mat> {
    let (sum_p, sum_q) = pairs
        .iter()
        .fold((Vec3::ZERO, Vec3::ZERO), |(p, q), &(_, a, b)| {
            (p + a, q + b)
        });
    let p0 = sum_p / pairs.len() as f64;
    let q0 = sum_q / pairs.len() as f64;
    let mut system = [[0.; 4]; 3];
    for &(_, p, q) in pairs {
        let a = p - p0;
        let b = q - q0;
        let rhs = a.cross(b);
        for (i, row) in system.iter_mut().enumerate() {
            for (j, v) in row[..3].iter_mut().enumerate() {
                *v += (if i == j { a.len2() } else { 0. }) - coord(a, i) * coord(a, j);
            }
            row[3] += coord(rhs, i);
        }
    }
    let scale = system[0][0] + system[1][1] + system[2][2];
    for i in 0..3 {
        let pivot = system
            .iter()
            .enumerate()
            .skip(i)
            .filter_map(|(k, row)| row.get(i).map(|v| (k, v.abs())))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|v| v.0)
            .ok_or("invalid rigid solve pivot")?;
        let old = *system.get(i).ok_or("invalid rigid solve row")?;
        let replacement = *system.get(pivot).ok_or("invalid rigid solve pivot")?;
        *system.get_mut(i).ok_or("invalid rigid solve row")? = replacement;
        *system.get_mut(pivot).ok_or("invalid rigid solve pivot")? = old;
        let row = system.get_mut(i).ok_or("invalid rigid solve row")?;
        let div = *row.get(i).ok_or("invalid rigid solve diagonal")?;
        if !div.is_finite() || div.abs() <= scale * 1e-12 {
            return Err("scan correspondences are collinear or degenerate");
        }
        for v in row.iter_mut().skip(i) {
            *v /= div;
        }
        let unit = *row;
        for (k, row) in system.iter_mut().enumerate() {
            if k != i {
                let coeff = *row.get(i).ok_or("invalid rigid solve column")?;
                for (cell, &u) in row.iter_mut().zip(&unit).skip(i) {
                    *cell -= coeff * u;
                }
            }
        }
    }
    let spin = Vec3::new(system[0][3], system[1][3], system[2][3]);
    Ok(rigid(q0 - p0, p0, spin, spin.len().min(0.35)))
}
/// Deterministic transformed source-corner samples, sorted and deduplicated.
/// Deterministically sample distinct referenced vertices in world coordinates.
pub fn sample_vertices(
    positions: &[f64],
    indices: &[u32],
    frame: &Mat,
    limit: usize,
) -> GeometryResult<Vec<[f64; 3]>> {
    if positions.len() % 3 != 0 || indices.iter().any(|&i| i as usize >= positions.len() / 3) {
        return Err("invalid mesh vertex");
    }

    let corners = indices;
    let vertices = records::<_, 3>(positions)?;
    let count = limit.min(corners.len());
    let mut out = reserved(count)?;
    for i in 0..count {
        let id = *corners
            .get(sample_slot(i, corners.len(), count)?)
            .ok_or("invalid sample index")?;
        let &[x, y, z] = vertices.get(id as usize).ok_or("invalid mesh vertex")?;
        let p = apply_point(frame, Vec3::new(x, y, z));
        if !p.is_finite() {
            return Err("nonfinite scan point");
        }
        out.push(p);
    }
    out.sort_unstable_by(|a, b| {
        a.x.total_cmp(&b.x)
            .then(a.y.total_cmp(&b.y))
            .then(a.z.total_cmp(&b.z))
    });
    out.dedup();
    if out.len() < 3 {
        return Err("both scans need at least three distinct points");
    }
    Ok(out.into_iter().map(a).collect())
}
/// Measured rigid alignment, with transformed-sample residuals.
#[derive(Clone, Debug)]
/// Rigid alignment and sampled correspondence metrics.
pub struct AlignmentFit {
    /// Column-major world-space rigid transform.
    pub transform: Mat,
    /// Sampled RMS before alignment.
    pub before: f64,
    /// Sampled RMS after alignment.
    pub after: f64,
    /// Number of retained trimmed point pairs.
    pub correspondences: usize,
    /// Accepted refinement iterations.
    pub iterations: u32,
}
/// Refine overlapping scans with deterministic trimmed point-to-point ICP.
/// Trimmed nearest-neighbor rigid alignment, retaining the initial and final sampled RMS.
pub fn fine_align(
    points: &[[f64; 3]],
    target: &[[f64; 3]],
    limit: u32,
) -> GeometryResult<AlignmentFit> {
    if points.len() < 3
        || target.len() < 3
        || !(1..=100).contains(&limit)
        || !points.iter().chain(target).flatten().all(|x| x.is_finite())
    {
        return Err("invalid finite alignment samples");
    }
    let points: Vec<_> = points.iter().copied().map(v).collect();
    let mut target: Vec<_> = target.iter().copied().map(v).collect();
    let start = *target.first().ok_or("fixed scan has no sample points")?;
    let lo = target.iter().copied().fold(start, Vec3::min);
    let hi = target.iter().copied().fold(start, Vec3::max);
    let scale = (hi - lo).len();
    let axis = target
        .iter()
        .map(|&p| p - start)
        .max_by(|a, b| a.len2().total_cmp(&b.len2()))
        .unwrap_or(Vec3::ZERO);
    if !scale.is_finite()
        || !target
            .iter()
            .any(|&p| axis.cross(p - start).len() > scale * scale * 1e-12)
    {
        return Err("fixed scan points must span at least two directions");
    }
    build(&mut target, 0);
    let mut transform = IDENTITY;
    let (mut pairs, initial) = matches(&points, &target, &transform);
    if initial > scale * 0.25 {
        return Err("bring the overlapping scans roughly into alignment first");
    }
    let mut rms = initial;
    let mut steps = 0;
    for _ in 0..limit {
        let trial = mat_mul(&step(&pairs)?, &transform);
        let (next, error) = matches(&points, &target, &trial);
        if !error.is_finite() || error > rms {
            break;
        }
        let gain = rms - error;
        (transform, pairs, rms) = (trial, next, error);
        steps += 1;
        if gain <= scale * 1e-9 {
            break;
        }
    }
    if !is_placement(&transform) {
        return Err("invalid fitted rigid transform");
    }
    if rms >= initial && initial > scale * 1e-9 {
        return Err("alignment did not improve; bring the scans closer first");
    }
    Ok(AlignmentFit {
        transform,
        before: initial,
        after: rms,
        correspondences: pairs.len(),
        iterations: steps,
    })
}
fn frame(points: &[Vec3]) -> GeometryResult<(Vec3, [Vec3; 3])> {
    let center = points.iter().copied().fold(Vec3::ZERO, |a, b| a + b) / points.len() as f64;
    let mut covariance = [[0.; 3]; 3];
    for &point in points {
        let v = point - center;
        for (i, row) in covariance.iter_mut().enumerate() {
            for (j, entry) in row.iter_mut().enumerate() {
                *entry += coord(v, i) * coord(v, j);
            }
        }
    }
    let (values, basis) = principal_axes(covariance)?;
    if values[1] <= values[2] * 1e-12 || values[2] <= 0. {
        return Err("each scan must span at least two directions");
    }
    let [a, b, _] = basis.map(|v| Vec3::new(v[0], v[1], v[2]));
    Ok((center, [a, b, a.cross(b)]))
}
/// Explore all proper principal-axis frames, then refine the best measured registration.
/// Search 24 principal-axis frames before trimmed rigid refinement.
pub fn coarse_align(points: &[[f64; 3]], target: &[[f64; 3]]) -> GeometryResult<AlignmentFit> {
    if points.len() < 3
        || target.len() < 3
        || !points.iter().chain(target).flatten().all(|x| x.is_finite())
    {
        return Err("invalid finite alignment samples");
    }
    let points: Vec<_> = points.iter().copied().map(v).collect();
    let mut target: Vec<_> = target.iter().copied().map(v).collect();
    let (center, basis) = frame(&points)?;
    let (goal, axes) = frame(&target)?;
    build(&mut target, 0);
    let initial = matches(&points, &target, &IDENTITY).1;
    let mut best = IDENTITY;
    let mut rms = initial;
    // A principal axis has no sign and nearly equal axes may trade places.
    // Try all 24 right-handed frames against the actual sampled surfaces.
    for (first, second) in [
        (axes[0], axes[1]),
        (axes[1], axes[0]),
        (axes[0], axes[2]),
        (axes[2], axes[0]),
        (axes[1], axes[2]),
        (axes[2], axes[1]),
    ] {
        for u in [-1., 1.] {
            for v in [-1., 1.] {
                let a = first * u;
                let b = second * v;
                let dest = [a, b, a.cross(b)];
                let mut transform = IDENTITY;
                for (row, r) in transform[..3].iter_mut().enumerate() {
                    for (col, entry) in r[..3].iter_mut().enumerate() {
                        *entry = dest
                            .iter()
                            .zip(&basis)
                            .map(|(&d, &b)| coord(d, col) * coord(b, row))
                            .sum();
                    }
                }
                let shift = goal - apply_vector(&transform, center);
                for (target, source) in transform[3].iter_mut().zip([shift.x, shift.y, shift.z]) {
                    *target = source;
                }
                let score = matches(&points, &target, &transform).1;
                if score < rms {
                    best = transform;
                    rms = score;
                }
            }
        }
    }
    let (mut pairs, _) = matches(&points, &target, &best);
    let mut steps = 0;
    for _ in 0..12 {
        let Ok(delta) = step(&pairs) else { break };
        let trial = mat_mul(&delta, &best);
        let (next, error) = matches(&points, &target, &trial);
        if !error.is_finite() || error >= rms {
            break;
        }
        let gain = rms - error;
        (best, pairs, rms) = (trial, next, error);
        steps += 1;
        if gain < 1e-8 {
            break;
        }
    }
    Ok(AlignmentFit {
        transform: best,
        before: initial,
        after: rms,
        correspondences: pairs.len(),
        iterations: steps,
    })
}
fn triple(raw: [[f64; 3]; 3]) -> GeometryResult<[Vec3; 3]> {
    if !raw
        .iter()
        .flatten()
        .all(|v| v.is_finite() && v.abs() <= 1e9)
    {
        return Err("landmarks must be finite world positions within the model bounds");
    }
    Ok(raw.map(|[x, y, z]| Vec3::new(x, y, z)))
}
fn basis([o, a, b]: [Vec3; 3]) -> GeometryResult<Mat> {
    let length = (a - o).len().max((b - o).len()).max((b - a).len());
    let cross = (a - o).cross(b - o);
    if length <= 1e-9 || cross.len() <= 1e-8 * length * length {
        return Err("pick three distinct, noncollinear landmarks");
    }
    let x = (a - o) / (a - o).len();
    let z = cross / cross.len();
    let y = z.cross(x);
    Ok([
        [x.x, x.y, x.z, 0.],
        [y.x, y.y, y.z, 0.],
        [z.x, z.y, z.z, 0.],
        [o.x, o.y, o.z, 1.],
    ])
}
fn error(points: [Vec3; 3], targets: [Vec3; 3], m: &Mat) -> f64 {
    (points
        .into_iter()
        .zip(targets)
        .map(|(a, b)| (apply_point(m, a) - b).len2())
        .sum::<f64>()
        / 3.)
        .sqrt()
}
fn fit(points: [Vec3; 3], targets: [Vec3; 3]) -> GeometryResult<Mat> {
    let mut a = basis(points)?;
    let mut b = basis(targets)?;
    for (frame, cloud) in [(&mut a, points), (&mut b, targets)] {
        let center = (cloud[0] + cloud[1] + cloud[2]) / 3.;
        frame[3] = [center.x, center.y, center.z, 1.];
    }
    let inv_a = mat_inverse(&a).ok_or("invalid moving coordinate frame")?;
    let inv_b = mat_inverse(&b).ok_or("invalid reference coordinate frame")?;
    let (mut dot, mut cross) = (0., 0.);
    for (a, b) in points.into_iter().zip(targets) {
        let p = apply_point(&inv_a, a);
        let q = apply_point(&inv_b, b);
        dot += p.x * q.x + p.y * q.y;
        cross += p.x * q.y - p.y * q.x;
    }
    let spin = rigid(
        Vec3::ZERO,
        Vec3::ZERO,
        Vec3::Z,
        crate::math::det::atan2(cross, dot),
    );
    Ok(mat_mul(&b, &mat_mul(&spin, &inv_a)))
}
/// Validate and construct a datum from three world landmarks.
pub fn landmark_frame(points: [[f64; 3]; 3]) -> GeometryResult<Mat> {
    basis(triple(points)?)
}
/// Fit three noncollinear pairs with in-plane orthogonal Procrustes.
pub fn landmark_fit(points: [[f64; 3]; 3], targets: [[f64; 3]; 3]) -> GeometryResult<Mat> {
    fit(triple(points)?, triple(targets)?)
}
/// RMS at the three chosen landmarks only.
pub fn landmark_error(
    points: [[f64; 3]; 3],
    targets: [[f64; 3]; 3],
    m: &Mat,
) -> GeometryResult<f64> {
    Ok(error(triple(points)?, triple(targets)?, m))
}
/// Place an oriented datum at world origin/X/XY and retain measured before/after residuals.
pub fn datum_align(points: [[f64; 3]; 3]) -> GeometryResult<AlignmentFit> {
    let points = triple(points)?;
    let frame = basis(points)?;
    let transform = mat_inverse(&frame).ok_or("invalid datum frame")?;
    let x = points[1] - points[0];
    let other = points[2] - points[0];
    let along = x / x.len();
    let targets = [
        Vec3::ZERO,
        Vec3::new(x.len(), 0., 0.),
        Vec3::new(other.dot(along), other.cross(along).len(), 0.),
    ];
    Ok(AlignmentFit {
        transform,
        before: error(points, targets, &IDENTITY),
        after: error(points, targets, &transform),
        correspondences: 3,
        iterations: 0,
    })
}
/// Transform scan buffers; callers publish their working copy only after success.
pub fn transform_buffers(
    positions: &mut [f64],
    normals: &mut [f64],
    m: &Mat,
) -> GeometryResult<()> {
    if positions.len() % 3 != 0 || normals.len() % 3 != 0 {
        return Err("invalid scan coordinates");
    }
    for xyz in records_mut::<_, 3>(positions)? {
        let p = apply_point(m, v(*xyz));
        if !p.is_finite() {
            return Err("alignment produced a nonfinite vertex");
        }
        *xyz = a(p);
    }
    for xyz in records_mut::<_, 3>(normals)? {
        *xyz = a(apply_vector(m, v(*xyz)));
    }
    Ok(())
}

/// Oriented plane data in world coordinates.
#[derive(Clone, Debug)]
/// Oriented plane basis and the signed cutting normal.
pub struct CuttingPlane {
    /// Origin in the input coordinate frame.
    pub origin: [f64; 3],
    /// Unit in-plane X direction.
    pub x: [f64; 3],
    /// Unit in-plane Y direction.
    pub y: [f64; 3],
    /// Unit normal defining the positive side.
    pub normal: [f64; 3],
}
/// Principal 0=YZ, 1=XZ, 2=XY or an explicit normal, retaining signed half-space conventions.
pub fn cutting_plane(
    principal: usize,
    direction: Option<[f64; 3]>,
    offset: f64,
) -> GeometryResult<CuttingPlane> {
    if !offset.is_finite() {
        return Err("enter a finite plane offset");
    }
    let (n, x, y) = if let Some(raw) = direction {
        let n = v(raw)
            .normalized()
            .filter(|p| p.is_finite() && p.len2() > 0.99)
            .ok_or("enter a finite nonzero plane normal")?;
        let tangent = if n.x.abs() < 0.8 { Vec3::X } else { Vec3::Y };
        let x = (tangent - n * n.dot(tangent))
            .normalized()
            .ok_or("invalid plane basis")?;
        (n, x, n.cross(x))
    } else {
        match principal {
            2 => (Vec3::Z, Vec3::X, Vec3::Y),
            1 => (Vec3::Y, Vec3::X, Vec3::Z),
            0 => (Vec3::X, Vec3::Y, Vec3::Z),
            _ => return Err("invalid principal plane"),
        }
    };
    Ok(CuttingPlane {
        origin: a(n * offset),
        x: a(x),
        y: a(y),
        normal: a(n),
    })
}
/// Actual residual of a placed oriented plane against a signed target normal through origin.
pub fn plane_alignment_residual(
    origin: [f64; 3],
    x: [f64; 3],
    y: [f64; 3],
    axis: [f64; 3],
) -> (f64, f64) {
    let n = v(x).cross(v(y));
    let axis = v(axis);
    (
        crate::math::det::atan2(n.cross(axis).len(), n.dot(axis)).to_degrees(),
        v(origin).dot(axis).abs(),
    )
}
#[cfg(test)]
mod alignment_tests {
    use super::*;
    #[test]
    fn fine_coarse_and_landmarks_recover_actual_rigid_geometry() {
        let fixed = [
            Vec3::ZERO,
            Vec3::new(4., 0., 0.),
            Vec3::new(0., 5., 0.),
            Vec3::new(1., 2., 7.),
        ];
        let shift = rigid(
            Vec3::new(0.14, -0.2, 0.07),
            Vec3::ZERO,
            Vec3::new(1., 2., 3.),
            0.065,
        );
        let moving = fixed.map(|p| a(apply_point(&shift, p)));
        let fixed = fixed.map(a);
        for fit in [
            fine_align(&moving, &fixed, 30).unwrap(),
            coarse_align(&moving, &fixed).unwrap(),
        ] {
            assert!(fit.after < 1e-8, "{}", fit.after);
            assert!(is_placement(&fit.transform));
        }
        let points = [fixed[0], fixed[1], fixed[2]];
        let targets = points.map(|p| a(apply_point(&shift, v(p))));
        let transform = landmark_fit(points, targets).unwrap();
        assert!(landmark_error(points, targets, &transform).unwrap() < 1e-11);
        assert!(landmark_frame([[0., 0., 0.], [1., 0., 0.], [2., 0., 0.]]).is_err());
        let datum = datum_align(targets).unwrap();
        assert!(datum.after < 1e-11);
    }
}

/// Rasterized lasso polygon for constant-cost centroid containment.
pub struct Screen {
    origin: [f64; 2],
    step: f64,
    width: usize,
    height: usize,
    rows: Vec<Vec<f64>>,
}
impl Screen {
    /// Rasterize a finite polygon into scanline spans with bounded screen cells.
    pub fn new(poly: &[[f64; 2]]) -> GeometryResult<Self> {
        if !(3..=16384).contains(&poly.len()) || poly.iter().flatten().any(|p| !p.is_finite()) {
            return Err("draw a finite closed lasso");
        }
        let mut lo = *poly.first().ok_or("draw a finite closed lasso")?;
        let mut hi = lo;
        for p in poly {
            for ((low, high), point) in lo.iter_mut().zip(&mut hi).zip(p) {
                *low = low.min(*point);
                *high = high.max(*point);
            }
        }
        let extent = (hi[0] - lo[0]).max(hi[1] - lo[1]);
        if !extent.is_finite() || (hi[0] - lo[0]).min(hi[1] - lo[1]) < 1. {
            return Err("draw a larger lasso");
        }
        let step = (extent / 2048.).max(0.5);
        let width = ((hi[0] - lo[0]) / step).ceil() as usize + 1;
        let height = ((hi[1] - lo[1]) / step).ceil() as usize + 1;
        let mut rows = vec![Vec::<f64>::new(); height];
        for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
            let (a, b) = if a[1] <= b[1] { (a, b) } else { (b, a) };
            let start = ((a[1] - lo[1]) / step - 0.5).ceil().max(0.) as usize;
            let end = (((b[1] - lo[1]) / step - 0.5).ceil().max(0.) as usize).min(height);
            for (dy, row) in rows
                .get_mut(start.min(height)..end)
                .ok_or("invalid lasso scanline extent")?
                .iter_mut()
                .enumerate()
            {
                let y = lo[1] + (start as f64 + dy as f64 + 0.5) * step;
                row.push(a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]));
            }
        }
        for row in &mut rows {
            row.sort_unstable_by(f64::total_cmp);
        }
        Ok(Self {
            origin: lo,
            step,
            width,
            height,
            rows,
        })
    }
    fn xy(&self, p: [f64; 3]) -> [f64; 2] {
        [
            (p[0] - self.origin[0]) / self.step,
            (p[1] - self.origin[1]) / self.step,
        ]
    }
    /// Return the raster cell for an in-polygon projected point.
    pub fn cell(&self, p: [f64; 3]) -> Option<usize> {
        let [x, y] = self.xy(p);
        if !x.is_finite()
            || !y.is_finite()
            || x < 0.
            || y < 0.
            || x >= self.width as f64
            || y >= self.height as f64
        {
            return None;
        }
        let iy = y as usize;
        (self.rows.get(iy)?.partition_point(|&v| v <= p[0]) % 2 == 1)
            .then_some(iy * self.width + x as usize)
    }
}

#[derive(Clone, Copy)]
/// Projected source facet candidate for depth occlusion.
pub struct Candidate {
    /// Original source facet index.
    pub facet: u32,
    /// Projected centroid with affine screen depth.
    pub center: [f64; 3],
    /// Whether a nearer visible facet occludes the candidate.
    pub hidden: bool,
}

fn cross(a: [f64; 3], b: [f64; 3], p: [f64; 3]) -> f64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

/// Index sample points by screen x, then by y within narrow x stripes. A triangle considers
/// only centers actually inside its projected bounding box: on a zoomed-out scan many
/// independent facets can fit inside one pixel. A nearer sample elsewhere in that pixel
/// is not an occluder. Use f64 throughout, including the perspective reciprocal-depth plane.
fn excluded_facet(ranges: &[[u32; 2]], facet: usize) -> bool {
    let at = ranges.partition_point(|range| (range[1] as usize) < facet);
    ranges
        .get(at)
        .is_some_and(|range| range[0] as usize <= facet)
}

/// Mark facet-centroid candidates hidden by nearer projected triangle interiors.
///
/// # Errors
/// Refuses invalid projected vertex references or inconsistent internal span extents.
pub fn remove_occluded(
    candidates: &mut [Candidate],
    projected: &[[f64; 3]],
    faces: &[[u32; 3]],
    excluded: &[[u32; 2]],
) -> GeometryResult<()> {
    const STRIPE: usize = 128;
    if candidates.is_empty() {
        return Ok(());
    }
    candidates.sort_unstable_by(|a, b| a.center[0].total_cmp(&b.center[0]));
    let mut xbounds = reserved(candidates.len().div_ceil(STRIPE))?;
    for stripe in candidates.chunks_mut(STRIPE) {
        let first = stripe.first().ok_or("empty occlusion stripe")?;
        let last = stripe.last().ok_or("empty occlusion stripe")?;
        xbounds.push((first.center[0], last.center[0]));
        stripe.sort_unstable_by(|a, b| a.center[1].total_cmp(&b.center[1]));
    }
    for (id, face) in faces.iter().enumerate() {
        if excluded_facet(excluded, id) {
            continue;
        }
        let [a, b, c] = referenced_points(projected, *face)?;
        if !a[0].is_finite() || !b[0].is_finite() || !c[0].is_finite() {
            continue;
        }
        let area = cross(a, b, c);
        if area.abs() < 1e-13 {
            continue;
        }
        let (xmin, xmax) = (a[0].min(b[0]).min(c[0]), a[0].max(b[0]).max(c[0]));
        let (ymin, ymax) = (a[1].min(b[1]).min(c[1]), a[1].max(b[1]).max(c[1]));
        let first = xbounds.partition_point(|&(_, hi)| hi < xmin);
        let last = xbounds.partition_point(|&(lo, _)| lo <= xmax);
        if first == last {
            continue;
        }
        let end = (last * STRIPE).min(candidates.len());
        for stripe in candidates
            .get_mut(first * STRIPE..end)
            .ok_or("invalid occlusion stripe extent")?
            .chunks_mut(STRIPE)
        {
            let lo = stripe.partition_point(|s| s.center[1] < ymin);
            let hi = stripe.partition_point(|s| s.center[1] <= ymax);
            for sample in stripe
                .get_mut(lo..hi)
                .ok_or("invalid occlusion sample extent")?
            {
                if sample.hidden
                    || sample.facet == id as u32
                    || sample.center[0] < xmin
                    || sample.center[0] > xmax
                {
                    continue;
                }
                let u = cross(b, c, sample.center) / area;
                let v = cross(c, a, sample.center) / area;
                let w = 1. - u - v;
                if u >= 0. && v >= 0. && w >= 0. {
                    let front = u * a[2] + v * b[2] + w * c[2];
                    let tol = 64.
                        * f64::EPSILON
                        * sample.center[2]
                            .abs()
                            .max(front.abs())
                            .max(f64::MIN_POSITIVE);
                    if front + tol < sample.center[2] {
                        sample.hidden = true;
                    }
                }
            }
        }
    }
    Ok(())
}

fn append_range(ranges: &mut Vec<[u32; 2]>, id: u32) {
    if let Some(last) = ranges
        .last_mut()
        .filter(|last| last[1].checked_add(1) == Some(id))
    {
        last[1] = id;
    } else {
        ranges.push([id, id]);
    }
}
fn sample_slot(index: usize, total: usize, samples: usize) -> GeometryResult<usize> {
    let tail = total.checked_sub(1).ok_or("empty facet sample")?;
    let numerator = u64::try_from(index)
        .ok()
        .and_then(|i| u64::try_from(tail).ok().and_then(|n| i.checked_mul(n)))
        .ok_or("facet sample overflow")?;
    let denominator =
        u64::try_from(samples.saturating_sub(1).max(1)).map_err(|_| "facet sample overflow")?;
    usize::try_from(
        numerator
            .checked_div(denominator)
            .ok_or("invalid facet sample divisor")?,
    )
    .map_err(|_| "facet sample overflow")
}
fn referenced_points(points: &[[f64; 3]], face: [u32; 3]) -> GeometryResult<[[f64; 3]; 3]> {
    let [a, b, c] = face;
    Ok([
        *points.get(a as usize).ok_or("invalid mesh vertex")?,
        *points.get(b as usize).ok_or("invalid mesh vertex")?,
        *points.get(c as usize).ok_or("invalid mesh vertex")?,
    ])
}
fn rows_valid(positions: &[f64], faces: &[[u32; 3]]) -> GeometryResult<()> {
    if faces.len() > u32::MAX as usize
        || positions.len() % 3 != 0
        || faces
            .iter()
            .flatten()
            .any(|&i| i as usize >= positions.len() / 3)
    {
        return Err("invalid mesh vertex");
    }
    Ok(())
}

/// Source-index-preserving scan selection geometry, independent of document revision ownership.
/// Map selected source facet ranges to surviving full-resolution display primitive IDs.
pub fn display_facet_indices(
    positions: &[f64],
    faces: &[[u32; 3]],
    ranges: &[[u32; 2]],
) -> GeometryResult<Vec<u32>> {
    rows_valid(positions, faces)?;
    let pts = records::<_, 3>(positions)?;
    let mut last = None;
    for &[a, b] in ranges {
        if a > b || b as usize >= faces.len() || last.is_some_and(|v| a <= v) {
            return Err("invalid source facet range");
        }
        last = Some(b);
    }
    let mut ranges = ranges.iter().peekable();
    let mut out = Vec::new();
    let mut display = 0;
    for (i, face) in faces.iter().enumerate() {
        let i = i as u32;
        if ranges.peek().is_some_and(|r| r[1] < i) {
            ranges.next();
        }
        let Some(range) = ranges.peek() else { break };
        let [a, b, c] = referenced_points(pts, *face)?;
        if a == b || a == c || b == c {
            continue;
        }
        if range[0] <= i {
            out.push(display);
        }
        display += 1;
    }
    Ok(out)
}

/// Source-index-preserving scan selection geometry, independent of document revision ownership.
/// Sample selected facets into a bounded world-coordinate overlay.
pub fn preview_facets(
    positions: &[f64],
    faces: &[[u32; 3]],
    frame: &Mat,
    ranges: &[[u32; 2]],
) -> GeometryResult<Vec<[[f64; 3]; 3]>> {
    rows_valid(positions, faces)?;
    let pts = records::<_, 3>(positions)?;
    let mut count = 0usize;
    let mut last = None;
    for &[a, b] in ranges {
        if a > b || b as usize >= faces.len() || last.is_some_and(|v| a <= v) {
            return Err("invalid source facet range");
        }
        count += b as usize - a as usize + 1;
        last = Some(b);
    }
    let n = count.min(4096);
    let mut output = reserved(n)?;
    let (mut range, mut offset) = (0, 0);
    for i in 0..n {
        let index = sample_slot(i, count, n)?;
        let id = loop {
            let &[first, last] = ranges.get(range).ok_or("invalid source facet range")?;
            let width = (last - first) as usize;
            if index - offset <= width {
                break first as usize + index - offset;
            }
            offset += width + 1;
            range += 1;
        };
        let face = *faces.get(id).ok_or("invalid source facet range")?;
        output.push(
            referenced_points(pts, face)?
                .map(|[x, y, z]| a(apply_point(frame, Vec3::new(x, y, z)))),
        );
    }
    Ok(output)
}

/// Source-index-preserving scan selection geometry, independent of document revision ownership.
/// Map display primitive IDs back to compact original source facet ranges.
pub fn source_facet_ranges(
    positions: &[f64],
    faces: &[[u32; 3]],
    indices: &[u32],
) -> GeometryResult<Vec<[u32; 2]>> {
    rows_valid(positions, faces)?;
    let pts = records::<_, 3>(positions)?;
    let mut want = indices.to_vec();
    want.sort_unstable();
    want.dedup();
    let mut want = want.into_iter().peekable();
    let mut render = 0u32;
    let mut ranges = Vec::new();
    for (i, face) in faces.iter().enumerate() {
        if want.peek().is_none() {
            break;
        }
        let [a, b, c] = referenced_points(pts, *face)?;
        if a == b || b == c || a == c {
            continue;
        }
        if want.next_if_eq(&render).is_some() {
            append_range(&mut ranges, i as u32);
        }
        render += 1;
    }
    if want.peek().is_some() {
        return Err("display facet outside current mesh");
    }
    Ok(ranges)
}

/// Source-index-preserving scan selection geometry, independent of document revision ownership.
/// Select source facets by projected centroids, excluding hidden ranges before occlusion.
pub fn lasso_facets(
    positions: &[f64],
    faces: &[[u32; 3]],
    frame: &Mat,
    project: impl Fn([f64; 3]) -> Option<[f64; 3]>,
    polygon: &[[f64; 2]],
    visible_only: bool,
    excluded: &[[u32; 2]],
) -> GeometryResult<FacetSelection> {
    rows_valid(positions, faces)?;
    let mut previous = None;
    for &[first, last] in excluded {
        if first > last
            || last as usize >= faces.len()
            || previous.is_some_and(|last| first <= last)
        {
            return Err("invalid excluded facet range");
        }
        previous = Some(last);
    }
    let screen = Screen::new(polygon)?;
    let xyz = records::<_, 3>(positions)?;
    let world = |p: [f64; 3]| apply_point(frame, v(p));
    let projected: Vec<_> = xyz
        .iter()
        .map(|&p| {
            project(a(world(p)))
                .filter(|a| a.iter().all(|x| x.is_finite()))
                .unwrap_or([f64::NAN; 3])
        })
        .collect();
    let mut candidates = Vec::new();
    for (i, face) in faces.iter().enumerate() {
        if excluded_facet(excluded, i) {
            continue;
        }
        let tri = referenced_points(&projected, *face)?;
        if tri.iter().any(|q| !q[0].is_finite()) {
            continue;
        }
        let [a, b, c] = tri;
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        // A valid facet seen exactly edge-on is still part of a through selection.
        if area.abs() < 1e-13 {
            let [a, b, c] = referenced_points(xyz, *face)?.map(world);
            if visible_only || (b - a).cross(c - a).len2() == 0.0 {
                continue;
            }
        }
        let center = [
            (a[0] + b[0] + c[0]) / 3.,
            (a[1] + b[1] + c[1]) / 3.,
            (a[2] + b[2] + c[2]) / 3.,
        ];
        if screen.cell(center).is_some() {
            candidates.push(Candidate {
                facet: i as u32,
                center,
                hidden: false,
            });
        }
    }
    if visible_only {
        remove_occluded(&mut candidates, &projected, faces, excluded)?;
    }
    let mut selected: Vec<_> = candidates
        .into_iter()
        .filter(|c| !c.hidden)
        .map(|c| c.facet)
        .collect();
    if visible_only {
        selected.sort_unstable();
    }
    let mut ranges = Vec::new();
    for &id in &selected {
        append_range(&mut ranges, id);
    }
    let sample = selected.len().min(4096);
    let overlay = (0..sample)
        .map(|i| {
            let slot = sample_slot(i, selected.len(), sample)?;
            let id = *selected.get(slot).ok_or("invalid selected facet sample")?;
            let face = *faces
                .get(id as usize)
                .ok_or("invalid selected facet sample")?;
            Ok(referenced_points(xyz, face)?.map(|point| a(world(point))))
        })
        .collect::<GeometryResult<Vec<_>>>()?;
    Ok((ranges, selected.len(), overlay))
}

#[cfg(test)]
mod lasso_checked_input_tests {
    use super::*;
    #[test]
    fn checked_selection_preserves_source_rows_and_refuses_bad_references() {
        let positions = [0., 0., 0., 1., 0., 0., 0., 1., 0.];
        let faces = [[0, 0, 1], [0, 1, 2]];
        assert_eq!(
            display_facet_indices(&positions, &faces, &[[1, 1]]).unwrap(),
            vec![0]
        );
        assert_eq!(
            source_facet_ranges(&positions, &faces, &[0]).unwrap(),
            vec![[1, 1]]
        );
        assert!(display_facet_indices(&positions, &[[0, 1, 99]], &[[0, 0]]).is_err());
        assert!(preview_facets(&positions, &faces, &IDENTITY, &[[1, 0]]).is_err());
        let projected = [[0., 0., 1.], [1., 0., 1.], [0., 1., 1.]];
        let mut candidates = [Candidate {
            facet: 0,
            center: [0.25, 0.25, 1.],
            hidden: false,
        }];
        assert!(remove_occluded(&mut candidates, &projected, &[[0, 1, 99]], &[]).is_err());
    }
    #[test]
    fn raster_rejects_nonfinite_centers_and_large_sample_indices_do_not_overflow() {
        let screen = Screen::new(&[[0., 0.], [8., 0.], [8., 8.], [0., 8.]]).unwrap();
        assert!(screen.cell([f64::NAN, 1., 1.]).is_none());
        assert!(screen.cell([1., f64::INFINITY, 1.]).is_none());
        assert!(screen.cell([1., 1., 1.]).is_some());
        assert_eq!(sample_slot(4095, 3_609_748, 4096).unwrap(), 3_609_747);
    }
}

fn closest_triangle_point(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let den = d1 - d3;
        return if den > 0.0 { a + ab * (d1 / den) } else { a };
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let den = d2 - d6;
        return if den > 0.0 { a + ac * (d2 / den) } else { a };
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let den = (d4 - d3) + (d5 - d6);
        return if den > 0.0 {
            b + (c - b) * ((d4 - d3) / den)
        } else {
            b
        };
    }
    let den = va + vb + vc;
    if den.abs() < 1e-300 {
        return a;
    }
    a + ab * (vb / den) + ac * (vc / den)
}

/// Exact closest point on a triangle, preserving the Ericson region tests.
pub fn closest_on_triangle(p: [f64; 3], a0: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [f64; 3] {
    a(closest_triangle_point(v(p), v(a0), v(b), v(c)))
}

use std::sync::Arc;
/// Single-facet editing operation.
#[derive(Clone, Copy)]
pub enum FacetOp {
    /// Translate every welded copy of the picked corner.
    Move([f64; 3]),
    /// Bisect the picked edge while retaining per-side attribute seams.
    Split,
    /// Split the picked facet into three centroid-connected facets.
    Subdivide,
    /// Remove the picked facet while retaining at least one facet.
    Delete,
    /// Replace the shared diagonal of an uncolored oriented facet pair.
    FlipEdge,
    /// Remove the connected island containing the picked facet.
    DeleteIsland,
}

fn facet_vertex(m: &super::scan_edit::MeshEditor, index: u32) -> Result<Vec3, String> {
    let p = records::<_, 3>(&m.positions)?
        .get(index as usize)
        .ok_or("triangle refers to a missing vertex")?;
    Ok(Vec3::new(p[0], p[1], p[2]))
}
fn facet_points(m: &super::scan_edit::MeshEditor, t: [u32; 3]) -> Result<[Vec3; 3], String> {
    Ok([
        facet_vertex(m, t[0])?,
        facet_vertex(m, t[1])?,
        facet_vertex(m, t[2])?,
    ])
}
fn facet_choose_triangle(m: &super::scan_edit::MeshEditor, p: Vec3) -> Result<usize, String> {
    // Most scan facets lie entirely on one side of the pick. Reject their AABBs before
    // the closest-point calculation. This search runs only when the edit is applied.
    let mut best = f64::INFINITY;
    let mut chosen = None;
    for (i, &tri) in records::<_, 3>(&m.triangles)?.iter().enumerate() {
        let [a, b, c] = facet_points(m, tri)?;
        let outside =
            |s: f64, u: f64, v: f64, w: f64| (u.min(v).min(w) - s).max(s - u.max(v).max(w)).max(0.);
        let d = Vec3::new(
            outside(p.x, a.x, b.x, c.x),
            outside(p.y, a.y, b.y, c.y),
            outside(p.z, a.z, b.z, c.z),
        );
        if d.len2() >= best || (b - a).cross(c - a).len2() == 0. {
            continue;
        }
        let distance = (closest_triangle_point(p, a, b, c) - p).len2();
        if distance < best {
            best = distance;
            chosen = Some(i);
            if best == 0. {
                break;
            }
        }
    }
    chosen.ok_or_else(|| "no triangle at the pick".into())
}

fn facet_choose_corner(tri: [Vec3; 3], p: Vec3, edge: bool) -> usize {
    tri.iter()
        .copied()
        .zip(tri.iter().copied().cycle().skip(1))
        .enumerate()
        .map(|(i, (a, b))| {
            let ab = b - a;
            let q = if edge && ab.len2() > 0. {
                a + ab * ((p - a).dot(ab) / ab.len2()).clamp(0., 1.)
            } else {
                a
            };
            (i, (p - q).len2())
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(0, |v| v.0)
}

fn facet_apply(
    m: &mut super::scan_edit::MeshEditor,
    p: Option<Vec3>,
    index: Option<usize>,
    corner: Option<usize>,
    op: FacetOp,
) -> Result<(), String> {
    if let Some(appearance) = &m.appearance {
        appearance.validate(m.triangles.len() / 3)?;
    }
    if p.is_some_and(|p| !p.is_finite()) || p.is_some() == index.is_some() {
        return Err("give exactly one finite world point or source triangle index".into());
    }
    let idx = match (index, p) {
        (Some(i), _) => i,
        (_, Some(p)) => facet_choose_triangle(m, p)?,
        _ => return Err("missing pick".into()),
    };
    let tri = *records::<_, 3>(&m.triangles)?
        .get(idx)
        .ok_or("source triangle index out of range")?;
    let pts = facet_points(m, tri)?;
    let at = match &op {
        FacetOp::Move(_) | FacetOp::Split | FacetOp::FlipEdge => match (corner, p) {
            (Some(i), None) if i < 3 => i,
            (None, Some(p)) => {
                facet_choose_corner(pts, p, matches!(op, FacetOp::Split | FacetOp::FlipEdge))
            }
            _ => return Err("pick a point or give a triangle with corner 0, 1, or 2".into()),
        },
        _ if corner.is_some() => return Err("a face edit takes a triangle without a corner".into()),
        _ => 0,
    };
    if matches!(op, FacetOp::DeleteIsland) {
        return m.delete_scan_island(idx);
    }
    if (pts[1] - pts[0]).cross(pts[2] - pts[0]).len2() == 0. && !matches!(op, FacetOp::Delete) {
        return Err("the picked triangle is degenerate; clean the scan first".into());
    }
    let a = *pts.get(at).ok_or("invalid source corner")?;
    let b = *pts.get((at + 1) % 3).ok_or("invalid source corner")?;
    if matches!(op, FacetOp::FlipEdge) {
        return facet_flip_edge(m, idx, at);
    }
    if let FacetOp::Move(delta) = op {
        let moved = a + Vec3::new(delta[0], delta[1], delta[2]);
        if moved == a
            || !moved.is_finite()
            || [moved.x, moved.y, moved.z].iter().any(|v| v.abs() >= 1e9)
        {
            return Err(
                "enter a finite nonzero vertex displacement within the model bounds".into(),
            );
        }
        // The importer welds equal coordinates even when STL/OBJ stores several source indices.
        // Moving every copy keeps the same connections the displayed mesh has.
        for xyz in records_mut::<_, 3>(Arc::make_mut(&mut m.positions))? {
            if *xyz == [a.x, a.y, a.z] {
                *xyz = [moved.x, moved.y, moved.z];
            }
        }
        // Recompute only affected normals. Preserve imported artist normals elsewhere.
        let mut normals = m.corner_normals.clone();
        for (i, &t) in records::<_, 3>(&m.triangles)?.iter().enumerate() {
            let [u, v, w] = facet_points(m, t)?;
            if [u, v, w].contains(&moved) {
                let n = (v - u)
                    .cross(w - u)
                    .normalized()
                    .ok_or("move would collapse a triangle")?;
                if !normals.is_empty() {
                    let group = records_mut::<_, 9>(Arc::make_mut(&mut normals))?
                        .get_mut(i)
                        .ok_or("invalid mesh normals")?;
                    for xyz in records_mut::<_, 3>(group)? {
                        *xyz = [n.x, n.y, n.z];
                    }
                }
            }
        }
        m.corner_normals = normals;
        return Ok(());
    }
    let triangles = records::<_, 3>(&m.triangles)?;
    if matches!(op, FacetOp::Delete) && triangles.len() == 1 {
        return Err("the mesh must retain at least one triangle".into());
    }
    let new_vertex = u32::try_from(m.positions.len() / 3).map_err(|_| "mesh is too large")?;
    let mut indices = reserved(m.triangles.len())?;
    let mut shading = reserved(m.corner_normals.len())?;
    let mut appearance = super::scan_edit::AppearanceBuilder::new(&m.appearance);
    // Corner index 3 is the new vertex, interpolated independently on each side of a crease.
    // Single-face edits copy the unchanged prefix and suffix as contiguous slices.
    // Only edge splits need to visit the other facets to find shared edge incidences.
    let range = if matches!(op, FacetOp::Split) {
        0..triangles.len()
    } else {
        idx..idx + 1
    };
    let copy_range = |r: std::ops::Range<usize>,
                      indices: &mut Vec<u32>,
                      shading: &mut Vec<f64>|
     -> Result<(), String> {
        indices.extend_from_slice(
            m.triangles
                .get(r.start * 3..r.end * 3)
                .ok_or("invalid source facet range")?,
        );
        if !m.corner_normals.is_empty() {
            shading.extend_from_slice(
                m.corner_normals
                    .get(r.start * 9..r.end * 9)
                    .ok_or("invalid source normal range")?,
            );
        }
        Ok(())
    };
    copy_range(0..range.start, &mut indices, &mut shading)?;
    for face in 0..range.start {
        appearance.copy_face(face)?;
    }
    for i in range.clone() {
        let t = *triangles.get(i).ok_or("invalid source facet")?;
        let source_normals = records::<_, 9>(&m.corner_normals)?.get(i);
        let mut emit = |corners: [usize; 3], blend: &[usize]| -> Result<(), String> {
            let mut weights = [[0.; 3]; 3];
            for (row, &corner) in weights.iter_mut().zip(&corners) {
                if corner == 3 {
                    for &j in blend {
                        *row.get_mut(j).ok_or("invalid interpolation corner")? =
                            1. / blend.len() as f64;
                    }
                } else {
                    *row.get_mut(corner).ok_or("invalid interpolation corner")? = 1.;
                }
            }

            appearance.interpolate_face(i, weights)?;
            for c in corners {
                indices.push(if c == 3 {
                    new_vertex
                } else {
                    *t.get(c).ok_or("invalid source corner")?
                });
                if let Some(ns) = source_normals {
                    let normal = |j: usize| -> Result<Vec3, String> {
                        let [x, y, z] =
                            *records::<_, 3>(ns)?.get(j).ok_or("invalid source normal")?;
                        Ok(Vec3::new(x, y, z))
                    };
                    let n = if c == 3 {
                        let mut sum = Vec3::ZERO;
                        for &j in blend {
                            sum += normal(j)?;
                        }
                        match sum.normalized() {
                            Some(n) => n,
                            None => normal(*blend.first().ok_or("empty normal interpolation")?)?,
                        }
                    } else {
                        normal(c)?
                    };
                    shading.extend([n.x, n.y, n.z]);
                }
            }
            Ok(())
        };
        match op {
            FacetOp::Delete if i == idx => {}
            FacetOp::Subdivide if i == idx => {
                for j in 0..3 {
                    emit([j, (j + 1) % 3, 3], &[0, 1, 2])?;
                }
            }
            FacetOp::Split => {
                let verts = facet_points(m, t)?;
                let on = verts
                    .iter()
                    .copied()
                    .zip(verts.iter().copied().cycle().skip(1))
                    .position(|(u, v)| [u, v] == [a, b] || [u, v] == [b, a]);
                if let Some(j) = on {
                    let k = (j + 1) % 3;
                    let other = (j + 2) % 3;
                    emit([j, 3, other], &[j, k])?;
                    emit([3, k, other], &[j, k])?;
                } else {
                    emit([0, 1, 2], &[])?;
                }
            }
            _ => emit([0, 1, 2], &[])?,
        }
    }
    copy_range(range.end..triangles.len(), &mut indices, &mut shading)?;
    for face in range.end..triangles.len() {
        appearance.copy_face(face)?;
    }
    let new_point = match op {
        FacetOp::Split => Some((a + b) * 0.5),
        FacetOp::Subdivide => Some((pts[0] + pts[1] + pts[2]) * (1. / 3.)),
        _ => None,
    };
    if let Some(v) = new_point {
        let mut positions = m.positions.to_vec();
        positions.extend([v.x, v.y, v.z]);
        m.positions = positions.into();
    }
    m.triangles = indices.into();
    m.corner_normals = shading.into();
    m.appearance = appearance.finish();
    Ok(())
}

/// Swap A--B for C--D in the two oriented facets [A,B,C] and [B,A,D].
/// Compare coordinates as well as indices: STL stores independent copies along shared edges.
fn facet_flip_edge(
    mesh: &mut super::scan_edit::MeshEditor,
    picked: usize,
    corner: usize,
) -> Result<(), String> {
    if mesh.appearance.is_some() {
        return Err("edge flipping of coloured or textured scans is not supported yet; use split or subdivide to preserve texture seams".into());
    }
    let faces = records::<_, 3>(&mesh.triangles)?;
    let first = *faces.get(picked).ok_or("invalid source facet")?;
    let a0 = corner;
    let b0 = (corner + 1) % 3;
    let c0 = (corner + 2) % 3;
    let first_pts = facet_points(mesh, first)?;
    let (a, b, c) = (
        *first_pts.get(a0).ok_or("invalid corner")?,
        *first_pts.get(b0).ok_or("invalid corner")?,
        *first_pts.get(c0).ok_or("invalid corner")?,
    );
    let mut across = None;
    for (i, &face) in faces.iter().enumerate() {
        if i == picked {
            continue;
        }
        let vertices = facet_points(mesh, face)?;
        let (Some(ia), Some(ib)) = (
            vertices.iter().position(|&p| p == a),
            vertices.iter().position(|&p| p == b),
        ) else {
            continue;
        };
        if across.is_some() {
            return Err("cannot flip a non-manifold edge shared by more than two triangles".into());
        }
        if (ib + 1) % 3 != ia {
            return Err("the triangles have inconsistent winding along this edge".into());
        }
        let id = (ia + 1) % 3;
        across = Some((i, ib, id, *vertices.get(id).ok_or("invalid corner")?));
    }
    let (other, b1, d1, d) = across.ok_or("cannot flip a boundary edge")?;
    if c == d {
        return Err("the two triangles have the same opposite vertex".into());
    }
    let second = *faces.get(other).ok_or("invalid source facet")?;
    // The quadrilateral's oriented area is independent of its diagonal. In the projection
    // on this normal, both diagonals must leave two strictly positive-area triangles.
    let normal = (b - a).cross(c - a) + (a - b).cross(d - b);
    let first_new = (a - c).cross(d - c);
    let second_new = (b - d).cross(c - d);
    let oriented = |n: Vec3| n.dot(normal) > 0.0;
    if ![
        (b - a).cross(c - a),
        (a - b).cross(d - b),
        first_new,
        second_new,
    ]
    .into_iter()
    .all(oriented)
    {
        return Err("flipping would collapse or invert a triangle".into());
    }
    for (i, &face) in faces.iter().enumerate() {
        if i != picked && i != other {
            let vertices = facet_points(mesh, face)?;
            if vertices.contains(&c) && vertices.contains(&d) {
                return Err("the replacement diagonal already exists".into());
            }
        }
    }
    let changed = [
        [
            *first.get(c0).ok_or("invalid corner")?,
            *first.get(a0).ok_or("invalid corner")?,
            *second.get(d1).ok_or("invalid corner")?,
        ],
        [
            *second.get(d1).ok_or("invalid corner")?,
            *second.get(b1).ok_or("invalid corner")?,
            *first.get(c0).ok_or("invalid corner")?,
        ],
    ];
    if !mesh.corner_normals.is_empty() {
        if faces.len().checked_mul(9) != Some(mesh.corner_normals.len()) {
            return Err("invalid mesh normals".into());
        }
        let normal_at = |i: usize, j: usize| -> Result<[f64; 3], String> {
            records::<_, 3>(&mesh.corner_normals)?
                .get(i * 3 + j)
                .copied()
                .ok_or_else(|| "invalid mesh normals".into())
        };
        let updated = [
            [
                normal_at(picked, c0)?,
                normal_at(picked, a0)?,
                normal_at(other, d1)?,
            ],
            [
                normal_at(other, d1)?,
                normal_at(other, b1)?,
                normal_at(picked, c0)?,
            ],
        ];
        // Smooth or artist-authored corner normals travel with their vertex. If both
        // original facets were flat shaded, a non-planar flip needs the new face normals.
        let flat = |i| -> Result<bool, String> {
            Ok(normal_at(i, 0)? == normal_at(i, 1)? && normal_at(i, 1)? == normal_at(i, 2)?)
        };
        let updated = if flat(picked)? && flat(other)? {
            [first_new, second_new].map(|n| {
                let n = n / n.len();
                [[n.x, n.y, n.z]; 3]
            })
        } else {
            updated
        };
        let mut changed = false;
        for (i, n) in [picked, other].into_iter().zip(&updated) {
            if mesh
                .corner_normals
                .get(9 * i..9 * i + 9)
                .ok_or("invalid normal range")?
                != n.as_flattened()
            {
                changed = true;
            }
        }
        if changed {
            let buffer = Arc::make_mut(&mut mesh.corner_normals);
            for (i, n) in [picked, other].into_iter().zip(&updated) {
                let target = buffer
                    .get_mut(9 * i..9 * i + 9)
                    .ok_or("invalid normal range")?;
                for (target, source) in target.iter_mut().zip(n.as_flattened()) {
                    *target = *source;
                }
            }
        }
    }
    let triangles = records_mut::<_, 3>(Arc::make_mut(&mut mesh.triangles))?;
    *triangles.get_mut(picked).ok_or("invalid source facet")? = changed[0];
    *triangles.get_mut(other).ok_or("invalid source facet")? = changed[1];
    Ok(())
}

/// Edit an owned working copy; callers publish returned buffers only on success.
pub fn edit_facet(
    data: cad_values::scan::MeshBuffers,
    p: Option<[f64; 3]>,
    index: Option<usize>,
    corner: Option<usize>,
    op: FacetOp,
) -> Result<cad_values::scan::MeshBuffers, String> {
    let mut m = super::scan_edit::MeshEditor::new(data);
    super::scan_edit::checked_arrays(
        &m.positions,
        &m.triangles,
        &m.corner_normals,
        m.appearance.as_deref(),
    )?;
    facet_apply(&mut m, p.map(v), index, corner, op)?;
    Ok(m.into_buffers())
}
/// Find the nearest nondegenerate source facet to a local-space point.
pub fn pick_facet(data: cad_values::scan::MeshBuffers, p: [f64; 3]) -> Result<usize, String> {
    facet_choose_triangle(&super::scan_edit::MeshEditor::new(data), v(p))
}

fn tri_area(t: [Vec3; 3]) -> f64 {
    (t[1] - t[0]).cross(t[2] - t[0]).len() * 0.5
}
/// Generate fixed-count area-stratified samples in triangle interiors.
pub fn surface_samples(
    rows: &[[u32; 3]],
    vertex: impl Fn(u32) -> Option<[f64; 3]>,
    count: usize,
) -> GeometryResult<Vec<[f64; 3]>> {
    let triangles = || {
        rows.iter().filter_map(|f| {
            let [Some(a), Some(b), Some(c)] = f.map(|i| vertex(i).map(v)) else {
                return None;
            };
            Some([a, b, c])
        })
    };
    let total: f64 = triangles().map(tri_area).sum();
    if !total.is_finite() || total <= 0. {
        return Ok(vec![]);
    }
    let mut out = reserved(count)?;
    let mut cumulative = 0.;
    for t in triangles() {
        let area = tri_area(t);
        if area <= 0. {
            continue;
        }
        cumulative += area;
        while out.len() < count && (out.len() as f64 + 0.5) * total / (count as f64) <= cumulative {
            // Low-discrepancy barycentric positions distribute samples inside large facets.
            let i = (out.len() + 1) as f64;
            let r = (i * 0.7548776662466927).fract().sqrt();
            let v = (i * 0.5698402909980532).fract();
            out.push(t[0] * (1. - r) + t[1] * (r * (1. - v)) + t[2] * (r * v));
        }
    }
    Ok(out.into_iter().map(a).collect())
}

/// Compact selected source indices, transform positions, and fingerprint the original source patch.
pub fn selected_patch(
    positions_buffer: &[f64],
    faces: &[[u32; 3]],
    frame: &Mat,
    indices: &[u32],
) -> GeometryResult<SelectedPatch> {
    let mut vertices = std::collections::BTreeMap::new();
    let mut positions = Vec::new();
    let mut triangles = Vec::new();
    let source_positions = records::<_, 3>(positions_buffer)?;
    let source_faces = faces;
    let mut hash = 14695981039346656037u64;
    let mut hash_word = |word: u64| {
        for b in word.to_le_bytes() {
            hash = (hash ^ u64::from(b)).wrapping_mul(1099511628211);
        }
    };
    hash_word(source_faces.len() as u64);
    hash_word(source_positions.len() as u64);
    for &index in indices {
        hash_word(u64::from(index));
        let face = source_faces
            .get(index as usize)
            .ok_or("Selected facet no longer exists.")?;
        let mut mapped = [0; 3];
        for (slot, &vertex) in mapped.iter_mut().zip(face) {
            hash_word(u64::from(vertex));
            let local = source_positions
                .get(vertex as usize)
                .ok_or("Invalid scan vertex index.")?;
            for &value in local {
                hash_word(value.to_bits());
            }
            *slot = if let Some(&n) = vertices.get(&vertex) {
                n
            } else {
                let n =
                    u32::try_from(positions.len()).map_err(|_| "Patch vertex budget exceeded.")?;
                let world = apply_point(frame, v(*local));
                positions.push([world.x, world.y, world.z]);
                vertices.insert(vertex, n);
                n
            };
        }
        triangles.push(mapped);
    }
    Ok((positions, triangles, format!("{hash:016x}")))
}

/// Robust weighted station placement, preserving sparse full extents and shoulder bands.
pub fn section_stations(
    positions: &[f64],
    faces: &[[u32; 3]],
    frame: &Mat,
    axis: Option<usize>,
    offsets: Option<&Vec<f64>>,
    count: usize,
) -> GeometryResult<([f64; 3], Vec<f64>)> {
    rows_valid(positions, faces)?;
    if !(1..=32).contains(&count) {
        return Err("choose 1 to 32 sections");
    }
    let points = records::<_, 3>(positions)?;
    let n = faces.len().min(16384);
    let mut samples = reserved(n)?;
    for i in 0..n {
        let f = *faces
            .get((i as u64 * faces.len() as u64 / n as u64) as usize)
            .ok_or("invalid station facet")?;
        let point = |i| checked_point(positions, i).map(|p| apply_point(frame, p));
        let p = [point(f[0])?, point(f[1])?, point(f[2])?];
        let weight = (p[1] - p[0]).cross(p[2] - p[0]).len();
        if weight > 0. && weight.is_finite() {
            samples.push(((p[0] + p[1] + p[2]) / 3., weight));
        }
    }
    if samples.is_empty() {
        return Err("scan has no finite surface");
    }
    let total = samples.iter().map(|s| s.1).sum::<f64>();
    let base = samples.first().ok_or("scan has no finite surface")?.0;
    let mean = base
        + samples
            .iter()
            .fold(Vec3::ZERO, |sum, (p, w)| sum + (*p - base) * (*w / total));
    let axis = match axis {
        Some(0) => Vec3::X,
        Some(1) => Vec3::Y,
        Some(2) => Vec3::Z,
        _ => {
            let mut cov = [[0.; 3]; 3];
            for &(p, w) in &samples {
                let d = p - mean;
                let v = [d.x, d.y, d.z];
                for (row, &i) in cov.iter_mut().zip(&v) {
                    for (cell, &j) in row.iter_mut().zip(&v) {
                        *cell += w / total * i * j;
                    }
                }
            }
            let (_, axes) = principal_axes(cov)?;
            let mut v = axes[2];
            let major = v
                .iter()
                .copied()
                .max_by(|a, b| a.abs().total_cmp(&b.abs()))
                .unwrap_or(1.);
            if major < 0. {
                v = v.map(|x| -x);
            }
            Vec3::new(v[0], v[1], v[2])
        }
    };
    if let Some(values) = offsets {
        if values.is_empty() || values.len() > 32 || values.iter().any(|v| !v.is_finite()) {
            return Err("enter one to 32 finite station offsets");
        }
        let mut values = values.clone();
        values.sort_by(f64::total_cmp);
        if values
            .iter()
            .zip(values.iter().skip(1))
            .any(|(a, b)| (*b - *a).abs() < 1e-8)
        {
            return Err("each station needs a distinct offset");
        }
        return Ok((a(axis), values));
    }
    let mut projected: Vec<_> = samples.iter().map(|s| (axis.dot(s.0), s.1)).collect();
    projected.sort_by(|a, b| a.0.total_cmp(&b.0));
    // On a sparse CAD-derived mesh the section must span the full geometry rather than just its few facet centroids.
    let (lo, hi) = if faces.len() < 1024 {
        points
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &p| {
                let d = axis.dot(apply_point(frame, v(p)));
                (lo.min(d), hi.max(d))
            })
    } else {
        let quantile = |q: f64| {
            let mut w = 0.;
            for &(d, weight) in &projected {
                w += weight;
                if w >= q * total {
                    return d;
                }
            }
            projected.last().map_or(0., |p| p.0)
        };
        (quantile(0.01), quantile(0.99))
    };
    if hi - lo < 1e-8 {
        return Err("the scan has no depth along this axis; choose another direction");
    }
    let mut offsets: Vec<_> = (0..count)
        .map(|i| lo + (hi - lo) * (i as f64 + 0.5) / count as f64)
        .collect();
    // Give every station its own band. Within it, favour changes in the transverse
    // section size, such as the shoulder of a handle. On a straight part use the midpoint.
    if samples.len() >= 512 && count > 1 {
        let bins = count * 8;
        let mut bands = vec![(0., Vec3::ZERO, 0., 0usize); bins];
        for &(p, w) in &samples {
            let t = (axis.dot(p) - lo) / (hi - lo);
            if !(0.0..1.0).contains(&t) {
                continue;
            }
            let q = p - mean;
            let radial = q - axis * q.dot(axis);
            let b = bands
                .get_mut(((t * bins as f64) as usize).min(bins - 1))
                .ok_or("invalid station band")?;
            b.0 += w;
            b.1 += radial * w;
            b.2 += w * radial.len2();
            b.3 += 1;
        }
        let radius = |i: usize| {
            let &(w, sum, sq, n) = bands.get(i)?;
            (n >= 4 && w > 0.).then(|| (sq / w - (sum / w).len2()).max(0.).sqrt())
        };
        for (k, offset) in offsets.iter_mut().enumerate() {
            let mut threshold = 0.08;
            for j in k * 8 + 2..k * 8 + 6 {
                if let (Some(a), Some(b)) = (radius(j - 1), radius(j + 1)) {
                    let change = (a - b).abs() / a.max(b).max(1e-9);
                    if change > threshold {
                        threshold = change;
                        *offset = lo + (hi - lo) * (j as f64 + 0.5) / bins as f64;
                    }
                }
            }
        }
    }
    Ok((a(axis), offsets))
}

/// Transform one indexed source facet, without changing its source identity.
pub fn world_facet(
    positions: &[f64],
    faces: &[[u32; 3]],
    frame: &Mat,
    index: u32,
) -> GeometryResult<[[f64; 3]; 3]> {
    let row = faces
        .get(index as usize)
        .ok_or("source triangle index out of range")?;
    let point = |i: u32| {
        let p = records::<_, 3>(positions)?
            .get(i as usize)
            .ok_or("invalid source mesh vertex")?;
        Ok(a(apply_point(frame, v(*p))))
    };
    Ok([point(row[0])?, point(row[1])?, point(row[2])?])
}
/// Arithmetic centroid of a triangle.
pub fn facet_center(points: [[f64; 3]; 3]) -> [f64; 3] {
    a((v(points[0]) + v(points[1]) + v(points[2])) / 3.)
}
/// Whether a facet references three unequal position coordinates.
pub fn distinct_facet(positions: &[f64], row: [u32; 3]) -> bool {
    let Ok(points) = records::<_, 3>(positions) else {
        return false;
    };
    let [Some(a), Some(b), Some(c)] = row.map(|i| points.get(i as usize)) else {
        return false;
    };
    a != b && b != c && c != a
}
/// Evenly sample selected source IDs into world-space triangles.
pub fn region_preview(
    positions: &[f64],
    faces: &[[u32; 3]],
    frame: &Mat,
    selected: &[u32],
    limit: usize,
) -> GeometryResult<Vec<[[f64; 3]; 3]>> {
    let count = selected.len();
    let sample = count.min(limit);
    (0..sample)
        .map(|i| {
            world_facet(
                positions,
                faces,
                frame,
                *selected
                    .get(sample_slot(i, count, sample)?)
                    .ok_or("invalid preview sample")?,
            )
        })
        .collect()
}

/// Independent local point positions and authored RGB colors.
pub struct CloudVertices {
    /// Origin in the input coordinate frame.
    pub origin: [f64; 3],
    /// Packed f32 local xyz values relative to origin.
    pub positions: Vec<f32>,
    /// Packed per-point RGB bytes, empty when unauthored.
    pub colors: Vec<u8>,
}
/// Copy selected mesh corners to independent point buffers, preserving colored seams.
/// Photographic baking remains an explicit unsupported operation at the command layer.
pub fn cloud_vertices(
    data: &cad_values::scan::MeshBuffers,
    ranges: &[[u32; 2]],
    limit: usize,
) -> Result<CloudVertices, String> {
    let (positions, faces) = super::scan_edit::checked_arrays(
        &data.positions,
        &data.triangles,
        &data.corner_normals,
        data.appearance.as_deref(),
    )?;
    if ranges
        .iter()
        .any(|r| r[0] > r[1] || r[1] as usize >= faces.len())
    {
        return Err("source triangle index out of range".into());
    }
    let mut selected = vec![false; positions.len()];
    for &[a, b] in ranges {
        for f in faces
            .get(a as usize..=b as usize)
            .ok_or("invalid source facet interval")?
        {
            for &vertex in f {
                *selected
                    .get_mut(vertex as usize)
                    .ok_or("invalid source mesh vertex")? = true;
            }
        }
    }
    // A binary STL can repeat every corner. Deduplicate exact coordinates before f32 storage.
    let mut distinct = std::collections::HashSet::new();
    let mut out = Vec::new();
    let mut origin = None;
    let mut colors = Vec::<u8>::new();
    if let Some(appearance) = &data.appearance {
        appearance.validate(faces.len())?;
        let mut colored_distinct = std::collections::HashSet::new();
        for &[a, b] in ranges {
            for i in a as usize..=b as usize {
                let material = appearance.triangle_materials.get(i).copied().unwrap_or(0) as usize;
                let tint = appearance
                    .materials
                    .get(material)
                    .map_or([1.; 4], |m| m.base_color);
                for j in 0..3 {
                    let row = faces.get(i).ok_or("invalid source facet")?;
                    let p = *positions
                        .get(*row.get(j).ok_or("invalid source corner")? as usize)
                        .ok_or("invalid source vertex")?;
                    let rgb = appearance
                        .corner_colors
                        .get(i)
                        .and_then(|c| c.get(j).copied())
                        .unwrap_or([255; 4]);
                    let color = [
                        (f32::from(rgb[0]) * tint[0]).round().clamp(0., 255.) as u8,
                        (f32::from(rgb[1]) * tint[1]).round().clamp(0., 255.) as u8,
                        (f32::from(rgb[2]) * tint[2]).round().clamp(0., 255.) as u8,
                    ];
                    let key = p.map(|v| if v == 0. { 0 } else { v.to_bits() });
                    if !colored_distinct.insert((key, color)) {
                        continue;
                    }
                    if colored_distinct.len() > limit {
                        return Err("selection exceeds the point cloud limit".into());
                    }
                    let center = *origin.get_or_insert(p);
                    out.extend(p.into_iter().zip(center).map(|(p, c)| (p - c) as f32));
                    colors.extend(color);
                }
            }
        }
    } else {
        for (&p, keep) in positions.iter().zip(selected) {
            if !keep || !distinct.insert(p.map(|v| if v == 0. { 0 } else { v.to_bits() })) {
                continue;
            }
            if distinct.len() > limit {
                return Err("selection exceeds the point cloud limit".into());
            }
            let center = *origin.get_or_insert(p);
            out.extend(p.into_iter().zip(center).map(|(p, c)| (p - c) as f32));
        }
    }
    let origin = origin.ok_or("no source vertices")?;
    Ok(CloudVertices {
        origin,
        positions: out,
        colors,
    })
}

fn section_chains(n: usize, edges: &[[usize; 2]]) -> GeometryResult<Vec<Vec<usize>>> {
    let mut adj = vec![Vec::new(); n];
    for (i, &[a, b]) in edges.iter().enumerate() {
        adj.get_mut(a).ok_or("invalid section graph")?.push((b, i));
        adj.get_mut(b).ok_or("invalid section graph")?.push((a, i));
    }
    let mut seen = vec![false; edges.len()];
    let mut paths = Vec::new();
    for endpoints_first in [true, false] {
        for (start, neighbors) in adj.iter().enumerate() {
            if endpoints_first != (neighbors.len() != 2) {
                continue;
            }
            for &(mut to, mut edge) in neighbors {
                if *seen.get(edge).ok_or("invalid section edge")? {
                    continue;
                }
                let mut path = vec![start];
                loop {
                    *seen.get_mut(edge).ok_or("invalid section edge")? = true;
                    path.push(to);
                    let neighbors = adj.get(to).ok_or("invalid section vertex")?;
                    if to == start || neighbors.len() != 2 {
                        break;
                    }
                    let mut next = None;
                    for &(v, i) in neighbors {
                        if !*seen.get(i).ok_or("invalid section edge")? {
                            next = Some((v, i));
                            break;
                        }
                    }
                    let Some((v, i)) = next else {
                        break;
                    };
                    to = v;
                    edge = i;
                }
                paths.push(path);
            }
        }
    }
    Ok(paths)
}
/// Iterative Douglas-Peucker, preserving closed-ring endpoints and stable source identity.
fn section_simplify(path: &[usize], pts: &[Vec3], tol: f64) -> GeometryResult<Vec<usize>> {
    if path.len() <= 2 || tol == 0. {
        return Ok(path.to_vec());
    }
    let last = path.len() - 1;
    let first = *path.first().ok_or("empty contour")?;
    let end = *path.last().ok_or("empty contour")?;
    let point = |j: usize| -> GeometryResult<Vec3> {
        let i = *path.get(j).ok_or("invalid contour index")?;
        pts.get(i).copied().ok_or("invalid contour point")
    };
    let mut keep = vec![false; path.len()];
    *keep.first_mut().ok_or("empty contour")? = true;
    *keep.last_mut().ok_or("empty contour")? = true;
    let mut work = vec![(0, last)];
    if first == end {
        let base = point(0)?;
        let mut far = None;
        for j in 1..last {
            let distance = point(j)?.dist(base);
            if far.is_none_or(|(_, d)| distance >= d) {
                far = Some((j, distance));
            }
        }
        let far = far.map_or(1, |v| v.0);
        *keep.get_mut(far).ok_or("invalid closed contour")? = true;
        work = vec![(0, far), (far, last)];
    }
    while let Some((lo, hi)) = work.pop() {
        let mut best = tol;
        let mut split = None;
        let a = point(lo)?;
        let b = point(hi)?;
        for i in lo + 1..hi {
            let d = segment_distance(point(i)?, a, b);
            if d > best {
                best = d;
                split = Some(i);
            }
        }
        if let Some(i) = split {
            *keep.get_mut(i).ok_or("invalid retained contour point")? = true;
            work.extend([(lo, i), (i, hi)]);
        }
    }
    let result: Vec<_> = path
        .iter()
        .zip(keep)
        .filter_map(|(&p, yes)| yes.then_some(p))
        .collect();
    if first == end && result.len() < 4 {
        return Ok(path.to_vec());
    }
    Ok(result)
}

/// Directed error from each original section vertex to its retained span. Each
/// original point is counted once, including the final endpoint, in linear time.
/// Kept spans remain inside their own intersection chain: gaps are never bridged.
#[derive(Default)]
/// Measured contour fitting residuals and emitted curve families.
pub struct FitErrors {
    /// Number of measured source contour points.
    pub points: usize,
    /// Sum of squared measured source-point errors.
    pub squares: f64,
    /// Maximum measured source-point error.
    pub max: f64,
    /// Names of emitted analytic curve families.
    pub families: Vec<String>,
}
impl FitErrors {
    fn add(&mut self, distance: f64) {
        self.points += 1;
        self.squares += distance * distance;
        self.max = self.max.max(distance);
    }
    /// Root-mean-square measured source-point fitting error; zero for no samples.
    pub fn rms(&self) -> f64 {
        if self.points == 0 {
            0.
        } else {
            (self.squares / self.points as f64).sqrt()
        }
    }
    fn measure(
        &mut self,
        original: &[usize],
        kept: &[usize],
        points: &[Vec3],
    ) -> GeometryResult<()> {
        if !self.families.iter().any(|v| v == "line") {
            self.families.push("line".into());
        }
        let point = |i: usize| points.get(i).copied().ok_or("invalid section point");
        let mut cursor = 0;
        for ends in kept.windows(2) {
            let [&a, &b] = [
                ends.first().ok_or("empty span")?,
                ends.last().ok_or("empty span")?,
            ];
            let tail = original
                .get(cursor + 1..)
                .ok_or("section fit correspondence was lost")?;
            let end = tail
                .iter()
                .position(|p| *p == b)
                .map(|i| cursor + 1 + i)
                .ok_or("section fit correspondence was lost")?;
            let first = point(a)?;
            let last = point(b)?;
            for &i in original
                .get(cursor..end)
                .ok_or("invalid contour interval")?
            {
                self.add(segment_distance(point(i)?, first, last));
            }
            cursor = end;
        }
        if original.first() != original.last() {
            if let Some(&i) = original.last() {
                self.add(point(i)?.dist(point(*kept.last().ok_or("empty section fit")?)?));
            }
        }
        Ok(())
    }
}

fn segment_distance(p: Vec3, a: Vec3, b: Vec3) -> f64 {
    let ab = b - a;
    let l2 = ab.len2();
    let t = if l2 > 0. {
        ((p - a).dot(ab) / l2).clamp(0., 1.)
    } else {
        0.
    };
    p.dist(a + ab * t)
}
fn section_local(plane: &CuttingPlane, p: Vec3) -> cad_values::Vec2 {
    let d = p - v(plane.origin);
    cad_values::Vec2::new(d.dot(v(plane.x)), d.dot(v(plane.y)))
}
/// Editable planar curve with retained source endpoint identity.
pub enum SectionCurve {
    /// Straight span retaining its original source endpoint IDs.
    Line {
        /// Original source endpoint indices, even when positions coincide.
        ends: [usize; 2],
        /// Endpoints projected to the section plane's local coordinates.
        points: [[f64; 2]; 2],
    },
    /// Circular contour with measured source fitting errors.
    Circle {
        /// Fitted center in the section plane's local coordinates.
        center: [f64; 2],
        /// Fitted radius in model units.
        radius: f64,
    },
}
/// Prepare independent editable planar contours without bridging source gaps.
pub fn section_profiles(
    points: &[[f64; 3]],
    edges: &[[usize; 2]],
    plane: &CuttingPlane,
    tol: f64,
    close_open: bool,
) -> GeometryResult<(Vec<SectionCurve>, usize, FitErrors)> {
    if edges.iter().flatten().any(|i| *i >= points.len()) {
        return Err("invalid section graph");
    }
    let pts: Vec<_> = points.iter().copied().map(v).collect();
    let mut curves = Vec::new();
    let point = |i: usize| pts.get(i).copied().ok_or("invalid contour point");
    let mut closing_edges = 0;
    let mut errors = FitErrors::default();
    for mut path in section_chains(pts.len(), edges)? {
        if path.first() == path.last() {
            let local: Vec<_> = path
                .iter()
                .map(|&index| point(index).map(|p| section_local(plane, p)))
                .collect::<GeometryResult<Vec<_>>>()?;
            if let Some(circle) = super::scan_profile::circle_contour(&local, tol) {
                curves.push(SectionCurve::Circle {
                    center: [circle.center.x, circle.center.y],
                    radius: circle.radius,
                });
                errors.points += circle.sampled_points;
                errors.squares +=
                    circle.rms_error * circle.rms_error * circle.sampled_points as f64;
                errors.max = errors.max.max(circle.max_error);
                if !errors.families.iter().any(|family| family == "circle") {
                    errors.families.push("circle".into());
                }
                continue;
            }
        }
        if path.len() > 3 && path.first() == path.last() {
            path.pop();
            let n = path.len();
            // Start a closed contour at a corner. Starting on the middle of a
            // straight side would leave a redundant sketch vertex at the seam.
            let bend = |i: usize| -> GeometryResult<f64> {
                let at = point(*path.get(i).ok_or("invalid contour position")?)?;
                let previous = point(
                    *path
                        .get((i + n - 1) % n)
                        .ok_or("invalid contour position")?,
                )?;
                let next = point(*path.get((i + 1) % n).ok_or("invalid contour position")?)?;
                let a = (at - previous).normalized();
                let b = (next - at).normalized();
                Ok(a.zip(b).map_or(0., |(a, b)| 1. - a.dot(b)))
            };
            let mut best = None;
            for i in 0..n {
                let value = bend(i)?;
                if best.is_none_or(|(_, v): (_, f64)| value.total_cmp(&v).is_ge()) {
                    best = Some((i, value));
                }
            }
            let corner = best.map_or(0, |v| v.0);
            path.rotate_left(corner);
            path.push(*path.first().ok_or("empty contour")?);
        }
        let original = path;
        let mut path = section_simplify(&original, &pts, tol)?;
        errors.measure(&original, &path, &pts)?;
        if close_open && path.len() >= 3 && path.first() != path.last() {
            let first = point(*path.first().ok_or("empty contour")?)?;
            let last = point(*path.last().ok_or("empty contour")?)?;
            let mut bent = false;
            for &i in &path {
                if segment_distance(point(i)?, first, last) > tol.max(1e-8) {
                    bent = true;
                    break;
                }
            }
            if bent {
                path.push(*path.first().ok_or("empty contour")?);
                closing_edges += 1;
            }
        }
        for pair in path.windows(2) {
            let ends = [
                *pair.first().ok_or("empty span")?,
                *pair.last().ok_or("empty span")?,
            ];
            let a = section_local(plane, point(ends[0])?);
            let b = section_local(plane, point(ends[1])?);
            curves.push(SectionCurve::Line {
                ends,
                points: [[a.x, a.y], [b.x, b.y]],
            });
        }
    }
    Ok((curves, closing_edges, errors))
}

/// Simplify one connected section path while preserving its endpoint identities.
pub fn simplify_section(
    path: &[usize],
    points: &[[f64; 3]],
    tol: f64,
) -> GeometryResult<Vec<usize>> {
    section_simplify(
        path,
        &points.iter().copied().map(v).collect::<Vec<_>>(),
        tol,
    )
}
impl FitErrors {
    /// Accumulate directed source-vertex distances to retained spans in the same contour.
    pub fn measure_section(
        &mut self,
        original: &[usize],
        kept: &[usize],
        points: &[[f64; 3]],
    ) -> GeometryResult<()> {
        self.measure(
            original,
            kept,
            &points.iter().copied().map(v).collect::<Vec<_>>(),
        )
    }
}

/// Transform a position list to world space without changing order or source membership.
pub fn world_points(frame: &Mat, points: &[[f64; 3]]) -> Vec<[f64; 3]> {
    points
        .iter()
        .map(|p| a(apply_point(frame, v(*p))))
        .collect()
}

/// Plane basis for point-cloud slab projection, with the original twice-normalized frame convention.
pub fn cloud_plane(origin: [f64; 3], normal: [f64; 3]) -> GeometryResult<CuttingPlane> {
    let n = v(normal).normalized().ok_or("normal has zero length")?;
    let axes = plane_axes(v(origin), n).ok_or("invalid section plane")?;
    Ok(CuttingPlane {
        origin,
        x: a(axes.x),
        y: a(axes.y),
        normal: a(n),
    })
}
/// Project a point inside a plane slab into an occupied cell; reject unbounded grid coordinates.
pub fn cloud_cell(
    plane: &CuttingPlane,
    p: [f64; 3],
    thickness: f64,
    resolution: f64,
) -> GeometryResult<Option<(i32, i32)>> {
    let d = v(p) - v(plane.origin);
    if d.dot(v(plane.normal)).abs() > thickness / 2. {
        return Ok(None);
    }
    let q = section_local(plane, v(p));
    let (x, y) = ((q.x / resolution).floor(), (q.y / resolution).floor());
    if x.abs() > 1e9 || y.abs() > 1e9 {
        return Err(
            "point grid outside supported range; move the plane origin closer or enlarge cells",
        );
    }
    Ok(Some((x as i32, y as i32)))
}

#[cfg(test)]
mod scan_edit_port_tests {
    use super::*;
    fn square() -> cad_values::scan::MeshBuffers {
        cad_values::scan::MeshBuffers {
            name: "Patch".into(),
            positions: vec![0., 0., 2., 2., 0., 2., 2., 2., 2., 0., 2., 2.].into(),
            triangles: vec![0, 1, 2, 0, 2, 3].into(),
            corner_normals: Arc::from([]),
            color: None,
            appearance: None,
        }
    }
    #[test]
    fn selected_source_ids_and_hidden_occluders_are_retained() {
        let m = square();
        let faces = records::<_, 3>(&m.triangles).unwrap();
        let polygon = [[-1., -1.], [3., -1.], [3., 3.], [-1., 3.]];
        let (ranges, count, preview) = lasso_facets(
            &m.positions,
            faces,
            &IDENTITY,
            Some,
            &polygon,
            true,
            &[[0, 0]],
        )
        .unwrap();
        assert_eq!(ranges, [[1, 1]]);
        assert_eq!(count, 1);
        assert_eq!(preview.len(), 1);
        assert_eq!(
            source_facet_ranges(&m.positions, faces, &[1]).unwrap(),
            [[1, 1]]
        );
        assert_eq!(
            display_facet_indices(&m.positions, faces, &[[1, 1]]).unwrap(),
            [1]
        );
        let projected = [
            [0., 0., 1.],
            [3., 0., 1.],
            [0., 3., 1.],
            [0., 0., 2.],
            [3., 0., 2.],
            [0., 3., 2.],
        ];
        let faces = [[0, 1, 2], [3, 4, 5]];
        let candidate = Candidate {
            facet: 1,
            center: [1., 1., 2.],
            hidden: false,
        };
        let mut ordinary = [candidate];
        remove_occluded(&mut ordinary, &projected, &faces, &[]).unwrap();
        assert!(ordinary[0].hidden);
        let mut hidden = [candidate];
        remove_occluded(&mut hidden, &projected, &faces, &[[0, 0]]).unwrap();
        assert!(!hidden[0].hidden);
    }
    #[test]
    fn facade_edits_preserve_source_and_interpolate_independent_corners() {
        let mut m = square();
        let appearance = cad_values::scan::MeshAppearance {
            corner_uvs: vec![
                [[0., 0.], [1., 0.], [1., 1.]],
                [[0.2, 0.3], [0.7, 0.8], [0., 1.]],
            ]
            .into(),
            ..Default::default()
        };
        m.appearance = Some(Arc::new(appearance));
        let before = m.clone();
        let result = edit_facet(m.clone(), None, Some(0), None, FacetOp::Subdivide).unwrap();
        assert_eq!(result.triangles.len() / 3, 4);
        assert_eq!(&*m.positions, &*before.positions);
        assert_eq!(&*m.triangles, &*before.triangles);
        let a = result.appearance.unwrap();
        assert_eq!(a.corner_uvs.len(), 4);
        assert_eq!(
            a.corner_uvs[3],
            m.appearance.as_ref().unwrap().corner_uvs[1]
        );
        assert_eq!(a.corner_uvs[0][2], [2. / 3., 1. / 3.]);
        let mut bad = before.clone();
        bad.positions = vec![0., 0., 0.].into();
        assert!(edit_facet(bad, None, Some(0), None, FacetOp::Subdivide).is_err());
    }
    #[test]
    fn sections_preserve_disconnected_equal_coordinates_and_exact_errors() {
        let plane = cutting_plane(2, None, 2.).unwrap();
        let points = [[0., 0., 2.], [2., 0., 2.], [0., 0., 2.], [0., 2., 2.]];
        let (curves, closing, errors) =
            section_profiles(&points, &[[0, 1], [2, 3]], &plane, 0.01, false).unwrap();
        assert_eq!(curves.len(), 2);
        assert_eq!(closing, 0);
        assert_eq!(errors.points, 4);
        assert_eq!(errors.max, 0.);
        assert_eq!(errors.rms(), 0.);
        let ends: Vec<_> = curves
            .into_iter()
            .filter_map(|c| match c {
                SectionCurve::Line { ends, .. } => Some(ends),
                SectionCurve::Circle { .. } => None,
            })
            .collect();
        assert_eq!(ends, [[0, 1], [2, 3]]);
        let m = square();
        let samples = surface_samples(
            records::<_, 3>(&m.triangles).unwrap(),
            |i| records::<_, 3>(&m.positions).ok()?.get(i as usize).copied(),
            64,
        )
        .unwrap();
        assert_eq!(samples.len(), 64);
        // Three nonnegative barycentric terms have total absolute magnitude at most 2.
        // Forming their weights and summing takes at most seven rounded operations;
        // the standard gamma_7 bound therefore encloses each coordinate by 2*gamma_7.
        let unit_roundoff = f64::EPSILON * 0.5;
        let enclosure = 2. * (7. * unit_roundoff) / (1. - 7. * unit_roundoff);
        assert!(samples.iter().all(|p| (p[2] - 2.).abs() <= enclosure
            && p[0] >= -enclosure
            && p[0] <= 2. + enclosure
            && p[1] >= -enclosure
            && p[1] <= 2. + enclosure));
    }
}
