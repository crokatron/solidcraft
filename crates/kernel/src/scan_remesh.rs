//! Editable scan remeshing behind SolidCraft's kernel adapter boundary.
use crate::{KernelError, Result};
pub use solidcore_ops::scan_remesh::{Attributes, Goal, Report, Scan};

/// Redistribute or reduce triangles while preserving boundaries and appearance charts.
pub fn run(scan: Scan, goal: Goal) -> Result<(Scan, Report)> {
    solidcore_ops::scan_remesh::run(scan, goal).map_err(|error| KernelError::Failed(error.to_string()))
}
