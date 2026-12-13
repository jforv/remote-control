use serde::{Deserialize, Serialize};

/// Normalized display bounds for positioning the click-through overlay window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub id: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale_factor: f64,
    pub is_primary: bool,
}

/// Selects the requested monitor by `id`, falling back to the primary monitor or the first available.
pub fn select_monitor<'a>(
    monitors: &'a [MonitorInfo],
    selected_id: Option<&str>,
) -> Option<&'a MonitorInfo> {
    if let Some(id) = selected_id {
        if let Some(found) = monitors.iter().find(|m| m.id == id) {
            return Some(found);
        }
    }
    monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| monitors.first())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_monitors() -> Vec<MonitorInfo> {
        vec![
            MonitorInfo {
                id: "ext-1".to_string(),
                name: "Projector HDMI".to_string(),
                x: 1920,
                y: 0,
                width: 1920,
                height: 1080,
                scale_factor: 1.0,
                is_primary: false,
            },
            MonitorInfo {
                id: "builtin".to_string(),
                name: "Built-in Retina".to_string(),
                x: 0,
                y: 0,
                width: 3024,
                height: 1964,
                scale_factor: 2.0,
                is_primary: true,
            },
        ]
    }

    #[test]
    fn selects_requested_or_primary_fallback() {
        let monitors = sample_monitors();
        assert_eq!(
            select_monitor(&monitors, Some("ext-1")).map(|m| m.id.as_str()),
            Some("ext-1")
        );
        assert_eq!(
            select_monitor(&monitors, Some("missing")).map(|m| m.id.as_str()),
            Some("builtin")
        );
        assert_eq!(
            select_monitor(&monitors, None).map(|m| m.id.as_str()),
            Some("builtin")
        );
        assert!(select_monitor(&[], Some("ext-1")).is_none());
    }
}
