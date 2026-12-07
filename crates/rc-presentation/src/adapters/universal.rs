use crate::traits::{
    AdapterCapabilities, PresentationAdapter, PresentationError, SlideInspector, SlideNavigator,
};
use rc_protocol::BlankMode;
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HidKeyIntent {
    RightArrow,
    LeftArrow,
    Home,
    End,
    StartShow,
    Escape,
    BlackScreen,
    WhiteScreen,
}

/// Universal OS-input baseline adapter (works with `PowerPoint`, Keynote, Google Slides, Canva, PDF).
#[derive(Default)]
pub struct UniversalHidAdapter {
    dispatched_intents: Mutex<Vec<HidKeyIntent>>,
}

impl UniversalHidAdapter {
    pub fn recorded_intents(&self) -> Vec<HidKeyIntent> {
        self.dispatched_intents
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    fn emit(&self, intent: HidKeyIntent) -> Result<(), PresentationError> {
        let mut guard = self
            .dispatched_intents
            .lock()
            .map_err(|_| PresentationError::Backend("mutex poisoned".to_string()))?;
        guard.push(intent);
        Ok(())
    }
}

impl PresentationAdapter for UniversalHidAdapter {
    fn id(&self) -> &'static str {
        "universal-hid"
    }

    fn display_name(&self) -> &'static str {
        "Universal Mode (Any Presentation App)"
    }

    fn priority(&self) -> u8 {
        10
    }

    fn is_available(&self) -> bool {
        true
    }

    fn capabilities(&self) -> AdapterCapabilities {
        AdapterCapabilities::SLIDE_NAV | AdapterCapabilities::BLANK_SCREEN
    }

    fn navigator(&self) -> &dyn SlideNavigator {
        self
    }

    fn inspector(&self) -> Option<&dyn SlideInspector> {
        None
    }
}

impl SlideNavigator for UniversalHidAdapter {
    fn next_slide(&self) -> Result<(), PresentationError> {
        self.emit(HidKeyIntent::RightArrow)
    }

    fn prev_slide(&self) -> Result<(), PresentationError> {
        self.emit(HidKeyIntent::LeftArrow)
    }

    fn first_slide(&self) -> Result<(), PresentationError> {
        self.emit(HidKeyIntent::Home)
    }

    fn last_slide(&self) -> Result<(), PresentationError> {
        self.emit(HidKeyIntent::End)
    }

    fn go_to_slide(&self, _index: u16) -> Result<(), PresentationError> {
        Err(PresentationError::UnsupportedCapability("GOTO_SLIDE"))
    }

    fn start_presentation(&self) -> Result<(), PresentationError> {
        self.emit(HidKeyIntent::StartShow)
    }

    fn end_presentation(&self) -> Result<(), PresentationError> {
        self.emit(HidKeyIntent::Escape)
    }

    fn toggle_blank(&self, mode: BlankMode) -> Result<(), PresentationError> {
        match mode {
            BlankMode::Black => self.emit(HidKeyIntent::BlackScreen),
            BlankMode::White => self.emit(HidKeyIntent::WhiteScreen),
        }
    }
}
