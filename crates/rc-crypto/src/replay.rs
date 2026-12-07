use crate::CryptoError;

/// RFC 6479 64-bit sliding-window anti-replay filter.
///
/// Operates in `O(1)` time and `16 bytes` of state, permitting up to 63
/// out-of-order packets on lossy Wi-Fi while rejecting duplicates and stale frames.
#[derive(Debug, Clone, Copy, Default)]
pub struct ReplayWindow {
    highest_seq: u64,
    bitmap: u64,
}

impl ReplayWindow {
    /// Creates an empty replay window. Sequence `0` is reserved/invalid.
    pub fn new() -> Self {
        Self::default()
    }

    /// Validates `seq` and advances the sliding window if fresh.
    pub fn check_and_accept(&mut self, seq: u64) -> Result<(), CryptoError> {
        if seq == 0 {
            return Err(CryptoError::ReplayDetected(seq));
        }

        if seq > self.highest_seq {
            let shift = seq - self.highest_seq;
            self.bitmap = if shift >= 64 {
                1
            } else {
                (self.bitmap << shift) | 1
            };
            self.highest_seq = seq;
            return Ok(());
        }

        let diff = self.highest_seq - seq;
        if diff >= 64 {
            return Err(CryptoError::ReplayDetected(seq));
        }

        let mask = 1u64 << diff;
        if (self.bitmap & mask) != 0 {
            return Err(CryptoError::ReplayDetected(seq));
        }

        self.bitmap |= mask;
        Ok(())
    }

    /// Returns the highest accepted sequence number so far.
    pub fn highest_seq(&self) -> u64 {
        self.highest_seq
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_in_order_and_out_of_order_within_window() {
        let mut w = ReplayWindow::new();
        assert!(w.check_and_accept(1).is_ok());
        assert!(w.check_and_accept(5).is_ok());
        assert!(w.check_and_accept(3).is_ok());
        assert!(w.check_and_accept(2).is_ok());
        assert!(w.check_and_accept(4).is_ok());
        assert_eq!(w.highest_seq(), 5);
    }

    #[test]
    fn rejects_zero_duplicates_and_stale_packets() {
        let mut w = ReplayWindow::new();
        assert_eq!(w.check_and_accept(0), Err(CryptoError::ReplayDetected(0)));

        assert!(w.check_and_accept(100).is_ok());
        assert_eq!(
            w.check_and_accept(100),
            Err(CryptoError::ReplayDetected(100))
        );
        // 100 - 36 = 64 -> outside 64-bit window
        assert_eq!(w.check_and_accept(36), Err(CryptoError::ReplayDetected(36)));
        // 100 - 37 = 63 -> still inside window
        assert!(w.check_and_accept(37).is_ok());
        // Duplicate of 37
        assert_eq!(w.check_and_accept(37), Err(CryptoError::ReplayDetected(37)));
    }
}
