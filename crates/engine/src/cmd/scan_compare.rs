//! Directed, unsigned scan-to-scan distances. Every sampled point is compared with
//! the full triangle surface of the reference, independently of its tessellation density.
use super::CommandSpec;
use crate::{
    Result, Session,
    params::bad,
    schema::{TypedContract, output_schema_for},
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use solidcraft_geom::{Mesh, compare::TriangleTree};
use solidcraft_kernel::api::record::Vec3;
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Params {
    body: String,
    reference: String,
    samples: Option<usize>,
    tolerance: Option<f64>,
}
#[derive(Serialize, JsonSchema)]
struct Overlay {
    point: [f64; 3],
    distance_mm: f64,
}
#[derive(Serialize, JsonSchema)]
struct Report {
    body: String,
    reference: String,
    samples: usize,
    tolerance_mm: f64,
    mean_mm: f64,
    rms_mm: f64,
    max_mm: f64,
    coverage_percent: f64,
    overlay: Vec<Overlay>,
}
const ID: &str = "mesh.compare_scans";
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct CadParams {
    body: String,
    reference: String,
    samples: Option<usize>,
    tolerance: Option<f64>,
    signed: Option<bool>,
}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ProbeParams {
    reference: String,
    point: [f64; 3],
    signed: Option<bool>,
}
#[derive(Serialize, JsonSchema)]
struct CadSample {
    point: [f64; 3],
    nearest: [f64; 3],
    distance_mm: f64,
}
#[derive(Serialize, JsonSchema)]
struct CadReport {
    body: String,
    reference: String,
    method: String,
    sign_convention: String,
    requested_samples: usize,
    measured_samples: usize,
    failed_samples: usize,
    measured_coverage_percent: f64,
    within_tolerance_percent: f64,
    tolerance_mm: f64,
    mean_signed_mm: f64,
    mean_absolute_mm: f64,
    rms_mm: f64,
    max_absolute_mm: f64,
    min_mm: f64,
    max_mm: f64,
    samples: Vec<CadSample>,
}
#[derive(Serialize, JsonSchema)]
struct CadProbe {
    reference: String,
    method: String,
    sign_convention: String,
    #[serde(flatten)]
    sample: CadSample,
}
pub(super) static COMMANDS:&[CommandSpec]=&[
    CommandSpec::new("scan.compare_cad", "CAD to Scan Deviation", crate::checked!("scan.compare_cad", compare_cad))
        .icon("inspect").noundo().contract(&TypedContract::<CadParams>::new()).output(output_schema_for::<CadReport>)
        .params("body: scan, reference: exact CAD body; samples 1–4096 (default 512), tolerance mm (default 1), signed? (default true for solids, false for sheets). Area-stratified scan samples use exact trimmed CAD closest-point solves. Signed positive is outside CAD material, negative inside; report explicit failed-sample and tolerance coverage. No mesh approximation of CAD and no continuous maximum-error certificate."),
    CommandSpec::new("scan.probe_cad", "Probe CAD Deviation", crate::checked!("scan.probe_cad", probe_cad))
        .icon("inspect").noundo().contract(&TypedContract::<ProbeParams>::new()).output(output_schema_for::<CadProbe>)
        .params("reference: exact CAD body, point: finite world [x,y,z], signed?; exact trimmed-surface nearest point and signed distance (outside positive, material inside negative). Open sheets support unsigned distance only."),
    CommandSpec::new(ID,"Compare Scans",crate::checked!("mesh.compare_scans",compare_scans)).icon("inspect").noundo().contract(&TypedContract::<Params>::new()).output(output_schema_for::<Report>).params("Unsigned distances from area-stratified samples on body to the full reference triangle surface in world coordinates. tolerance in mm (default 1), samples 1 to 65536 (default 4096). coverage_percent is the fraction within tolerance. Overlay includes up to 512 sampled world points and distances."),
];

fn cad_sign(body: &solidcraft_kernel::Body, requested: Option<bool>, id: &str) -> Result<bool> {
    if body.is_mesh() {
        return Err(bad(id, "the reference must be an exact CAD body, not a scan mesh"));
    }
    let signed = requested.unwrap_or(!body.is_surface());
    if signed && body.is_surface() {
        return Err(bad(id, "an open CAD sheet has no material inside/outside; use signed:false"));
    }
    Ok(signed)
}
fn convention(signed: bool) -> String {
    if signed {
        "positive outside CAD material; negative inside; boundary zero".into()
    } else {
        "unsigned distance to the trimmed CAD boundary".into()
    }
}
fn signed_distance(distance: f64, class: Option<solidcraft_kernel::PointClass>) -> f64 {
    match class {
        Some(solidcraft_kernel::PointClass::Inside) => -distance,
        Some(solidcraft_kernel::PointClass::OnBoundary) => 0.,
        _ => distance,
    }
}
fn compare_cad(s: &mut Session, p: &Value) -> Result<Value> {
    let id = "scan.compare_cad";
    let args: CadParams = serde_json::from_value(p.clone()).map_err(|e| bad(id, e.to_string()))?;
    let count = args.samples.unwrap_or(512);
    if !(1..=4096).contains(&count) {
        return Err(bad(id, "samples must be from 1 through 4096"));
    }
    let tolerance = args.tolerance.unwrap_or(1.);
    if !tolerance.is_finite() || tolerance < 0. {
        return Err(bad(id, "tolerance must be finite and nonnegative"));
    }
    let world = s.world_state()?;
    let scan = world.body(&args.body).filter(|b| b.body.is_mesh()).ok_or_else(|| bad(id, "body must name a scan mesh"))?;
    let cad = world.body(&args.reference).ok_or_else(|| bad(id, "reference CAD body is missing"))?;
    let signed = cad_sign(&cad.body, args.signed, id)?;
    let points = surface_samples(&scan.mesh(), count).map_err(|e| bad(id, e))?;
    if points.len() != count {
        return Err(bad(id, "scan has no measurable triangle surface"));
    }
    let faces: Vec<_> = (0..cad.body.record().faces.len()).collect();
    let edges: Vec<_> = (0..cad.body.record().edges.len()).collect();
    let classes =
        if signed { Some(cad.body.classify_points(&points).map_err(|e| bad(id, format!("CAD material classification failed: {e}")))?) } else { None };
    let solved = solidcraft_kernel::map_on_threads(&points, 16, |point| cad.body.closest_to_point(&faces, &edges, [point.x, point.y, point.z]));
    let mut samples = Vec::with_capacity(count);
    let mut sum = 0.;
    let mut absolute = 0.;
    let mut squares = 0.;
    let mut maximum = 0.0_f64;
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    let mut within = 0;
    for (i, result) in solved.into_iter().enumerate() {
        let Some(Ok(Some(hit))) = result else { continue };
        if !hit.distance.is_finite() || hit.distance < 0. || hit.to.iter().any(|v| !v.is_finite()) {
            continue;
        }
        let class = classes.as_ref().and_then(|v| v.get(i)).copied();
        let distance = signed_distance(hit.distance, class);
        sum += distance;
        absolute += distance.abs();
        squares += distance * distance;
        maximum = maximum.max(distance.abs());
        min = min.min(distance);
        max = max.max(distance);
        within += usize::from(distance.abs() <= tolerance);
        let point = points.get(i).ok_or_else(|| bad(id, "sample identity was lost"))?;
        samples.push(CadSample { point: [point.x, point.y, point.z], nearest: hit.to, distance_mm: distance });
    }
    if samples.is_empty() {
        return Err(bad(id, "the exact CAD closest-point solve could not measure any scan samples"));
    }
    let measured = samples.len();
    Ok(json!(CadReport {
        body: args.body,
        reference: args.reference,
        method: "exact trimmed CAD boundary closest-point solve; sampled scan surface".into(),
        sign_convention: convention(signed),
        requested_samples: count,
        measured_samples: measured,
        failed_samples: count - measured,
        measured_coverage_percent: 100. * measured as f64 / count as f64,
        within_tolerance_percent: 100. * within as f64 / count as f64,
        tolerance_mm: tolerance,
        mean_signed_mm: sum / measured as f64,
        mean_absolute_mm: absolute / measured as f64,
        rms_mm: (squares / measured as f64).sqrt(),
        max_absolute_mm: maximum,
        min_mm: min,
        max_mm: max,
        samples,
    }))
}
fn probe_cad(s: &mut Session, p: &Value) -> Result<Value> {
    let id = "scan.probe_cad";
    let args: ProbeParams = serde_json::from_value(p.clone()).map_err(|e| bad(id, e.to_string()))?;
    if args.point.iter().any(|v| !v.is_finite()) {
        return Err(bad(id, "point must be finite world coordinates"));
    }
    let world = s.world_state()?;
    let cad = world.body(&args.reference).ok_or_else(|| bad(id, "reference CAD body is missing"))?;
    let signed = cad_sign(&cad.body, args.signed, id)?;
    let faces: Vec<_> = (0..cad.body.record().faces.len()).collect();
    let edges: Vec<_> = (0..cad.body.record().edges.len()).collect();
    let hit = cad
        .body
        .closest_to_point(&faces, &edges, args.point)
        .map_err(|e| bad(id, e.to_string()))?
        .ok_or_else(|| bad(id, "CAD closest-point solve found no boundary"))?;
    if !hit.distance.is_finite() || hit.distance < 0. || hit.to.iter().any(|v| !v.is_finite()) {
        return Err(bad(id, "CAD closest-point solve returned an invalid distance"));
    }
    let class = if signed {
        Some(cad.body.classify_point(Vec3::new(args.point[0], args.point[1], args.point[2])).map_err(|e| bad(id, e.to_string()))?)
    } else {
        None
    };
    Ok(json!(CadProbe {
        reference: args.reference,
        method: "exact trimmed CAD boundary closest-point solve".into(),
        sign_convention: convention(signed),
        sample: CadSample { point: args.point, nearest: hit.to, distance_mm: signed_distance(hit.distance, class) }
    }))
}

fn surface_samples(mesh: &Mesh, count: usize) -> std::result::Result<Vec<Vec3>, &'static str> {
    solidcraft_kernel::scan_edit_geometry::surface_samples(
        mesh.triangle_indices(),
        |i| mesh.positions.get(i as usize).map(|p| [p.x, p.y, p.z]),
        count,
    )
    .map(|points| points.into_iter().map(|p| Vec3::new(p[0], p[1], p[2])).collect())
}

fn compare_scans(s: &mut Session, p: &Value) -> Result<Value> {
    let a: Params = serde_json::from_value(p.clone()).map_err(|e| bad(ID, e.to_string()))?;
    let count = a.samples.unwrap_or(4096);
    let tolerance = a.tolerance.unwrap_or(1.0);
    if !(1..=65536).contains(&count) {
        return Err(bad(ID, "samples must be from 1 through 65536"));
    }
    if !tolerance.is_finite() || tolerance < 0. {
        return Err(bad(ID, "tolerance must be a finite nonnegative distance"));
    }
    if a.body == a.reference {
        return Err(bad(ID, "select two different scans"));
    }
    let state = s.world_state()?;
    let get = |n: &str| state.body(n).filter(|b| b.body.is_mesh()).map(|b| b.mesh()).ok_or_else(|| bad(ID, format!("select an imported scan: {n}")));
    let source = get(&a.body)?;
    let reference = get(&a.reference)?;
    let points = surface_samples(&source, count).map_err(|e| bad(ID, e))?;
    if points.len() != count {
        return Err(bad(ID, "source scan has no measurable surface area"));
    }
    let tree = TriangleTree::new(&reference);
    if tree.is_empty() {
        return Err(bad(ID, "reference scan has no triangles"));
    }
    let distances = solidcraft_kernel::map_on_threads(&points, 16, |p| tree.nearest(*p).map(|(d, _)| d));
    let mut sum = 0.;
    let mut squares = 0.;
    let mut max = 0.0_f64;
    let mut covered = 0;
    let mut overlay = Vec::new();
    let cap = count.min(512);
    for (i, dist) in distances.into_iter().enumerate() {
        let d = dist.flatten().ok_or_else(|| bad(ID, "could not measure a sample on the reference scan"))?;
        sum += d;
        squares += d * d;
        max = max.max(d);
        if d <= tolerance {
            covered += 1;
        }
        if (i + 1) * cap / count != i * cap / count {
            let p = points[i];
            overlay.push(Overlay { point: [p.x, p.y, p.z], distance_mm: d });
        }
    }
    Ok(json!(Report {
        body: a.body,
        reference: a.reference,
        samples: count,
        tolerance_mm: tolerance,
        mean_mm: sum / count as f64,
        rms_mm: (squares / count as f64).sqrt(),
        max_mm: max,
        coverage_percent: 100. * covered as f64 / count as f64,
        overlay
    }))
}

#[cfg(test)]
mod tests {
    use crate::{
        Session,
        doc::{Document, FeatureKind, MeshData},
    };
    use serde_json::json;
    #[test]
    fn unsigned_scan_deviation_uses_triangle_interiors_with_world_units() {
        let mut doc = Document::default();
        let patch = |name: &str, z: f64| MeshData {
            appearance: None,
            name: name.into(),
            positions: vec![0., 0., z, 12., 0., z, 0., 8., z].into(),
            triangles: vec![0, 1, 2].into(),
            color: None,
            corner_normals: Default::default(),
        };
        doc.add_feature(FeatureKind::MeshImport { file: "pair.obj".into(), meshes: vec![patch("Source", 3.), patch("Reference", 0.)] }, None)
            .unwrap();
        doc.features[0].body_names = vec!["Source".into(), "Reference".into()];
        let mut s = Session::new(doc);
        let original = s.doc.to_json();
        for (tol, expected) in [(2.5, 0.), (3.5, 100.)] {
            let r = s.execute("mesh.compare_scans", &json!({"body":"Source","reference":"Reference","samples":768,"tolerance":tol})).unwrap();
            for k in ["mean_mm", "rms_mm", "max_mm"] {
                assert!((r[k].as_f64().unwrap() - 3.).abs() < 1e-9);
            }
            assert_eq!(r["samples"], 768);
            assert_eq!(r["overlay"].as_array().unwrap().len(), 512);
            assert_eq!(r["coverage_percent"].as_f64().unwrap(), expected);
        }
        assert_eq!(original, s.doc.to_json());
    }
    #[test]
    fn exact_cad_probe_reports_signed_trimmed_boundary_distance() {
        let mut s = Session::new(Document::default());
        s.execute("solid.box", &json!({"length":10,"width":10,"height":10,"corner":[0,0,0],"body_name":"CAD"})).unwrap();
        let before = s.doc.to_json();
        for (point, expected) in [([5., 5., 12.], 2.), ([5., 5., 5.], -5.), ([12., 13., 5.], 13.0_f64.sqrt()), ([5., 5., 10.], 0.)] {
            let report = s.execute("scan.probe_cad", &json!({"reference":"CAD","point":point})).unwrap();
            assert!((report["distance_mm"].as_f64().unwrap() - expected).abs() < 1e-6, "{report}");
        }
        let unsigned = s.execute("scan.probe_cad", &json!({"reference":"CAD","point":[5.,5.,5.],"signed":false})).unwrap();
        assert!((unsigned["distance_mm"].as_f64().unwrap() - 5.).abs() < 1e-6);
        assert_eq!(before, s.doc.to_json());
    }
    #[test]
    fn sampled_exact_cad_deviation_reports_coverage_and_preserves_document() {
        let mut doc = Document::default();
        doc.add_feature(
            FeatureKind::MeshImport {
                file: "safe.obj".into(),
                meshes: vec![MeshData {
                    name: "Scan".into(),
                    positions: vec![2., 2., 12., 8., 2., 12., 2., 8., 12.].into(),
                    triangles: vec![0, 1, 2].into(),
                    color: None,
                    appearance: None,
                    corner_normals: Default::default(),
                }],
            },
            None,
        )
        .unwrap();
        doc.features[0].body_names = vec!["Scan".into()];
        let mut s = Session::new(doc);
        s.execute("solid.box", &json!({"length":10,"width":10,"height":10,"corner":[0,0,0],"body_name":"CAD"})).unwrap();
        let before = s.doc.to_json();
        for (tolerance, expected) in [(1., 0.), (3., 100.)] {
            let r = s.execute("scan.compare_cad", &json!({"body":"Scan","reference":"CAD","samples":32,"tolerance":tolerance})).unwrap();
            assert_eq!(r["measured_samples"], 32);
            assert_eq!(r["failed_samples"], 0);
            assert_eq!(r["within_tolerance_percent"], expected);
            assert!((r["rms_mm"].as_f64().unwrap() - 2.).abs() < 1e-6, "{r}");
        }
        assert!(s.execute("scan.compare_cad", &json!({"body":"Scan","reference":"Scan"})).is_err());
        assert!(s.execute("scan.compare_cad", &json!({"body":"Scan","reference":"CAD","samples":4097})).is_err());
        assert_eq!(before, s.doc.to_json());
    }
}
