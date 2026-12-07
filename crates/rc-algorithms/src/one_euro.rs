use std::f32::consts::TAU;

/// 1€ Filter (Casiez et al.) for adaptive low-latency pointer smoothing.
///
/// Uses low cutoff `min_cutoff` at rest to suppress hand tremor and scales cutoff
/// linearly with signal speed (`beta * |dx/dt|`) to eliminate lag on fast sweeps.
#[derive(Debug, Clone)]
pub struct OneEuroFilter {
    min_cutoff: f32,
    beta: f32,
    d_cutoff: f32,
    x_prev: Option<f32>,
    dx_prev: f32,
}

impl OneEuroFilter {
    pub fn new(min_cutoff: f32, beta: f32, d_cutoff: f32) -> Self {
        Self {
            min_cutoff: min_cutoff.max(0.01),
            beta: beta.max(0.0),
            d_cutoff: d_cutoff.max(0.01),
            x_prev: None,
            dx_prev: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.x_prev = None;
        self.dx_prev = 0.0;
    }

    fn alpha(cutoff: f32, dt: f32) -> f32 {
        let tau = 1.0 / (TAU * cutoff);
        1.0 / (1.0 + tau / dt)
    }

    /// Filters a sample `x` with elapsed time `dt` seconds.
    pub fn filter(&mut self, x: f32, dt: f32) -> f32 {
        if dt <= 0.0 || !x.is_finite() {
            return self.x_prev.unwrap_or(x);
        }
        let Some(x_prev) = self.x_prev else {
            self.x_prev = Some(x);
            self.dx_prev = 0.0;
            return x;
        };

        let dx = (x - x_prev) / dt;
        let alpha_d = Self::alpha(self.d_cutoff, dt);
        let dx_hat = alpha_d * dx + (1.0 - alpha_d) * self.dx_prev;
        self.dx_prev = dx_hat;

        let cutoff = self.min_cutoff + self.beta * dx_hat.abs();
        let alpha = Self::alpha(cutoff, dt);
        let x_hat = alpha * x + (1.0 - alpha) * x_prev;
        self.x_prev = Some(x_hat);
        x_hat
    }
}

/// Coupled 2D 1€ Filter for normalized `(x, y)` laser & spotlight coordinates.
#[derive(Debug, Clone)]
pub struct OneEuroFilter2D {
    fx: OneEuroFilter,
    fy: OneEuroFilter,
}

impl Default for OneEuroFilter2D {
    fn default() -> Self {
        Self::new(1.5, 0.08, 1.0)
    }
}

impl OneEuroFilter2D {
    pub fn new(min_cutoff: f32, beta: f32, d_cutoff: f32) -> Self {
        Self {
            fx: OneEuroFilter::new(min_cutoff, beta, d_cutoff),
            fy: OneEuroFilter::new(min_cutoff, beta, d_cutoff),
        }
    }

    pub fn filter(&mut self, x: f32, y: f32, dt: f32) -> (f32, f32) {
        (self.fx.filter(x, dt), self.fy.filter(y, dt))
    }

    pub fn reset(&mut self) {
        self.fx.reset();
        self.fy.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suppresses_stationary_jitter_while_tracking_ramps() {
        let mut filter = OneEuroFilter::new(1.0, 4.0, 1.0);
        let dt = 1.0 / 120.0;

        // Stationary jitter around 0.5
        let mut max_dev = 0.0f32;
        for i in 0..60 {
            let noisy = 0.5 + if i % 2 == 0 { 0.01 } else { -0.01 };
            let out = filter.filter(noisy, dt);
            if i > 10 {
                max_dev = max_dev.max((out - 0.5).abs());
            }
        }
        assert!(
            max_dev < 0.007,
            "expected jitter attenuation, got {max_dev}"
        );

        // Fast sweep to 0.9
        let mut last = 0.5;
        for step in 1..=20 {
            let target = 0.5 + 0.02 * step as f32;
            last = filter.filter(target, dt);
        }
        assert!(last > 0.85, "expected low-lag tracking, got {last}");
    }

    #[test]
    fn handles_non_positive_dt_safely() {
        let mut filter = OneEuroFilter2D::default();
        assert_eq!(filter.filter(0.25, 0.75, 1.0 / 120.0), (0.25, 0.75));
        assert_eq!(filter.filter(0.5, 0.5, 0.0), (0.25, 0.75));
        assert_eq!(filter.filter(0.5, 0.5, -0.01), (0.25, 0.75));
    }
}
