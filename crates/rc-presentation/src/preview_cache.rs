use crate::{PresentationError, SlideInspector};
use rc_protocol::{HostEvent, OverlayMode};
use std::collections::{HashMap, VecDeque};

/// Maximum PNG payload size per preview frame to stay comfortably within `MAX_CONTROL_FRAME_BYTES`.
pub const MAX_PREVIEW_PNG_BYTES: usize = 60_000;

/// Bounded LRU slide preview deduplication cache keyed by `slide_index` and `BLAKE3` hash.
pub struct SlidePreviewCache {
    capacity: usize,
    hashes: HashMap<u16, [u8; 32]>,
    order: VecDeque<u16>,
}

impl SlidePreviewCache {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            hashes: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    /// Returns `Some(blake3_hash)` if the slide preview changed and should be transmitted,
    /// or `None` if the exact image was already sent for `slide_index`.
    pub fn check_and_record(&mut self, slide_index: u16, png_bytes: &[u8]) -> Option<[u8; 32]> {
        let hash = *blake3::hash(png_bytes).as_bytes();
        if self.hashes.get(&slide_index) == Some(&hash) {
            self.touch(slide_index);
            return None;
        }

        if !self.hashes.contains_key(&slide_index) && self.hashes.len() >= self.capacity {
            if let Some(evicted) = self.order.pop_front() {
                self.hashes.remove(&evicted);
            }
        }

        self.hashes.insert(slide_index, hash);
        self.touch(slide_index);
        Some(hash)
    }

    /// Collects `SlideStateChanged`, optional `SpeakerNotesUpdated`, and deduplicated `SlidePreviewUpdated`.
    /// Revisiting an unchanged slide transmits 0 image bytes.
    pub fn build_sync_events(
        &mut self,
        inspector: &dyn SlideInspector,
        overlay_mode: OverlayMode,
    ) -> Result<Vec<HostEvent>, PresentationError> {
        let mut state = inspector.current_state()?;
        state.overlay_mode = overlay_mode;
        let slide_index = state.current_slide;
        let mut events = vec![HostEvent::SlideStateChanged(state)];

        if let Ok(notes) = inspector.speaker_notes(slide_index) {
            events.push(HostEvent::SpeakerNotesUpdated { slide_index, notes });
        }

        if let Ok(png_bytes) = inspector.slide_preview_png(slide_index) {
            if !png_bytes.is_empty() && png_bytes.len() <= MAX_PREVIEW_PNG_BYTES {
                if let Some(blake3_hash) = self.check_and_record(slide_index, &png_bytes) {
                    events.push(HostEvent::SlidePreviewUpdated {
                        slide_index,
                        blake3_hash,
                        png_bytes,
                    });
                }
            }
        }

        Ok(events)
    }

    fn touch(&mut self, slide_index: u16) {
        self.order.retain(|&idx| idx != slide_index);
        self.order.push_back(slide_index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deduplicates_identical_previews_and_evicts_lru() {
        let mut cache = SlidePreviewCache::new(2);
        assert!(cache.check_and_record(1, b"slide-1").is_some());
        assert!(cache.check_and_record(1, b"slide-1").is_none());
        assert!(cache.check_and_record(2, b"slide-2").is_some());
        // Touch slide 1 so slide 2 becomes LRU
        assert!(cache.check_and_record(1, b"slide-1").is_none());
        // Insert slide 3 -> evicts slide 2
        assert!(cache.check_and_record(3, b"slide-3").is_some());
        assert!(cache.check_and_record(2, b"slide-2").is_some());
    }

    #[test]
    fn revisiting_slide_transmits_zero_image_bytes() {
        use crate::{MockPresentationAdapter, PresentationAdapter, SlideNavigator};

        let adapter = MockPresentationAdapter::new("mock", "Mock Deck", 100, true);
        let inspector = adapter.inspector().expect("inspector");
        let mut cache = SlidePreviewCache::new(8);

        let first = cache
            .build_sync_events(inspector, OverlayMode::Hidden)
            .expect("sync 1");
        assert!(first
            .iter()
            .any(|e| matches!(e, HostEvent::SlidePreviewUpdated { slide_index: 1, .. })));

        adapter.next_slide().expect("next");
        let second = cache
            .build_sync_events(inspector, OverlayMode::Hidden)
            .expect("sync 2");
        assert!(second
            .iter()
            .any(|e| matches!(e, HostEvent::SlidePreviewUpdated { slide_index: 2, .. })));

        adapter.prev_slide().expect("prev");
        let revisit = cache
            .build_sync_events(inspector, OverlayMode::Hidden)
            .expect("revisit 1");
        assert!(revisit
            .iter()
            .any(|e| matches!(e, HostEvent::SlideStateChanged(_))));
        assert!(revisit
            .iter()
            .any(|e| matches!(e, HostEvent::SpeakerNotesUpdated { slide_index: 1, .. })));
        assert!(!revisit
            .iter()
            .any(|e| matches!(e, HostEvent::SlidePreviewUpdated { .. })));
    }
}
