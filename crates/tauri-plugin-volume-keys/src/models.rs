use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Distinct haptic feedback patterns for eyes-free volume-button navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HapticPattern {
    NextSlideTick,
    PrevSlideDoubleTick,
    BlankHeavyPulse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumePluginConfig {
    pub intercept_enabled: bool,
}

/// Optional Android `SYSTEM_ALERT_WINDOW` floating FAB bubble configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FloatingBubbleConfig {
    pub enabled: bool,
}

/// Runtime status of the optional floating FAB bubble service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FloatingBubbleState {
    pub supported: bool,
    pub permission_granted: bool,
    pub active: bool,
}

impl Default for VolumePluginConfig {
    fn default() -> Self {
        Self {
            intercept_enabled: true,
        }
    }
}

#[derive(Debug, Error)]
pub enum VolumePluginError {
    #[error("plugin error: {0}")]
    Plugin(String),
}

impl Serialize for VolumePluginError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::ser::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}
