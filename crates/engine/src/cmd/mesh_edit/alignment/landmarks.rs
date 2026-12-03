use super::*;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(in crate::cmd::mesh_edit) struct Landmarks {
    moving: String,
    fixed: String,
    moving_points: [[f64; 3]; 3],
    fixed_points: [[f64; 3]; 3],
}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(in crate::cmd::mesh_edit) struct Datum {
    moving: String,
    origin: [f64; 3],
    x_point: [f64; 3],
    xy_point: [f64; 3],
}
#[derive(serde::Serialize, JsonSchema)]
pub(in crate::cmd::mesh_edit) struct ResultData {
    moving: String,
    rms_before_mm: f64,
    rms_after_mm: f64,
    align_report: String,
}
fn triple(raw: [[f64; 3]; 3], id: &str) -> Result<[Vec3; 3]> {
    if !raw.iter().flatten().all(|v| v.is_finite() && v.abs() <= 1e9) {
        return Err(bad(id, "landmarks must be finite world positions within the model bounds"));
    }
    Ok(raw.map(|[x, y, z]| Vec3::new(x, y, z)))
}
/// Columns are the X direction, in-plane Y and their right-handed normal. Reject a
/// nearly collinear triple relative to its longest edge before any source edit.
#[cfg(test)]
fn basis(points: [Vec3; 3], id: &str) -> Result<Mat> {
    solidcraft_kernel::scan_edit_geometry::landmark_frame(points.map(|p| [p.x, p.y, p.z])).map_err(|e| bad(id, e))
}

fn error(points: [Vec3; 3], targets: [Vec3; 3], m: &Mat) -> f64 {
    solidcraft_kernel::scan_edit_geometry::landmark_error(points.map(|p| [p.x, p.y, p.z]), targets.map(|p| [p.x, p.y, p.z]), m)
        .unwrap_or(f64::INFINITY)
}

/// Three noncollinear pairs span two planes. Map their oriented normals, then solve
/// the remaining in-plane rotation by 2-D orthogonal Procrustes about each centroid.
fn fit(points: [Vec3; 3], targets: [Vec3; 3], id: &str) -> Result<Mat> {
    solidcraft_kernel::scan_edit_geometry::landmark_fit(points.map(|p| [p.x, p.y, p.z]), targets.map(|p| [p.x, p.y, p.z])).map_err(|e| bad(id, e))
}
#[test]
fn exact_and_noisy_landmarks_and_datum() {
    let id = "test";
    let points = [Vec3::ZERO, Vec3::new(4., 0., 0.), Vec3::new(0., 5., 0.)];
    let moved = rigid(Vec3::new(61., -45., 18.), Vec3::ZERO, Vec3::new(1., 2., 3.), 2.7);
    let targets = points.map(|v| apply_point(&moved, v));
    let fit_matrix = fit(points, targets, id).unwrap();
    assert!(error(points, targets, &fit_matrix) < 1e-11 && is_placement(&fit_matrix));
    let mut noisy = targets;
    noisy[2].x += 0.3;
    let trial = fit(points, noisy, id).unwrap();
    assert!(error(points, noisy, &trial) < error(points, noisy, &moved));
    assert!(basis([Vec3::ZERO, Vec3::X, Vec3::X * 2.], id).is_err());
    let datum = mat_inverse(&basis(targets, id).unwrap()).unwrap();
    assert!(error(targets, points, &datum) < 1e-11);
}

pub(in crate::cmd::mesh_edit) fn landmarks(s: &mut Session, p: &Value) -> Result<Value> {
    let id = "mesh.align_landmarks";
    let args: Landmarks = parse(p, id)?;
    let moving = source(s, id, Some(&args.moving))?;
    let fixed = source(s, id, Some(&args.fixed))?;
    if (moving.feature, moving.index) == (fixed.feature, fixed.index) {
        return Err(bad(id, "choose two distinct imported meshes"));
    }
    let points = triple(args.moving_points, id)?;
    let targets = triple(args.fixed_points, id)?;
    let transform = fit(points, targets, id)?;
    let before = error(points, targets, &IDENTITY);
    let after = error(points, targets, &transform);
    apply_world(s, id, &args.moving, &transform)?;
    Ok(json!(ResultData {
        moving: args.moving,
        rms_before_mm: before,
        rms_after_mm: after,
        align_report: format!("Aligned three landmark pairs. RMS {before:.4} → {after:.4} mm.")
    }))
}
pub(in crate::cmd::mesh_edit) fn datum(s: &mut Session, p: &Value) -> Result<Value> {
    let id = "mesh.align_datum";
    let args: Datum = parse(p, id)?;
    let points = triple([args.origin, args.x_point, args.xy_point], id)?;
    let result = solidcraft_kernel::scan_edit_geometry::datum_align(points.map(|p| [p.x, p.y, p.z])).map_err(|e| bad(id, e))?;
    let transform = result.transform;
    let before = result.before;
    let after = result.after;
    apply_world(s, id, &args.moving, &transform)?;
    Ok(json!(ResultData {
        moving: args.moving,
        rms_before_mm: before,
        rms_after_mm: after,
        align_report: format!("Placed the scan on the global origin, positive X axis and XY plane. Datum RMS {after:.4} mm.")
    }))
}
