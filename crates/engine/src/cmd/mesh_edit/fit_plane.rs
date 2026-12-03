use super::*;
use crate::geom::prelude::*;
use solidcraft_doc::{PlaneRef, apply_vector};
use solidcraft_kernel::api::record::Plane;

#[derive(serde::Serialize, JsonSchema)]
pub(super) struct PlaneResult {
    #[serde(flatten)]
    feature: crate::schema::features::FeatureResult,
    region_triangles: usize,
    rms_mm: f64,
    max_mm: f64,
    fit_report: String,
}

pub(super) fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let id = "mesh.fit_region_plane";
    let args: region::Region = parse(p, id)?;
    let src = source(s, id, args.body.as_deref())?;
    let region = region::members(&args, &src, id, 20.)?;
    let fit = solidcraft_kernel::scan_edit_geometry::fit_plane(&src.mesh.positions, src.mesh.triangle_indices(), &region).map_err(|e| bad(id, e))?;
    let centroid = Vec3::new(fit.origin[0], fit.origin[1], fit.origin[2]);
    let normal = Vec3::new(fit.normal[0], fit.normal[1], fit.normal[2]);
    let rms = fit.rms;
    let maximum = fit.maximum;
    let plane =
        Plane::from_normal(apply_point(&src.frame, centroid), apply_vector(&src.frame, normal)).ok_or_else(|| bad(id, "invalid fitted plane"))?;
    let owner = json!([src.feature, src.index]);
    let mut result = super::super::features::add_feature(
        s,
        &json!({"name":"Fitted scan plane"}),
        FeatureKind::ConstructionPlane { plane: PlaneRef::Custom { plane } },
    )?;
    let feature = result["feature"].as_u64().ok_or_else(|| bad(id, "fitted feature id missing"))?;
    s.doc_mut().metadata.0.insert(alignment::plane::owner_key(feature), owner);
    result["region_triangles"] = json!(region.len());
    result["rms_mm"] = json!(rms);
    result["max_mm"] = json!(maximum);
    result["fit_report"] =
        json!(format!("Fitted a construction plane to {} triangles. RMS deviation {rms:.4} mm; maximum {maximum:.4} mm.", region.len()));
    Ok(result)
}
