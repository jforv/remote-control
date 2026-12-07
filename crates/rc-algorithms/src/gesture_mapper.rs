use crate::{GestureTrigger, RadialTool, VolumeAction};
use rc_protocol::{BlankMode, ControlCommand, InteractionMode, OverlayMode};
use std::collections::HashMap;

/// Action produced by `GestureCommandMapper` for the mobile controller.
#[derive(Debug, Clone, PartialEq)]
pub enum MappedAction {
    None,
    SendCommand(ControlCommand),
    PointerMove { x: f32, y: f32 },
    PointerRelease,
    AdjustSpotlightRadius { delta: f32 },
    ToggleVolumeMode,
    ToggleAirMouse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GestureKind {
    SwipeLeft,
    SwipeRight,
    TwoFingerTap,
    TwoFingerSwipeLeft,
    TwoFingerSwipeDown,
    ThreeFingerSwipeUp,
    ThreeFingerSwipeDown,
}

/// SOLID Open/Closed strategy table mapping Gestures, FAB Tools, and Volume Buttons
/// to allowlisted `ControlCommand`s without modifying the recognizers.
#[derive(Debug, Clone)]
pub struct GestureCommandMapper {
    mode: InteractionMode,
    gesture_table: HashMap<GestureKind, ControlCommand>,
}

impl Default for GestureCommandMapper {
    fn default() -> Self {
        Self::new(InteractionMode::Hybrid)
    }
}

impl GestureCommandMapper {
    pub fn new(mode: InteractionMode) -> Self {
        let mut gesture_table = HashMap::new();
        gesture_table.insert(GestureKind::SwipeLeft, ControlCommand::NextSlide);
        gesture_table.insert(GestureKind::SwipeRight, ControlCommand::PrevSlide);
        gesture_table.insert(
            GestureKind::TwoFingerTap,
            ControlCommand::ToggleBlank(BlankMode::Black),
        );
        gesture_table.insert(
            GestureKind::TwoFingerSwipeLeft,
            ControlCommand::UndoAnnotation,
        );
        gesture_table.insert(
            GestureKind::TwoFingerSwipeDown,
            ControlCommand::ClearAnnotations,
        );
        gesture_table.insert(
            GestureKind::ThreeFingerSwipeUp,
            ControlCommand::StartPresentation,
        );
        gesture_table.insert(
            GestureKind::ThreeFingerSwipeDown,
            ControlCommand::EndPresentation,
        );

        Self {
            mode,
            gesture_table,
        }
    }

    pub fn mode(&self) -> InteractionMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: InteractionMode) {
        self.mode = mode;
    }

    pub fn set_gesture_binding(&mut self, gesture: GestureKind, command: ControlCommand) {
        self.gesture_table.insert(gesture, command);
    }

    pub fn map_gesture(&self, trigger: GestureTrigger) -> MappedAction {
        if self.mode == InteractionMode::FabOnly {
            return MappedAction::None;
        }
        match trigger {
            GestureTrigger::None => MappedAction::None,
            GestureTrigger::LongPressDragStart { x, y }
            | GestureTrigger::LongPressDragMove { x, y } => MappedAction::PointerMove { x, y },
            GestureTrigger::LongPressDragEnd => MappedAction::PointerRelease,
            GestureTrigger::PinchScale { scale_delta } => {
                MappedAction::AdjustSpotlightRadius { delta: scale_delta }
            }
            GestureTrigger::SwipeLeft => self.lookup(GestureKind::SwipeLeft),
            GestureTrigger::SwipeRight => self.lookup(GestureKind::SwipeRight),
            GestureTrigger::TwoFingerTap => self.lookup(GestureKind::TwoFingerTap),
            GestureTrigger::TwoFingerSwipeLeft => self.lookup(GestureKind::TwoFingerSwipeLeft),
            GestureTrigger::TwoFingerSwipeDown => self.lookup(GestureKind::TwoFingerSwipeDown),
            GestureTrigger::ThreeFingerSwipeUp => self.lookup(GestureKind::ThreeFingerSwipeUp),
            GestureTrigger::ThreeFingerSwipeDown => self.lookup(GestureKind::ThreeFingerSwipeDown),
        }
    }

    pub fn map_radial_tool(&self, tool: RadialTool) -> MappedAction {
        if self.mode == InteractionMode::GestureOnly {
            return MappedAction::None;
        }
        match tool {
            RadialTool::Laser => {
                MappedAction::SendCommand(ControlCommand::SetOverlayMode(OverlayMode::Laser))
            }
            RadialTool::Spotlight => {
                MappedAction::SendCommand(ControlCommand::SetOverlayMode(OverlayMode::Spotlight))
            }
            RadialTool::Ink => {
                MappedAction::SendCommand(ControlCommand::SetOverlayMode(OverlayMode::Ink))
            }
            RadialTool::BlankScreen => {
                MappedAction::SendCommand(ControlCommand::ToggleBlank(BlankMode::Black))
            }
            RadialTool::AirMouse => MappedAction::ToggleAirMouse,
            RadialTool::VolumeNav => MappedAction::ToggleVolumeMode,
        }
    }

    pub fn map_volume(&self, action: VolumeAction) -> MappedAction {
        match action {
            VolumeAction::None => MappedAction::None,
            VolumeAction::NextSlide => MappedAction::SendCommand(ControlCommand::NextSlide),
            VolumeAction::PrevSlide => MappedAction::SendCommand(ControlCommand::PrevSlide),
            VolumeAction::ToggleBlank => {
                MappedAction::SendCommand(ControlCommand::ToggleBlank(BlankMode::Black))
            }
        }
    }

    fn lookup(&self, kind: GestureKind) -> MappedAction {
        self.gesture_table
            .get(&kind)
            .cloned()
            .map_or(MappedAction::None, MappedAction::SendCommand)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respects_interaction_mode_and_custom_bindings() {
        let mut mapper = GestureCommandMapper::new(InteractionMode::FabOnly);
        assert_eq!(
            mapper.map_gesture(GestureTrigger::SwipeLeft),
            MappedAction::None
        );
        assert_eq!(
            mapper.map_radial_tool(RadialTool::Laser),
            MappedAction::SendCommand(ControlCommand::SetOverlayMode(OverlayMode::Laser))
        );

        mapper.set_mode(InteractionMode::GestureOnly);
        assert_eq!(
            mapper.map_radial_tool(RadialTool::Laser),
            MappedAction::None
        );
        mapper.set_gesture_binding(GestureKind::SwipeLeft, ControlCommand::PrevSlide);
        assert_eq!(
            mapper.map_gesture(GestureTrigger::SwipeLeft),
            MappedAction::SendCommand(ControlCommand::PrevSlide)
        );
    }
}
