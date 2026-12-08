//! Graphite's look for Vitral components: the same flat, square, monospaced chrome that
//! Graphite's own renderer draws, so native menus and buttons match the editor around them.

use crate::app::vitral_theme_adapter::color_from_hex_u32;
use crate::app::window::theme::Theme as GraphiteTheme;
use vitral::core::{Border, Color, Corners, Edges};
use vitral::layout::{Align, Justify, Length};
use vitral::prelude::{column, container, row, text, use_theme, CursorIcon, Element};
use vitral::view::{OverlayMotion, ScrollAxes, Transition};
use vitral::widgets::{
    ButtonParts, Emphasis, Look, MenuItemMark, MenuItemParts, MenuParts, MenuSeparatorParts,
};

/// Height of one menu row, as Graphite's menus draw it.
pub(crate) const MENU_ROW_HEIGHT: f32 = 26.0;
/// Space at the top and bottom of a menu, inside its border.
pub(crate) const MENU_VERTICAL_PADDING: f32 = 3.0;
/// Horizontal inset of a highlighted row from the menu border.
pub(crate) const MENU_ROW_INSET: f32 = 1.0;
/// Width of the column on the left of every row that holds the check mark.
pub(crate) const MENU_MARK_COLUMN: f32 = 28.0;
/// Space right of the shortcut or submenu arrow.
pub(crate) const MENU_TRAILING_PADDING: f32 = 10.0;
/// Least space between a label and its shortcut.
pub(crate) const MENU_SHORTCUT_GAP: f32 = 28.0;
/// Height of a menu separator, including the space around its line.
pub(crate) const MENU_SEPARATOR_HEIGHT: f32 = 9.0;
/// Horizontal inset of a separator line from the menu border.
pub(crate) const MENU_SEPARATOR_INSET: f32 = 7.0;

/// Graphite's colors, resolved for the active theme each time they are read.
pub(crate) mod palette {
    use super::*;

    pub(crate) fn sidebar() -> Color {
        color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::SIDEBAR, 0x252526))
    }

    pub(crate) fn border() -> Color {
        color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::DIM, 0x454545))
    }

    pub(crate) fn text() -> Color {
        color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::TEXT, 0xd4d4d4))
    }

    pub(crate) fn dim() -> Color {
        color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::DIM, 0x858585))
    }

    /// Background of the row or button under the pointer.
    pub(crate) fn hover() -> Color {
        color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::ACTIVE_ROW, 0x3f3f46))
    }

    /// Background of the open top-level menu.
    pub(crate) fn selected() -> Color {
        color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::ACTIVE_ROW, 0x37373d))
    }

    pub(crate) fn activity_bar() -> Color {
        color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::ACTIVITY_BAR, 0xe8e8e8))
    }

    pub(crate) fn status() -> Color {
        color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::STATUS, 0x005a9e))
    }

    pub(crate) fn accent() -> Color {
        color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::STATUS, 0x007acc))
    }
}

/// Graphite's look: Vitral's components drawn flat and square in Graphite's colors and
/// monospaced text, appearing and leaving at once as Graphite's own menus do.
pub(crate) fn graphite_look() -> Look {
    Look::vitral()
        .with_menu(menu_panel)
        .with_menu_item(menu_item)
        .with_menu_separator(menu_separator)
        .with_button(flat_button)
        .with_layer_motion(|_| OverlayMotion {
            enter: Transition::instant(),
            exit: Transition::instant(),
            slide: 0.0,
        })
}

fn menu_panel(parts: MenuParts) -> Element {
    let theme = use_theme();
    column(parts.items.scroll(ScrollAxes::Vertical))
        .padding(Edges {
            top: MENU_VERTICAL_PADDING,
            bottom: MENU_VERTICAL_PADDING,
            left: MENU_ROW_INSET,
            right: MENU_ROW_INSET,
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
        .corner_radius(Corners::all(0.0))
        .min_width(Length::Px(220.0))
}

fn menu_item(parts: MenuItemParts) -> Element {
    let theme = use_theme();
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
    .width(Length::Px(MENU_MARK_COLUMN))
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
                left: MENU_SHORTCUT_GAP,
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
                left: MENU_SHORTCUT_GAP,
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
            right: MENU_TRAILING_PADDING,
        })
        .min_height(Length::Px(MENU_ROW_HEIGHT))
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
    .height(Length::Px(MENU_SEPARATOR_HEIGHT))
    .padding(Edges::symmetric(0.0, MENU_SEPARATOR_INSET))
}

/// A flat button: no fill until the pointer is over it, square, in Graphite's text color.
fn flat_button(parts: ButtonParts) -> Element {
    let theme = use_theme();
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
        .corner_radius(Corners::all(0.0))
        .cursor(CursorIcon::Default)
}
