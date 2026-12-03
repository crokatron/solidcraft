//! Document-side commit for native scan repairs.
use crate::{MeshData, Result};
impl MeshData {
    pub fn orient_scan_normals(&mut self) -> Result<()> {
        self.edit_scan(|m| m.orient_scan_normals())
    }
    pub fn fill_scan_holes(&mut self, max_edges: u32) -> Result<()> {
        self.edit_scan(|m| m.fill_scan_holes(max_edges))
    }
}
