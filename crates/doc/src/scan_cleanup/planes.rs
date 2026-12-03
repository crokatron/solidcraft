#[cfg(test)]
mod tests {
    use crate::MeshData;
    fn square() -> MeshData {
        MeshData {
            appearance: None,
            name: "quad".into(),
            color: None,
            positions: vec![-1., -1., 0., 1., -1., 0., 1., 1., 0., -1., 1., 0.].into(),
            triangles: vec![0, 1, 2, 0, 2, 3].into(),
            corner_normals: [0., 0., 1.].repeat(6).into(),
        }
    }

    #[test]
    fn crossing_facets_are_split_with_shared_points_normals_and_winding() {
        for sign in [-1., 1.] {
            let mut m = square();
            m.trim_scan_plane([sign, 0., 0., 0.]).unwrap();
            assert_eq!(m.triangles.len(), 9);
            assert_eq!(m.positions.len(), 15);
            assert_eq!(m.corner_normals.len(), 27);
            let points = m.positions.as_chunks::<3>().0;
            assert!(points.iter().all(|p| sign * p[0] >= 0.));
            let area: f64 = m
                .triangles
                .as_chunks::<3>()
                .0
                .iter()
                .map(|f| {
                    let [a, b, c] = f.map(|i| points[i as usize]);
                    ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) * 0.5
                })
                .sum();
            assert_eq!(area, 2.);
        }
        let mut m = square();
        assert!(m.trim_scan_plane([1., 0., 0., -2.]).is_err());
        assert_eq!(m.triangles, square().triangles);
    }
    #[test]
    fn plane_sections_join_at_shared_edges_and_ignore_coplanar_diagonals() {
        let m = square();
        let (_, edges) = m.section_scan_plane([0., 0., 1., 0.]).unwrap();
        assert_eq!(edges.len(), 4);
        let (pts, edges) = m.section_scan_plane([1., 0., 0., 0.]).unwrap();
        assert_eq!(pts.len(), 3);
        assert_eq!(edges.len(), 2);
        assert!(pts.iter().all(|p| p[0] == 0.));
        assert!(m.section_scan_plane([0., 1., 0., -4.]).is_err());
    }
}
