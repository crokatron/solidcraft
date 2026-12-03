//! Delegate authored corner mapping to the native geometry service.
use solidcraft_geom::mesh_appearance::MeshAppearance;
use solidcraft_kernel::api::record::Vec3;
use std::sync::Arc;
#[cfg(test)]
pub(crate) fn evaluated_appearance(source: &crate::MeshData, display: &solidcraft_geom::Mesh) -> crate::Result<Option<Arc<MeshAppearance>>> {
    evaluated_triangles(source, &display.positions, display.triangle_indices())
}
pub(crate) fn evaluated_triangles(
    source: &crate::MeshData,
    positions: &[Vec3],
    triangles: &[[u32; 3]],
) -> crate::Result<Option<Arc<MeshAppearance>>> {
    solidcraft_kernel::scan_edit::evaluated_triangles(&source.scan_buffers(), positions, triangles).map_err(crate::DocError::Invalid)
}
