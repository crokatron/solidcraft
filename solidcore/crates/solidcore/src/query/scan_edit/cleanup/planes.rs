use super::{at, at_mut, gather3, invalid};
use crate::query::scan_edit::{MeshData, Result};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};

type Point = [f64; 3];
type Key = [u64; 3];
fn key(p: Point) -> Key {
    p.map(|v| if v == 0.0 { 0 } else { v.to_bits() })
}

/// A source vertex or the intersection of an original triangle side with the plane.
#[derive(Clone, Copy)]
enum Corner {
    Vertex(usize),
    Cut(usize, usize),
}

fn polygon(face: [u32; 3], dist: &[f64], out: &mut [Corner; 4]) -> Result<usize> {
    let mut n = 0;
    for (i, j) in [(0, 1), (1, 2), (2, 0)] {
        let (a, b) = (
            *at(dist, *at(&face, i)? as usize)?,
            *at(dist, *at(&face, j)? as usize)?,
        );
        if a >= 0.0 {
            *at_mut(out, n)? = Corner::Vertex(i);
            n += 1;
        }
        if (a < 0.0 && b > 0.0) || (a > 0.0 && b < 0.0) {
            *at_mut(out, n)? = Corner::Cut(i, j);
            n += 1;
        }
    }
    Ok(n)
}

fn interpolate(a: Point, b: Point, t: f64) -> Point {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}
fn cut(points: &[Point], ds: &[f64], a: u32, b: u32) -> Result<(Point, f64)> {
    let (pa, pb) = (*at(points, a as usize)?, *at(points, b as usize)?);
    let (da, db) = (*at(ds, a as usize)?, *at(ds, b as usize)?);
    // Identical bit patterns for opposite windings and triangles duplicated across STL seams.
    if key(pa) <= key(pb) {
        let t = da / (da - db);
        Ok((interpolate(pa, pb, t), t))
    } else {
        let t = db / (db - da);
        Ok((interpolate(pb, pa, t), 1.0 - t))
    }
}

fn distances(points: &[Point], plane: [f64; 4]) -> Vec<f64> {
    let [x, y, z, c] = plane;
    points
        .par_iter()
        .map(|p| {
            let v = x * p[0] + y * p[1] + z * p[2] + c;
            let eps = 8.0
                * f64::EPSILON
                * ((x * p[0]).abs() + (y * p[1]).abs() + (z * p[2]).abs() + c.abs()).max(1.0);
            if v.abs() <= eps {
                0.0
            } else {
                v
            }
        })
        .collect()
}

impl MeshData {
    /// Clip against the nonnegative half-space of a plane in mesh-local coordinates.
    pub fn trim_scan_plane(&mut self, plane: [f64; 4]) -> Result<()> {
        let (p, faces) = self.scan_arrays()?;
        let d = distances(p, plane);
        let mut remap = vec![u32::MAX; p.len()];
        let mut cuts = HashMap::new();
        let mut positions = Vec::new();
        let mut indices = Vec::new();
        let mut normals = Vec::new();
        let mut appearance =
            crate::query::scan_edit::appearance::AppearanceBuilder::new(&self.appearance);
        let shading = bytemuck::try_cast_slice::<f64, [f64; 3]>(&self.corner_normals)
            .map_err(|_| invalid("invalid scan normals"))?;
        let mut removed = false;
        for (f, &face) in faces.iter().enumerate() {
            if gather3(&d, face)?.iter().any(|&value| value < 0.) {
                removed = true;
            }
            let mut corners = [Corner::Vertex(0); 4];
            let n = polygon(face, &d, &mut corners)?;
            if n < 3 {
                continue;
            }
            let mut verts = [0; 4];
            let mut ns = [[0.; 3]; 4];
            let mut weights = [[0.; 3]; 4];
            for (k, corner) in corners
                .get(..n)
                .ok_or_else(|| invalid("invalid trim polygon"))?
                .iter()
                .enumerate()
            {
                let (slot, pos) = match *corner {
                    Corner::Vertex(a) => {
                        *at_mut(at_mut(&mut weights, k)?, a)? = 1.;
                        let i = *at(&face, a)? as usize;
                        if !shading.is_empty() {
                            *at_mut(&mut ns, k)? = *at(shading, 3 * f + a)?;
                        }
                        (at_mut(&mut remap, i)?, *at(p, i)?)
                    }
                    Corner::Cut(a, b) => {
                        let (u, v) = (*at(&face, a)?, *at(&face, b)?);
                        let (pt, t) = cut(p, &d, u, v)?;
                        *at_mut(at_mut(&mut weights, k)?, a)? = 1. - t;
                        *at_mut(at_mut(&mut weights, k)?, b)? = t;
                        if !shading.is_empty() {
                            let v =
                                interpolate(*at(shading, 3 * f + a)?, *at(shading, 3 * f + b)?, t);
                            let len = v.iter().map(|x| x * x).sum::<f64>().sqrt();
                            *at_mut(&mut ns, k)? = if len > 0. {
                                v.map(|x| x / len)
                            } else {
                                *at(shading, 3 * f + a)?
                            };
                        }
                        (cuts.entry(key(pt)).or_insert(u32::MAX), pt)
                    }
                };
                if *slot == u32::MAX {
                    let i = positions.len() / 3;
                    if i >= u32::MAX as usize {
                        return Err(invalid("trim exceeds the mesh vertex limit"));
                    }
                    *slot = i as u32;
                    positions.extend(pos);
                }
                *at_mut(&mut verts, k)? = *slot;
            }
            for i in 1..n - 1 {
                appearance
                    .interpolate_face(f, [weights[0], *at(&weights, i)?, *at(&weights, i + 1)?])
                    .map_err(|e| invalid(&e))?;
                for j in [0, i, i + 1] {
                    indices.push(*at(&verts, j)?);
                    if !shading.is_empty() {
                        normals.extend(*at(&ns, j)?);
                    }
                }
            }
        }
        if indices.is_empty() {
            return Err(invalid("the selected side contains no triangles"));
        }
        if !removed {
            return Err(invalid(
                "the plane does not trim this mesh on the selected side",
            ));
        }
        self.positions = positions.into();
        self.triangles = indices.into();
        self.corner_normals = normals.into();
        self.appearance = appearance.finish();
        Ok(())
    }

    /// Shared endpoints and unique section segments. A patch lying in the plane contributes its perimeter.
    pub fn section_scan_plane(&self, plane: [f64; 4]) -> Result<(Vec<Point>, Vec<[usize; 2]>)> {
        let (p, faces) = self.scan_arrays()?;
        let d = distances(p, plane);
        let mut ids = HashMap::new();
        let mut pts = Vec::new();
        let mut edges = HashSet::new();
        let mut coplanar = HashMap::<[usize; 2], usize>::new();
        let mut segment = |a: Point, b: Point, coplanar_face: bool| {
            if key(a) == key(b) {
                return;
            }
            let mut pair = [a, b].map(|p| {
                *ids.entry(key(p)).or_insert_with(|| {
                    pts.push(p);
                    pts.len() - 1
                })
            });
            pair.sort_unstable();
            if coplanar_face {
                *coplanar.entry(pair).or_default() += 1;
            } else {
                edges.insert(pair);
            }
        };
        for &face in faces {
            let ds = gather3(&d, face)?;
            if ds.iter().all(|&x| x > 0.) || ds.iter().all(|&x| x < 0.) {
                continue;
            }
            let vertex = |i: usize| -> Result<Point> { Ok(*at(p, *at(&face, i)? as usize)?) };
            if ds == [0.; 3] {
                for i in 0..3 {
                    segment(vertex(i)?, vertex((i + 1) % 3)?, true);
                }
                continue;
            }
            let mut hits = [[0.; 3]; 3];
            let mut n = 0;
            for i in 0..3 {
                let j = (i + 1) % 3;
                if *at(&ds, i)? == 0. {
                    *at_mut(&mut hits, n)? = vertex(i)?;
                    n += 1;
                } else if *at(&ds, j)? != 0.
                    && at(&ds, i)?.is_sign_positive() != at(&ds, j)?.is_sign_positive()
                {
                    *at_mut(&mut hits, n)? = cut(p, &d, *at(&face, i)?, *at(&face, j)?)?.0;
                    n += 1;
                }
            }
            if n == 2 {
                segment(hits[0], hits[1], false);
            }
        }
        edges.extend(
            coplanar
                .into_iter()
                .filter(|(_, n)| *n == 1)
                .map(|(e, _)| e),
        );
        if edges.is_empty() {
            return Err(invalid("the plane contains no section segments"));
        }
        let mut segments: Vec<_> = edges.into_iter().collect();
        segments.sort_unstable();
        Ok((pts, segments))
    }
}
