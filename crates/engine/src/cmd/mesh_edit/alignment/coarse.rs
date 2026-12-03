use super::*;

const COARSE: &str = "mesh.align_coarse";

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(in crate::cmd::mesh_edit) struct Args {
    moving: String,
    fixed: String,
}

pub(in crate::cmd::mesh_edit) fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let args: Args = parse(p, COARSE)?;
    let moving = source(s, COARSE, Some(&args.moving))?;
    let fixed = source(s, COARSE, Some(&args.fixed))?;
    if (moving.feature, moving.index) == (fixed.feature, fixed.index) {
        return Err(bad(COARSE, "choose two distinct imported meshes"));
    }
    let points = samples(&moving, 8192)?;
    let target = samples(&fixed, 8192)?;
    let arrays = |p: &Vec3| [p.x, p.y, p.z];
    let result = solidcraft_kernel::scan_edit_geometry::coarse_align(
        &points.iter().map(arrays).collect::<Vec<_>>(),
        &target.iter().map(arrays).collect::<Vec<_>>(),
    )
    .map_err(|e| bad(COARSE, e))?;
    let best = result.transform;
    let initial = result.before;
    let rms = result.after;
    let steps = result.iterations;
    let correspondences = result.correspondences;
    apply_world(s, COARSE, &args.moving, &best)?;
    Ok(json!(Report {
        moving: args.moving,
        fixed: args.fixed,
        rms_before_mm: initial,
        rms_after_mm: rms,
        correspondences,
        iterations: steps,
        align_report: format!(
            "Auto alignment sampled RMS {initial:.4} → {rms:.4} mm across {} matches. Check orientation on symmetric scans.",
            correspondences
        )
    }))
}
