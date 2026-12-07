use bitflags::bitflags;
use rc_protocol::{BlankMode, OverlayMode, SlideState};
use thiserror::Error;

bitflags! {
    /// Honest capability flags declared by each presentation adapter (LSP).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct AdapterCapabilities: u32 {
        const SLIDE_NAV      = 1 << 0;
        const GOTO_SLIDE     = 1 << 1;
        const BLANK_SCREEN   = 1 << 2;
        const SPEAKER_NOTES  = 1 << 3;
        const SLIDE_PREVIEWS = 1 << 4;
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PresentationError {
    #[error("capability unsupported by active adapter: {0}")]
    UnsupportedCapability(&'static str),
    #[error("no active presentation adapter available")]
    NoAdapterAvailable,
    #[error("slide index out of bounds: {0}")]
    InvalidSlideIndex(u16),
    #[error("adapter backend error: {0}")]
    Backend(String),
}

/// Identity & availability contract for presentation adapters.
pub trait PresentationAdapter: Send + Sync {
    fn id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    fn priority(&self) -> u8;
    fn is_available(&self) -> bool;
    fn capabilities(&self) -> AdapterCapabilities;
    fn navigator(&self) -> &dyn SlideNavigator;
    fn inspector(&self) -> Option<&dyn SlideInspector>;
}

/// Segregated navigation port (ISP).
pub trait SlideNavigator: Send + Sync {
    fn next_slide(&self) -> Result<(), PresentationError>;
    fn prev_slide(&self) -> Result<(), PresentationError>;
    fn first_slide(&self) -> Result<(), PresentationError>;
    fn last_slide(&self) -> Result<(), PresentationError>;
    fn go_to_slide(&self, index: u16) -> Result<(), PresentationError>;
    fn start_presentation(&self) -> Result<(), PresentationError>;
    fn end_presentation(&self) -> Result<(), PresentationError>;
    fn toggle_blank(&self, mode: BlankMode) -> Result<(), PresentationError>;
}

/// Segregated metadata & preview port (ISP).
pub trait SlideInspector: Send + Sync {
    fn current_state(&self) -> Result<SlideState, PresentationError>;
    fn speaker_notes(&self, slide_index: u16) -> Result<String, PresentationError>;
    fn slide_preview_png(&self, slide_index: u16) -> Result<Vec<u8>, PresentationError>;
}

/// Segregated overlay control port injected into `CommandDispatcher` (DIP).
pub trait OverlayPort: Send + Sync {
    fn set_mode(&self, mode: OverlayMode);
    fn undo_annotation(&self);
    fn clear_annotations(&self);
}
