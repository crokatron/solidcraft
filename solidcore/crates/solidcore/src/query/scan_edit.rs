//! Editable scan operations over shared, portable buffers. All geometry and incidence work
//! lives here; applications retain document state and delegate through their kernel adapter.
use crate::Vec3;
use cad_values::scan::{MeshAppearance, MeshBuffers};
use std::ops::{Deref, DerefMut};
mod appearance;
mod display_appearance;
pub use appearance::AppearanceBuilder;
pub use display_appearance::evaluated_triangles;
mod cleanup;
mod remesh;
mod repair;
pub use cleanup::{ScanSegmentation, ScanTopology};
/// Operation errors without document/UI ownership.
pub type Result<T> = std::result::Result<T, String>;
/// Borrowed coordinate triples and source-facet indices validated by [`checked_arrays`].
pub type ScanArrays<'a> = (&'a [[f64; 3]], &'a [[u32; 3]]);

fn at<T>(values: &[T], index: usize) -> Result<&T> {
    values
        .get(index)
        .ok_or_else(|| "invalid scan buffer index".into())
}

fn at_mut<T>(values: &mut [T], index: usize) -> Result<&mut T> {
    values
        .get_mut(index)
        .ok_or_else(|| "invalid scan buffer index".into())
}

fn gather3<T: Copy>(values: &[T], [a, b, c]: [u32; 3]) -> Result<[T; 3]> {
    Ok([
        *at(values, a as usize)?,
        *at(values, b as usize)?,
        *at(values, c as usize)?,
    ])
}
/// Shared scan editor. Cloning shares source arrays and image bytes until an edit changes them.
#[derive(Clone)]
pub struct MeshEditor {
    data: MeshBuffers,
}
type MeshData = MeshEditor;
impl MeshEditor {
    /// Begin an edit without copying source arrays.
    pub fn new(data: MeshBuffers) -> Self {
        Self { data }
    }
    /// Return edited buffers for the owning document to commit atomically.
    pub fn into_buffers(self) -> MeshBuffers {
        self.data
    }
}
impl Deref for MeshEditor {
    type Target = MeshBuffers;
    fn deref(&self) -> &Self::Target {
        &self.data
    }
}
impl DerefMut for MeshEditor {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.data
    }
}
/// Validate complete finite arrays, source indices, normal count and authored channels.
/// Returned slices borrow the original allocations and never copy a scan.
pub fn checked_arrays<'a>(
    positions: &'a [f64],
    triangles: &'a [u32],
    normals: &[f64],
    appearance: Option<&MeshAppearance>,
) -> Result<ScanArrays<'a>> {
    let points: &[[f64; 3]] =
        bytemuck::try_cast_slice(positions).map_err(|_| "invalid scan coordinate buffer")?;
    let faces: &[[u32; 3]] =
        bytemuck::try_cast_slice(triangles).map_err(|_| "invalid scan facet buffer")?;
    if faces.is_empty()
        || points.len() > u32::MAX as usize
        || positions.iter().any(|x| !x.is_finite())
        || triangles.iter().any(|&i| i as usize >= points.len())
        || (!normals.is_empty() && faces.len().checked_mul(9) != Some(normals.len()))
    {
        return Err("expected a finite, indexed triangle mesh".into());
    }
    if let Some(appearance) = appearance {
        appearance.validate(faces.len())?;
    }
    Ok((points, faces))
}
// Preserve the original scan algorithms' thresholds and arithmetic order exactly.
trait Metrics {
    fn len(self) -> f64;
    fn len2(self) -> f64;
    fn normalized(self) -> Option<Self>
    where
        Self: Sized;
    fn is_finite(&self) -> bool;
    fn any_perp(self) -> Self;
}
impl Metrics for Vec3 {
    fn len(self) -> f64 {
        self.len2().sqrt()
    }
    fn len2(self) -> f64 {
        self.dot(self)
    }
    fn normalized(self) -> Option<Self> {
        let n = self.len();
        (n > 1e-9 && n.is_finite()).then(|| self / n)
    }
    fn is_finite(&self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
    fn any_perp(self) -> Self {
        let a = if self.x.abs() < 0.9 { Self::X } else { Self::Y };
        self.cross(a).normalized().unwrap_or(Self::Z)
    }
}

/// Repair dense indexed winding while preserving matching authored corners.
pub fn unify_dense_winding(
    triangles: &mut [[u32; 3]],
    corner_normals: &mut [[cad_values::Vec3; 3]],
) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    use rayon::prelude::*;
    // The packed side record reserves one direction bit in addition to the corner index.
    if triangles.len() > u32::MAX as usize / 6 {
        return false;
    }
    let records = |(i, t): (usize, &[u32; 3])| {
        let side = |a: u32, b: u32, k: usize| {
            (
                (u64::from(a.min(b)) << 32) | u64::from(a.max(b)),
                ((3 * i + k) as u32) << 1 | u32::from(a > b),
            )
        };
        [
            side(t[0], t[1], 0),
            side(t[1], t[2], 1),
            side(t[2], t[0], 2),
        ]
    };
    #[cfg(not(target_arch = "wasm32"))]
    let mut sides: Vec<_> = triangles
        .par_iter()
        .enumerate()
        .flat_map_iter(records)
        .collect();
    #[cfg(target_arch = "wasm32")]
    let mut sides: Vec<_> = triangles.iter().enumerate().flat_map(records).collect();
    #[cfg(not(target_arch = "wasm32"))]
    sides.par_sort_unstable();
    #[cfg(target_arch = "wasm32")]
    sides.sort_unstable();
    let mut manifold = true;
    let mut consistent = true;
    for group in sides.chunk_by(|a, b| a.0 == b.0) {
        if let [a, b] = group {
            consistent &= (a.1 ^ b.1) & 1 != 0;
        } else {
            manifold = false;
        }
    }
    if consistent {
        return manifold;
    }

    // Each entry gives the adjacent face and whether the two original sides
    // pointed the same way. Non-manifold edges stay disconnected.
    let mut neighbors = vec![[u32::MAX; 3]; triangles.len()];
    for group in sides.chunk_by(|a, b| a.0 == b.0) {
        if let [a, b] = group {
            let same = 1 ^ ((a.1 ^ b.1) & 1);
            let [a, b] = [a, b].map(|s| (s.1 >> 1) as usize);
            let Some(side) = neighbors
                .get_mut(a / 3)
                .and_then(|face| face.get_mut(a % 3))
            else {
                return false;
            };
            *side = ((b / 3) as u32) << 1 | same;
            let Some(side) = neighbors
                .get_mut(b / 3)
                .and_then(|face| face.get_mut(b % 3))
            else {
                return false;
            };
            *side = ((a / 3) as u32) << 1 | same;
        }
    }
    drop(sides);
    let mut flip = vec![2u8; neighbors.len()];
    let mut stack = Vec::new();
    for start in 0..neighbors.len() {
        let Some(start_flip) = flip.get_mut(start) else {
            return false;
        };
        if *start_flip != 2 {
            continue;
        }
        *start_flip = 0;
        stack.push(start);
        while let Some(i) = stack.pop() {
            for k in 0..3 {
                let Some(&current_flip) = flip.get(i) else {
                    return false;
                };
                let corner = if current_flip == 0 { k } else { 2 - k };
                let Some(&side) = neighbors.get(i).and_then(|face| face.get(corner)) else {
                    return false;
                };
                if side == u32::MAX {
                    continue;
                }
                let j = (side >> 1) as usize;
                let needed = current_flip ^ ((side & 1) as u8);
                let Some(other_flip) = flip.get_mut(j) else {
                    return false;
                };
                if *other_flip == 2 {
                    *other_flip = needed;
                    stack.push(j);
                } else if *other_flip != needed {
                    manifold = false;
                }
            }
        }
    }
    for (i, (t, &flipped)) in triangles.iter_mut().zip(&flip).enumerate() {
        if flipped == 1 {
            t.swap(1, 2);
            if let Some(n) = corner_normals.get_mut(i) {
                n.swap(1, 2);
            }
        }
    }
    manifold
}

/// Normalize an authored shading direction using the scan geometry tolerance.
pub fn authored_normal(point: [f64; 3]) -> Option<[f64; 3]> {
    let p = Vec3::new(point[0], point[1], point[2]);
    let p = p.normalized().filter(Metrics::is_finite)?;
    Some([p.x, p.y, p.z])
}
