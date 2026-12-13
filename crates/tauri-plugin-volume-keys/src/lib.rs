pub mod models;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod desktop;
#[cfg(any(target_os = "android", target_os = "ios"))]
mod mobile;

pub use models::{
    FloatingBubbleConfig, FloatingBubbleState, HapticPattern, VolumePluginConfig, VolumePluginError,
};

#[cfg(not(any(target_os = "android", target_os = "ios")))]
use desktop::VolumeKeys;
#[cfg(any(target_os = "android", target_os = "ios"))]
use mobile::VolumeKeys;

use tauri::{
    plugin::{Builder, TauriPlugin},
    Manager, Runtime,
};

/// Extension trait exposing volume-key interception & haptic controls on `AppHandle` / `Window`.
pub trait VolumeKeysExt<R: Runtime> {
    fn volume_keys(&self) -> &VolumeKeys<R>;
}

impl<R: Runtime, T: Manager<R>> VolumeKeysExt<R> for T {
    fn volume_keys(&self) -> &VolumeKeys<R> {
        self.state::<VolumeKeys<R>>().inner()
    }
}

/// Initializes `tauri-plugin-volume-keys` for desktop (no-op) and `iOS`/Android native hosts.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("volume-keys")
        .setup(|app, api| {
            #[cfg(any(target_os = "android", target_os = "ios"))]
            let volume_keys = mobile::init(app, api)?;
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            let volume_keys = {
                let _ = api;
                desktop::init(app)
            };
            app.manage(volume_keys);
            Ok(())
        })
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_enables_interception_and_serializes_haptics() {
        let cfg = VolumePluginConfig::default();
        assert!(cfg.intercept_enabled);

        let serialized = serde_json::to_string(&HapticPattern::PrevSlideDoubleTick)
            .expect("serialize haptic pattern");
        assert_eq!(serialized, "\"PrevSlideDoubleTick\"");

        let bubble = FloatingBubbleState {
            supported: true,
            permission_granted: true,
            active: false,
        };
        let bubble_json = serde_json::to_string(&bubble).expect("serialize bubble state");
        assert!(bubble_json.contains("\"permissionGranted\":true"));
        assert!(bubble_json.contains("\"supported\":true"));
    }
}
