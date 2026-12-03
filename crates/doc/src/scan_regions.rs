//! Named selections of source scan facets. A topology digest prevents reuse of stale indices.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedScanRegion {
    pub body: String,
    pub source_feature: u64,
    pub source_mesh: usize,
    /// SHA-256 of vertex count and ordered topology; point movement preserves membership.
    pub topology_sha256: String,
    pub source_triangles: usize,
    /// Sorted, disjoint inclusive source-facet intervals.
    pub ranges: Vec<[u32; 2]>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}
