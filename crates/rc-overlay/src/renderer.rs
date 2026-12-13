use crate::scene::TrailPoint;
use rc_algorithms::Point2D;
use rc_protocol::OverlayMode;
use serde::{Deserialize, Serialize};

/// Immutable snapshot passed from `OverlayScene` to any `OverlayRenderer` (Tauri canvas, WebGPU, etc.).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayFrameSnapshot {
    pub mode: OverlayMode,
    pub pointer: Option<Point2D>,
    pub spotlight_radius: f32,
    pub trail: Vec<TrailPoint>,
    pub committed_strokes: Vec<Vec<Point2D>>,
    pub active_stroke: Vec<Point2D>,
}

/// Segregated renderer port (DIP/ISP).
pub trait OverlayRenderer: Send + Sync {
    fn render(&self, snapshot: &OverlayFrameSnapshot);
}
