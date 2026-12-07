use crate::traits::{
    AdapterCapabilities, PresentationAdapter, PresentationError, SlideInspector, SlideNavigator,
};
use rc_protocol::{BlankMode, OverlayMode, SlideState};
use std::sync::Mutex;

/// Deterministic in-memory presentation adapter for unit tests and local host simulation.
pub struct MockPresentationAdapter {
    id: &'static str,
    display_name: &'static str,
    priority: u8,
    available: bool,
    state: Mutex<SlideState>,
}

impl MockPresentationAdapter {
    pub fn new(
        id: &'static str,
        display_name: &'static str,
        priority: u8,
        available: bool,
    ) -> Self {
        Self {
            id,
            display_name,
            priority,
            available,
            state: Mutex::new(SlideState {
                app_name: display_name.to_string(),
                current_slide: 1,
                total_slides: 12,
                is_presenting: true,
                blank_mode: None,
                overlay_mode: OverlayMode::Hidden,
            }),
        }
    }
}

impl PresentationAdapter for MockPresentationAdapter {
    fn id(&self) -> &'static str {
        self.id
    }

    fn display_name(&self) -> &'static str {
        self.display_name
    }

    fn priority(&self) -> u8 {
        self.priority
    }

    fn is_available(&self) -> bool {
        self.available
    }

    fn capabilities(&self) -> AdapterCapabilities {
        AdapterCapabilities::all()
    }

    fn navigator(&self) -> &dyn SlideNavigator {
        self
    }

    fn inspector(&self) -> Option<&dyn SlideInspector> {
        Some(self)
    }
}

impl SlideNavigator for MockPresentationAdapter {
    fn next_slide(&self) -> Result<(), PresentationError> {
        let mut s = self
            .state
            .lock()
            .map_err(|_| PresentationError::Backend("mutex poisoned".to_string()))?;
        if s.current_slide < s.total_slides {
            s.current_slide += 1;
        }
        Ok(())
    }

    fn prev_slide(&self) -> Result<(), PresentationError> {
        let mut s = self
            .state
            .lock()
            .map_err(|_| PresentationError::Backend("mutex poisoned".to_string()))?;
        if s.current_slide > 1 {
            s.current_slide -= 1;
        }
        Ok(())
    }

    fn first_slide(&self) -> Result<(), PresentationError> {
        let mut s = self
            .state
            .lock()
            .map_err(|_| PresentationError::Backend("mutex poisoned".to_string()))?;
        s.current_slide = 1;
        Ok(())
    }

    fn last_slide(&self) -> Result<(), PresentationError> {
        let mut s = self
            .state
            .lock()
            .map_err(|_| PresentationError::Backend("mutex poisoned".to_string()))?;
        s.current_slide = s.total_slides;
        Ok(())
    }

    fn go_to_slide(&self, index: u16) -> Result<(), PresentationError> {
        let mut s = self
            .state
            .lock()
            .map_err(|_| PresentationError::Backend("mutex poisoned".to_string()))?;
        if index == 0 || index > s.total_slides {
            return Err(PresentationError::InvalidSlideIndex(index));
        }
        s.current_slide = index;
        Ok(())
    }

    fn start_presentation(&self) -> Result<(), PresentationError> {
        let mut s = self
            .state
            .lock()
            .map_err(|_| PresentationError::Backend("mutex poisoned".to_string()))?;
        s.is_presenting = true;
        Ok(())
    }

    fn end_presentation(&self) -> Result<(), PresentationError> {
        let mut s = self
            .state
            .lock()
            .map_err(|_| PresentationError::Backend("mutex poisoned".to_string()))?;
        s.is_presenting = false;
        Ok(())
    }

    fn toggle_blank(&self, mode: BlankMode) -> Result<(), PresentationError> {
        let mut s = self
            .state
            .lock()
            .map_err(|_| PresentationError::Backend("mutex poisoned".to_string()))?;
        s.blank_mode = if s.blank_mode == Some(mode) {
            None
        } else {
            Some(mode)
        };
        Ok(())
    }
}

impl SlideInspector for MockPresentationAdapter {
    fn current_state(&self) -> Result<SlideState, PresentationError> {
        self.state
            .lock()
            .map(|s| s.clone())
            .map_err(|_| PresentationError::Backend("mutex poisoned".to_string()))
    }

    fn speaker_notes(&self, slide_index: u16) -> Result<String, PresentationError> {
        Ok(format!(
            "Speaker notes for slide {slide_index}: Pause for audience Q&A."
        ))
    }

    fn slide_preview_png(&self, slide_index: u16) -> Result<Vec<u8>, PresentationError> {
        Ok(format!("MOCK_PNG_SLIDE_{slide_index}").into_bytes())
    }
}
