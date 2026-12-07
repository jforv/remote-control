use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

/// Tools exposed on the Floating Multi-Tool FAB radial arc.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RadialTool {
    Laser,
    Spotlight,
    Ink,
    BlankScreen,
    AirMouse,
    VolumeNav,
}

impl RadialTool {
    pub const ALL: [Self; 6] = [
        Self::Laser,
        Self::Spotlight,
        Self::Ink,
        Self::BlankScreen,
        Self::AirMouse,
        Self::VolumeNav,
    ];
}

/// `O(1)` polar-sector marking-menu classifier with inner dead-zone and angular hysteresis.
#[derive(Debug, Clone)]
pub struct RadialMenuClassifier {
    dead_zone_radius: f32,
    hysteresis_rad: f32,
    active_index: Option<usize>,
}

impl Default for RadialMenuClassifier {
    fn default() -> Self {
        Self::new(24.0, 6.0f32.to_radians())
    }
}

impl RadialMenuClassifier {
    pub fn new(dead_zone_radius: f32, hysteresis_rad: f32) -> Self {
        Self {
            dead_zone_radius: dead_zone_radius.max(1.0),
            hysteresis_rad: hysteresis_rad.max(0.0),
            active_index: None,
        }
    }

    pub fn reset(&mut self) {
        self.active_index = None;
    }

    /// Classifies pointer offset `(dx, dy)` from FAB center into an optional `RadialTool`.
    pub fn classify(&mut self, dx: f32, dy: f32) -> Option<RadialTool> {
        let r = (dx * dx + dy * dy).sqrt();
        if r < self.dead_zone_radius {
            self.active_index = None;
            return None;
        }

        let n = RadialTool::ALL.len();
        let sector_width = TAU / n as f32;
        let mut angle = dy.atan2(dx);
        if angle < 0.0 {
            angle += TAU;
        }

        if let Some(current) = self.active_index {
            let center = (current as f32 + 0.5) * sector_width;
            let diff = Self::angular_distance(angle, center);
            if diff <= (sector_width * 0.5) + self.hysteresis_rad {
                return Some(RadialTool::ALL[current]);
            }
        }

        let idx = ((angle / sector_width).floor() as usize) % n;
        self.active_index = Some(idx);
        Some(RadialTool::ALL[idx])
    }

    fn angular_distance(a: f32, b: f32) -> f32 {
        let diff = (a - b).abs() % TAU;
        if diff > std::f32::consts::PI {
            TAU - diff
        } else {
            diff
        }
    }
}

/// Critically damped analytical spring for snapping a dragged FAB to the nearest screen edge.
#[derive(Debug, Clone, Copy)]
pub struct EdgeSnapSpring {
    omega: f32,
}

impl Default for EdgeSnapSpring {
    fn default() -> Self {
        Self { omega: 18.0 }
    }
}

impl EdgeSnapSpring {
    pub fn new(omega: f32) -> Self {
        Self {
            omega: omega.max(1.0),
        }
    }

    /// Returns `(next_pos, next_vel)` after `dt` seconds converging toward `target` with zero overshoot.
    pub fn step(&self, pos: f32, vel: f32, target: f32, dt: f32) -> (f32, f32) {
        if dt <= 0.0 {
            return (pos, vel);
        }
        let x = pos - target;
        let exp = (-self.omega * dt).exp();
        let c2 = vel + self.omega * x;
        let next_x = (x + c2 * dt) * exp;
        let next_vel = (c2 - self.omega * (x + c2 * dt)) * exp;
        (target + next_x, next_vel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dead_zone_and_sector_hysteresis_prevent_flicker() {
        let mut clf = RadialMenuClassifier::default();
        assert_eq!(clf.classify(5.0, 5.0), None);

        // Sector 0 spans [0, 60 deg)
        let t0 = clf.classify(60.0, 30.0);
        assert_eq!(t0, Some(RadialTool::Laser));

        // Slightly past 60 deg (63 deg) stays on Laser due to 6 deg hysteresis
        let angle_63 = 63.0f32.to_radians();
        let t_hyst = clf.classify(80.0 * angle_63.cos(), 80.0 * angle_63.sin());
        assert_eq!(t_hyst, Some(RadialTool::Laser));

        // Well into sector 1 (90 deg) switches to Spotlight
        let t1 = clf.classify(0.0, 80.0);
        assert_eq!(t1, Some(RadialTool::Spotlight));
    }

    #[test]
    fn edge_snap_spring_converges_without_overshoot() {
        let spring = EdgeSnapSpring::default();
        let mut pos = 120.0;
        let mut vel = 0.0;
        let target = 24.0;
        for _ in 0..30 {
            (pos, vel) = spring.step(pos, vel, target, 1.0 / 60.0);
            assert!(
                pos >= target - 1e-3,
                "critically damped must not overshoot: {pos}"
            );
        }
        assert!((pos - target).abs() < 0.5, "did not converge: {pos}");
    }
}
