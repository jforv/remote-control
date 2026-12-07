use serde::{Deserialize, Serialize};

/// 2D normalized point used in ink strokes and gesture trails.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point2D {
    pub x: f32,
    pub y: f32,
}

impl Point2D {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

fn perpendicular_distance(p: Point2D, start: Point2D, end: Point2D) -> f32 {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let len_sq = dx * dx + dy * dy;
    if len_sq <= 1e-12 {
        return ((p.x - start.x).powi(2) + (p.y - start.y).powi(2)).sqrt();
    }
    ((dy * p.x - dx * p.y + end.x * start.y - end.y * start.x).abs()) / len_sq.sqrt()
}

/// Ramer–Douglas–Peucker polyline decimation.
///
/// Reduces 120 Hz touch ink strokes by 60–80% while preserving geometric fidelity within `epsilon`.
pub fn decimate_rdp(points: &[Point2D], epsilon: f32) -> Vec<Point2D> {
    if points.len() <= 2 {
        return points.to_vec();
    }

    let first = points[0];
    let last = points[points.len() - 1];
    let mut max_dist = 0.0f32;
    let mut split_idx = 0usize;

    for (idx, &pt) in points.iter().enumerate().skip(1).take(points.len() - 2) {
        let d = perpendicular_distance(pt, first, last);
        if d > max_dist {
            max_dist = d;
            split_idx = idx;
        }
    }

    if max_dist > epsilon {
        let mut left = decimate_rdp(&points[..=split_idx], epsilon);
        let right = decimate_rdp(&points[split_idx..], epsilon);
        left.pop();
        left.extend_from_slice(&right);
        left
    } else {
        vec![first, last]
    }
}

/// Samples a smooth Catmull–Rom spline chain through control `points` with `subdivisions` per segment.
pub fn catmull_rom_chain(points: &[Point2D], subdivisions: usize) -> Vec<Point2D> {
    if points.len() < 2 || subdivisions == 0 {
        return points.to_vec();
    }
    let mut out = Vec::with_capacity((points.len() - 1) * subdivisions + 1);
    for i in 0..points.len() - 1 {
        let p0 = if i == 0 { points[0] } else { points[i - 1] };
        let p1 = points[i];
        let p2 = points[i + 1];
        let p3 = if i + 2 < points.len() {
            points[i + 2]
        } else {
            points[points.len() - 1]
        };

        for step in 0..subdivisions {
            let t = step as f32 / subdivisions as f32;
            let t2 = t * t;
            let t3 = t2 * t;
            let x = 0.5
                * ((2.0 * p1.x)
                    + (-p0.x + p2.x) * t
                    + (2.0 * p0.x - 5.0 * p1.x + 4.0 * p2.x - p3.x) * t2
                    + (-p0.x + 3.0 * p1.x - 3.0 * p2.x + p3.x) * t3);
            let y = 0.5
                * ((2.0 * p1.y)
                    + (-p0.y + p2.y) * t
                    + (2.0 * p0.y - 5.0 * p1.y + 4.0 * p2.y - p3.y) * t2
                    + (-p0.y + 3.0 * p1.y - 3.0 * p2.y + p3.y) * t3);
            out.push(Point2D::new(x, y));
        }
    }
    out.push(points[points.len() - 1]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rdp_collapses_collinear_points() {
        let pts = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(0.25, 0.001),
            Point2D::new(0.5, -0.001),
            Point2D::new(1.0, 0.0),
        ];
        let reduced = decimate_rdp(&pts, 0.01);
        assert_eq!(reduced.len(), 2);
        assert_eq!(reduced[0], Point2D::new(0.0, 0.0));
        assert_eq!(reduced[1], Point2D::new(1.0, 0.0));
    }

    #[test]
    fn catmull_rom_interpolates_endpoints() {
        let pts = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(0.5, 0.5),
            Point2D::new(1.0, 0.0),
        ];
        let curve = catmull_rom_chain(&pts, 4);
        assert_eq!(curve.len(), 9);
        assert_eq!(curve[0], pts[0]);
        assert_eq!(curve[curve.len() - 1], pts[2]);
    }
}
