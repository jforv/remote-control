use crate::renderer::OverlayFrameSnapshot;
use rc_algorithms::{catmull_rom_chain, decimate_rdp, OneEuroFilter2D, Point2D, RingBuffer};
use rc_protocol::{OverlayMode, PointerDatagram, PointerMode};
use serde::{Deserialize, Serialize};

pub const MAX_COMMITTED_STROKES: usize = 128;
pub const MAX_ACTIVE_STROKE_POINTS: usize = 2048;
pub const SPLINE_SUBDIVISIONS: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrailPoint {
    pub x: f32,
    pub y: f32,
    pub timestamp_us: u32,
}

/// Pure-Rust scene state for the click-through desktop overlay window.
pub struct OverlayScene {
    mode: OverlayMode,
    filter: OneEuroFilter2D,
    pointer: Option<Point2D>,
    spotlight_radius: f32,
    trail: RingBuffer<TrailPoint, 32>,
    active_stroke: Vec<Point2D>,
    committed_strokes: Vec<Vec<Point2D>>,
    last_timestamp_us: Option<u32>,
}

impl Default for OverlayScene {
    fn default() -> Self {
        Self::new()
    }
}

impl OverlayScene {
    pub fn new() -> Self {
        Self {
            mode: OverlayMode::Hidden,
            filter: OneEuroFilter2D::default(),
            pointer: None,
            spotlight_radius: 0.14,
            trail: RingBuffer::new(),
            active_stroke: Vec::new(),
            committed_strokes: Vec::new(),
            last_timestamp_us: None,
        }
    }

    pub fn mode(&self) -> OverlayMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: OverlayMode) {
        self.mode = mode;
        if mode == OverlayMode::Hidden {
            self.pointer = None;
            self.trail.clear();
            self.filter.reset();
            self.last_timestamp_us = None;
        }
    }

    pub fn adjust_spotlight_radius(&mut self, delta: f32) {
        self.spotlight_radius = (self.spotlight_radius + delta).clamp(0.05, 0.45);
    }

    pub fn undo_stroke(&mut self) {
        self.committed_strokes.pop();
    }

    pub fn clear_strokes(&mut self) {
        self.active_stroke.clear();
        self.committed_strokes.clear();
    }

    pub fn apply_datagram(&mut self, dg: &PointerDatagram) {
        let clamped_x = dg.x_norm.clamp(0.0, 1.0);
        let clamped_y = dg.y_norm.clamp(0.0, 1.0);

        let dt = self.last_timestamp_us.map_or(1.0 / 120.0, |prev| {
            let delta_us = dg.timestamp_us.wrapping_sub(prev);
            (delta_us as f32 / 1_000_000.0).clamp(0.001, 0.1)
        });
        self.last_timestamp_us = Some(dg.timestamp_us);

        let (sx, sy) = self.filter.filter(clamped_x, clamped_y, dt);
        let pt = Point2D::new(sx.clamp(0.0, 1.0), sy.clamp(0.0, 1.0));
        self.pointer = Some(pt);

        match dg.mode {
            PointerMode::Laser => {
                self.mode = OverlayMode::Laser;
                self.trail.push(TrailPoint {
                    x: pt.x,
                    y: pt.y,
                    timestamp_us: dg.timestamp_us,
                });
            }
            PointerMode::Spotlight => {
                self.mode = OverlayMode::Spotlight;
            }
            PointerMode::InkDown => {
                self.mode = OverlayMode::Ink;
                self.active_stroke.clear();
                self.active_stroke.push(pt);
            }
            PointerMode::InkMove => {
                self.mode = OverlayMode::Ink;
                self.active_stroke.push(pt);
                if self.active_stroke.len() >= MAX_ACTIVE_STROKE_POINTS {
                    let decimated = decimate_rdp(&self.active_stroke, 0.0025);
                    if decimated.len() >= MAX_ACTIVE_STROKE_POINTS {
                        let keep_from = decimated.len() - (MAX_ACTIVE_STROKE_POINTS / 2);
                        self.active_stroke = decimated[keep_from..].to_vec();
                    } else {
                        self.active_stroke = decimated;
                    }
                }
            }
            PointerMode::InkUp => {
                if !self.active_stroke.is_empty() {
                    let compressed = decimate_rdp(&self.active_stroke, 0.0025);
                    if self.committed_strokes.len() >= MAX_COMMITTED_STROKES {
                        self.committed_strokes.remove(0);
                    }
                    self.committed_strokes.push(compressed);
                    self.active_stroke.clear();
                }
            }
            PointerMode::Hover => {
                self.pointer = None;
                self.trail.clear();
            }
        }
    }

    pub fn snapshot(&self) -> OverlayFrameSnapshot {
        OverlayFrameSnapshot {
            mode: self.mode,
            pointer: self.pointer,
            spotlight_radius: self.spotlight_radius,
            trail: self.trail.iter().copied().collect(),
            committed_strokes: self
                .committed_strokes
                .iter()
                .map(|stroke| catmull_rom_chain(stroke, SPLINE_SUBDIVISIONS))
                .collect(),
            active_stroke: catmull_rom_chain(&self.active_stroke, SPLINE_SUBDIVISIONS),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_coordinates_and_manages_ink_undo_clear() {
        let mut scene = OverlayScene::new();
        scene.apply_datagram(&PointerDatagram {
            seq: 1,
            timestamp_us: 0,
            x_norm: 1.5,
            y_norm: -0.2,
            mode: PointerMode::Laser,
            pressure: 255,
        });
        let snap = scene.snapshot();
        assert_eq!(snap.mode, OverlayMode::Laser);
        let pt = snap.pointer.expect("pointer present");
        assert!((0.0..=1.0).contains(&pt.x));
        assert!((0.0..=1.0).contains(&pt.y));
        assert_eq!(snap.trail.len(), 1);

        // Ink stroke commit + undo + clear
        for (idx, (x, y, mode)) in [
            (0.1, 0.1, PointerMode::InkDown),
            (0.2, 0.1, PointerMode::InkMove),
            (0.3, 0.1, PointerMode::InkUp),
        ]
        .into_iter()
        .enumerate()
        {
            scene.apply_datagram(&PointerDatagram {
                seq: idx as u64 + 2,
                timestamp_us: (idx as u32 + 1) * 8_333,
                x_norm: x,
                y_norm: y,
                mode,
                pressure: 200,
            });
        }
        assert_eq!(scene.snapshot().committed_strokes.len(), 1);
        scene.undo_stroke();
        assert_eq!(
            scene.snapshot().committed_strokes,
            Vec::<Vec<Point2D>>::new()
        );
        scene.clear_strokes();
        assert_eq!(scene.snapshot().active_stroke, Vec::new());
    }

    #[test]
    fn bounded_memory_under_60_minute_simulation() {
        let mut scene = OverlayScene::new();
        for i in 0..500u32 {
            let t = i as f32 / 500.0;
            scene.apply_datagram(&PointerDatagram {
                seq: u64::from(i) + 1,
                timestamp_us: i * 8_333,
                x_norm: t,
                y_norm: (t * std::f32::consts::TAU).sin().mul_add(0.25, 0.5),
                mode: PointerMode::Laser,
                pressure: 255,
            });
        }
        assert!(scene.snapshot().trail.len() <= 32);

        let mut seq = 1_000u64;
        for s in 0..200u32 {
            let y = ((s % 10) as f32) * 0.08 + 0.1;
            for (step, mode) in [
                PointerMode::InkDown,
                PointerMode::InkMove,
                PointerMode::InkMove,
                PointerMode::InkUp,
            ]
            .into_iter()
            .enumerate()
            {
                seq += 1;
                scene.apply_datagram(&PointerDatagram {
                    seq,
                    timestamp_us: (seq as u32) * 8_333,
                    x_norm: (step as f32) * 0.2 + 0.1,
                    y_norm: y + if step == 1 { 0.05 } else { 0.0 },
                    mode,
                    pressure: 220,
                });
            }
        }

        let snap = scene.snapshot();
        assert!(snap.committed_strokes.len() <= MAX_COMMITTED_STROKES);
        assert!(snap.committed_strokes[0].len() > 3);
    }

    #[test]
    fn snapshot_serializes_to_camel_case_json() {
        let mut scene = OverlayScene::new();
        scene.apply_datagram(&PointerDatagram {
            seq: 1,
            timestamp_us: 8_333,
            x_norm: 0.5,
            y_norm: 0.5,
            mode: PointerMode::Laser,
            pressure: 255,
        });
        let json = serde_json::to_string(&scene.snapshot()).expect("serialize snapshot");
        assert!(json.contains("\"spotlightRadius\""));
        assert!(json.contains("\"timestampUs\""));
        assert!(json.contains("\"committedStrokes\""));
        assert!(json.contains("\"activeStroke\""));
    }
}
