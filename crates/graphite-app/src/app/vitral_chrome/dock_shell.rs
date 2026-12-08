//! `vitral-dock` workbench layout model and JSON persistence helpers for editor groups,
//! sidebars and bottom panels.

use vitral::dock::{DockLabels, DockLayout, Zone};

pub(crate) const PANEL_PRIMARY_SIDEBAR: &str = "graphite.primary_sidebar";
pub(crate) const PANEL_EDITOR_GROUPS: &str = "graphite.editor_groups";
pub(crate) const PANEL_SECONDARY_SIDEBAR: &str = "graphite.secondary_sidebar";
pub(crate) const PANEL_BOTTOM: &str = "graphite.bottom_panel";

/// Creates the default Graphite workbench [`DockLayout`] with primary sidebar on the left,
/// editor groups in the center, bottom panel below and secondary sidebar on the right.
pub(crate) fn default_workbench_dock_layout() -> DockLayout {
    let mut layout = DockLayout::new();
    let center = layout.add(PANEL_EDITOR_GROUPS, None);
    layout.split(center, Zone::Left, [PANEL_PRIMARY_SIDEBAR]);
    layout.split(center, Zone::Bottom, [PANEL_BOTTOM]);
    layout.split(center, Zone::Right, [PANEL_SECONDARY_SIDEBAR]);
    layout
}

/// Builds localized [`DockLabels`] from a `graphite-i18n` translator.
#[allow(dead_code)]
pub(crate) fn dock_labels(translator: graphite_i18n::Translator) -> DockLabels {
    DockLabels {
        panels: translator.text_or("dock.panels", "Panels").to_owned(),
        close: translator.text_or("common.close", "Close").to_owned(),
        resize: translator.text_or("dock.resize", "Resize").to_owned(),
        float: translator.text_or("dock.float", "Float").to_owned(),
        dock: translator.text_or("dock.dock", "Dock").to_owned(),
    }
}

/// Serializes a [`DockLayout`] to JSON for persistence in Graphite's profile directory.
#[allow(dead_code)]
pub(crate) fn serialize_dock_layout(layout: &DockLayout) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(layout)
}

/// Restores a [`DockLayout`] from JSON, returning `None` if the JSON is corrupted.
#[allow(dead_code)]
pub(crate) fn deserialize_dock_layout(raw: &str) -> Option<DockLayout> {
    serde_json::from_str(raw).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_dock_layout_round_trips_through_json() {
        let layout = default_workbench_dock_layout();
        let json = serialize_dock_layout(&layout).expect("layout should serialize");
        let restored = deserialize_dock_layout(&json).expect("layout should deserialize");
        assert_eq!(layout, restored);
    }

    #[test]
    fn corrupted_dock_json_returns_none() {
        assert!(deserialize_dock_layout("{not valid json").is_none());
    }
}
