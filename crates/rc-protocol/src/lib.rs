pub mod codec;
pub mod commands;
pub mod datagram;
pub mod error;

pub use codec::{
    decode_control_envelope, encode_control_envelope, ControlEnvelope, MAX_CONTROL_FRAME_BYTES,
    PROTOCOL_MAGIC, PROTOCOL_VERSION,
};
pub use commands::{
    BlankMode, ControlCommand, HostEvent, InteractionMode, OverlayMode, PointerMode, SlideState,
};
pub use datagram::{PointerDatagram, POINTER_DATAGRAM_BYTES};
pub use error::ProtocolError;
