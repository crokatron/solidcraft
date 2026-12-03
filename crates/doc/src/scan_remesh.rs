//! Document-side commit for native chart-preserving remeshing.
use crate::{MeshData, Result};
pub use solidcraft_kernel::scan_remesh::Report;
impl MeshData {
    pub fn remesh_scan(&mut self, target_length: Option<f64>) -> Result<Report> {
        self.edit_scan(|m| m.remesh_scan(target_length))
    }
    pub fn decimate_scan_report(&mut self, keep_percent: u32) -> Result<Report> {
        self.edit_scan(|m| m.decimate_scan_report(keep_percent))
    }
}
