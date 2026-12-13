use crate::models::{
    FloatingBubbleConfig, FloatingBubbleState, HapticPattern, VolumePluginConfig, VolumePluginError,
};
use std::sync::Mutex;
use tauri::{
    plugin::{PluginApi, PluginHandle},
    AppHandle, Runtime,
};

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_volume_keys);

pub struct VolumeKeys<R: Runtime> {
    handle: PluginHandle<R>,
    config: Mutex<VolumePluginConfig>,
}

impl<R: Runtime> VolumeKeys<R> {
    pub fn set_intercept_enabled(&self, enabled: bool) -> Result<(), VolumePluginError> {
        let mut guard = self
            .config
            .lock()
            .map_err(|_| VolumePluginError::Plugin("config lock poisoned".to_string()))?;
        guard.intercept_enabled = enabled;
        self.handle
            .run_mobile_plugin::<()>(
                "setInterceptEnabled",
                VolumePluginConfig {
                    intercept_enabled: enabled,
                },
            )
            .map_err(|e| VolumePluginError::Plugin(e.to_string()))
    }

    pub fn is_intercept_enabled(&self) -> bool {
        self.config.lock().map_or(true, |g| g.intercept_enabled)
    }

    pub fn trigger_haptic(&self, pattern: HapticPattern) -> Result<(), VolumePluginError> {
        #[derive(serde::Serialize)]
        struct HapticPayload {
            pattern: HapticPattern,
        }
        self.handle
            .run_mobile_plugin::<()>("triggerHaptic", HapticPayload { pattern })
            .map_err(|e| VolumePluginError::Plugin(e.to_string()))
    }

    pub fn set_floating_bubble_enabled(
        &self,
        enabled: bool,
    ) -> Result<FloatingBubbleState, VolumePluginError> {
        self.handle
            .run_mobile_plugin::<FloatingBubbleState>(
                "setFloatingBubbleEnabled",
                FloatingBubbleConfig { enabled },
            )
            .map_err(|e| VolumePluginError::Plugin(e.to_string()))
    }

    pub fn floating_bubble_state(&self) -> Result<FloatingBubbleState, VolumePluginError> {
        self.handle
            .run_mobile_plugin::<FloatingBubbleState>("getFloatingBubbleState", ())
            .map_err(|e| VolumePluginError::Plugin(e.to_string()))
    }
}

pub fn init<R: Runtime, C: serde::de::DeserializeOwned>(
    _app: &AppHandle<R>,
    api: PluginApi<R, C>,
) -> Result<VolumeKeys<R>, VolumePluginError> {
    #[cfg(target_os = "android")]
    let handle = api
        .register_android_plugin("com.slidedeck.volumekeys", "VolumeKeysPlugin")
        .map_err(|e| VolumePluginError::Plugin(e.to_string()))?;
    #[cfg(target_os = "ios")]
    let handle = api
        .register_ios_plugin(init_plugin_volume_keys)
        .map_err(|e| VolumePluginError::Plugin(e.to_string()))?;

    Ok(VolumeKeys {
        handle,
        config: Mutex::new(VolumePluginConfig::default()),
    })
}
