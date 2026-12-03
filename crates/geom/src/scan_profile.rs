//! Shared native circular contour recognition.
#[cfg(test)]
use crate::prelude::*;
#[cfg(test)]
use cad_values::Vec2;
pub use solidcraft_kernel_services::scan_profile::{CircleFit, circle_contour};
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    fn ring(n: usize, radius: f64) -> Vec<Vec2> {
        (0..=n)
            .map(|i| {
                let angle = i as f64 / n as f64 * std::f64::consts::TAU;
                Vec2::new(1000. + radius * angle.cos(), -50. + radius * angle.sin())
            })
            .collect()
    }
    #[test]
    fn recognizes_translated_circle_and_reports_polyline_chord_error() {
        let points = ring(96, 10.);
        let fit = circle_contour(&points, 0.006).unwrap();
        assert!(fit.center.dist(Vec2::new(1000., -50.)) < 1e-9);
        assert!((fit.radius - 10.).abs() < 1e-9);
        assert!((fit.max_error - 10. * (1. - (std::f64::consts::PI / 96.).cos())).abs() < 1e-9);
        assert_eq!(fit.sampled_points, 96);
        assert!(fit.rms_error < 1e-9);
    }
    #[test]
    fn noisy_circle_passes_but_one_outlier_cannot_be_hidden() {
        let mut points = ring(128, 20.);
        for p in points.iter_mut().take(128).step_by(3) {
            p.x += 0.002;
        }
        let last = points.len() - 1;
        points[last] = points[0];
        assert!(circle_contour(&points, 0.01).is_some());
        points[30].x += 1.;
        assert!(circle_contour(&points, 0.01).is_none());
    }
    #[test]
    fn rejects_partial_arcs_polygons_ellipses_and_degenerate_lines() {
        let mut partial = ring(64, 10.);
        partial.truncate(48);
        assert!(circle_contour(&partial, 0.1).is_none());
        partial.push(partial[0]);
        assert!(circle_contour(&partial, 0.1).is_none());
        let mut square = Vec::new();
        for (a, b) in [
            (Vec2::new(0., 0.), Vec2::new(4., 0.)),
            (Vec2::new(4., 0.), Vec2::new(4., 4.)),
            (Vec2::new(4., 4.), Vec2::new(0., 4.)),
            (Vec2::new(0., 4.), Vec2::new(0., 0.)),
        ] {
            for i in 0..4 {
                square.push(a + (b - a) * (i as f64 / 4.));
            }
        }
        square.push(square[0]);
        assert!(circle_contour(&square, 0.01).is_none());
        let mut ellipse = ring(64, 10.);
        for p in &mut ellipse {
            p.y *= 2.;
        }
        assert!(circle_contour(&ellipse, 0.01).is_none());
        assert!(circle_contour(&vec![Vec2::ZERO; 20], 0.01).is_none());
    }
}
