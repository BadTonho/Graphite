//! The title bar's layout in logical pixels, for a title bar drawn outside Graphite's renderer
//! that must place every part exactly where Graphite's own title bar does.

use super::*;
use crate::app::window::titlebar_layout_controls::LayoutControl;

/// A rectangle in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ChromeRect {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) width: f32,
    pub(crate) height: f32,
}

impl ChromeRect {
    /// A rectangle given in physical pixels as `(x, y, width, height)`.
    pub(crate) fn from_physical(rect: (f32, f32, f32, f32), scale: f32) -> Self {
        Self::from_tuple(rect, scale.max(0.5))
    }

    fn scaled(rect: MenuItemRectLike, scale: f32) -> Self {
        Self::from_tuple((rect.x, rect.y, rect.width, rect.height), scale)
    }

    fn from_tuple((x, y, width, height): RectTuple, scale: f32) -> Self {
        Self {
            x: x / scale,
            y: y / scale,
            width: width / scale,
            height: height / scale,
        }
    }
}

/// Where each part of the title bar goes, in logical pixels.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct TitlebarGeometry {
    pub(crate) height: f32,
    pub(crate) icon: ChromeRect,
    /// The visible top-level menus, left to right, with [`WorkbenchMenu::More`] last when some
    /// menus do not fit.
    pub(crate) menus: Vec<(WorkbenchMenu, ChromeRect)>,
    /// The menus that do not fit, which the More menu lists.
    pub(crate) overflowed: Vec<WorkbenchMenu>,
    pub(crate) back: ChromeRect,
    pub(crate) forward: ChromeRect,
    pub(crate) search_field: ChromeRect,
    pub(crate) layout_controls: Vec<(LayoutControl, ChromeRect)>,
    pub(crate) update_button: Option<ChromeRect>,
    pub(crate) mode_button: ChromeRect,
    pub(crate) return_button: Option<ChromeRect>,
    pub(crate) minimize: ChromeRect,
    pub(crate) maximize: ChromeRect,
    pub(crate) close: ChromeRect,
}

impl App {
    /// The title bar for the viewport's current width, or only its height before the viewport
    /// has been measured.
    pub(crate) fn chrome_titlebar_geometry(&self) -> TitlebarGeometry {
        let scale = self.sidebar_scale_factor.max(0.5);
        match (self.viewport_size(), self.viewport_char_width()) {
            (Some((width, _)), Some(char_width)) => self.titlebar_geometry(width, char_width),
            _ => TitlebarGeometry {
                height: self.full_titlebar_height() / scale,
                ..TitlebarGeometry::default()
            },
        }
    }

    /// The full-height title bar of a window `width_px` physical pixels wide, laid out as
    /// Graphite's title bar is, in logical pixels.
    pub(crate) fn titlebar_geometry(&self, width_px: f32, char_width_px: f32) -> TitlebarGeometry {
        let scale = self.sidebar_scale_factor.max(0.5);
        let layout =
            self.titlebar_layout_with_height(width_px, char_width_px, self.full_titlebar_height());
        let rect = |rect: MenuItemRectLike| ChromeRect::scaled(rect, scale);
        TitlebarGeometry {
            height: layout.height / scale,
            icon: rect(layout.icon),
            menus: layout
                .menus
                .iter()
                .map(|item| {
                    (
                        item.menu,
                        ChromeRect::from_tuple((item.x, 0.0, item.width, layout.height), scale),
                    )
                })
                .collect(),
            overflowed: layout.overflowed.clone(),
            back: rect(layout.command_center.back),
            forward: rect(layout.command_center.forward),
            search_field: rect(layout.command_center.field),
            layout_controls: layout
                .layout_controls
                .iter()
                .map(|(control, bounds)| (*control, ChromeRect::from_tuple(*bounds, scale)))
                .collect(),
            update_button: layout.update_button.map(rect),
            mode_button: rect(self.mode_button_rect(layout.mode_button)),
            return_button: layout
                .return_button
                .map(|button| rect(self.mode_button_rect(button))),
            minimize: rect(layout.controls.minimize),
            maximize: rect(layout.controls.maximize),
            close: rect(layout.controls.close),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    fn app() -> (TempDir, App) {
        let temp = TempDir::new();
        let app = App::new_with_options(temp.path().to_path_buf(), None, true);
        (temp, app)
    }

    #[test]
    fn geometry_matches_the_drawn_title_bar_at_full_height() {
        let (_temp, mut app) = app();
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 1.0;
        let geometry = app.titlebar_geometry(1600.0, 9.0);
        assert!((geometry.height - app.font_size * 2.1).abs() < 0.01);
        let names: Vec<WorkbenchMenu> = geometry.menus.iter().map(|(menu, _)| *menu).collect();
        assert_eq!(names, WorkbenchMenu::ALL.to_vec());
        assert!(geometry.overflowed.is_empty());
        assert!((geometry.menus[0].1.x - MENU_START_X).abs() < 0.01);
        for pair in geometry.menus.windows(2) {
            assert!((pair[1].1.x - (pair[0].1.x + pair[0].1.width)).abs() < 0.01);
        }
        assert!((geometry.close.x + geometry.close.width - 1600.0).abs() < 0.01);
        assert!(geometry.search_field.width > 0.0);
        assert_eq!(geometry.layout_controls.len(), 4);
    }

    #[test]
    fn narrow_windows_move_menus_into_more_and_logical_pixels_follow_the_scale() {
        let (_temp, mut app) = app();
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 2.0;
        let geometry = app.titlebar_geometry(1400.0, 18.0);
        assert!(!geometry.overflowed.is_empty());
        assert_eq!(
            geometry.menus.last().map(|(menu, _)| *menu),
            Some(WorkbenchMenu::More)
        );
        assert!((geometry.close.x + geometry.close.width - 700.0).abs() < 0.01);
        assert!((geometry.height - app.font_size * 2.1).abs() < 0.01);
    }
}
