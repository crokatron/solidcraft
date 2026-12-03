//! Pure geometric construction and screen-space projection for interactive manipulators.
//! Coordinates and matrices are neutral values; UI state, picking policy and painting stay in the host.
use crate::math::det as dm;

type V3 = [f64; 3];
type V2 = [f64; 2];
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: V3, s: f64) -> V3 {
    a.map(|x| x * s)
}
fn dot(a: V3, b: V3) -> f64 {
    a.into_iter().zip(b).map(|(a, b)| a * b).sum()
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn len(a: V3) -> f64 {
    dot(a, a).sqrt()
}
/// Unit direction, absent for a degenerate or nonfinite vector.
pub fn unit_direction(a: V3) -> Option<V3> {
    let n = len(a);
    (n > 1e-9 && n.is_finite()).then(|| mul(a, 1. / n))
}
/// World vector resolved along the columns of a rigid coordinate frame.
pub fn frame_coordinates(frame: &[[f64; 4]; 4], world: V3) -> V3 {
    [
        dot(world, [frame[0][0], frame[0][1], frame[0][2]]),
        dot(world, [frame[1][0], frame[1][1], frame[1][2]]),
        dot(world, [frame[2][0], frame[2][1], frame[2][2]]),
    ]
}
/// XYZ Euler angles of a rigid frame, retaining its gimbal-lock convention.
pub fn frame_euler_xyz(frame: &[[f64; 4]; 4]) -> V3 {
    let pitch = dm::asin((-frame[0][2]).clamp(-1., 1.));
    if dm::cos(pitch).abs() > 1e-8 {
        [
            dm::atan2(frame[1][2], frame[2][2]),
            pitch,
            dm::atan2(frame[0][1], frame[0][0]),
        ]
    } else {
        [0., pitch, dm::atan2(-frame[1][0], frame[1][1])]
    }
}
/// Outward extension direction across the nearest segment of an edge.
pub fn edge_extension(
    normal: V3,
    interior: V3,
    at: V3,
    segments: impl IntoIterator<Item = [V3; 2]>,
) -> Option<V3> {
    let seg = segments.into_iter().min_by(|a, b| {
        segment_distance3(at, a[0], a[1]).total_cmp(&segment_distance3(at, b[0], b[1]))
    })?;
    let across = unit_direction(cross(normal, sub(seg[1], seg[0])))?;
    Some(if dot(across, sub(at, interior)) < 0. {
        mul(across, -1.)
    } else {
        across
    })
}
fn segment_distance3(p: V3, a: V3, b: V3) -> f64 {
    let v = sub(b, a);
    let l2 = dot(v, v);
    let t = if l2 > 0. {
        (dot(sub(p, a), v) / l2).clamp(0., 1.)
    } else {
        0.
    };
    len(sub(p, add(a, mul(v, t))))
}
/// Signed principal axis selected by a drag vector.
pub fn directed_axis(delta: V3, axis: V3) -> V3 {
    if dot(delta, axis) < 0. {
        mul(axis, -1.)
    } else {
        axis
    }
}
/// Translate a plane's existing pivot to an absolute offset along its normal.
pub fn plane_pivot(normal: V3, pivot: V3, offset: f64) -> V3 {
    add(pivot, mul(normal, offset - dot(normal, pivot)))
}
/// Signed plane offset of a pivot.
pub fn plane_offset(normal: V3, pivot: V3) -> f64 {
    dot(normal, pivot)
}
/// Bounded square on a cutting plane, using a stable orthogonal basis.
pub fn plane_square(normal: V3, pivot: V3, half: f64) -> Option<[V3; 4]> {
    let axis = if normal[0].abs() < 0.8 {
        [1., 0., 0.]
    } else {
        [0., 1., 0.]
    };
    let u = unit_direction(sub(axis, mul(normal, dot(normal, axis))))?;
    let v = cross(normal, u);
    Some(
        [
            sub(mul(u, -1.), v),
            sub(u, v),
            add(u, v),
            add(mul(u, -1.), v),
        ]
        .map(|a| add(pivot, mul(a, half))),
    )
}
/// Ray intersection with an anchor's view-normal plane for free placement.
pub fn free_plane_point(origin: V3, direction: V3, anchor: V3, normal: V3) -> Option<V3> {
    let den = dot(direction, normal);
    (den.abs() > 1e-12).then(|| {
        add(
            origin,
            mul(direction, dot(sub(anchor, origin), normal) / den),
        )
    })
}
/// End-on axis placement converts vertical pointer travel at the anchor's depth.
pub fn end_on_axis(
    anchor: V3,
    axis: V3,
    screen_anchor: V2,
    screen_up: V2,
    cursor: V2,
) -> Option<V3> {
    let scale = screen_distance(screen_up, screen_anchor);
    (scale > 1e-6).then(|| add(anchor, mul(axis, (screen_anchor[1] - cursor[1]) / scale)))
}
/// Eye depth suitable for screen-space facet visibility interpolation.
pub fn facet_depth(eye: V3, point: V3, back: V3, perspective: bool) -> Option<f64> {
    let d = dot(sub(eye, point), back);
    if perspective {
        (d > 0.).then(|| -d.recip())
    } else {
        Some(d)
    }
}
/// Euclidean distance between two screen coordinates.
pub fn screen_distance(a: V2, b: V2) -> f64 {
    dm::hypot(a[0] - b[0], a[1] - b[1])
}
/// Nearest point distance to a bounded screen segment.
pub fn screen_segment_distance(p: V2, a: V2, b: V2) -> f64 {
    let v = [b[0] - a[0], b[1] - a[1]];
    let t = (((p[0] - a[0]) * v[0] + (p[1] - a[1]) * v[1]) / (v[0] * v[0] + v[1] * v[1]).max(1e-8))
        .clamp(0., 1.);
    screen_distance(p, [a[0] + v[0] * t, a[1] + v[1] * t])
}
/// A projected normal arrow keeps a visible fixed length even when end-on.
pub fn normal_arrow(anchor: V2, probe: V2) -> [V2; 2] {
    let d = [probe[0] - anchor[0], probe[1] - anchor[1]];
    let n = dm::hypot(d[0], d[1]);
    let u = if n < 12. {
        [0., -1.]
    } else {
        [d[0] / n, d[1] / n]
    };
    [anchor, [anchor[0] + u[0] * 152., anchor[1] + u[1] * 152.]]
}
/// Signed drag distance along a projected axis, in model units.
pub fn axis_drag(delta: V2, screen_axis: V2, world_length: f64) -> f64 {
    (delta[0] * screen_axis[0] + delta[1] * screen_axis[1])
        / (screen_axis[0] * screen_axis[0] + screen_axis[1] * screen_axis[1]).max(1e-8)
        * world_length
}
/// Unit screen direction, with an explicit degenerate fallback.
pub fn screen_direction(a: V2, b: V2) -> V2 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let n = dm::hypot(d[0], d[1]);
    if n > 0. {
        [d[0] / n, d[1] / n]
    } else {
        [0., 0.]
    }
}
/// Angle in degrees between the endpoint directions of two curves.
pub fn curve_angle(a: [V3; 2], b: [V3; 2]) -> Option<f64> {
    let u = sub(a[1], a[0]);
    let v = sub(b[1], b[0]);
    let den = len(u) * len(v);
    (den > 1e-12).then(|| dm::acos((dot(u, v) / den).clamp(-1., 1.)).to_degrees())
}
/// Local angle of a projected ellipse, retaining screen-coordinate precision.
pub fn dial_angle(center: V2, x: V2, y: V2, p: V2) -> f64 {
    let v = [p[0] - center[0], p[1] - center[1]];
    let det = x[0] * y[1] - x[1] * y[0];
    let a = (v[0] * y[1] - v[1] * y[0]) / det;
    let b = (x[0] * v[1] - x[1] * v[0]) / det;
    f64::from(dm::atan2(f64::from(b as f32), f64::from(a as f32)) as f32)
}
/// Widen an edge-on ellipse to a usable thirteen-pixel minor axis.
pub fn usable_dial_basis(mut x: V2, mut y: V2) -> Option<[V2; 2]> {
    let det = x[0] * y[1] - x[1] * y[0];
    let sign = if det < 0. { -1. } else { 1. };
    let lx = dm::hypot(x[0], x[1]);
    let ly = dm::hypot(y[0], y[1]);
    let major = lx.max(ly);
    if major < 4. {
        return None;
    }
    if det.abs() / major < 13. {
        if lx >= ly {
            let a = [x[0] / lx, x[1] / lx];
            let d = y[0] * a[0] + y[1] * a[1];
            y = [a[0] * d - a[1] * 13. * sign, a[1] * d + a[0] * 13. * sign];
        } else {
            let b = [y[0] / ly, y[1] / ly];
            let d = x[0] * b[0] + x[1] * b[1];
            x = [b[0] * d + b[1] * 13. * sign, b[1] * d - b[0] * 13. * sign];
        }
    }
    Some([x, y])
}
/// Ellipse sample in screen space.
pub fn dial_point(center: V2, x: V2, y: V2, angle: f64) -> V2 {
    [
        center[0] + x[0] * dm::cos(angle) + y[0] * dm::sin(angle),
        center[1] + x[1] * dm::cos(angle) + y[1] * dm::sin(angle),
    ]
}
/// Ring hit test measures a bounded set of ellipse samples in pixels.
pub fn dial_hit(center: V2, x: V2, y: V2, p: V2) -> bool {
    (0..=72).any(|i| {
        screen_distance(
            dial_point(center, x, y, std::f64::consts::TAU * f64::from(i) / 72.),
            p,
        ) <= 10.
    })
}
/// Principal wrapped angle change, accumulated without discontinuity at plus/minus pi.
pub fn dial_delta(cursor: f64, last: f64) -> f64 {
    (cursor - last + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI
}
/// Mask facets without renumbering them, preserving source facet IDs and corner attributes.
pub fn mask_triangle_ranges(rows: &[[u32; 3]], ranges: &[[u32; 2]]) -> Vec<[u32; 3]> {
    let mut output = rows.to_vec();
    mask_triangle_ranges_in_place(&mut output, ranges);
    output
}
/// Apply a visibility mask to an already-owned index buffer without copying positions or facets.
pub fn mask_triangle_ranges_in_place(output: &mut [[u32; 3]], ranges: &[[u32; 2]]) {
    for &[first, last] in ranges {
        if let Some(slice) = output.get_mut(first as usize..=last as usize) {
            for triangle in slice {
                *triangle = [triangle[0]; 3];
            }
        }
    }
}
/// Screen stroke contains a genuine lasso rather than a click's pointer jitter.
pub fn stroke_has_extent(points: impl IntoIterator<Item = V2>, first: V2, slop: f64) -> bool {
    points.into_iter().any(|p| screen_distance(p, first) > slop)
}

/// Stable orthogonal circle axes, using the existing normal's perpendicular convention.
pub fn circle_axes(normal: V3) -> [V3; 2] {
    let axis = if normal[0].abs() < 0.9 {
        [1., 0., 0.]
    } else {
        [0., 1., 0.]
    };
    let u = unit_direction(cross(normal, axis)).unwrap_or([0., 0., 1.]);
    [u, cross(normal, u)]
}
/// Borrowed, neutral corner attributes for a triangle stream.
#[derive(Clone, Copy, Debug)]
pub struct TextureCorners<'a> {
    /// Per-face UV corners, or empty for a default UV.
    pub uvs: &'a [[[f32; 2]; 3]],
    /// Per-face sRGB RGBA corners, or empty for white.
    pub colors: &'a [[[u8; 4]; 3]],
    /// Per-face material indices, or empty for the default material.
    pub materials: &'a [u32],
    /// Material base-color factors, or empty for white.
    pub factors: &'a [[f32; 4]],
}
/// Emit material-grouped position/UV/color corners without copying the source vertex store.
/// Invalid references fail before that corner is emitted; callers discard incomplete output.
///
/// # Errors
/// Returns an error for an invalid material or vertex reference.
pub fn visit_textured_vertices(
    rows: &[[u32; 3]],
    vertex: impl Fn(u32) -> Option<V3>,
    data: TextureCorners<'_>,
    mut emit: impl FnMut(usize, [f32; 5], [u8; 4]),
) -> Result<(), &'static str> {
    let TextureCorners {
        uvs,
        colors,
        materials,
        factors,
    } = data;
    for (face, indices) in rows.iter().enumerate() {
        let material = materials.get(face).copied().unwrap_or(0) as usize;
        if material >= factors.len().max(1) {
            return Err("scan material index out of range");
        }
        let factor = factors.get(material).copied().unwrap_or([1.; 4]);
        for (corner, index) in indices.iter().enumerate() {
            let p = vertex(*index).ok_or("scan vertex index out of range")?;
            let uv = uvs
                .get(face)
                .and_then(|u| u.get(corner))
                .copied()
                .unwrap_or([0.; 2]);
            let color = colors
                .get(face)
                .and_then(|c| c.get(corner))
                .copied()
                .unwrap_or([255; 4]);
            let channel = |c: u8, f: f32| (f32::from(c) * f).round().clamp(0., 255.) as u8;
            let rgba = [
                channel(color[0], factor[0]),
                channel(color[1], factor[1]),
                channel(color[2], factor[2]),
                channel(color[3], factor[3]),
            ];
            emit(
                material,
                [p[0] as f32, p[1] as f32, p[2] as f32, uv[0], 1. - uv[1]],
                rgba,
            );
        }
    }
    Ok(())
}

/// Closest referenced triangle and its distance. Invalid indices are skipped and row IDs
/// remain source IDs; degenerate triangles have infinite distance.
pub fn closest_triangle(
    point: V3,
    rows: &[[u32; 3]],
    mut vertex: impl FnMut(u32) -> Option<V3>,
) -> Option<(f64, usize)> {
    let mut best = None;
    for (index, row) in rows.iter().enumerate() {
        let [Some(a), Some(b), Some(c)] = row.map(&mut vertex) else {
            continue;
        };
        let distance = point_triangle_distance(point, a, b, c);
        if best.is_none_or(|(d, _)| distance < d) {
            best = Some((distance, index));
        }
    }
    best
}
fn point_triangle_distance(p: V3, a: V3, b: V3, c: V3) -> f64 {
    let n = cross(sub(b, a), sub(c, a));
    let Some(nn) = unit_direction(n) else {
        return f64::INFINITY;
    };
    let h = dot(sub(p, a), nn);
    let q = sub(p, mul(nn, h));
    let inside = [(a, b), (b, c), (c, a)]
        .iter()
        .all(|(u, v)| dot(cross(sub(*v, *u), sub(q, *u)), n) >= -1e-12);
    if inside {
        h.abs()
    } else {
        [(a, b), (b, c), (c, a)]
            .iter()
            .map(|(u, v)| segment_distance3(p, *u, *v))
            .fold(f64::INFINITY, f64::min)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cutting_plane_quad_and_offset_share_a_normal() {
        let n = [0., 0., 1.];
        let p = plane_pivot(n, [2., 3., 4.], 9.);
        assert_eq!(p, [2., 3., 9.]);
        for c in plane_square(n, p, 5.).unwrap() {
            assert_eq!(plane_offset(n, c), 9.);
        }
        assert_eq!(
            free_plane_point([0., 0., 20.], [0., 0., -1.], p, n),
            Some([0., 0., 9.])
        );
        assert_eq!(free_plane_point([0., 0., 20.], [1., 0., 0.], p, n), None);
    }
    #[test]
    fn frame_axes_and_gimbal_angles_keep_the_existing_convention() {
        let f = [
            [0., 1., 0., 0.],
            [-1., 0., 0., 0.],
            [0., 0., 1., 0.],
            [5., 6., 7., 1.],
        ];
        assert_eq!(frame_coordinates(&f, [2., 3., 4.]), [3., -2., 4.]);
        let a = frame_euler_xyz(&f);
        assert!((a[2] - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        assert_eq!(directed_axis([-3., 0., 0.], [1., 0., 0.]), [-1., 0., 0.]);
    }
    #[test]
    fn ring_remains_pickable_end_on_and_drag_parameter_wraps() {
        let [x, y] = usable_dial_basis([100., 0.], [30., 0.]).unwrap();
        assert!(y[1].abs() >= 13.);
        let p = dial_point([10., 20.], x, y, 0.7);
        assert!((dial_angle([10., 20.], x, y, p) - 0.7).abs() < 1e-6);
        assert!(dial_hit([10., 20.], x, y, p));
        assert!((dial_delta(-3.1, 3.1) - 0.083185307179586).abs() < 1e-12);
        assert!((axis_drag([5., 0.], [100., 0.], 20.) - 1.).abs() < 1e-12);
        assert_eq!(
            normal_arrow([10., 20.], [10., 20.]),
            [[10., 20.], [10., -132.]]
        );
    }
    #[test]
    fn facet_visibility_and_masks_keep_source_ids() {
        assert_eq!(
            facet_depth([0., 0., 10.], [0., 0., 2.], [0., 0., 1.], false),
            Some(8.)
        );
        assert_eq!(
            facet_depth([0., 0., 10.], [0., 0., 2.], [0., 0., 1.], true),
            Some(-0.125)
        );
        assert_eq!(
            mask_triangle_ranges(&[[0, 1, 2], [2, 3, 0], [4, 5, 6]], &[[1, 1]]),
            vec![[0, 1, 2], [2, 2, 2], [4, 5, 6]]
        );
        assert!(!stroke_has_extent(
            [[0., 0.], [1., 1.], [2., 0.]],
            [0., 0.],
            3.
        ));
        assert!(stroke_has_extent([[0., 0.], [5., 1.]], [0., 0.], 3.));
    }
    #[test]
    fn textured_corner_transfer_keeps_material_seams_uvs_and_colors() {
        let rows = [[0, 1, 2], [2, 1, 0]];
        let positions = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]];
        let uv = [
            [[0., 0.], [1., 0.], [0., 1.]],
            [[0.2, 0.3], [0.4, 0.5], [0.6, 0.7]],
        ];
        let color = [[[255, 100, 20, 255]; 3], [[10, 40, 80, 255]; 3]];
        let mut output = Vec::new();
        visit_textured_vertices(
            &rows,
            |i| positions.get(i as usize).copied(),
            TextureCorners {
                uvs: &uv,
                colors: &color,
                materials: &[0, 1],
                factors: &[[1.; 4], [0.5, 1., 1., 1.]],
            },
            |m, p, c| output.push((m, p, c)),
        )
        .unwrap();
        assert_eq!(output.len(), 6);
        assert_eq!(
            *output.first().unwrap(),
            (0, [0., 0., 0., 0., 1.], [255, 100, 20, 255])
        );
        assert_eq!(
            *output.get(3).unwrap(),
            (1, [0., 1., 0., 0.2, 0.7], [5, 40, 80, 255])
        );
        assert!(visit_textured_vertices(
            &[[99, 0, 0]],
            |i| positions.get(i as usize).copied(),
            TextureCorners {
                uvs: &[],
                colors: &[],
                materials: &[],
                factors: &[]
            },
            |_, _, _| {}
        )
        .is_err());
    }
    #[test]
    fn closest_facet_keeps_row_identity_and_rejects_missing_vertices() {
        let p = [
            [0., 0., 0.],
            [2., 0., 0.],
            [0., 2., 0.],
            [0., 0., 5.],
            [2., 0., 5.],
            [0., 2., 5.],
        ];
        let (distance, row) =
            closest_triangle([0.5, 0.5, 4.], &[[0, 1, 2], [3, 4, 5], [999, 0, 1]], |i| {
                p.get(i as usize).copied()
            })
            .unwrap();
        assert_eq!((distance, row), (1., 1));
        assert_eq!(
            curve_angle([[0., 0., 0.], [1., 0., 0.]], [[0., 0., 0.], [0., 1., 0.]]),
            Some(90.)
        );
    }
}
