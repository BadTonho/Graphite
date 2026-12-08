//! Graphite Simple: Graphite's default look, frozen.
//!
//! Everything here is locked by `graphite_simple.lock.json`. A test fails when any value
//! differs from that file, so the theme never changes by accident. A new look is a new
//! theme, never an edit to this one.

use super::model::{
    Appearance, FontChoice, MenuMetrics, Motion, Shape, ThemeOrigin, Typography, VisualTheme,
};

pub(crate) const NAME: &str = "Graphite Simple";

pub(crate) const TYPOGRAPHY: Typography = Typography {
    family: FontChoice::Monospace,
    line_height: 1.4,
    weight: 400,
};

pub(crate) const SHAPE: Shape = Shape {
    corner_radius: 0.0,
    shadows: false,
};

pub(crate) const MENUS: MenuMetrics = MenuMetrics {
    row_height: 26.0,
    vertical_padding: 3.0,
    row_inset: 1.0,
    mark_column: 28.0,
    trailing_padding: 10.0,
    shortcut_gap: 28.0,
    separator_height: 9.0,
    separator_inset: 7.0,
    min_width: 220.0,
};

/// Layers show and hide at once, as Graphite's own menus always have.
pub(crate) const MOTION: Motion = Motion {
    overlay_duration_ms: 0,
    overlay_slide: 0.0,
};

/// Every color Graphite lets a theme set, with Graphite Simple's value.
const COLORS: &[(&str, &str)] = &[
    ("editor.background", "#1e1e1e"),
    ("editor.foreground", "#d4d4d4"),
    ("editorLineNumber.foreground", "#858585"),
    ("editorCursor.foreground", "#aeafad"),
    ("editor.lineHighlightBackground", "#37373d"),
    ("sideBar.background", "#252526"),
    ("activityBar.background", "#333333"),
    ("statusBar.background", "#007acc"),
    ("syntax.keyword", "#569cd6"),
    ("syntax.function", "#dcdcaa"),
    ("syntax.type", "#4ec9b0"),
    ("syntax.string", "#ce9178"),
    ("syntax.number", "#b5cea8"),
    ("syntax.comment", "#6a9955"),
    ("syntax.variable", "#9cdcfe"),
];

/// The Graphite Simple theme.
pub(crate) fn theme() -> VisualTheme {
    VisualTheme {
        name: NAME.to_owned(),
        appearance: Appearance::Dark,
        colors: COLORS
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect(),
        typography: TYPOGRAPHY,
        shape: SHAPE,
        menus: MENUS,
        motion: MOTION,
        origin: ThemeOrigin::BuiltIn,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCK: &str = include_str!("graphite_simple.lock.json");

    #[test]
    fn graphite_simple_matches_its_lock_file() {
        let locked: VisualTheme = serde_json::from_str(LOCK).expect("the lock file parses");
        assert_eq!(
            theme(),
            locked,
            "Graphite Simple is frozen: it must not change. Create a new visual theme instead \
             of editing this one."
        );
    }

    #[test]
    fn graphite_simple_sets_every_color_a_theme_can_set() {
        let theme = theme();
        let keys: Vec<_> = crate::app::theme::themable_color_keys().collect();
        for key in &keys {
            assert!(theme.colors.contains_key(*key), "missing {key}");
        }
        assert_eq!(theme.colors.len(), keys.len());
    }

    #[test]
    fn graphite_simple_colors_are_the_dark_palette_it_was_drawn_with() {
        use crate::app::theme::Theme;
        let theme = theme();
        let hex = |value: u32| format!("#{value:06x}");
        for (key, base) in [
            ("editor.background", Theme::BG),
            ("activityBar.background", Theme::ACTIVITY_BAR),
            ("sideBar.background", Theme::SIDEBAR),
            ("editor.foreground", Theme::TEXT),
            ("editorLineNumber.foreground", Theme::DIM),
            ("editorCursor.foreground", Theme::CURSOR),
            ("editor.lineHighlightBackground", Theme::ACTIVE_ROW),
            ("statusBar.background", Theme::STATUS),
        ] {
            assert_eq!(theme.colors.get(key), Some(&hex(base)), "{key}");
        }
    }
}
