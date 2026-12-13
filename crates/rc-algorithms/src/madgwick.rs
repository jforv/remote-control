/// 6-DOF Madgwick AHRS quaternion orientation filter for Air-Mouse / Gyro pointing.
///
/// Gimbal-lock free and immune to projector/laptop magnetometer interference.
#[derive(Debug, Clone)]
pub struct MadgwickAhrs {
    beta: f32,
    q: [f32; 4],
    prev_yaw: f32,
    prev_pitch: f32,
    initialized: bool,
}

impl Default for MadgwickAhrs {
    fn default() -> Self {
        Self::new(0.08)
    }
}

impl MadgwickAhrs {
    pub fn new(beta: f32) -> Self {
        Self {
            beta: beta.max(0.001),
            q: [1.0, 0.0, 0.0, 0.0],
            prev_yaw: 0.0,
            prev_pitch: 0.0,
            initialized: false,
        }
    }

    pub fn quaternion(&self) -> [f32; 4] {
        self.q
    }

    /// Updates orientation from `gyro` (`rad/s`) and `accel` (`m/s^2` or `g`),
    /// returning incremental `(delta_yaw, delta_pitch)` radians for air-mouse cursor motion.
    #[allow(clippy::manual_midpoint)]
    pub fn update_imu(&mut self, gyro: [f32; 3], accel: [f32; 3], dt: f32) -> (f32, f32) {
        if dt <= 0.0 {
            return (0.0, 0.0);
        }

        let [gx, gy, gz] = gyro;
        let [ax, ay, az] = accel;
        let [mut q0, mut q1, mut q2, mut q3] = self.q;

        // Rate of change of quaternion from gyroscope
        let mut q_dot1 = 0.5 * (-q1 * gx - q2 * gy - q3 * gz);
        let mut q_dot2 = 0.5 * (q0 * gx + q2 * gz - q3 * gy);
        let mut q_dot3 = 0.5 * (q0 * gy - q1 * gz + q3 * gx);
        let mut q_dot4 = 0.5 * (q0 * gz + q1 * gy - q2 * gx);

        // Compute feedback only if accelerometer measurement is valid
        let acc_norm = (ax * ax + ay * ay + az * az).sqrt();
        if acc_norm > 1e-6 {
            let ax = ax / acc_norm;
            let ay = ay / acc_norm;
            let az = az / acc_norm;

            let two_q0 = 2.0 * q0;
            let two_q1 = 2.0 * q1;
            let two_q2 = 2.0 * q2;
            let two_q3 = 2.0 * q3;
            let four_q0 = 4.0 * q0;
            let four_q1 = 4.0 * q1;
            let four_q2 = 4.0 * q2;
            let eight_q1 = 8.0 * q1;
            let eight_q2 = 8.0 * q2;
            let q0q0 = q0 * q0;
            let q1q1 = q1 * q1;
            let q2q2 = q2 * q2;
            let q3q3 = q3 * q3;

            let mut s0 = four_q0 * q2q2 + two_q2 * ax + four_q0 * q1q1 - two_q1 * ay;
            let mut s1 = four_q1 * q3q3 - two_q3 * ax + 4.0 * q0q0 * q1 - two_q0 * ay - four_q1
                + eight_q1 * q1q1
                + eight_q1 * q2q2
                + four_q1 * az;
            let mut s2 = 4.0 * q0q0 * q2 + two_q0 * ax + four_q2 * q3q3 - two_q3 * ay - four_q2
                + eight_q2 * q1q1
                + eight_q2 * q2q2
                + four_q2 * az;
            let mut s3 = 4.0 * q1q1 * q3 - two_q1 * ax + 4.0 * q2q2 * q3 - two_q2 * ay;

            let s_norm = (s0 * s0 + s1 * s1 + s2 * s2 + s3 * s3).sqrt();
            if s_norm > 1e-6 {
                s0 /= s_norm;
                s1 /= s_norm;
                s2 /= s_norm;
                s3 /= s_norm;

                q_dot1 -= self.beta * s0;
                q_dot2 -= self.beta * s1;
                q_dot3 -= self.beta * s2;
                q_dot4 -= self.beta * s3;
            }
        }

        q0 += q_dot1 * dt;
        q1 += q_dot2 * dt;
        q2 += q_dot3 * dt;
        q3 += q_dot4 * dt;

        let q_norm = (q0 * q0 + q1 * q1 + q2 * q2 + q3 * q3).sqrt();
        if q_norm > 1e-6 {
            self.q = [q0 / q_norm, q1 / q_norm, q2 / q_norm, q3 / q_norm];
        }

        let (yaw, pitch) = self.yaw_pitch();
        if !self.initialized {
            self.prev_yaw = yaw;
            self.prev_pitch = pitch;
            self.initialized = true;
            return (0.0, 0.0);
        }

        let dyaw = Self::wrap_angle(yaw - self.prev_yaw);
        let dpitch = Self::wrap_angle(pitch - self.prev_pitch);
        self.prev_yaw = yaw;
        self.prev_pitch = pitch;
        (dyaw, dpitch)
    }

    fn yaw_pitch(&self) -> (f32, f32) {
        let [q0, q1, q2, q3] = self.q;
        let yaw = (2.0 * (q0 * q3 + q1 * q2)).atan2(1.0 - 2.0 * (q2 * q2 + q3 * q3));
        let sinp = (2.0 * (q0 * q2 - q3 * q1)).clamp(-1.0, 1.0);
        let pitch = sinp.asin();
        (yaw, pitch)
    }

    fn wrap_angle(mut angle: f32) -> f32 {
        use std::f32::consts::{PI, TAU};
        while angle > PI {
            angle -= TAU;
        }
        while angle < -PI {
            angle += TAU;
        }
        angle
    }
}

/// Wrist-aimed Air-Mouse controller backed by `MadgwickAhrs`.
#[derive(Debug, Clone)]
pub struct AirMouseController {
    ahrs: MadgwickAhrs,
    x_norm: f32,
    y_norm: f32,
    sensitivity_x: f32,
    sensitivity_y: f32,
    dead_zone_rad: f32,
    enabled: bool,
}

impl Default for AirMouseController {
    fn default() -> Self {
        Self::new()
    }
}

impl AirMouseController {
    pub fn new() -> Self {
        Self {
            ahrs: MadgwickAhrs::default(),
            x_norm: 0.5,
            y_norm: 0.5,
            sensitivity_x: 0.85,
            sensitivity_y: 0.85,
            dead_zone_rad: 0.0008,
            enabled: false,
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if enabled {
            self.recenter();
        }
    }

    pub fn recenter(&mut self) {
        self.x_norm = 0.5;
        self.y_norm = 0.5;
        self.ahrs = MadgwickAhrs::default();
    }

    pub fn position(&self) -> (f32, f32) {
        (self.x_norm, self.y_norm)
    }

    /// Integrates 6-DOF IMU `(gyro rad/s, accel m/s^2, dt s)` into clamped normalized `[0, 1]` coordinates.
    pub fn process_imu(&mut self, gyro: [f32; 3], accel: [f32; 3], dt: f32) -> Option<(f32, f32)> {
        if !self.enabled {
            return None;
        }
        let (dyaw, dpitch) = self.ahrs.update_imu(gyro, accel, dt);
        let dx = if dyaw.abs() < self.dead_zone_rad {
            0.0
        } else {
            -dyaw * self.sensitivity_x
        };
        let dy = if dpitch.abs() < self.dead_zone_rad {
            0.0
        } else {
            -dpitch * self.sensitivity_y
        };
        self.x_norm = (self.x_norm + dx).clamp(0.0, 1.0);
        self.y_norm = (self.y_norm + dy).clamp(0.0, 1.0);
        Some((self.x_norm, self.y_norm))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quaternion_remains_unit_norm_under_rotation() {
        let mut ahrs = MadgwickAhrs::default();
        let mut total_yaw = 0.0f32;
        for _ in 0..100 {
            let (dy, _) = ahrs.update_imu([0.0, 0.0, 1.0], [0.0, 0.0, 9.81], 0.01);
            total_yaw += dy;
        }
        let q = ahrs.quaternion();
        let norm = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
        assert!((norm - 1.0).abs() < 1e-4, "norm drifted: {norm}");
        assert!(
            total_yaw > 0.8,
            "expected positive yaw integration, got {total_yaw}"
        );
    }

    #[test]
    fn air_mouse_controller_tracks_recenter_and_deadzone() {
        let mut ctrl = AirMouseController::new();
        assert!(!ctrl.is_enabled());
        assert!(ctrl
            .process_imu([0.5, 0.0, 0.0], [0.0, 0.0, 9.81], 0.01)
            .is_none());

        ctrl.set_enabled(true);
        assert_eq!(ctrl.position(), (0.5, 0.5));

        // Stationary gyro below dead-zone keeps cursor centered
        let p0 = ctrl
            .process_imu([0.0, 0.0, 0.0], [0.0, 0.0, 9.81], 0.01)
            .expect("enabled");
        assert_eq!(p0, (0.5, 0.5));

        // Sustained yaw rotation moves normalized x smoothly within [0, 1]
        for _ in 0..40 {
            ctrl.process_imu([0.0, 0.0, 1.0], [0.0, 0.0, 9.81], 0.01);
        }
        let (x, y) = ctrl.position();
        assert!(x < 0.5 && (0.0..=1.0).contains(&x));
        assert!((0.0..=1.0).contains(&y));

        ctrl.recenter();
        assert_eq!(ctrl.position(), (0.5, 0.5));
    }
}
