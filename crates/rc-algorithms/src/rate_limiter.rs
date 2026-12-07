/// `O(1)` Token Bucket rate limiter for LAN `DoS` and command-flood protection.
#[derive(Debug, Clone)]
pub struct TokenBucket {
    capacity: f64,
    tokens: f64,
    refill_per_sec: f64,
    last_micros: u64,
}

impl TokenBucket {
    pub fn new(capacity: f64, refill_per_sec: f64, now_micros: u64) -> Self {
        let cap = capacity.max(1.0);
        Self {
            capacity: cap,
            tokens: cap,
            refill_per_sec: refill_per_sec.max(0.1),
            last_micros: now_micros,
        }
    }

    /// Attempts to consume `cost` tokens at `now_micros`. Returns `true` if allowed.
    pub fn try_acquire(&mut self, cost: f64, now_micros: u64) -> bool {
        if now_micros > self.last_micros {
            let elapsed_sec = (now_micros - self.last_micros) as f64 / 1_000_000.0;
            self.tokens = (self.tokens + elapsed_sec * self.refill_per_sec).min(self.capacity);
            self.last_micros = now_micros;
        }
        if self.tokens >= cost {
            self.tokens -= cost;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_burst_and_refills_over_time() {
        let mut bucket = TokenBucket::new(3.0, 10.0, 0);
        assert!(bucket.try_acquire(1.0, 0));
        assert!(bucket.try_acquire(1.0, 0));
        assert!(bucket.try_acquire(1.0, 0));
        assert!(!bucket.try_acquire(1.0, 0));

        // 150ms later at 10 tokens/sec -> +1.5 tokens
        assert!(bucket.try_acquire(1.0, 150_000));
        assert!(!bucket.try_acquire(1.0, 150_000));
    }
}
