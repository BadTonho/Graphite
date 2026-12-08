//! What a visual theme is made of: colors, typography, shape, menu metrics and motion.
//!
//! The same structure describes the themes built into Graphite and the themes loaded from
//! JSON files, so a theme written in code and one downloaded from elsewhere work the same way.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// A complete look for the workbench.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct VisualTheme {
    /// The name shown in the Themes menu and stored in `workbench.colorTheme`.
    pub name: String,
    /// Whether the theme is dark or light. It decides the palette that colors not listed in
    /// `colors` come from.
    #[serde(default)]
    pub appearance: Appearance,
    /// Colors by the same keys color themes use, such as `editor.background`, as `#rrggbb`.
    #[serde(default)]
    pub colors: BTreeMap<String, String>,
    #[serde(default)]
    pub typography: Typography,
    #[serde(default)]
    pub shape: Shape,
    #[serde(default)]
    pub menus: MenuMetrics,
    #[serde(default)]
    pub motion: Motion,
    /// Where the theme comes from. Not part of a theme file.
    #[serde(skip)]
    pub origin: ThemeOrigin,
}

impl VisualTheme {
    /// Whether the theme is built into Graphite and so cannot be replaced or edited.
    pub(crate) fn is_built_in(&self) -> bool {
        self.origin == ThemeOrigin::BuiltIn
    }

    pub(crate) fn is_dark(&self) -> bool {
        self.appearance == Appearance::Dark
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum ThemeOrigin {
    #[default]
    BuiltIn,
    /// Loaded from this JSON file in the profile.
    External(PathBuf),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Appearance {
    #[default]
    Dark,
    Light,
}

/// The face of all interface text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum FontChoice {
    #[default]
    Monospace,
    SansSerif,
    Serif,
    /// A family by name, such as `"Inter"`, when it is installed.
    Named(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub(crate) struct Typography {
    pub family: FontChoice,
    /// Distance between lines, as a multiple of the font size.
    pub line_height: f32,
    pub weight: u16,
}

impl Default for Typography {
    fn default() -> Self {
        super::graphite_simple::TYPOGRAPHY
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub(crate) struct Shape {
    /// Corner radius of controls and panels, in logical pixels.
    pub corner_radius: f32,
    /// Whether menus and dialogs cast drop shadows.
    pub shadows: bool,
}

impl Default for Shape {
    fn default() -> Self {
        super::graphite_simple::SHAPE
    }
}

/// How menus, dialogs and the other layers over the workbench appear and leave. Layers
/// always show and hide at once when the system asks for less motion.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub(crate) struct Motion {
    /// How long a layer takes to appear or leave, in milliseconds. Zero shows and hides it at
    /// once.
    pub overlay_duration_ms: u32,
    /// How far a layer slides from the side it opens on while it appears, in logical pixels.
    /// Zero only fades.
    pub overlay_slide: f32,
}

impl Default for Motion {
    fn default() -> Self {
        super::graphite_simple::MOTION
    }
}

impl Motion {
    /// Whether the motion is short enough to keep the interface responsive and can be drawn.
    pub(crate) fn is_valid(&self) -> bool {
        self.overlay_duration_ms <= 1000
            && self.overlay_slide.is_finite()
            && (0.0..=64.0).contains(&self.overlay_slide)
    }
}

/// Sizes of menu panels and rows, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub(crate) struct MenuMetrics {
    pub row_height: f32,
    /// Space at the top and bottom of a menu, inside its border.
    pub vertical_padding: f32,
    /// Horizontal inset of a highlighted row from the menu border.
    pub row_inset: f32,
    /// Width of the column on the left of every row that holds the check mark.
    pub mark_column: f32,
    /// Space right of the shortcut or submenu arrow.
    pub trailing_padding: f32,
    /// Least space between a label and its shortcut.
    pub shortcut_gap: f32,
    /// Height of a separator, including the space around its line.
    pub separator_height: f32,
    /// Horizontal inset of a separator line from the menu border.
    pub separator_inset: f32,
    pub min_width: f32,
}

impl Default for MenuMetrics {
    fn default() -> Self {
        super::graphite_simple::MENUS
    }
}

impl MenuMetrics {
    /// Whether every size is a finite number that a menu can be drawn with.
    pub(crate) fn is_valid(&self) -> bool {
        [
            self.row_height,
            self.vertical_padding,
            self.row_inset,
            self.mark_column,
            self.trailing_padding,
            self.shortcut_gap,
            self.separator_height,
            self.separator_inset,
            self.min_width,
        ]
        .iter()
        .all(|value| value.is_finite() && (0.0..=1000.0).contains(value))
            && self.row_height >= 8.0
    }
}
