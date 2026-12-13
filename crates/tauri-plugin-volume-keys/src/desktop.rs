use crate::models::{FloatingBubbleState, HapticPattern, VolumePluginConfig, VolumePluginError};
use std::sync::Mutex;
use tauri::{AppHandle, Runtime};

pub struct VolumeKeys<R: Runtime> {
    _app: AppHandle<R>,
    config: Mutex<VolumePluginConfig>,
}

impl<R: Runtime> VolumeKeys<R> {
    pub fn set_intercept_enabled(&self, enabled: bool) -> Result<(), VolumePluginError> {
        let mut guard = self
            .config
            .lock()
            .map_err(|_| VolumePluginError::Plugin("config lock poisoned".to_string()))?;
        guard.intercept_enabled = enabled;
        Ok(())
    }

    pub fn is_intercept_enabled(&self) -> bool {
        self.config.lock().map_or(true, |g| g.intercept_enabled)
    }

    #[allow(clippy::unused_self, clippy::unnecessary_wraps)]
    pub fn trigger_haptic(&self, _pattern: HapticPattern) -> Result<(), VolumePluginError> {
        Ok(())
    }

    #[allow(clippy::unused_self, clippy::unnecessary_wraps)]
    pub fn set_floating_bubble_enabled(
        &self,
        _enabled: bool,
    ) -> Result<FloatingBubbleState, VolumePluginError> {
        Ok(FloatingBubbleState::default())
    }

    #[allow(clippy::unused_self, clippy::unnecessary_wraps)]
    pub fn floating_bubble_state(&self) -> Result<FloatingBubbleState, VolumePluginError> {
        Ok(FloatingBubbleState::default())
    }
}

pub fn init<R: Runtime>(app: &AppHandle<R>) -> VolumeKeys<R> {
    VolumeKeys {
        _app: app.clone(),
        config: Mutex::new(VolumePluginConfig::default()),
    }
}
