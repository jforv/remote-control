pub mod monitor;
pub mod renderer;
pub mod scene;

pub use monitor::{select_monitor, MonitorInfo};
pub use renderer::{OverlayFrameSnapshot, OverlayRenderer};
pub use scene::{
    OverlayScene, TrailPoint, MAX_ACTIVE_STROKE_POINTS, MAX_COMMITTED_STROKES, SPLINE_SUBDIVISIONS,
};
