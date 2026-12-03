use solidcraft_doc::MeshData;
use solidcraft_kernel::api::record::Vec3;
pub(super) use solidcraft_kernel::scan_edit_geometry::FacetOp as Op;
pub(super) fn choose_triangle(m: &MeshData, p: Vec3) -> Result<usize, String> {
    solidcraft_kernel::scan_edit_geometry::pick_facet(buffers(m), [p.x, p.y, p.z])
}
pub(super) fn apply(m: &mut MeshData, p: Option<Vec3>, index: Option<usize>, corner: Option<usize>, op: Op) -> Result<(), String> {
    let data = buffers(m);
    let data = solidcraft_kernel::scan_edit_geometry::edit_facet(data, p.map(|p| [p.x, p.y, p.z]), index, corner, op)?;
    let solidcraft_kernel::api::scan::MeshBuffers { name, positions, triangles, corner_normals, color, appearance } = data;
    *m = MeshData { name, positions, triangles, corner_normals, color, appearance };
    Ok(())
}

fn buffers(m: &MeshData) -> solidcraft_kernel::api::scan::MeshBuffers {
    solidcraft_kernel::api::scan::MeshBuffers {
        name: m.name.clone(),
        positions: m.positions.clone(),
        triangles: m.triangle_storage().clone(),
        corner_normals: m.corner_normals.clone(),
        color: m.color,
        appearance: m.appearance.clone(),
    }
}
