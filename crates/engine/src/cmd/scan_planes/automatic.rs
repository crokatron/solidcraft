use super::*;
use std::collections::HashMap;
const ID: &str = "mesh.auto_sections";
#[derive(Default, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Axis {
    #[default]
    Auto,
    X,
    Y,
    Z,
}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Args {
    body: Option<String>,
    #[serde(default)]
    axis: Axis,
    count: Option<usize>,
    offsets: Option<Vec<f64>>,
    tolerance: Option<f64>,
    name: Option<String>,
    /// Join the ends of each open, non-collinear contour with a straight sketch edge.
    #[serde(default)]
    close_open: bool,
}
#[derive(Serialize, JsonSchema)]
struct Profile {
    feature: u64,
    name: String,
    offset: f64,
    curves: usize,
    closing_edges: usize,
    closed_profiles: usize,
    sampled_points: usize,
    max_fit_error_mm: f64,
    rms_fit_error_mm: f64,
    fitting_metric: String,
    curve_families: Vec<String>,
}
#[derive(Serialize, JsonSchema)]
pub(super) struct Output {
    axis: [f64; 3],
    profiles: Vec<Profile>,
    skipped_offsets: Vec<f64>,
    sections_report: String,
    sampled_points: usize,
    max_fit_error_mm: f64,
    rms_fit_error_mm: f64,
}

/// Stratified triangle samples weight the measured surface and avoid unused import vertices.
/// Robust end quantiles avoid putting the first and last profiles on isolated scanner debris.
fn stations(src: &mesh_edit::Source<'_>, args: &Args, count: usize) -> Result<(Vec3, Vec<f64>)> {
    let axis = match args.axis {
        Axis::Auto => None,
        Axis::X => Some(0),
        Axis::Y => Some(1),
        Axis::Z => Some(2),
    };
    solidcraft_kernel::scan_edit_geometry::section_stations(
        &src.mesh.positions,
        src.mesh.triangle_rows(),
        &src.frame,
        axis,
        args.offsets.as_ref(),
        count,
    )
    .map(|(p, o)| (Vec3::new(p[0], p[1], p[2]), o))
    .map_err(|e| bad(ID, e))
}

/// Trace the actual intersection graph. Stop at open ends and branches, without bridging scan gaps.
use solidcraft_kernel::scan_edit_geometry::FitErrors;
#[cfg(test)]
fn simplify(path: &[usize], pts: &[Vec3], tol: f64) -> Vec<usize> {
    solidcraft_kernel::scan_edit_geometry::simplify_section(path, &pts.iter().map(|p| [p.x, p.y, p.z]).collect::<Vec<_>>(), tol).unwrap()
}
fn make_sketch(
    src: &mesh_edit::Source<'_>,
    axis: Vec3,
    offset: f64,
    tol: f64,
    close_open: bool,
) -> Result<Option<(FeatureKind, usize, usize, FitErrors)>> {
    let (plane, _) = cutting_plane(Principal::XY, Some([axis.x, axis.y, axis.z]), offset, ID)?;
    let (pts, edges) = match src.mesh.section_scan_plane(equation(&src.frame, axis, offset)) {
        Ok(v) => v,
        Err(e) if e.to_string().contains("no section segments") => return Ok(None),
        Err(e) => return Err(bad(ID, e.to_string())),
    };
    let neutral_plane = solidcraft_kernel::scan_edit_geometry::cutting_plane(2, Some([axis.x, axis.y, axis.z]), offset).map_err(|e| bad(ID, e))?;
    let pts = solidcraft_kernel::scan_edit_geometry::world_points(&src.frame, &pts);
    let (curves, closing_edges, errors) =
        solidcraft_kernel::scan_edit_geometry::section_profiles(&pts, &edges, &neutral_plane, tol, close_open).map_err(|e| bad(ID, e))?;
    let count = curves.len();
    let mut sketch = Sketch::new();
    let mut ids = HashMap::new();
    let mut batch = sketch.batch();
    for curve in curves {
        match curve {
            solidcraft_kernel::scan_edit_geometry::SectionCurve::Circle { center, radius } => {
                let c = batch.add_point(solidcraft_kernel::api::record::Vec2::new(center[0], center[1]), None)?;
                batch.add_curve(CurveKind::Circle { c, r: radius }, None)?;
            }
            solidcraft_kernel::scan_edit_geometry::SectionCurve::Line { ends: source_ids, points: pair } => {
                let mut ends = [0; 2];
                for (i, p) in pair.into_iter().enumerate() {
                    let key = source_ids[i];
                    ends[i] = if let Some(&id) = ids.get(&key) {
                        id
                    } else {
                        let id = batch.add_point(solidcraft_kernel::api::record::Vec2::new(p[0], p[1]), None)?;
                        ids.insert(key, id);
                        id
                    };
                }
                batch.add_curve(CurveKind::Line { a: ends[0], b: ends[1] }, None)?;
            }
        }
    }
    drop(batch);
    Ok(Some((FeatureKind::Sketch { plane: PlaneRef::Custom { plane }, sketch }, count, closing_edges, errors)))
}
pub(super) fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let args: Args = serde_json::from_value(p.clone()).map_err(|e| bad(ID, e.to_string()))?;
    let count = args.count.unwrap_or(5);
    let tol = args.tolerance.unwrap_or(0.05);
    if !(1..=32).contains(&count) || !tol.is_finite() || tol < 0. {
        return Err(bad(ID, "choose 1 to 32 sections and a nonnegative tolerance"));
    }
    let src = mesh_edit::source(s, ID, args.body.as_deref())?;
    let (axis, offsets) = stations(&src, &args, count)?;
    let mut prepared = Vec::new();
    let mut skipped = Vec::new();
    for offset in offsets {
        if let Some((kind, n, closing_edges, errors)) = make_sketch(&src, axis, offset, tol, args.close_open)? {
            prepared.push((offset, kind, n, closing_edges, errors));
        } else {
            skipped.push(offset);
        }
    }
    if prepared.is_empty() {
        return Err(bad(ID, "none of the stations intersect the scan"));
    }
    let mut profiles = Vec::new();
    let comp = s.active_component;
    let base = args.name.as_deref().map(str::trim).filter(|v| !v.is_empty()).unwrap_or("Scan Profile");
    let mut number = 1usize;
    for (offset, mut kind, curves, closing_edges, errors) in prepared {
        super::super::component::to_active_frame(s, &mut kind);
        let name = loop {
            let candidate = format!("{base} {number}");
            number += 1;
            if !s.doc.features.iter().any(|f| f.name == candidate) {
                break candidate;
            }
        };
        let feature = s.doc_mut().add_feature(kind, Some(&name))?;
        let f = s.doc_mut().feature_mut(feature).ok_or_else(|| bad(ID, "new profile is missing"))?;
        f.component = comp;
        profiles.push(Profile {
            feature,
            name: f.name.clone(),
            offset,
            curves,
            closing_edges,
            closed_profiles: 0,
            sampled_points: errors.points,
            max_fit_error_mm: errors.max,
            rms_fit_error_mm: errors.rms(),
            fitting_metric: "line spans: original section vertex distances; circles: radial vertex RMS and maximum over source segment interiors; artificial closing edges have no source data".into(),
            curve_families: errors.families,
        });
    }
    s.refresh();
    let mut closed = 0;
    for row in &mut profiles {
        if let Some(e) = s.model.result(row.feature).and_then(|r| r.error.as_ref()) {
            return Err(bad(ID, e));
        }
        if let Some(sk) = s.model.state().sketch(row.feature) {
            row.closed_profiles = sk.profiles.len();
            closed += sk.profiles.len();
        }
    }
    let added: usize = profiles.iter().map(|p| p.closing_edges).sum();
    let max_error = profiles.iter().map(|profile| profile.max_fit_error_mm).fold(0.0_f64, f64::max);
    let sampled_points = profiles.iter().map(|profile| profile.sampled_points).sum::<usize>();
    let rms_error = if sampled_points == 0 {
        0.
    } else {
        (profiles.iter().map(|profile| profile.rms_fit_error_mm.powi(2) * profile.sampled_points as f64).sum::<f64>() / sampled_points as f64).sqrt()
    };
    let sections_report = format!(
        "Created {} editable section sketches with {closed} closed profiles. Added {added} straight closing edges. Skipped {} empty stations. Maximum measured fit error {max_error:.4} mm; RMS vertex error {rms_error:.4} mm over {sampled_points} points. Lines and conservatively recognised full circles; unmeasured gaps remain open unless closure was requested.",
        profiles.len(),
        skipped.len()
    );
    Ok(json!(Output {
        axis: [axis.x, axis.y, axis.z],
        profiles,
        skipped_offsets: skipped,
        sections_report,
        sampled_points,
        max_fit_error_mm: max_error,
        rms_fit_error_mm: rms_error
    }))
}

#[cfg(test)]
mod fit_error_tests {
    use super::*;
    #[test]
    fn noisy_line_error_uses_all_original_points_and_keeps_corner_and_gap() {
        let points = vec![Vec3::new(0., 0., 0.), Vec3::new(1., 0.03, 0.), Vec3::new(2., -0.04, 0.), Vec3::new(3., 0., 0.), Vec3::new(3., 2., 0.)];
        let original = vec![0, 1, 2, 3, 4];
        let kept = simplify(&original, &points, 0.05);
        assert_eq!(kept, vec![0, 3, 4]);
        let mut errors = FitErrors::default();
        errors.measure_section(&original, &kept, &points.iter().map(|p| [p.x, p.y, p.z]).collect::<Vec<_>>()).unwrap();
        assert_eq!(errors.points, 5);
        assert!((errors.max - 0.04).abs() < 1e-12);
        assert!((errors.rms() - (0.0025_f64 / 5.).sqrt()).abs() < 1e-12);
        // A second disconnected chain has its own correspondence and contributes no gap span.
        let mut separated = FitErrors::default();
        separated.measure_section(&[0, 1], &[0, 1], &points.iter().map(|p| [p.x, p.y, p.z]).collect::<Vec<_>>()).unwrap();
        separated.measure_section(&[3, 4], &[3, 4], &points.iter().map(|p| [p.x, p.y, p.z]).collect::<Vec<_>>()).unwrap();
        assert_eq!(separated.points, 4);
        assert_eq!(separated.max, 0.);
    }
    #[test]
    fn closed_section_keeps_hole_and_reports_zero_for_unsimplified_samples() {
        let points = vec![Vec3::new(0., 0., 0.), Vec3::new(3., 0., 0.), Vec3::new(3., 2., 0.), Vec3::new(0., 2., 0.)];
        let ring = vec![0, 1, 2, 3, 0];
        let kept = simplify(&ring, &points, 0.01);
        assert_eq!(kept.first(), kept.last());
        assert_eq!(kept.len(), 5);
        let mut errors = FitErrors::default();
        errors.measure_section(&ring, &kept, &points.iter().map(|p| [p.x, p.y, p.z]).collect::<Vec<_>>()).unwrap();
        assert_eq!(errors.points, 4);
        assert_eq!(errors.max, 0.);
        assert_eq!(errors.rms(), 0.);
    }
}
