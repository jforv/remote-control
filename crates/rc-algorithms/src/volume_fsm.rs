use serde::{Deserialize, Serialize};

/// Hardware volume button events captured by mobile native plugins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VolumeButtonEvent {
    UpDown { timestamp_ms: u64 },
    UpRelease { timestamp_ms: u64 },
    DownDown { timestamp_ms: u64 },
    DownRelease { timestamp_ms: u64 },
}

/// Deterministic actions emitted by `VolumeButtonFsm`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VolumeAction {
    None,
    NextSlide,
    PrevSlide,
    ToggleBlank,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeyState {
    Idle,
    UpHeld { pressed_at_ms: u64 },
    DownHeld { pressed_at_ms: u64 },
}

/// Deterministic FSM for eyes-free hardware volume-button presentation navigation.
#[derive(Debug, Clone)]
pub struct VolumeButtonFsm {
    debounce_ms: u64,
    long_press_ms: u64,
    state: KeyState,
    last_action_ms: Option<u64>,
}

impl Default for VolumeButtonFsm {
    fn default() -> Self {
        Self::new(180, 550)
    }
}

impl VolumeButtonFsm {
    pub fn new(debounce_ms: u64, long_press_ms: u64) -> Self {
        Self {
            debounce_ms,
            long_press_ms,
            state: KeyState::Idle,
            last_action_ms: None,
        }
    }

    pub fn process(&mut self, event: VolumeButtonEvent) -> VolumeAction {
        match (self.state, event) {
            (KeyState::Idle, VolumeButtonEvent::UpDown { timestamp_ms }) => {
                self.state = KeyState::UpHeld {
                    pressed_at_ms: timestamp_ms,
                };
                VolumeAction::None
            }
            (KeyState::Idle, VolumeButtonEvent::DownDown { timestamp_ms }) => {
                self.state = KeyState::DownHeld {
                    pressed_at_ms: timestamp_ms,
                };
                VolumeAction::None
            }
            (KeyState::UpHeld { .. }, VolumeButtonEvent::UpRelease { timestamp_ms }) => {
                self.state = KeyState::Idle;
                if self.is_debounced(timestamp_ms) {
                    return VolumeAction::None;
                }
                self.last_action_ms = Some(timestamp_ms);
                VolumeAction::NextSlide
            }
            (
                KeyState::DownHeld { pressed_at_ms },
                VolumeButtonEvent::DownRelease { timestamp_ms },
            ) => {
                self.state = KeyState::Idle;
                if self.is_debounced(timestamp_ms) {
                    return VolumeAction::None;
                }
                self.last_action_ms = Some(timestamp_ms);
                if timestamp_ms.saturating_sub(pressed_at_ms) >= self.long_press_ms {
                    VolumeAction::ToggleBlank
                } else {
                    VolumeAction::PrevSlide
                }
            }
            _ => {
                // Reset safely on mismatched press/release pairs
                self.state = KeyState::Idle;
                VolumeAction::None
            }
        }
    }

    fn is_debounced(&self, now_ms: u64) -> bool {
        self.last_action_ms
            .is_some_and(|prev| now_ms.saturating_sub(prev) < self.debounce_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_short_up_short_down_and_long_down() {
        let mut fsm = VolumeButtonFsm::default();

        assert_eq!(
            fsm.process(VolumeButtonEvent::UpDown { timestamp_ms: 100 }),
            VolumeAction::None
        );
        assert_eq!(
            fsm.process(VolumeButtonEvent::UpRelease { timestamp_ms: 150 }),
            VolumeAction::NextSlide
        );

        // Bounce within 180ms is ignored
        fsm.process(VolumeButtonEvent::UpDown { timestamp_ms: 200 });
        assert_eq!(
            fsm.process(VolumeButtonEvent::UpRelease { timestamp_ms: 240 }),
            VolumeAction::None
        );

        // Short Down -> PrevSlide
        fsm.process(VolumeButtonEvent::DownDown { timestamp_ms: 400 });
        assert_eq!(
            fsm.process(VolumeButtonEvent::DownRelease { timestamp_ms: 460 }),
            VolumeAction::PrevSlide
        );

        // Long Down >= 550ms -> ToggleBlank
        fsm.process(VolumeButtonEvent::DownDown { timestamp_ms: 700 });
        assert_eq!(
            fsm.process(VolumeButtonEvent::DownRelease { timestamp_ms: 1300 }),
            VolumeAction::ToggleBlank
        );
    }
}
