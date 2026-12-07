use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TouchPhase {
    Down,
    Move,
    Up,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TouchSample {
    pub id: u32,
    pub phase: TouchPhase,
    pub x: f32,
    pub y: f32,
    pub timestamp_ms: u64,
}

/// High-level semantic gestures emitted by `GestureRecognizerFsm`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum GestureTrigger {
    None,
    SwipeLeft,
    SwipeRight,
    TwoFingerTap,
    TwoFingerSwipeLeft,
    TwoFingerSwipeDown,
    ThreeFingerSwipeUp,
    ThreeFingerSwipeDown,
    LongPressDragStart { x: f32, y: f32 },
    LongPressDragMove { x: f32, y: f32 },
    LongPressDragEnd,
    PinchScale { scale_delta: f32 },
}

#[derive(Debug, Clone, Copy)]
struct TouchSlot {
    id: u32,
    start_x: f32,
    start_y: f32,
    last_x: f32,
    last_y: f32,
    start_ms: u64,
}

/// Zero-allocation 5-slot deterministic multi-touch gesture recognizer FSM.
#[derive(Debug, Clone)]
pub struct GestureRecognizerFsm {
    slots: [Option<TouchSlot>; 5],
    max_fingers_seen: u8,
    long_press_ms: u64,
    swipe_min_dist: f32,
    tap_max_dist: f32,
    laser_active: bool,
    prev_pinch_dist: Option<f32>,
}

impl Default for GestureRecognizerFsm {
    fn default() -> Self {
        Self {
            slots: [None; 5],
            max_fingers_seen: 0,
            long_press_ms: 250,
            swipe_min_dist: 48.0,
            tap_max_dist: 18.0,
            laser_active: false,
            prev_pinch_dist: None,
        }
    }
}

impl GestureRecognizerFsm {
    pub fn active_count(&self) -> u8 {
        self.slots.iter().filter(|s| s.is_some()).count() as u8
    }

    pub fn process(&mut self, sample: TouchSample) -> GestureTrigger {
        match sample.phase {
            TouchPhase::Down => self.on_down(sample),
            TouchPhase::Move => self.on_move(sample),
            TouchPhase::Up => self.on_up(sample),
            TouchPhase::Cancel => {
                let was_laser = self.laser_active;
                self.reset();
                if was_laser {
                    GestureTrigger::LongPressDragEnd
                } else {
                    GestureTrigger::None
                }
            }
        }
    }

    fn reset(&mut self) {
        self.slots = [None; 5];
        self.max_fingers_seen = 0;
        self.laser_active = false;
        self.prev_pinch_dist = None;
    }

    fn on_down(&mut self, s: TouchSample) -> GestureTrigger {
        if let Some(empty) = self.slots.iter_mut().find(|slot| slot.is_none()) {
            *empty = Some(TouchSlot {
                id: s.id,
                start_x: s.x,
                start_y: s.y,
                last_x: s.x,
                last_y: s.y,
                start_ms: s.timestamp_ms,
            });
        }
        let count = self.active_count();
        self.max_fingers_seen = self.max_fingers_seen.max(count);
        if count == 2 {
            self.prev_pinch_dist = self.two_finger_distance();
        }
        GestureTrigger::None
    }

    fn on_move(&mut self, s: TouchSample) -> GestureTrigger {
        let mut found = None;
        for slot in self.slots.iter_mut().flatten() {
            if slot.id == s.id {
                slot.last_x = s.x;
                slot.last_y = s.y;
                found = Some(*slot);
                break;
            }
        }
        let Some(slot) = found else {
            return GestureTrigger::None;
        };

        let active = self.active_count();
        if active == 1 && self.max_fingers_seen == 1 {
            let elapsed = s.timestamp_ms.saturating_sub(slot.start_ms);
            let dist = ((s.x - slot.start_x).powi(2) + (s.y - slot.start_y).powi(2)).sqrt();
            if self.laser_active {
                return GestureTrigger::LongPressDragMove { x: s.x, y: s.y };
            }
            if elapsed >= self.long_press_ms && dist < self.tap_max_dist {
                self.laser_active = true;
                return GestureTrigger::LongPressDragStart { x: s.x, y: s.y };
            }
        } else if active == 2 {
            if let Some(dist) = self.two_finger_distance() {
                if let Some(prev) = self.prev_pinch_dist {
                    let delta = dist - prev;
                    if delta.abs() >= 12.0 {
                        self.prev_pinch_dist = Some(dist);
                        return GestureTrigger::PinchScale {
                            scale_delta: delta / 200.0,
                        };
                    }
                } else {
                    self.prev_pinch_dist = Some(dist);
                }
            }
        }

        GestureTrigger::None
    }

    fn on_up(&mut self, s: TouchSample) -> GestureTrigger {
        let mut released: Option<TouchSlot> = None;
        for slot_opt in &mut self.slots {
            if let Some(slot) = slot_opt {
                if slot.id == s.id {
                    let mut updated = *slot;
                    updated.last_x = s.x;
                    updated.last_y = s.y;
                    released = Some(updated);
                    *slot_opt = None;
                    break;
                }
            }
        }

        if self.laser_active && self.active_count() == 0 {
            self.reset();
            return GestureTrigger::LongPressDragEnd;
        }

        let Some(slot) = released else {
            return GestureTrigger::None;
        };

        let dx = slot.last_x - slot.start_x;
        let dy = slot.last_y - slot.start_y;
        let dist = (dx * dx + dy * dy).sqrt();
        let fingers = self.max_fingers_seen;

        let trigger = if dist < self.tap_max_dist && fingers == 2 {
            GestureTrigger::TwoFingerTap
        } else if dist >= self.swipe_min_dist {
            let horizontal = dx.abs() >= dy.abs();
            match (fingers, horizontal, dx < 0.0, dy < 0.0) {
                (1, true, true, _) => GestureTrigger::SwipeLeft,
                (1, true, false, _) => GestureTrigger::SwipeRight,
                (2, true, true, _) => GestureTrigger::TwoFingerSwipeLeft,
                (2, false, _, false) => GestureTrigger::TwoFingerSwipeDown,
                (3, false, _, true) => GestureTrigger::ThreeFingerSwipeUp,
                (3, false, _, false) => GestureTrigger::ThreeFingerSwipeDown,
                _ => GestureTrigger::None,
            }
        } else {
            GestureTrigger::None
        };

        if self.active_count() == 0 {
            self.reset();
        }
        trigger
    }

    fn two_finger_distance(&self) -> Option<f32> {
        let mut pts = [None; 2];
        let mut idx = 0;
        for slot in self.slots.iter().flatten() {
            if idx < 2 {
                pts[idx] = Some((slot.last_x, slot.last_y));
                idx += 1;
            }
        }
        if let (Some((x0, y0)), Some((x1, y1))) = (pts[0], pts[1]) {
            Some(((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt())
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_single_finger_swipe_left_and_right() {
        let mut fsm = GestureRecognizerFsm::default();
        fsm.process(TouchSample {
            id: 1,
            phase: TouchPhase::Down,
            x: 200.0,
            y: 300.0,
            timestamp_ms: 0,
        });
        assert_eq!(
            fsm.process(TouchSample {
                id: 1,
                phase: TouchPhase::Up,
                x: 80.0,
                y: 305.0,
                timestamp_ms: 90,
            }),
            GestureTrigger::SwipeLeft
        );

        fsm.process(TouchSample {
            id: 2,
            phase: TouchPhase::Down,
            x: 100.0,
            y: 300.0,
            timestamp_ms: 200,
        });
        assert_eq!(
            fsm.process(TouchSample {
                id: 2,
                phase: TouchPhase::Up,
                x: 220.0,
                y: 302.0,
                timestamp_ms: 280,
            }),
            GestureTrigger::SwipeRight
        );
    }

    #[test]
    fn recognizes_long_press_drag_laser_lifecycle() {
        let mut fsm = GestureRecognizerFsm::default();
        fsm.process(TouchSample {
            id: 1,
            phase: TouchPhase::Down,
            x: 150.0,
            y: 400.0,
            timestamp_ms: 0,
        });
        let start = fsm.process(TouchSample {
            id: 1,
            phase: TouchPhase::Move,
            x: 152.0,
            y: 401.0,
            timestamp_ms: 260,
        });
        assert!(matches!(start, GestureTrigger::LongPressDragStart { .. }));

        let mv = fsm.process(TouchSample {
            id: 1,
            phase: TouchPhase::Move,
            x: 210.0,
            y: 440.0,
            timestamp_ms: 276,
        });
        assert_eq!(mv, GestureTrigger::LongPressDragMove { x: 210.0, y: 440.0 });

        let end = fsm.process(TouchSample {
            id: 1,
            phase: TouchPhase::Up,
            x: 210.0,
            y: 440.0,
            timestamp_ms: 300,
        });
        assert_eq!(end, GestureTrigger::LongPressDragEnd);
    }

    #[test]
    fn recognizes_two_finger_tap_and_three_finger_swipe() {
        let mut fsm = GestureRecognizerFsm::default();
        fsm.process(TouchSample {
            id: 1,
            phase: TouchPhase::Down,
            x: 100.0,
            y: 200.0,
            timestamp_ms: 0,
        });
        fsm.process(TouchSample {
            id: 2,
            phase: TouchPhase::Down,
            x: 180.0,
            y: 200.0,
            timestamp_ms: 5,
        });
        assert_eq!(
            fsm.process(TouchSample {
                id: 1,
                phase: TouchPhase::Up,
                x: 102.0,
                y: 201.0,
                timestamp_ms: 70,
            }),
            GestureTrigger::TwoFingerTap
        );
        fsm.process(TouchSample {
            id: 2,
            phase: TouchPhase::Up,
            x: 181.0,
            y: 200.0,
            timestamp_ms: 75,
        });

        // 3-finger swipe up
        for id in 1..=3 {
            fsm.process(TouchSample {
                id,
                phase: TouchPhase::Down,
                x: 100.0 * id as f32,
                y: 400.0,
                timestamp_ms: 200,
            });
        }
        let res = fsm.process(TouchSample {
            id: 1,
            phase: TouchPhase::Up,
            x: 100.0,
            y: 260.0,
            timestamp_ms: 310,
        });
        assert_eq!(res, GestureTrigger::ThreeFingerSwipeUp);
    }
}
