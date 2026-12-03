use super::*;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Args {
    body: String,
    /// Ordered inclusive ranges of original source triangle indices.
    ranges: Vec<[u32; 2]>,
    /// Token from `document.revision` at which the mask was generated.
    revision: u64,
}
fn apply(s: &mut Session, p: &Value, id: &str, isolate: bool) -> Result<Value> {
    let args: Args = parse(p, id)?;
    if args.revision != s.design_revision() {
        return Err(bad(id, "the design changed; draw the lasso again"));
    }
    edit(s, id, Some(&args.body), |m, _| m.retain_scan_facets(&args.ranges, isolate).map_err(|e| bad(id, e.to_string())))
}
pub(super) fn delete(s: &mut Session, p: &Value) -> Result<Value> {
    apply(s, p, "mesh.delete_facets", false)
}
pub(super) fn isolate(s: &mut Session, p: &Value) -> Result<Value> {
    apply(s, p, "mesh.isolate_facets", true)
}

pub(super) fn append(ranges: &mut Vec<[u32; 2]>, id: u32) {
    if let Some(last) = ranges.last_mut()
        && last[1].checked_add(1) == Some(id)
    {
        last[1] = id
    } else {
        ranges.push([id, id])
    }
}

/// Scanline intervals give a winding-even-odd polygon test
/// whose cost per tested facet is independent of the number of lasso vertices.
pub(super) struct Screen(solidcraft_kernel::scan_edit_geometry::Screen);
impl Screen {
    pub(super) fn new(poly: &[[f64; 2]]) -> Result<Self> {
        solidcraft_kernel::scan_edit_geometry::Screen::new(poly).map(Self).map_err(|e| bad("mesh.lasso", e))
    }
    pub(super) fn cell(&self, p: [f64; 3]) -> Option<usize> {
        self.0.cell(p)
    }
}

#[cfg(test)]
use solidcraft_kernel::scan_edit_geometry::{Candidate, remove_occluded};

#[test]
fn tilted_subpixel_facets_select_the_entire_front_layer() {
    let n = 128usize;
    let mut projected = Vec::new();
    let mut faces = Vec::new();
    for layer in 0..2 {
        let base = projected.len() as u32;
        for y in 0..=n {
            for x in 0..=n {
                let (x, y) = (x as f64 * 0.045, y as f64 * 0.045);
                projected.push([x, y, 1. + 0.37 * x + 0.25 * y + layer as f64 * 3.]);
            }
        }
        for y in 0..n {
            for x in 0..n {
                let a = base + (y * (n + 1) + x) as u32;
                let b = a + 1;
                let c = b + n as u32 + 1;
                faces.extend([[a, b, c], [a, c, c - 1]]);
            }
        }
    }
    let mut candidates = faces
        .iter()
        .enumerate()
        .map(|(facet, t)| {
            let [a, b, c] = t.map(|id| projected[id as usize]);
            Candidate { facet: facet as u32, center: std::array::from_fn(|k| (a[k] + b[k] + c[k]) / 3.), hidden: false }
        })
        .collect::<Vec<_>>();
    remove_occluded(&mut candidates, &projected, &faces, &[]).unwrap();
    let front = (2 * n * n) as u32;
    assert!(candidates.iter().all(|c| c.hidden == (c.facet >= front)));
}

impl Session {
    /// Source lasso ranges to full-resolution display primitive ids. The importer drops
    /// repeated-position corners but keeps collinear, distinct-position triangles.
    pub fn scan_facet_display_indices(&self, body: &str, ranges: &[[u32; 2]]) -> Result<Vec<u32>> {
        let src = source(self, "mesh.lasso", Some(body))?;
        solidcraft_kernel::scan_edit_geometry::display_facet_indices(&src.mesh.positions, src.mesh.triangle_rows(), ranges)
            .map_err(|e| bad("mesh.lasso", e))
    }
    /// Evenly sampled world triangles of the resulting replace/add/subtract mask.
    pub fn scan_facet_preview(&self, body: &str, ranges: &[[u32; 2]]) -> Result<Vec<[Vec3; 3]>> {
        let src = source(self, "mesh.lasso", Some(body))?;
        solidcraft_kernel::scan_edit_geometry::preview_facets(&src.mesh.positions, src.mesh.triangle_rows(), &src.frame, ranges)
            .map(|rows| rows.into_iter().map(|t| t.map(|p| Vec3::new(p[0], p[1], p[2]))).collect())
            .map_err(|e| bad("mesh.lasso", e))
    }
    pub fn mesh_source_facet_ranges(&self, body: &str, indices: &[u32]) -> Result<Vec<[u32; 2]>> {
        let src = source(self, "mesh.lasso", Some(body))?;
        solidcraft_kernel::scan_edit_geometry::source_facet_ranges(&src.mesh.positions, src.mesh.triangle_rows(), indices)
            .map_err(|e| bad("mesh.lasso", e))
    }
    /// Project returns logical screen x/y and a screen-affine depth increasing away from the eye.
    /// Use view depth for parallel cameras and negative reciprocal view depth for perspective.
    pub fn lasso_scan_facets(
        &self,
        body: &str,
        project: impl Fn(Vec3) -> Option<[f64; 3]>,
        polygon: &[[f64; 2]],
        visible_only: bool,
    ) -> Result<(Vec<[u32; 2]>, usize, Vec<[Vec3; 3]>)> {
        self.lasso_scan_facets_excluding(body, project, polygon, visible_only, &[])
    }

    /// Lasso editable source facets while excluding validated hidden-region ranges from
    /// both selection and depth occlusion. The returned IDs remain source facet indices.
    pub fn lasso_scan_facets_excluding(
        &self,
        body: &str,
        project: impl Fn(Vec3) -> Option<[f64; 3]>,
        polygon: &[[f64; 2]],
        visible_only: bool,
        excluded: &[[u32; 2]],
    ) -> Result<(Vec<[u32; 2]>, usize, Vec<[Vec3; 3]>)> {
        let src = source(self, "mesh.lasso", Some(body))?;
        solidcraft_kernel::scan_edit_geometry::lasso_facets(
            &src.mesh.positions,
            src.mesh.triangle_rows(),
            &src.frame,
            |p| project(Vec3::new(p[0], p[1], p[2])),
            polygon,
            visible_only,
            excluded,
        )
        .map(|(ranges, count, rows)| (ranges, count, rows.into_iter().map(|t| t.map(|p| Vec3::new(p[0], p[1], p[2]))).collect()))
        .map_err(|e| bad("mesh.lasso", e))
    }
}

#[test]
fn hidden_front_facets_do_not_occlude_the_visible_back_layer() {
    let projected = [[0., 0., 1.], [3., 0., 1.], [0., 3., 1.], [0., 0., 2.], [3., 0., 2.], [0., 3., 2.]];
    let faces = [[0, 1, 2], [3, 4, 5]];
    let back = Candidate { facet: 1, center: [1., 1., 2.], hidden: false };
    let mut ordinary = [back];
    remove_occluded(&mut ordinary, &projected, &faces, &[]).unwrap();
    assert!(ordinary[0].hidden);
    let mut shown = [back];
    remove_occluded(&mut shown, &projected, &faces, &[[0, 0]]).unwrap();
    assert!(!shown[0].hidden, "a hidden region cannot block picking the scan behind it");
    assert_eq!(shown[0].facet, 1, "source facet IDs remain unchanged");
}
