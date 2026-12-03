use super::{at, at_mut, gather3, invalid, region::face_normal, shared_vertices, MeshData, Result};
use crate::math::det as dm;
use rayon::prelude::*;

/// Source facet -> region id (`u32::MAX` for degenerates), then (representative source facet, size)
/// for each patch, largest first. Manifold-edge crossings respect the local dihedral angle.
/// Total normal deviation from the first facet in a patch is limited to twice that angle.
/// Source-facet membership followed by representative-facet and size pairs, largest first.
pub type ScanSegmentation = (Vec<u32>, Vec<(u32, u32)>);

impl MeshData {
    /// Group manifold-connected facets within local and cumulative normal-angle limits.
    /// Return source-facet membership and representative-facet/size pairs, largest region first.
    pub fn segment_scan(&self, degrees: f64) -> Result<ScanSegmentation> {
        if !(0.0..=180.0).contains(&degrees) {
            return Err(invalid("normal angle must be 0 to 180 degrees"));
        }
        let (pts, faces) = self.scan_arrays()?;
        if faces.len() >= u32::MAX as usize {
            return Err(invalid("too many scan facets"));
        }
        let normals = faces
            .par_iter()
            .map(|&f| face_normal(pts, f).map(|n| n.unwrap_or(crate::Vec3::ZERO)))
            .collect::<Result<Vec<_>>>()?;
        let mut neighbors = vec![[u32::MAX; 3]; faces.len()];
        let cos = dm::cos(degrees.to_radians()) - 8. * f64::EPSILON;
        {
            let canonical = shared_vertices(pts);
            let mut edges = Vec::new();
            edges
                .try_reserve_exact(self.triangles.len())
                .map_err(|_| invalid("cannot reserve scan facet edges"))?;
            for (i, face) in faces.iter().enumerate() {
                if *at(&normals, i)? == crate::Vec3::ZERO {
                    continue;
                }
                let [a, b, c] = gather3(&canonical, *face)?;
                for (u, v) in [(a, b), (b, c), (c, a)] {
                    edges.push([u.min(v), u.max(v), i as u32]);
                }
            }
            edges.par_sort_unstable_by_key(|e| (e[0], e[1]));
            for group in edges.chunk_by(|a, b| a[..2] == b[..2]) {
                let [a, b] = group else { continue };
                let (i, j) = (a[2], b[2]);
                if at(&normals, i as usize)?.dot(*at(&normals, j as usize)?) < cos {
                    continue;
                }
                for (from, to) in [(i, j), (j, i)] {
                    if let Some(slot) = at_mut(&mut neighbors, from as usize)?
                        .iter_mut()
                        .find(|v| **v == u32::MAX)
                    {
                        *slot = to;
                    }
                }
            }
        }
        // Without a fixed reference, locally smooth facets can walk around a small fillet
        // and combine two orthogonal planes. Bound total angular drift across each patch.
        let seed_cos = dm::cos((2. * degrees).min(180.).to_radians()) - 8. * f64::EPSILON;
        let mut ids = vec![u32::MAX; faces.len()];
        let mut groups = Vec::new();
        let mut queue = Vec::new();
        for seed in 0..faces.len() {
            if *at(&ids, seed)? != u32::MAX || *at(&normals, seed)? == crate::Vec3::ZERO {
                continue;
            }
            queue.clear();
            queue.push(seed as u32);
            *at_mut(&mut ids, seed)? = seed as u32;
            let mut head = 0;
            while head < queue.len() {
                let from = *at(&queue, head)?;
                head += 1;
                for &to in at(&neighbors, from as usize)? {
                    if to == u32::MAX || *at(&ids, to as usize)? != u32::MAX {
                        continue;
                    }
                    if at(&normals, to as usize)?.dot(*at(&normals, seed)?) >= seed_cos {
                        *at_mut(&mut ids, to as usize)? = seed as u32;
                        queue.push(to);
                    }
                }
            }
            groups.push((seed as u32, queue.len() as u32));
        }
        drop(neighbors);
        groups.par_sort_unstable_by_key(|&(seed, size)| (std::cmp::Reverse(size), seed));
        let mut final_ids = vec![u32::MAX; faces.len()];
        for (id, &(seed, _)) in groups.iter().enumerate() {
            *at_mut(&mut final_ids, seed as usize)? = id as u32;
        }
        ids.par_iter_mut().try_for_each(|id| -> Result<()> {
            if *id != u32::MAX {
                *id = *at(&final_ids, *id as usize)?;
            }
            Ok(())
        })?;
        Ok((ids, groups))
    }
}
