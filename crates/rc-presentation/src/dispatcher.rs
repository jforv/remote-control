use crate::{AdapterRegistry, OverlayPort, PresentationError};
use rc_protocol::ControlCommand;

/// Pure-Rust command dispatcher depending strictly on SOLID trait ports (DIP).
pub struct CommandDispatcher<'a> {
    registry: &'a AdapterRegistry,
    overlay: &'a dyn OverlayPort,
}

impl<'a> CommandDispatcher<'a> {
    pub fn new(registry: &'a AdapterRegistry, overlay: &'a dyn OverlayPort) -> Self {
        Self { registry, overlay }
    }

    pub fn dispatch(&self, command: &ControlCommand) -> Result<Option<u64>, PresentationError> {
        match command {
            ControlCommand::Ping(nonce) => Ok(Some(*nonce)),
            ControlCommand::SetOverlayMode(mode) => {
                self.overlay.set_mode(*mode);
                Ok(None)
            }
            ControlCommand::UndoAnnotation => {
                self.overlay.undo_annotation();
                Ok(None)
            }
            ControlCommand::ClearAnnotations => {
                self.overlay.clear_annotations();
                Ok(None)
            }
            other => {
                let adapter = self
                    .registry
                    .active()
                    .ok_or(PresentationError::NoAdapterAvailable)?;
                let nav = adapter.navigator();
                match other {
                    ControlCommand::NextSlide => nav.next_slide()?,
                    ControlCommand::PrevSlide => nav.prev_slide()?,
                    ControlCommand::FirstSlide => nav.first_slide()?,
                    ControlCommand::LastSlide => nav.last_slide()?,
                    ControlCommand::GoToSlide(idx) => nav.go_to_slide(*idx)?,
                    ControlCommand::StartPresentation => nav.start_presentation()?,
                    ControlCommand::EndPresentation => nav.end_presentation()?,
                    ControlCommand::ToggleBlank(mode) => nav.toggle_blank(*mode)?,
                    ControlCommand::Ping(_)
                    | ControlCommand::SetOverlayMode(_)
                    | ControlCommand::UndoAnnotation
                    | ControlCommand::ClearAnnotations => {}
                }
                Ok(None)
            }
        }
    }
}
