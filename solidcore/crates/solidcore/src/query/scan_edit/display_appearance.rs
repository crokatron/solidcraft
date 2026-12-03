use super::{MeshAppearance, MeshBuffers, Result};
use std::sync::Arc;
/// Map authored corner channels onto welded display facets, preserving seams and material images.
/// Refuse geometry whose surviving source corners cannot be matched exactly.
pub fn evaluated_triangles(
    source: &MeshBuffers,
    positions: &[cad_values::Vec3],
    triangles: &[[u32; 3]],
) -> Result<Option<Arc<MeshAppearance>>> {
    let Some(appearance) = &source.appearance else {
        return Ok(None);
    };
    appearance.validate(source.triangles.len() / 3)?;
    let invalid = || String::from("cannot map mesh texture corners through display geometry");
    let original_positions: &[[f64; 3]] =
        bytemuck::try_cast_slice(&source.positions).map_err(|_| invalid())?;
    let source_faces: &[[u32; 3]] =
        bytemuck::try_cast_slice(&source.triangles).map_err(|_| invalid())?;
    let mut changed: Option<Changed> = None;
    let mut output = 0usize;
    for (face, tri) in source_faces.iter().enumerate() {
        let original = [
            *original_positions
                .get(tri[0] as usize)
                .ok_or_else(invalid)?,
            *original_positions
                .get(tri[1] as usize)
                .ok_or_else(invalid)?,
            *original_positions
                .get(tri[2] as usize)
                .ok_or_else(invalid)?,
        ];
        // The kernel removes only triangles with coincident welded corners.
        if original[0] == original[1] || original[0] == original[2] || original[1] == original[2] {
            if changed.is_none() {
                changed = Some(Changed::prefix(appearance, face, triangles.len())?);
            }
            continue;
        }
        let target = triangles.get(output).ok_or_else(invalid)?;
        let mut order = [0usize; 3];
        for (slot, &index) in order.iter_mut().zip(target) {
            let point = positions.get(index as usize).ok_or_else(invalid)?;
            *slot = original
                .iter()
                .position(|p| *p == [point.x, point.y, point.z])
                .ok_or_else(invalid)?;
        }
        if order != [0, 1, 2] && changed.is_none() {
            changed = Some(Changed::prefix(appearance, face, triangles.len())?);
        }
        if let Some(changed) = &mut changed {
            if let Some(values) = appearance.corner_uvs.get(face) {
                changed.uv.push(reorder(values, order)?);
            }
            if let Some(values) = appearance.corner_colors.get(face) {
                changed.colors.push(reorder(values, order)?);
            }
            if let Some(&value) = appearance.triangle_materials.get(face) {
                changed.materials.push(value);
            }
        }
        output += 1;
    }
    if output != triangles.len() {
        return Err(invalid());
    }
    Ok(Some(match changed {
        None => appearance.clone(),
        Some(changed) => Arc::new(MeshAppearance {
            corner_uvs: changed.uv.into(),
            corner_colors: changed.colors.into(),
            triangle_materials: changed.materials.into(),
            materials: appearance.materials.clone(),
        }),
    }))
}
fn reorder<T: Copy>(values: &[T; 3], [a, b, c]: [usize; 3]) -> Result<[T; 3]> {
    let invalid = || String::from("invalid display corner order");
    Ok([
        *values.get(a).ok_or_else(invalid)?,
        *values.get(b).ok_or_else(invalid)?,
        *values.get(c).ok_or_else(invalid)?,
    ])
}
struct Changed {
    uv: Vec<[[f32; 2]; 3]>,
    colors: Vec<[[u8; 4]; 3]>,
    materials: Vec<u32>,
}
impl Changed {
    fn prefix(appearance: &MeshAppearance, prefix: usize, total: usize) -> Result<Self> {
        fn copy<T: Copy>(source: &[T], prefix: usize, total: usize) -> Result<Vec<T>> {
            let mut out = Vec::new();
            if !source.is_empty() {
                out.try_reserve_exact(total)
                    .map_err(|_| String::from("cannot reserve remapped scan appearance"))?;
                out.extend_from_slice(
                    source
                        .get(..prefix)
                        .ok_or_else(|| String::from("invalid scan appearance prefix"))?,
                );
            }
            Ok(out)
        }
        Ok(Self {
            uv: copy(&appearance.corner_uvs, prefix, total)?,
            colors: copy(&appearance.corner_colors, prefix, total)?,
            materials: copy(&appearance.triangle_materials, prefix, total)?,
        })
    }
}
