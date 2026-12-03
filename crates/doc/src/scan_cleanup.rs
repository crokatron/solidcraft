//! Scan document state delegates geometric work to the native kernel.
use crate::{DocError, MeshData, Result};
pub use solidcraft_kernel::scan_edit::ScanTopology;
#[cfg(test)]
#[path = "scan_cleanup/planes.rs"]
mod planes;
impl MeshData {
    /// Transfer shared source storage; no coordinates or attributes are recomputed here.
    pub fn scan_buffers(&self) -> solidcraft_kernel::api::scan::MeshBuffers {
        let Self { name, positions, triangles, corner_normals, color, appearance } = self;
        solidcraft_kernel::api::scan::MeshBuffers {
            name: name.clone(),
            positions: positions.clone(),
            triangles: triangles.clone(),
            corner_normals: corner_normals.clone(),
            color: *color,
            appearance: appearance.clone(),
        }
    }
    /// Commit portable edited buffers without copying their allocations.
    pub fn put_scan_buffers(&mut self, data: solidcraft_kernel::api::scan::MeshBuffers) {
        let solidcraft_kernel::api::scan::MeshBuffers { name, positions, triangles, corner_normals, color, appearance } = data;
        *self = Self { name, positions, triangles, corner_normals, color, appearance };
    }
    pub(crate) fn edit_scan<T>(
        &mut self,
        edit: impl FnOnce(&mut solidcraft_kernel::scan_edit::MeshEditor) -> std::result::Result<T, String>,
    ) -> Result<T> {
        let mut editor = solidcraft_kernel::scan_edit::MeshEditor::new(self.scan_buffers());
        let output = edit(&mut editor).map_err(DocError::Invalid)?;
        self.put_scan_buffers(editor.into_buffers());
        Ok(output)
    }
    pub fn scan_topology(&self) -> Result<ScanTopology> {
        solidcraft_kernel::scan_edit::MeshEditor::new(self.scan_buffers()).scan_topology().map_err(DocError::Invalid)
    }
    pub fn scan_region(&self, picked: usize, degrees: f64) -> Result<Vec<u32>> {
        solidcraft_kernel::scan_edit::MeshEditor::new(self.scan_buffers()).scan_region(picked, degrees).map_err(DocError::Invalid)
    }
    pub fn segment_scan(&self, degrees: f64) -> Result<(Vec<u32>, Vec<(u32, u32)>)> {
        solidcraft_kernel::scan_edit::MeshEditor::new(self.scan_buffers()).segment_scan(degrees).map_err(DocError::Invalid)
    }
    pub fn section_scan_plane(&self, plane: [f64; 4]) -> Result<(Vec<[f64; 3]>, Vec<[usize; 2]>)> {
        solidcraft_kernel::scan_edit::MeshEditor::new(self.scan_buffers()).section_scan_plane(plane).map_err(DocError::Invalid)
    }
    pub fn decimate_scan(&mut self, keep_percent: u32) -> Result<()> {
        self.decimate_scan_report(keep_percent).map(|_| ())
    }
    pub fn clean_scan(&mut self) -> Result<()> {
        self.edit_scan(|m| m.clean_scan())
    }
    pub fn remove_scan_islands(&mut self, min_triangles: u32) -> Result<()> {
        self.edit_scan(|m| m.remove_scan_islands(min_triangles))
    }
    pub fn smooth_scan(&mut self, iterations: u32) -> Result<()> {
        self.edit_scan(|m| m.smooth_scan(iterations))
    }
    pub fn delete_scan_island(&mut self, picked: usize) -> Result<()> {
        self.edit_scan(|m| m.delete_scan_island(picked))
    }
    pub fn retain_scan_facets(&mut self, ranges: &[[u32; 2]], isolate: bool) -> Result<()> {
        self.edit_scan(|m| m.retain_scan_facets(ranges, isolate))
    }
    pub fn edit_scan_region(&mut self, picked: usize, degrees: f64, isolate: bool) -> Result<()> {
        self.edit_scan(|m| m.edit_scan_region(picked, degrees, isolate))
    }
    pub fn trim_scan_plane(&mut self, plane: [f64; 4]) -> Result<()> {
        self.edit_scan(|m| m.trim_scan_plane(plane))
    }
}
#[test]
fn topology_counts_shared_stl_vertices_and_separates_edge_defects() {
    let mut mesh = MeshData {
        appearance: None,
        name: "scan".into(),
        positions: vec![0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., -1., 0.].into(),
        triangles: vec![0, 1, 2, 3, 4, 5, 0, 0, 1].into(),
        corner_normals: Default::default(),
        color: None,
    };
    let first = mesh.scan_topology().unwrap();
    assert_eq!(
        (first.triangles, first.degenerate_triangles, first.boundary_edges, first.winding_conflicts, first.nonmanifold_edges),
        (3, 1, 4, 1, 0)
    );
    mesh.triangles = vec![0, 1, 2, 3, 4, 5, 1, 0, 6].into();
    let third = mesh.scan_topology().unwrap();
    assert_eq!((third.boundary_edges, third.winding_conflicts, third.nonmanifold_edges), (6, 0, 1));
}
