/// Zero-allocation fixed-capacity circular buffer for 120 Hz laser trail storage.
#[derive(Debug, Clone)]
pub struct RingBuffer<T, const N: usize> {
    items: [Option<T>; N],
    head: usize,
    len: usize,
}

impl<T: Copy, const N: usize> Default for RingBuffer<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Copy, const N: usize> RingBuffer<T, N> {
    pub fn new() -> Self {
        Self {
            items: [None; N],
            head: 0,
            len: 0,
        }
    }

    /// Pushes `item` in `O(1)` time, overwriting the oldest element when full.
    pub fn push(&mut self, item: T) {
        if N == 0 {
            return;
        }
        let write_idx = (self.head + self.len) % N;
        self.items[write_idx] = Some(item);
        if self.len < N {
            self.len += 1;
        } else {
            self.head = (self.head + 1) % N;
        }
    }

    pub fn clear(&mut self) {
        self.items = [None; N];
        self.head = 0;
        self.len = 0;
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Iterates elements from oldest to newest.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        (0..self.len).filter_map(move |offset| {
            let idx = (self.head + offset) % N;
            self.items[idx].as_ref()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_around_and_preserves_oldest_to_newest_order() {
        let mut rb: RingBuffer<u32, 3> = RingBuffer::new();
        for i in 1..=5 {
            rb.push(i);
        }
        assert_eq!(rb.len(), 3);
        let collected: Vec<u32> = rb.iter().copied().collect();
        assert_eq!(collected, vec![3, 4, 5]);
    }
}
