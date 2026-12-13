//! Graphite's look for Vitral components: the same flat chrome that Graphite's own renderer
//! draws, so native menus and buttons match the editor around them. Sizes and corners come from
//! the active visual theme; colors from the active palette. Layers move as the active visual
//! theme says: Graphite Simple shows and hides them at once.

use crate::app::vitral_theme_adapter::color_from_hex_u32;
use crate::app::window::theme::Theme as GraphiteTheme;
use crate::visual_themes::model::{MenuMetrics, Motion};
use vitral::core::{Border, Color, Corners, Edges};
use vitral::layout::{Align, Justify, Length};
use vitral::prelude::{column, container, row, text, use_theme, CursorIcon, Element};
use vitral::theme::Theme as VitralTheme;
use vitral::view::{OverlayMotion, ScrollAxes, Transition};
use vitral::widgets::{
    ButtonParts, Emphasis, Look, MenuItemMark, MenuItemParts, MenuParts, MenuSeparatorParts,
};

/// Menu sizes and corner radius of the active visual theme, read when a menu is built.
fn metrics() -> (MenuMetrics, f32) {
    let theme = crate::visual_themes::active();
    (theme.menus, theme.shape.corner_radius)
}

/// Graphite's colors, resolved for the active theme each time they are read.
///
/// Graphite's palette is not reactive, so each color also reads the window's theme choice,
/// which the painter sets whenever the palette changes (see [`palette::follow`]). Every
/// element colored through here then redraws when the theme changes.
pub(crate) mod palette {
    use super::*;
    use std::cell::Cell;
    use vitral::reactive::Signal;
    use vitral::view::ThemeChoice;

    thread_local! {
        static THEME_CHOICE: Cell<Option<Signal<ThemeChoice>>> = const { Cell::new(None) };
    }

    /// Makes every color follow `choice`, the theme choice of the window being drawn.
    pub(crate) fn follow(choice: Signal<ThemeChoice>) {
        THEME_CHOICE.set(Some(choice));
    }

    /// Makes the running effect depend on the window's theme choice.
    fn track() {
        if let Some(choice) = THEME_CHOICE.get().filter(|choice| choice.is_alive()) {
            choice.with(|_| ());
        }
    }

    /// The color `dark` of the dark palette, or `light` of the light one, as the active theme
    /// resolves it.
    pub(crate) fn of(dark: u32, light: u32) -> Color {
        track();
        color_from_hex_u32(GraphiteTheme::color(dark, light))
    }

    pub(crate) fn sidebar() -> Color {
        track();
        color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::SIDEBAR, 0xf3f3f3))
    }

    pub(crate) fn border() -> Color {
        track();
        color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::DIM, 0x616161))
    }

    pub(crate) fn text() -> Color {
        track();
        color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::TEXT, 0x1e1e1e))
    }

    pub(crate) fn dim() -> Color {
        track();
        color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::DIM, 0x616161))
    }

    /// Background of the row or button under the pointer.
    pub(crate) fn hover() -> Color {
        track();
        color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::ACTIVE_ROW, 0xd6ebff))
    }

    /// Background of the open top-level menu.
    pub(crate) fn selected() -> Color {
        track();
        color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::ACTIVE_ROW, 0xd6ebff))
    }

    pub(crate) fn activity_bar() -> Color {
        track();
        color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::ACTIVITY_BAR, 0xe8e8e8))
    }

    pub(crate) fn status() -> Color {
        track();
        color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::STATUS, 0x005a9e))
    }

    pub(crate) fn accent() -> Color {
        track();
        color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::STATUS, 0x005a9e))
    }
}

/// How a layer moves under the visual theme's `motion` and the Vitral `theme`, whose motion
/// is zero when the system asks for less of it.
pub(crate) fn layer_motion(motion: Motion, theme: &VitralTheme) -> OverlayMotion {
    if motion.overlay_duration_ms == 0 || theme.motion.normal.is_zero() {
        return OverlayMotion {
            enter: Transition::instant(),
            exit: Transition::instant(),
            slide: 0.0,
        };
    }
    let duration = std::time::Duration::from_millis(u64::from(motion.overlay_duration_ms));
    OverlayMotion {
        enter: Transition::eased(duration, theme.motion.enter),
        exit: Transition::eased(duration, theme.motion.exit),
        slide: motion.overlay_slide,
    }
}

/// Graphite's look: Vitral's components drawn flat and square in Graphite's colors and
/// monospaced text, with layers moving as the active visual theme says.
pub(crate) fn graphite_look() -> Look {
    Look::vitral()
        .with_menu(menu_panel)
        .with_menu_item(menu_item)
        .with_menu_separator(menu_separator)
        .with_button(flat_button)
        .with_layer_motion(|theme| layer_motion(crate::visual_themes::active().motion, theme))
}

fn menu_panel(parts: MenuParts) -> Element {
    let theme = use_theme();
    let (menus, radius) = metrics();
    column(parts.items.scroll(ScrollAxes::Vertical))
        .padding(Edges {
            top: menus.vertical_padding,
            bottom: menus.vertical_padding,
            left: menus.row_inset,
            right: menus.row_inset,
        })
        .text_style(move || theme.get().typography.label.clone())
        .color(move || {
            theme.with(|_| ());
            palette::text()
        })
        .background(move || {
            theme.with(|_| ());
            palette::sidebar()
        })
        .border(move || {
            theme.with(|_| ());
            Border::new(1.0, palette::border())
        })
        .corner_radius(Corners::all(radius))
        .min_width(Length::Px(menus.min_width))
}

fn menu_item(parts: MenuItemParts) -> Element {
    let theme = use_theme();
    let (menus, _) = metrics();
    let MenuItemParts {
        label,
        shortcut,
        state,
        mark,
        checked,
        open,
    } = parts;
    let highlighted = move || {
        let current = state.get();
        !current.disabled && (current.hovered || current.focused || open.get())
    };
    let leading = container(
        text(move || if checked.get() { "✓" } else { "" }).color(move || {
            theme.with(|_| ());
            palette::text()
        }),
    )
    .width(Length::Px(menus.mark_column))
    .padding(Edges {
        top: 0.0,
        bottom: 0.0,
        left: 7.0,
        right: 0.0,
    })
    .shrink(0.0);
    let trailing = match (shortcut, mark) {
        (_, MenuItemMark::Submenu) => container(text("›"))
            .padding(Edges {
                top: 0.0,
                bottom: 0.0,
                left: menus.shortcut_gap,
                right: 0.0,
            })
            .shrink(0.0)
            .color(move || {
                theme.with(|_| ());
                palette::dim()
            }),
        (Some(shortcut), _) => container(shortcut)
            .padding(Edges {
                top: 0.0,
                bottom: 0.0,
                left: menus.shortcut_gap,
                right: 0.0,
            })
            .shrink(0.0)
            .color(move || {
                theme.with(|_| ());
                palette::dim()
            }),
        (None, _) => vitral::view::empty(),
    };
    row((leading, container(label).grow(1.0), trailing))
        .align_items(Align::Center)
        .shrink(0.0)
        .padding(Edges {
            top: 0.0,
            bottom: 0.0,
            left: 0.0,
            right: menus.trailing_padding,
        })
        .min_height(Length::Px(menus.row_height))
        .color(move || {
            theme.with(|_| ());
            if state.is_disabled() {
                palette::dim()
            } else {
                palette::text()
            }
        })
        .background(move || {
            theme.with(|_| ());
            if highlighted() {
                palette::hover()
            } else {
                Color::TRANSPARENT
            }
        })
        .cursor(CursorIcon::Default)
}

fn menu_separator(_: MenuSeparatorParts) -> Element {
    let theme = use_theme();
    let (menus, _) = metrics();
    column(
        container(vitral::view::empty())
            .height(Length::Px(1.0))
            .width(Length::Percent(1.0))
            .background(move || {
                theme.with(|_| ());
                palette::border()
            }),
    )
    .shrink(0.0)
    .justify(Justify::Center)
    .height(Length::Px(menus.separator_height))
    .padding(Edges::symmetric(0.0, menus.separator_inset))
}

/// A flat button: no fill until the pointer is over it, in Graphite's text color, with the
/// visual theme's corners.
fn flat_button(parts: ButtonParts) -> Element {
    let theme = use_theme();
    let (_, radius) = metrics();
    let ButtonParts {
        content,
        state,
        emphasis,
    } = parts;
    row(content)
        .align_items(Align::Center)
        .justify(Justify::Center)
        .shrink(0.0)
        .padding(Edges::symmetric(0.0, 8.0))
        .color(move || {
            theme.with(|_| ());
            if state.is_disabled() {
                palette::dim()
            } else {
                palette::text()
            }
        })
        .background(move || {
            theme.with(|_| ());
            let current = state.get();
            if current.disabled {
                Color::TRANSPARENT
            } else if current.hovered || current.pressed {
                palette::hover()
            } else if emphasis == Emphasis::Primary {
                palette::accent()
            } else {
                Color::TRANSPARENT
            }
        })
        .corner_radius(Corners::all(radius))
        .cursor(CursorIcon::Default)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vitral::theme::{SystemPreferences, Variant};

    fn theme(reduce_motion: bool) -> VitralTheme {
        VitralTheme::from_preferences(
            Variant::Neutral,
            &SystemPreferences {
                reduce_motion,
                ..SystemPreferences::default()
            },
        )
    }

    #[test]
    fn layers_move_only_when_the_visual_theme_asks_and_the_system_allows() {
        let simple = layer_motion(crate::visual_themes::graphite_simple::MOTION, &theme(false));
        assert!(simple.enter.duration().is_zero() && simple.exit.duration().is_zero());

        let gentle = Motion {
            overlay_duration_ms: 150,
            overlay_slide: 4.0,
        };
        let moving = layer_motion(gentle, &theme(false));
        assert_eq!(moving.enter.duration().as_millis(), 150);
        assert_eq!(moving.exit.duration().as_millis(), 150);
        assert_eq!(moving.slide, 4.0);

        let reduced = layer_motion(gentle, &theme(true));
        assert!(reduced.enter.duration().is_zero());
        assert_eq!(reduced.slide, 0.0);
    }
}
