use super::{region, *};
use solidcraft_doc::{Operation, apply_vector, point_expr};

#[derive(serde::Serialize, JsonSchema)]
pub(super) struct CylinderResult {
    #[serde(flatten)]
    feature: crate::schema::features::FeatureResult,
    region_triangles: usize,
    radius_mm: f64,
    height_mm: f64,
    rms_mm: f64,
    max_mm: f64,
    fit_report: String,
}

pub(super) fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let id = "mesh.fit_region_cylinder";
    let args: region::Region = parse(p, id)?;
    let src = source(s, id, args.body.as_deref())?;
    let mesh = src.mesh;
    let patch = region::members(&args, &src, id, 65.)?;
    let fit = solidcraft_kernel::scan_edit_geometry::fit_cylinder(&mesh.positions, mesh.triangle_indices(), &patch).map_err(|e| bad(id, e))?;
    let base = Vec3::new(fit.base[0], fit.base[1], fit.base[2]);
    let axis = Vec3::new(fit.axis[0], fit.axis[1], fit.axis[2]);
    let radius = fit.radius;
    let height = fit.height;
    let rms = fit.rms;
    let maximum = fit.maximum;
    let base = apply_point(&src.frame, base);
    let world_axis = apply_vector(&src.frame, axis);
    let kind = FeatureKind::Cylinder {
        base: point_expr(base),
        axis: [world_axis.x, world_axis.y, world_axis.z].map(|v| format!("{v}").into()),
        radius: format!("{radius} mm").into(),
        height: format!("{height} mm").into(),
        operation: Operation::NewBody,
        references: Vec::new(),
    };
    let mut result = super::super::features::add_feature(s, &json!({"name":"Fitted scan cylinder"}), kind)?;
    result["region_triangles"] = json!(patch.len());
    result["radius_mm"] = json!(radius);
    result["height_mm"] = json!(height);
    result["rms_mm"] = json!(rms);
    result["max_mm"] = json!(maximum);
    result["fit_report"] = json!(format!(
        "Fitted a cylinder to {} triangles: radius {radius:.4} mm, height {height:.4} mm. Radial error at vertices: RMS {rms:.4} mm, maximum {maximum:.4} mm.",
        patch.len()
    ));
    Ok(result)
}
