//! Phase 2 adapter mapping Graphite's active color theme, visual theme, high-contrast mode,
//! font size and zoom level into a reactive [`vitral::theme::Theme`] /
//! [`vitral::view::ThemeChoice`].

use crate::app::window::theme::{Theme as GraphiteTheme, DARK_THEME, HIGH_CONTRAST};
use crate::visual_themes::model::FontChoice;
use crate::visual_themes::VisualTheme;
use std::sync::atomic::Ordering;
use vitral::core::Color;
use vitral::text_system::FontFamily;
use vitral::theme::{readable_on, Mode, Theme as VitralTheme, Variant};
use vitral::view::ThemeChoice;

/// Whether Vitral widgets follow Graphite's active color theme or the operating system's native
/// look (Fluent on Windows, Adwaita/Breeze on Linux).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum GraphiteVitralThemeMode {
    #[default]
    Graphite,
    System,
}

impl GraphiteVitralThemeMode {
    /// Reads `GRAPHITE_VITRAL_THEME` (`"system"` selects the OS look; anything else uses
    /// Graphite's active color theme).
    pub(crate) fn from_env() -> Self {
        Self::parse(std::env::var("GRAPHITE_VITRAL_THEME").ok().as_deref())
    }

    pub(crate) fn parse(raw: Option<&str>) -> Self {
        match raw.map(str::trim) {
            Some(value) if value.eq_ignore_ascii_case("system") => Self::System,
            _ => Self::Graphite,
        }
    }
}

/// Snapshot of Graphite's active palette used to build a matching [`VitralTheme`] and detect
/// theme changes without re-building every frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GraphiteThemePalette {
    pub bg: u32,
    pub sidebar: u32,
    pub activity_bar: u32,
    pub text: u32,
    pub dim: u32,
    pub active_row: u32,
    pub accent: u32,
    pub dark: bool,
    pub high_contrast: bool,
}

impl GraphiteThemePalette {
    /// Captures Graphite's currently active global theme palette.
    pub(crate) fn current() -> Self {
        Self {
            bg: GraphiteTheme::color(GraphiteTheme::BG, 0xffffff),
            sidebar: GraphiteTheme::color(GraphiteTheme::SIDEBAR, 0xf3f3f3),
            activity_bar: GraphiteTheme::color(GraphiteTheme::ACTIVITY_BAR, 0xe8e8e8),
            text: GraphiteTheme::color(GraphiteTheme::TEXT, 0x1e1e1e),
            dim: GraphiteTheme::color(GraphiteTheme::DIM, 0x616161),
            active_row: GraphiteTheme::color(GraphiteTheme::ACTIVE_ROW, 0xd6ebff),
            accent: GraphiteTheme::color(GraphiteTheme::STATUS, 0x005a9e),
            dark: DARK_THEME.load(Ordering::Relaxed),
            high_contrast: HIGH_CONTRAST.load(Ordering::Relaxed),
        }
    }
}

/// Fingerprint combining palette, visual theme, base font size and zoom percentage for change
/// detection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ThemeSyncKey {
    pub palette: GraphiteThemePalette,
    /// [`crate::visual_themes::generation`] when captured.
    pub visual_generation: u64,
    pub font_bits: u32,
    pub zoom_percent: u16,
    pub mode: GraphiteVitralThemeMode,
}

impl ThemeSyncKey {
    pub(crate) fn capture(
        mode: GraphiteVitralThemeMode,
        base_font_size: f32,
        zoom_percent: u16,
    ) -> Self {
        Self {
            palette: GraphiteThemePalette::current(),
            visual_generation: crate::visual_themes::generation(),
            font_bits: base_font_size.to_bits(),
            zoom_percent,
            mode,
        }
    }
}

/// Converts a `0xRRGGBB` Graphite color integer into an opaque [`vitral::Color`].
pub(crate) fn color_from_hex_u32(hex: u32) -> Color {
    Color::rgba(
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
        1.0,
    )
}

/// Converts a `0xRRGGBB` color integer into a translucent [`vitral::Color`] with `alpha`.
pub(crate) fn color_from_hex_alpha(hex: u32, alpha: f32) -> Color {
    Color::rgba(
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
        alpha.clamp(0.0, 1.0),
    )
}

/// Builds a [`VitralTheme`] synchronized with Graphite's palette, the visual theme's typography
/// and shape, the font size and the zoom level.
pub(crate) fn build_vitral_theme(
    palette: &GraphiteThemePalette,
    visual: &VisualTheme,
    base_font_size: f32,
    zoom_percent: u16,
) -> VitralTheme {
    let mode = if palette.high_contrast {
        Mode::HighContrastDark
    } else if palette.dark {
        Mode::Dark
    } else {
        Mode::Light
    };

    let mut theme = VitralTheme::vitral(Variant::Balanced, mode);
    let accent = color_from_hex_u32(palette.accent);
    theme.colors.surface = color_from_hex_u32(palette.bg);
    theme.colors.raised_surface = color_from_hex_u32(palette.sidebar);
    theme.colors.text = color_from_hex_u32(palette.text);
    theme.colors.muted_text = color_from_hex_u32(palette.dim);
    theme.colors.accent = accent;
    theme.colors.accent_text = readable_on(accent);
    theme.colors.focus_ring = accent;
    // Graphite draws every separator and outline with its dim color.
    theme.colors.border = color_from_hex_u32(palette.dim);
    theme.colors.control_border = color_from_hex_u32(palette.dim);
    theme.colors.selection = color_from_hex_alpha(palette.active_row, 0.55);

    apply_shape(&mut theme, visual);
    apply_typography_zoom(&mut theme, visual, base_font_size, zoom_percent);
    theme
}

/// The visual theme's corners and shadows. Graphite Simple is square with no drop shadows.
fn apply_shape(theme: &mut VitralTheme, visual: &VisualTheme) {
    let radius = visual.shape.corner_radius;
    theme.shape.radii.small = radius;
    theme.shape.radii.medium = radius;
    theme.shape.radii.large = radius;
    if !visual.shape.shadows {
        theme.elevation.levels = [None; 5];
    }
}

fn font_family(choice: &FontChoice) -> FontFamily {
    match choice {
        FontChoice::Monospace => FontFamily::Monospace,
        FontChoice::SansSerif => FontFamily::SansSerif,
        FontChoice::Serif => FontFamily::Serif,
        FontChoice::Named(name) => FontFamily::Named(name.clone()),
    }
}

/// Graphite draws all of its interface text in one face at the editor font size, so every
/// Vitral text role uses the visual theme's face at that size, scaled by the zoom level.
fn apply_typography_zoom(
    theme: &mut VitralTheme,
    visual: &VisualTheme,
    base_font_size: f32,
    zoom_percent: u16,
) {
    let size = graphite_text_size(base_font_size, zoom_percent);
    let family = font_family(&visual.typography.family);
    let typography = &mut theme.typography;
    for style in [
        &mut typography.display,
        &mut typography.title,
        &mut typography.heading,
        &mut typography.body,
        &mut typography.label,
        &mut typography.caption,
        &mut typography.code,
    ] {
        style.size = size;
        style.line_height = visual.typography.line_height;
        style.weight = visual.typography.weight;
        style.italic = false;
        style.family = family.clone();
    }
}

/// Logical font size of Graphite's interface text at `zoom_percent`.
pub(crate) fn graphite_text_size(base_font_size: f32, zoom_percent: u16) -> f32 {
    let zoom = (f32::from(zoom_percent.clamp(50, 300)) / 100.0).clamp(0.5, 3.0);
    (base_font_size.max(8.0) * zoom).clamp(8.0, 72.0)
}

/// Resolves the [`ThemeChoice`] to install on [`vitral::App`] or update via `use_theme_choice()`.
pub(crate) fn vitral_theme_choice(
    mode: GraphiteVitralThemeMode,
    palette: &GraphiteThemePalette,
    visual: &VisualTheme,
    base_font_size: f32,
    zoom_percent: u16,
) -> ThemeChoice {
    match mode {
        GraphiteVitralThemeMode::System => vitral::system_theme_choice(),
        GraphiteVitralThemeMode::Graphite => ThemeChoice::fixed(build_vitral_theme(
            palette,
            visual,
            base_font_size,
            zoom_percent,
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::visual_themes::graphite_simple;

    fn simple() -> VisualTheme {
        graphite_simple::theme()
    }

    fn sample_dark_palette() -> GraphiteThemePalette {
        GraphiteThemePalette {
            bg: GraphiteTheme::BG,
            sidebar: GraphiteTheme::SIDEBAR,
            activity_bar: GraphiteTheme::ACTIVITY_BAR,
            text: GraphiteTheme::TEXT,
            dim: GraphiteTheme::DIM,
            active_row: GraphiteTheme::ACTIVE_ROW,
            accent: GraphiteTheme::STATUS,
            dark: true,
            high_contrast: false,
        }
    }

    fn sample_light_palette() -> GraphiteThemePalette {
        GraphiteThemePalette {
            bg: 0xffffff,
            sidebar: 0xf3f3f3,
            activity_bar: 0xe8e8e8,
            text: 0x1e1e1e,
            dim: 0x616161,
            active_row: 0xd6ebff,
            accent: 0x005a9e,
            dark: false,
            high_contrast: false,
        }
    }

    #[test]
    fn parses_theme_mode_flag() {
        assert_eq!(
            GraphiteVitralThemeMode::parse(Some("system")),
            GraphiteVitralThemeMode::System
        );
        assert_eq!(
            GraphiteVitralThemeMode::parse(Some(" SYSTEM ")),
            GraphiteVitralThemeMode::System
        );
        assert_eq!(
            GraphiteVitralThemeMode::parse(Some("graphite")),
            GraphiteVitralThemeMode::Graphite
        );
        assert_eq!(
            GraphiteVitralThemeMode::parse(None),
            GraphiteVitralThemeMode::Graphite
        );
    }

    #[test]
    fn maps_dark_light_and_high_contrast_palettes_to_vitral_theme() {
        let dark = build_vitral_theme(&sample_dark_palette(), &simple(), 14.0, 100);
        assert_eq!(dark.mode, Mode::Dark);
        assert_eq!(dark.colors.surface, color_from_hex_u32(GraphiteTheme::BG));
        assert_eq!(
            dark.colors.raised_surface,
            color_from_hex_u32(GraphiteTheme::SIDEBAR)
        );
        assert_eq!(dark.colors.text, color_from_hex_u32(GraphiteTheme::TEXT));
        assert_eq!(
            dark.colors.accent,
            color_from_hex_u32(GraphiteTheme::STATUS)
        );
        assert!(
            vitral::theme::contrast_ratio(dark.colors.accent_text, dark.colors.accent) >= 4.5,
            "accent_text must satisfy WCAG AA contrast against accent"
        );

        let light = build_vitral_theme(&sample_light_palette(), &simple(), 14.0, 100);
        assert_eq!(light.mode, Mode::Light);
        assert_eq!(light.colors.surface, Color::WHITE);

        let mut hc_palette = sample_dark_palette();
        hc_palette.high_contrast = true;
        let hc = build_vitral_theme(&hc_palette, &simple(), 14.0, 100);
        assert_eq!(hc.mode, Mode::HighContrastDark);
    }

    #[test]
    fn scales_typography_and_code_size_with_zoom_percent() {
        let palette = sample_dark_palette();
        let base = build_vitral_theme(&palette, &simple(), 14.0, 100);
        let zoomed = build_vitral_theme(&palette, &simple(), 14.0, 150);

        assert!((base.typography.code.size - 14.0).abs() < 0.01);
        assert!((zoomed.typography.code.size - 21.0).abs() < 0.01);
        assert!(zoomed.typography.body.size > base.typography.body.size);
        assert!(zoomed.typography.label.size > base.typography.label.size);
    }

    #[test]
    fn matches_graphite_text_renderer_typography_and_square_shape() {
        let theme = build_vitral_theme(&sample_dark_palette(), &simple(), 15.0, 100);
        for style in [
            &theme.typography.title,
            &theme.typography.body,
            &theme.typography.label,
            &theme.typography.caption,
            &theme.typography.code,
        ] {
            assert_eq!(style.family, FontFamily::Monospace);
            assert!((style.size - 15.0).abs() < 0.01);
            assert!((style.line_height - 1.4).abs() < 0.001);
        }
        assert_eq!(theme.shape.radii.small, 0.0);
        assert_eq!(theme.shape.radii.medium, 0.0);
        assert_eq!(theme.shape.radii.large, 0.0);
        assert!(theme.elevation.levels.iter().all(Option::is_none));
        assert_eq!(theme.colors.border, color_from_hex_u32(GraphiteTheme::DIM));
    }

    #[test]
    fn resolves_graphite_and_system_theme_choices() {
        let palette = sample_dark_palette();
        let graphite_choice = vitral_theme_choice(
            GraphiteVitralThemeMode::Graphite,
            &palette,
            &simple(),
            14.0,
            100,
        );
        assert!(matches!(graphite_choice, ThemeChoice::Fixed(_)));

        let system_choice = vitral_theme_choice(
            GraphiteVitralThemeMode::System,
            &palette,
            &simple(),
            14.0,
            100,
        );
        assert!(!matches!(system_choice, ThemeChoice::Fixed(_)));
    }

    #[test]
    fn follows_the_visual_theme_shape_and_typography() {
        let mut visual = simple();
        visual.shape.corner_radius = 6.0;
        visual.shape.shadows = true;
        visual.typography.family = FontChoice::Named("Inter".into());
        visual.typography.line_height = 1.25;
        visual.typography.weight = 500;
        let theme = build_vitral_theme(&sample_dark_palette(), &visual, 14.0, 100);
        assert_eq!(theme.shape.radii.medium, 6.0);
        assert!(theme.elevation.levels.iter().any(Option::is_some));
        assert_eq!(
            theme.typography.body.family,
            FontFamily::Named("Inter".into())
        );
        assert!((theme.typography.body.line_height - 1.25).abs() < 0.001);
        assert_eq!(theme.typography.label.weight, 500);
    }
}
