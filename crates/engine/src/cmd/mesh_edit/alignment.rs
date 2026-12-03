//! Fine point-to-point ICP on deterministic samples of the two imported scans.
pub(super) mod coarse;
use super::*;
use solidcraft_doc::{IDENTITY, Mat, is_placement, mat_mul};
#[cfg(test)]
use solidcraft_doc::{apply_vector, rigid};
use std::sync::Arc;

const ID: &str = "mesh.align_scans";
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Params {
    moving: String,
    fixed: String,
    /// Upper limit on rigid refinement steps, 1–100 (default 30).
    iterations: Option<u32>,
}
#[derive(serde::Serialize, JsonSchema)]
pub(super) struct Report {
    moving: String,
    fixed: String,
    rms_before_mm: f64,
    rms_after_mm: f64,
    correspondences: usize,
    iterations: u32,
    align_report: String,
}

// A balanced kd-tree stored in median order directly in the point array.

fn samples(source: &Source<'_>, limit: usize) -> Result<Vec<Vec3>> {
    solidcraft_kernel::scan_edit_geometry::sample_vertices(&source.mesh.positions, source.mesh.triangle_indices(), &source.frame, limit)
        .map(|p| p.into_iter().map(|p| Vec3::new(p[0], p[1], p[2])).collect())
        .map_err(|e| bad(ID, e))
}

// Solve the three rotational normal equations about the centroids. Re-evaluate exact
// Rodrigues rotations each step; the next match pass catches non-improving steps.

#[test]
fn fine_alignment_recovers_a_rigid_scan_transform_and_preserves_reference() {
    let vertices = [Vec3::new(0., 0., 0.), Vec3::new(4., 0., 0.), Vec3::new(0., 5., 0.), Vec3::new(1., 2., 7.)];
    let shift = rigid(Vec3::new(0.14, -0.2, 0.07), Vec3::ZERO, Vec3::new(1., 2., 3.), 0.065);
    let make = |name: &str, transform: &Mat| {
        let p = vertices
            .iter()
            .flat_map(|&p| {
                let v = apply_point(transform, p);
                [v.x, v.y, v.z]
            })
            .collect::<Vec<_>>();
        let n = apply_vector(transform, Vec3::Z);
        MeshData {
            appearance: None,
            name: name.into(),
            positions: p.into(),
            triangles: vec![0, 1, 2, 0, 3, 1, 0, 2, 3, 1, 3, 2].into(),
            color: None,
            corner_normals: (0..12).flat_map(|_| [n.x, n.y, n.z]).collect::<Vec<_>>().into(),
        }
    };
    let mut doc = solidcraft_doc::Document::default();
    let fixed = make("Fixed", &IDENTITY);
    let moving = make("Moving", &shift);
    let feature = doc.add_feature(FeatureKind::MeshImport { file: "proof.stl".into(), meshes: vec![moving, fixed.clone()] }, None).unwrap();
    doc.feature_mut(feature).unwrap().body_names = vec!["Moving".into(), "Fixed".into()];
    let mut s = Session::new(doc);
    s.param_check = crate::schema::ParamCheck::Strict;
    let before = s.doc.to_json();
    let result = s.execute("mesh.align_scans", &json!({"moving":"Moving","fixed":"Fixed"})).unwrap();
    assert!(result["rms_before_mm"].as_f64().unwrap() > 0.1 && result["rms_after_mm"].as_f64().unwrap() < 1e-8, "{result}");
    let FeatureKind::MeshImport { meshes, .. } = &s.doc.feature(feature).unwrap().kind else { panic!() };
    assert_eq!(meshes[1].positions, fixed.positions);
    assert_eq!(meshes[1].triangles, fixed.triangles);
    assert_eq!(meshes[1].corner_normals, fixed.corner_normals);
    for (a, b) in meshes[0].positions.iter().zip(fixed.positions.iter()).chain(meshes[0].corner_normals.iter().zip(fixed.corner_normals.iter())) {
        assert!((a - b).abs() < 1e-8, "{a} {b}");
    }
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(s.doc.to_json(), before);
    for args in [json!({"moving":"Moving","fixed":"Moving"}), json!({"moving":"Moving","fixed":"Fixed","iterations":0})] {
        assert!(s.execute("mesh.align_scans", &args).is_err());
        assert_eq!(s.doc.to_json(), before);
    }
}

mod landmarks;
pub(super) mod plane;
pub(super) use landmarks::{Datum, Landmarks, ResultData, datum, landmarks};

fn apply_world(s: &mut Session, id: &str, name: &str, transform: &Mat) -> Result<()> {
    if !is_placement(transform) {
        return Err(bad(id, "invalid rigid transform"));
    }
    let moving = source(s, id, Some(name))?;
    let frames = s.body_frames();
    if let Some((_, own, _)) = frames.iter().find(|(world, ..)| world == name)
        && frames.iter().filter(|(_, source, _)| source == own).count() > 1
    {
        return Err(bad(id, "the moving scan has shared occurrences; make an independent copy before aligning"));
    }
    let inverse = mat_inverse(&moving.frame).ok_or_else(|| bad(id, "moving scan has a singular placement"))?;
    let local = mat_mul(&mat_mul(&inverse, transform), &moving.frame);
    if !solidcraft_doc::is_identity(&local) {
        plane::move_linked(s, moving.feature, moving.index, transform)?;
        edit(s, id, Some(name), |mesh, _| {
            solidcraft_kernel::scan_edit_geometry::transform_buffers(
                Arc::make_mut(&mut mesh.positions),
                Arc::make_mut(&mut mesh.corner_normals),
                &local,
            )
            .map_err(|e| bad(id, e))?;
            Ok(())
        })?;
    }
    Ok(())
}

pub(super) fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let args: Params = parse(p, ID)?;
    let limit = args.iterations.unwrap_or(30);
    if !(1..=100).contains(&limit) {
        return Err(bad(ID, "iterations must be 1 to 100"));
    }
    let moving = source(s, ID, Some(&args.moving))?;
    let fixed = source(s, ID, Some(&args.fixed))?;
    if (moving.feature, moving.index) == (fixed.feature, fixed.index) {
        return Err(bad(ID, "choose two distinct imported meshes"));
    }

    let points = samples(&moving, 8192)?;
    let target = samples(&fixed, 32768)?;
    let arrays = |p: &Vec3| [p.x, p.y, p.z];
    let result = solidcraft_kernel::scan_edit_geometry::fine_align(
        &points.iter().map(arrays).collect::<Vec<_>>(),
        &target.iter().map(arrays).collect::<Vec<_>>(),
        limit,
    )
    .map_err(|e| bad(ID, e))?;
    let transform = result.transform;
    let initial = result.before;
    let rms = result.after;
    let steps = result.iterations;
    let correspondences = result.correspondences;
    apply_world(s, ID, &args.moving, &transform)?;
    Ok(json!(Report {
        moving: args.moving,
        fixed: args.fixed,
        rms_before_mm: initial,
        rms_after_mm: rms,
        iterations: steps,
        correspondences,
        align_report: format!("Sample RMS {initial:.4} → {rms:.4} mm over {} matches in {steps} iterations.", correspondences)
    }))
}
