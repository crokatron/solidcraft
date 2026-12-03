//! Display levels of detail for triangle meshes. Simplification and error measurement live in
//! solidcore-tess.

pub use solidcore_tess::simplify::{Level, MAX_TRIANGLES, levels, levels_from_indexed_facets};

#[cfg(test)]
#[path = "simplify_tests.rs"]
mod tests;

/// Reduce an editable scan through the shared kernel simplifier.
pub fn reduce(positions: &[cad_values::Vec3], triangles: &[[u32; 3]], target: usize) -> Option<(Vec<cad_values::Vec3>, Vec<[u32; 3]>)> {
    if target == 0 || target >= triangles.len() {
        return None;
    }
    let Level { positions, triangles, .. } = levels(positions, triangles, &[target]).pop()?;
    Some((positions, triangles))
}
