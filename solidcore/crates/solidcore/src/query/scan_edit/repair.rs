//! Repair triangle incidence in welded coordinate space, retaining the source vertex layout.
use super::cleanup::shared_vertices;
use super::{at, at_mut, gather3, MeshData, Result};
use crate::query::scan_edit::Metrics;
use crate::Vec3;
use std::collections::{HashMap, HashSet};

fn invalid(s: &str) -> String {
    s.into()
}
fn xyz(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}
fn key(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}
fn sides(t: [u32; 3]) -> [(u32, u32); 3] {
    [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]
}
struct Edge {
    first: u32,
    second: Option<u32>,
    forward: bool,
    same: bool,
}
struct Topology<'a> {
    points: &'a [[f64; 3]],
    faces: &'a [[u32; 3]],
    weld: Vec<u32>,
    edges: HashMap<(u32, u32), Edge>,
}
impl<'a> Topology<'a> {
    fn new(m: &'a MeshData) -> Result<Self> {
        let (points, faces) = m.scan_arrays()?;
        if faces.len() >= u32::MAX as usize {
            return Err(invalid("too many triangles"));
        }
        let weld = shared_vertices(points);
        let mut edges = HashMap::<_, Edge>::new();
        for (i, t) in faces.iter().enumerate() {
            let [p, q, r] = gather3(points, *t)?.map(xyz);
            if (q - p).cross(r - p).len2() == 0. {
                return Err(invalid(
                    "clean degenerate triangles before repairing the scan",
                ));
            }
            for (a, b) in sides(gather3(&weld, *t)?) {
                match edges.entry(key(a, b)) {
                    std::collections::hash_map::Entry::Vacant(entry) => {
                        entry.insert(Edge {
                            first: i as u32,
                            second: None,
                            forward: a < b,
                            same: false,
                        });
                    }
                    std::collections::hash_map::Entry::Occupied(mut entry) => {
                        let e = entry.get_mut();
                        if e.second.is_some() {
                            return Err(invalid(
                                "non-manifold edge has more than two incident faces",
                            ));
                        }
                        e.second = Some(i as u32);
                        e.same = e.forward == (a < b);
                    }
                }
            }
        }
        Ok(Self {
            points,
            faces,
            weld,
            edges,
        })
    }
    fn position(&self, i: u32) -> Result<Vec3> {
        Ok(xyz(*at(self.points, i as usize)?))
    }
}
impl MeshData {
    /// Make adjacent facets consistently oriented while preserving authored corner channels.
    /// Refuse degenerate, nonmanifold or non-orientable input before publishing changed buffers.
    pub fn orient_scan_normals(&mut self) -> Result<()> {
        let topology = Topology::new(self)?;
        let mut flip = vec![None; topology.faces.len()];
        let mut component = Vec::new();
        for start in 0..flip.len() {
            if at(&flip, start)?.is_some() {
                continue;
            }
            component.clear();
            component.push(start);
            *at_mut(&mut flip, start)? = Some(false);
            let mut cursor = 0;
            let mut reversed = 0;
            while cursor < component.len() {
                let i = *at(&component, cursor)?;
                cursor += 1;
                let f = at(&flip, i)?.ok_or_else(|| invalid("missing scan orientation"))?;
                reversed += usize::from(f);
                for (a, b) in sides(gather3(&topology.weld, *at(topology.faces, i)?)?) {
                    let Some(e) = topology.edges.get(&key(a, b)) else {
                        return Err(invalid("missing scan edge"));
                    };
                    let Some(second) = e.second else { continue };
                    let j = if e.first as usize == i {
                        second
                    } else {
                        e.first
                    } as usize;
                    let expected = f ^ e.same;
                    match *at(&flip, j)? {
                        Some(actual) if actual != expected => {
                            return Err(invalid("the mesh contains a non-orientable surface"));
                        }
                        None => {
                            *at_mut(&mut flip, j)? = Some(expected);
                            component.push(j);
                        }
                        _ => {}
                    }
                }
            }
            // An open or nested shell has no absolute outside: minimize changed facets.
            if reversed > component.len() - reversed {
                for &i in &component {
                    let value = *at(&flip, i)?;
                    *at_mut(&mut flip, i)? = value.map(|v| !v);
                }
            }
        }
        let mut appearance =
            crate::query::scan_edit::appearance::AppearanceBuilder::new(&self.appearance);
        let mut triangles = self.triangles.clone();
        let mut normals = self.corner_normals.clone();
        for (i, reversed) in flip.iter().enumerate() {
            let reversed = reversed == &Some(true);
            let weights = if reversed {
                [[1., 0., 0.], [0., 0., 1.], [0., 1., 0.]]
            } else {
                [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]
            };
            appearance
                .interpolate_face(i, weights)
                .map_err(|e| invalid(&e))?;
            if reversed {
                let row = std::sync::Arc::make_mut(&mut triangles)
                    .get_mut(i * 3..i * 3 + 3)
                    .ok_or_else(|| invalid("invalid scan triangle"))?;
                let row: &mut [u32; 3] = row
                    .try_into()
                    .map_err(|_| invalid("invalid scan triangle"))?;
                let [_, b, c] = row;
                std::mem::swap(b, c);
                if !normals.is_empty() {
                    let ns = std::sync::Arc::make_mut(&mut normals);
                    let row = ns
                        .get_mut(i * 9..i * 9 + 9)
                        .ok_or_else(|| invalid("invalid scan normals"))?;
                    let row: &mut [f64; 9] = row
                        .try_into()
                        .map_err(|_| invalid("invalid scan normals"))?;
                    let [_, _, _, a, b, c, d, e, f] = row;
                    std::mem::swap(a, d);
                    std::mem::swap(b, e);
                    std::mem::swap(c, f);
                }
            }
            if !normals.is_empty() {
                let t: &[u32; 3] = triangles
                    .get(i * 3..i * 3 + 3)
                    .ok_or_else(|| invalid("invalid scan triangle"))?
                    .try_into()
                    .map_err(|_| invalid("invalid scan triangle"))?;
                let [a, b, c] = [
                    topology.position(t[0])?,
                    topology.position(t[1])?,
                    topology.position(t[2])?,
                ];
                let n = (b - a).cross(c - a);
                for k in 0..3 {
                    let j = i * 9 + k * 3;
                    let v = xyz(normals
                        .get(j..j + 3)
                        .ok_or_else(|| invalid("invalid scan normals"))?
                        .try_into()
                        .map_err(|_| invalid("invalid scan normals"))?);
                    if !v.is_finite() || v.len2() == 0. {
                        return Err(invalid("invalid shading normal"));
                    }
                    if v.dot(n) < 0. {
                        for x in std::sync::Arc::make_mut(&mut normals)
                            .get_mut(j..j + 3)
                            .ok_or_else(|| invalid("invalid scan normals"))?
                        {
                            *x = -*x;
                        }
                    }
                }
            }
        }
        self.triangles = triangles;
        self.corner_normals = normals;
        self.appearance = appearance.finish();
        Ok(())
    }

    /// Cap simple, sufficiently planar boundary loops containing at most `max_edges` edges.
    /// New caps receive a neutral material; original facets retain their captured appearance.
    pub fn fill_scan_holes(&mut self, max_edges: u32) -> Result<()> {
        if !(3..=256).contains(&max_edges) {
            return Err(invalid("max_edges must be from 3 to 256"));
        }
        let top = Topology::new(self)?;
        let mut next = HashMap::new();
        let mut incoming = HashSet::new();
        for (&(a, b), e) in &top.edges {
            if e.same {
                return Err(invalid(
                    "orient inconsistent mesh normals before filling holes",
                ));
            }
            if e.second.is_some() {
                continue;
            }
            // Reverse the existing border so the cap and old surface share opposite half edges.
            let (from, to) = if e.forward { (b, a) } else { (a, b) };
            if next.insert(from, (to, e.first)).is_some() || !incoming.insert(to) {
                return Err(invalid("branching boundary cannot be filled safely"));
            }
        }
        if next.is_empty() {
            return Ok(());
        }
        let mut ordered_points = next
            .keys()
            .map(|&v| top.position(v).map(|p| (v, p.x)))
            .collect::<Result<Vec<_>>>()?;
        ordered_points.sort_unstable_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        let ordered: Vec<_> = ordered_points.into_iter().map(|(v, _)| v).collect();
        let mut visited = HashSet::new();
        let mut caps = Vec::new();
        let mut nested = HashSet::new();
        for &start in &ordered {
            if visited.contains(&start) {
                continue;
            }
            let mut ring = Vec::new();
            let mut v = start;
            while visited.insert(v) {
                ring.push(v);
                v = next
                    .get(&v)
                    .ok_or_else(|| invalid("boundary is not a closed loop"))?
                    .0;
            }
            if v != start {
                return Err(invalid("invalid boundary cycle"));
            }
            if ring.len() < 3 || ring.len() > max_edges as usize {
                continue;
            }
            let Some(cap) = planar_cap(&ring, &top, &next, &ordered, &mut nested)? else {
                continue;
            };
            caps.push((ring, cap));
        }
        caps.retain(|(ring, _)| !ring.iter().any(|v| nested.contains(v)));
        if caps.is_empty() {
            return Err(invalid(
                "no simple planar hole within the edge limit could be filled",
            ));
        }
        let mut appearance =
            crate::query::scan_edit::appearance::AppearanceBuilder::new(&self.appearance);
        for i in 0..self.triangles.len() / 3 {
            appearance.copy_face(i).map_err(|e| invalid(&e))?;
        }
        let mut triangles = self.triangles.to_vec();
        let mut normals = self.corner_normals.to_vec();
        for tri in caps.into_iter().flat_map(|(_, cap)| cap) {
            triangles.extend(tri);
            appearance.neutral_face().map_err(|e| invalid(&e))?;
            if !self.corner_normals.is_empty() {
                let [a, b, c] = [
                    top.position(tri[0])?,
                    top.position(tri[1])?,
                    top.position(tri[2])?,
                ];
                let n = (b - a)
                    .cross(c - a)
                    .normalized()
                    .ok_or_else(|| invalid("degenerate cap"))?;
                for _ in 0..3 {
                    normals.extend([n.x, n.y, n.z]);
                }
            }
        }
        self.triangles = triangles.into();
        self.corner_normals = normals.into();
        self.appearance = appearance.finish();
        Ok(())
    }
}

type P = [f64; 2];
fn orient(a: P, b: P, c: P) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}
fn planar_cap(
    ring: &[u32],
    top: &Topology<'_>,
    boundary: &HashMap<u32, (u32, u32)>,
    ordered: &[u32],
    nested: &mut HashSet<u32>,
) -> Result<Option<Vec<[u32; 3]>>> {
    if ring.len() < 3 {
        return Err(invalid("invalid boundary loop"));
    }
    let origin = top.position(*at(ring, 0)?)?;
    let pts = ring
        .iter()
        .map(|&v| top.position(v).map(|p| p - origin))
        .collect::<Result<Vec<_>>>()?;
    let scale = pts.iter().map(|p| p.len()).fold(0., f64::max);
    let eps = scale * 1e-7 + 1e-9;
    let area_eps = scale * eps * 0.01;
    let next = |i: usize, n: usize| if i + 1 < n { i + 1 } else { 0 };
    let mut sum = Vec3::ZERO;
    for i in 0..pts.len() {
        sum += at(&pts, i)?.cross(*at(&pts, next(i, pts.len()))?);
    }
    let Some(normal) = sum.normalized() else {
        return Ok(None);
    };
    if pts.iter().any(|p| p.dot(normal).abs() > eps) {
        return Ok(None);
    }
    let x = normal.any_perp();
    let y = normal.cross(x);
    let project = |p: Vec3| [p.dot(x), p.dot(y)];
    let xy: Vec<_> = pts.iter().copied().map(project).collect();
    let intersects = |a: P, b: P, c: P, d: P| {
        if a[0].max(b[0]) + eps < c[0].min(d[0])
            || c[0].max(d[0]) + eps < a[0].min(b[0])
            || a[1].max(b[1]) + eps < c[1].min(d[1])
            || c[1].max(d[1]) + eps < a[1].min(b[1])
        {
            return false;
        }
        let side = |v: f64| {
            if v > area_eps {
                1
            } else if v < -area_eps {
                -1
            } else {
                0
            }
        };
        side(orient(a, b, c)) * side(orient(a, b, d)) <= 0
            && side(orient(c, d, a)) * side(orient(c, d, b)) <= 0
    };
    for i in 0..ring.len() {
        let k = next(i, ring.len());
        let ri = *at(ring, i)?;
        let rk = *at(ring, k)?;
        let face = boundary
            .get(&ri)
            .ok_or_else(|| invalid("missing boundary edge"))?
            .1;
        let incident = *at(top.faces, face as usize)?;
        let welded = gather3(&top.weld, incident)?;
        let Some(third) = welded.into_iter().find(|v| *v != ri && *v != rk) else {
            return Ok(None);
        };
        let p = top.position(third)? - origin;
        if p.dot(normal).abs() <= eps && orient(*at(&xy, i)?, *at(&xy, k)?, project(p)) > area_eps {
            return Ok(None);
        }
        for j in i + 1..ring.len() {
            let l = next(j, ring.len());
            if j == k || l == i {
                continue;
            }
            if intersects(*at(&xy, i)?, *at(&xy, k)?, *at(&xy, j)?, *at(&xy, l)?) {
                return Ok(None);
            }
        }
    }
    let xmin = origin.x + pts.iter().map(|p| p.x).fold(f64::INFINITY, f64::min) - eps;
    let xmax = origin.x + pts.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max) + eps;
    let partition = |limit: f64, inclusive: bool| -> Result<usize> {
        let (mut low, mut high) = (0, ordered.len());
        while low < high {
            let mid = low + (high - low) / 2;
            let x = top.position(*at(ordered, mid)?)?.x;
            if if inclusive { x <= limit } else { x < limit } {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        Ok(low)
    };
    let low = partition(xmin, false)?;
    let high = partition(xmax, true)?;
    let own: HashSet<_> = ring.iter().copied().collect();
    let mut contains_ring = false;
    for &v in ordered
        .get(low..high)
        .ok_or_else(|| invalid("invalid boundary range"))?
    {
        let q = top.position(v)? - origin;
        if own.contains(&v) || q.dot(normal).abs() > eps {
            continue;
        }
        let q = project(q);
        let mut inside = false;
        for i in 0..xy.len() {
            let a = *at(&xy, i)?;
            let b = *at(&xy, next(i, xy.len()))?;
            inside ^= (a[1] > q[1]) != (b[1] > q[1])
                && q[0] < (b[0] - a[0]) * (q[1] - a[1]) / (b[1] - a[1]) + a[0];
        }
        if inside {
            nested.insert(v);
            contains_ring = true;
        }
    }
    if contains_ring {
        return Ok(None);
    }
    let mut order: Vec<_> = (0..ring.len()).collect();
    let mut out = Vec::new();
    while order.len() > 3 {
        let mut found = None;
        for i in 0..order.len() {
            let prev = if i == 0 { order.len() - 1 } else { i - 1 };
            let (a, b, c) = (
                *at(&order, prev)?,
                *at(&order, i)?,
                *at(&order, next(i, order.len()))?,
            );
            if orient(*at(&xy, a)?, *at(&xy, b)?, *at(&xy, c)?) <= area_eps {
                continue;
            }
            if top.edges.contains_key(&key(*at(ring, a)?, *at(ring, c)?)) {
                continue;
            }
            let mut blocked = false;
            for &j in &order {
                if j == a || j == b || j == c {
                    continue;
                }
                let mut inside = true;
                for [u, v] in [[a, b], [b, c], [c, a]] {
                    if !orient(*at(&xy, u)?, *at(&xy, v)?, *at(&xy, j)?).ge(&(-area_eps)) {
                        inside = false;
                        break;
                    }
                }
                if inside {
                    blocked = true;
                    break;
                }
            }
            if blocked {
                continue;
            }
            out.push([*at(ring, a)?, *at(ring, b)?, *at(ring, c)?]);
            found = Some(i);
            break;
        }
        let Some(index) = found else { return Ok(None) };
        let last = order.len() - 1;
        for i in index..last {
            let value = *at(&order, i + 1)?;
            *at_mut(&mut order, i)? = value;
        }
        order.pop();
    }
    let [a, b, c]: [usize; 3] = order
        .as_slice()
        .try_into()
        .map_err(|_| invalid("invalid cap order"))?;
    if orient(*at(&xy, a)?, *at(&xy, b)?, *at(&xy, c)?) <= area_eps {
        return Ok(None);
    }
    out.push([*at(ring, a)?, *at(ring, b)?, *at(ring, c)?]);
    Ok(Some(out))
}
