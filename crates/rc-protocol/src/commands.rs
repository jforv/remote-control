use serde::{Deserialize, Serialize};

/// Blank screen mode supported by presentation hosts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BlankMode {
    Black,
    White,
}

/// Active overlay mode rendered on the host click-through window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OverlayMode {
    Hidden,
    Laser,
    Spotlight,
    Ink,
}

/// Mobile controller interaction mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InteractionMode {
    Hybrid,
    FabOnly,
    GestureOnly,
}

/// Per-datagram pointer action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum PointerMode {
    Hover = 0,
    Laser = 1,
    Spotlight = 2,
    InkDown = 3,
    InkMove = 4,
    InkUp = 5,
}

impl PointerMode {
    pub fn from_u8(value: u8) -> Result<Self, crate::ProtocolError> {
        match value {
            0 => Ok(Self::Hover),
            1 => Ok(Self::Laser),
            2 => Ok(Self::Spotlight),
            3 => Ok(Self::InkDown),
            4 => Ok(Self::InkMove),
            5 => Ok(Self::InkUp),
            other => Err(crate::ProtocolError::InvalidPointerMode(other)),
        }
    }
}

/// Strictly allowlisted presentation & overlay commands.
///
/// Security invariant: Never accepts arbitrary keycodes or shell strings.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ControlCommand {
    NextSlide,
    PrevSlide,
    FirstSlide,
    LastSlide,
    GoToSlide(u16),
    StartPresentation,
    EndPresentation,
    ToggleBlank(BlankMode),
    SetOverlayMode(OverlayMode),
    UndoAnnotation,
    ClearAnnotations,
    Ping(u64),
}

/// Live presentation state published from Desktop Host to Mobile Controller.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlideState {
    pub app_name: String,
    pub current_slide: u16,
    pub total_slides: u16,
    pub is_presenting: bool,
    pub blank_mode: Option<BlankMode>,
    pub overlay_mode: OverlayMode,
}

/// Events sent from Desktop Host back to paired Mobile Controller.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum HostEvent {
    SlideStateChanged(SlideState),
    SpeakerNotesUpdated {
        slide_index: u16,
        notes: String,
    },
    SlidePreviewUpdated {
        slide_index: u16,
        blake3_hash: [u8; 32],
        png_bytes: Vec<u8>,
    },
    Pong(u64),
    SessionRevoked,
}
