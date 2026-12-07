use std::collections::{HashMap, VecDeque};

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
}
