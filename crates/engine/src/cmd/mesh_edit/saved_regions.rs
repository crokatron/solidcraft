//! Persistent named source-facet selections, with explicit invalidation on topology changes.
use super::*;
use sha2::{Digest, Sha256};
use solidcraft_doc::scan_regions::SavedScanRegion;
use std::collections::BTreeMap;

const MAX_REGIONS: usize = 4096;
const MAX_RANGES: usize = 1_000_000;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Save {
    name: String,
    body: String,
    ranges: Vec<[u32; 2]>,
    /// Token from `document.revision`.
    revision: u64,
}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Named {
    name: String,
}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct List {
    body: Option<String>,
}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Rename {
    name: String,
    new_name: String,
}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Visibility {
    name: String,
    hidden: bool,
}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Combine {
    names: Vec<String>,
    name: String,
}
#[derive(serde::Serialize, JsonSchema)]
pub(super) struct Info {
    name: String,
    body: String,
    hidden: bool,
    facets: u64,
    stale: bool,
    reason: Option<String>,
    ranges: Vec<[u32; 2]>,
    /// Token from `document.revision`.
    revision: u64,
}
#[derive(serde::Serialize, JsonSchema)]
pub(super) struct Listed {
    regions: Vec<Info>,
}
#[derive(serde::Serialize, JsonSchema)]
pub(super) struct Removed {
    removed: String,
}

fn checked_name(name: &str, id: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.len() > 160 || name.chars().any(char::is_control) {
        return Err(bad(id, "a region name must contain 1–160 bytes without control characters"));
    }
    Ok(name.to_owned())
}

fn topology(mesh: &MeshData) -> String {
    let mut hash = Sha256::new();
    hash.update((mesh.positions.len() as u64 / 3).to_le_bytes());
    hash.update((mesh.triangle_indices().len() as u64).to_le_bytes());
    for vertex in mesh.triangle_indices().iter() {
        hash.update(vertex.to_le_bytes());
    }
    format!("{:x}", hash.finalize())
}

fn canonical(ranges: &[[u32; 2]], facets: usize, id: &str) -> Result<Vec<[u32; 2]>> {
    if ranges.is_empty() || ranges.len() > MAX_RANGES {
        return Err(bad(id, "a selection needs 1–1,000,000 inclusive facet ranges"));
    }
    let mut sorted = ranges.to_vec();
    if sorted.iter().any(|r| r[0] > r[1] || r[1] as usize >= facets) {
        return Err(bad(id, "facet range is reversed or outside the source scan"));
    }
    sorted.sort_unstable();
    let mut output: Vec<[u32; 2]> = Vec::with_capacity(sorted.len());
    for [first, last] in sorted {
        if let Some(previous) = output.last_mut()
            && u64::from(first) <= u64::from(previous[1]) + 1
        {
            previous[1] = previous[1].max(last);
        } else {
            output.push([first, last]);
        }
    }
    Ok(output)
}

fn stale_reason(s: &Session, region: &SavedScanRegion, digest: &str) -> Option<String> {
    let src = match source(s, "mesh.region.recall", Some(&region.body)) {
        Ok(src) => src,
        Err(_) => return Some("source body is missing, renamed, or no longer an editable imported scan".into()),
    };
    if src.feature != region.source_feature || src.index != region.source_mesh {
        return Some("source body identity changed".into());
    }
    if digest != region.topology_sha256 || src.mesh.triangle_count() != region.source_triangles {
        return Some("source topology changed; remap or save the selection again".into());
    }
    match canonical(&region.ranges, region.source_triangles, "mesh.region.recall") {
        Err(e) => Some(e.to_string()),
        Ok(ranges) if ranges != region.ranges => Some("saved facet intervals are not canonical; save the selection again".into()),
        Ok(_) => None,
    }
}

fn info(s: &Session, name: &str, region: &SavedScanRegion, digest: &str, revision: u64) -> Info {
    let reason = stale_reason(s, region, digest);
    Info {
        name: name.into(),
        body: region.body.clone(),
        hidden: region.hidden,
        facets: region.ranges.iter().map(|r| u64::from(r[1]).saturating_sub(u64::from(r[0])) + 1).sum(),
        stale: reason.is_some(),
        reason,
        ranges: region.ranges.clone(),
        revision,
    }
}

fn current(s: &Session, name: &str, id: &str) -> Result<(SavedScanRegion, String)> {
    let region = s.doc.saved_scan_regions.get(name).ok_or_else(|| bad(id, "unknown saved scan region"))?.clone();
    let digest = source(s, id, Some(&region.body)).map(|src| topology(src.mesh)).unwrap_or_default();
    if let Some(reason) = stale_reason(s, &region, &digest) {
        return Err(bad(id, reason));
    }
    Ok((region, digest))
}

fn write(s: &mut Session, name: String, region: SavedScanRegion, digest: String, id: &str) -> Result<Value> {
    if s.doc.saved_scan_regions.contains_key(&name) {
        return Err(bad(id, "a saved region already has this name"));
    }
    if s.doc.saved_scan_regions.len() >= MAX_REGIONS {
        return Err(bad(id, "at most 4096 named regions may be saved"));
    }
    std::sync::Arc::make_mut(&mut s.doc_mut().saved_scan_regions).insert(name.clone(), region.clone());
    let revision = s.design_revision();
    Ok(json!(info(s, &name, &region, &digest, revision)))
}

pub(super) fn save(s: &mut Session, p: &Value) -> Result<Value> {
    let id = "mesh.region.save";
    let args: Save = parse(p, id)?;
    if args.revision != s.design_revision() {
        return Err(bad(id, "the design changed; select the scan facets again"));
    }
    let name = checked_name(&args.name, id)?;
    let src = source(s, id, Some(&args.body))?;
    let digest = topology(src.mesh);
    let region = SavedScanRegion {
        body: src.name,
        source_feature: src.feature,
        source_mesh: src.index,
        topology_sha256: digest.clone(),
        source_triangles: src.mesh.triangle_count(),
        ranges: canonical(&args.ranges, src.mesh.triangle_count(), id)?,
        hidden: false,
    };
    write(s, name, region, digest, id)
}
pub(super) fn list(s: &mut Session, p: &Value) -> Result<Value> {
    let args: List = parse(p, "mesh.region.list")?;
    let revision = s.design_revision();
    let mut digests = BTreeMap::new();
    let mut regions = Vec::new();
    for (name, region) in s.doc.saved_scan_regions.iter().filter(|(_, r)| args.body.as_ref().is_none_or(|b| b == &r.body)).take(MAX_REGIONS) {
        let digest = digests
            .entry(region.body.clone())
            .or_insert_with(|| source(s, "mesh.region.list", Some(&region.body)).map(|src| topology(src.mesh)).unwrap_or_default());
        regions.push(info(s, name, region, digest, revision));
    }
    Ok(json!(Listed { regions }))
}
pub(super) fn recall(s: &mut Session, p: &Value) -> Result<Value> {
    let args: Named = parse(p, "mesh.region.recall")?;
    let (region, digest) = current(s, &args.name, "mesh.region.recall")?;
    let revision = s.design_revision();
    Ok(json!(info(s, &args.name, &region, &digest, revision)))
}
pub(super) fn rename(s: &mut Session, p: &Value) -> Result<Value> {
    let id = "mesh.region.rename";
    let args: Rename = parse(p, id)?;
    let name = checked_name(&args.new_name, id)?;
    if name != args.name && s.doc.saved_scan_regions.contains_key(&name) {
        return Err(bad(id, "a saved region already has this name"));
    }
    let region = s.doc.saved_scan_regions.get(&args.name).ok_or_else(|| bad(id, "unknown saved scan region"))?.clone();
    if name != args.name {
        let regions = std::sync::Arc::make_mut(&mut s.doc_mut().saved_scan_regions);
        regions.remove(&args.name);
        regions.insert(name.clone(), region);
    }
    list(s, &json!({}))
}
pub(super) fn remove(s: &mut Session, p: &Value) -> Result<Value> {
    let args: Named = parse(p, "mesh.region.remove")?;
    if !s.doc.saved_scan_regions.contains_key(&args.name) {
        return Err(bad("mesh.region.remove", "unknown saved scan region"));
    }
    std::sync::Arc::make_mut(&mut s.doc_mut().saved_scan_regions).remove(&args.name);
    Ok(json!(Removed { removed: args.name }))
}
pub(super) fn visibility(s: &mut Session, p: &Value) -> Result<Value> {
    let args: Visibility = parse(p, "mesh.region.visibility")?;
    let (mut region, digest) = current(s, &args.name, "mesh.region.visibility")?;
    if region.hidden != args.hidden {
        region.hidden = args.hidden;
        std::sync::Arc::make_mut(&mut s.doc_mut().saved_scan_regions).insert(args.name.clone(), region.clone());
    }
    let revision = s.design_revision();
    Ok(json!(info(s, &args.name, &region, &digest, revision)))
}
pub(super) fn combine(s: &mut Session, p: &Value) -> Result<Value> {
    let id = "mesh.region.combine";
    let args: Combine = parse(p, id)?;
    if args.names.is_empty() || args.names.len() > MAX_REGIONS {
        return Err(bad(id, "select 1–4096 saved regions"));
    }
    let name = checked_name(&args.name, id)?;
    let (mut merged, digest) = current(s, &args.names[0], id)?;
    for source_name in args.names.iter().skip(1) {
        let (region, other_digest) = current(s, source_name, id)?;
        if region.body != merged.body || other_digest != digest {
            return Err(bad(id, "combine regions of the same current scan"));
        }
        if merged.ranges.len().saturating_add(region.ranges.len()) > MAX_RANGES {
            return Err(bad(id, "combined selection exceeds the range limit"));
        }
        merged.ranges.extend(region.ranges);
    }
    merged.ranges = canonical(&merged.ranges, merged.source_triangles, id)?;
    merged.hidden = false;
    write(s, name, merged, digest, id)
}
