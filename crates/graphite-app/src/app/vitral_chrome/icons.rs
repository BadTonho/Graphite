//! Icons of the native chrome, drawn with the same rectangles and glyphs as Graphite's own
//! title bar and activity bar. Sizes are Graphite's, in physical pixels, divided by `scale`.

use crate::app::window::titlebar_layout_controls::LayoutControl;
use vitral::core::{Color, Rect};
use vitral::layout::Length;
use vitral::prelude::{canvas, text, Element, FontFamily, Painter, Size};

/// Family of Graphite's embedded icon font, which the native chrome registers with Vitral.
pub(crate) const ICON_FONT_FAMILY: &str = graphite_render::icons::FAMILY;

/// A glyph of Graphite's icon font, `size` logical pixels tall.
pub(crate) fn glyph(icon: char, size: f32, color: Color) -> Element {
    text(icon.to_string())
        .family(FontFamily::Named(ICON_FONT_FAMILY.to_owned()))
        .font_size(size)
        .line_height(1.0)
        .color(color)
}

fn outline(painter: &mut Painter, x: f32, y: f32, width: f32, height: f32, color: Color) {
    painter.fill_rect(Rect::new(x, y, width, 1.0), color);
    painter.fill_rect(Rect::new(x, y + height - 1.0, width, 1.0), color);
    painter.fill_rect(Rect::new(x, y, 1.0, height), color);
    painter.fill_rect(Rect::new(x + width - 1.0, y, 1.0, height), color);
}

/// A canvas filling its parent that draws `draw` around its center, in Graphite's physical
/// pixel units.
fn centered(scale: f32, draw: impl Fn(&mut Painter, f32, f32) + 'static) -> Element {
    let scale = scale.max(0.5);
    canvas(move |painter: &mut Painter, size: Size| {
        let (cx, cy) = (size.width * 0.5 * scale, size.height * 0.5 * scale);
        painter.save();
        painter.scale(1.0 / scale, 1.0 / scale);
        draw(painter, cx, cy);
        painter.restore();
    })
    .width(Length::Percent(1.0))
    .height(Length::Percent(1.0))
}

/// The icon of a title bar layout button: an outlined window with the part the button shows
/// filled while it is visible, or a 2x2 grid for the customize button.
pub(crate) fn layout_control(
    control: LayoutControl,
    active: bool,
    foreground: Color,
    background: Color,
    scale: f32,
) -> Element {
    centered(scale, move |painter, cx, cy| {
        if control == LayoutControl::Customize {
            for (dx, dy) in [(-4.5, -4.5), (1.0, -4.5), (-4.5, 1.0), (1.0, 1.0)] {
                outline(painter, cx + dx, cy + dy, 3.5, 3.5, foreground);
            }
            return;
        }
        let (width, height) = (14.0, 11.0);
        let (x, y) = (cx - width * 0.5, cy - height * 0.5);
        outline(painter, x, y, width, height, foreground);
        let fill = if active { foreground } else { background };
        let part = match control {
            LayoutControl::PrimarySidebar => Rect::new(x + 1.0, y + 1.0, 4.0, height - 2.0),
            LayoutControl::SecondarySidebar => {
                Rect::new(x + width - 5.0, y + 1.0, 4.0, height - 2.0)
            }
            LayoutControl::Panel => Rect::new(x + 1.0, y + height - 4.0, width - 2.0, 3.0),
            LayoutControl::Customize => return,
        };
        painter.fill_rect(part, fill);
    })
}

pub(crate) fn minimize(foreground: Color, scale: f32) -> Element {
    centered(scale, move |painter, cx, cy| {
        painter.fill_rect(Rect::new(cx - 5.5, cy + 4.0, 11.0, 1.2), foreground);
    })
}

/// The maximize button: one window, or two overlapping ones while the window is maximized.
pub(crate) fn maximize(
    maximized: bool,
    foreground: Color,
    background: Color,
    scale: f32,
) -> Element {
    centered(scale, move |painter, cx, cy| {
        if maximized {
            painter.fill_rect(Rect::new(cx - 4.0, cy - 4.0, 8.0, 7.0), foreground);
            painter.fill_rect(Rect::new(cx - 1.0, cy - 1.0, 7.0, 7.0), background);
            painter.fill_rect(Rect::new(cx - 1.0, cy - 1.0, 7.0, 1.0), foreground);
            painter.fill_rect(Rect::new(cx + 5.0, cy - 1.0, 1.0, 7.0), foreground);
            painter.fill_rect(Rect::new(cx - 1.0, cy + 5.0, 7.0, 1.0), foreground);
        } else {
            outline(painter, cx - 5.0, cy - 5.0, 10.0, 10.0, foreground);
        }
    })
}

/// The settings gear of the activity bar, 20 physical pixels wide.
pub(crate) fn settings_gear(foreground: Color, background: Color, scale: f32) -> Element {
    centered(scale, move |painter, cx, cy| {
        let (x, y) = (cx - 10.0, cy - 10.0);
        for (dx, dy, width, height) in [
            (8.0, 0.0, 4.0, 5.0),
            (8.0, 15.0, 4.0, 5.0),
            (0.0, 8.0, 5.0, 4.0),
            (15.0, 8.0, 5.0, 4.0),
        ] {
            painter.fill_rect(Rect::new(x + dx, y + dy, width, height), foreground);
        }
        for (dx, dy, width) in [
            (6.0, 4.0, 8.0),
            (4.0, 6.0, 12.0),
            (4.0, 8.0, 12.0),
            (4.0, 10.0, 12.0),
            (6.0, 12.0, 8.0),
        ] {
            painter.fill_rect(Rect::new(x + dx, y + dy, width, 2.0), foreground);
        }
        painter.fill_rect(Rect::new(x + 7.0, y + 7.0, 6.0, 6.0), background);
    })
}

/// The profile silhouette of the activity bar, 20 physical pixels wide.
pub(crate) fn profile(foreground: Color, scale: f32) -> Element {
    centered(scale, move |painter, cx, cy| {
        let (x, y) = (cx - 10.0, cy - 10.0);
        for (dx, dy, width, height) in [
            (8.0, 2.0, 4.0, 2.0),
            (6.0, 4.0, 8.0, 2.0),
            (6.0, 6.0, 8.0, 4.0),
            (8.0, 10.0, 4.0, 2.0),
            (6.0, 12.0, 8.0, 2.0),
            (4.0, 14.0, 12.0, 2.0),
            (2.0, 16.0, 16.0, 2.0),
            (2.0, 18.0, 16.0, 2.0),
        ] {
            painter.fill_rect(Rect::new(x + dx, y + dy, width, height), foreground);
        }
    })
}
