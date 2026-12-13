//! Layout buttons in the title bar, left of the window controls: customize the layout, and show
//! or hide the primary side bar, the panel, and the secondary side bar.

use super::*;

/// Width of one layout button, before scaling.
const BUTTON_WIDTH: f32 = 30.0;
/// Pixel rectangle: x, y, width, height.
pub(crate) type Rect = (f32, f32, f32, f32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LayoutControl {
    Customize,
    PrimarySidebar,
    Panel,
    SecondarySidebar,
}

/// Left to right, the order the buttons appear in.
pub(crate) const LAYOUT_CONTROLS: [LayoutControl; 4] = [
    LayoutControl::Customize,
    LayoutControl::PrimarySidebar,
    LayoutControl::Panel,
    LayoutControl::SecondarySidebar,
];

impl LayoutControl {
    /// Command that the button runs; `Customize` opens the layout menu instead.
    pub(crate) fn command(self) -> &'static str {
        match self {
            LayoutControl::Customize => "graphite.layout.customize",
            LayoutControl::PrimarySidebar => "graphite.layout.togglePrimarySidebar",
            LayoutControl::Panel => "graphite.layout.togglePanel",
            LayoutControl::SecondarySidebar => "graphite.layout.toggleSecondarySidebar",
        }
    }

    /// Translation key of the tooltip, which also names the shortcut.
    pub(crate) fn tooltip_key(self) -> &'static str {
        match self {
            LayoutControl::Customize => "titlebar.layout.customize",
            LayoutControl::PrimarySidebar => "titlebar.layout.primary_sidebar",
            LayoutControl::Panel => "titlebar.layout.panel",
            LayoutControl::SecondarySidebar => "titlebar.layout.secondary_sidebar",
        }
    }
}

/// Rectangles of the four buttons, laid out immediately left of the window controls.
pub(crate) fn layout_control_rects(
    controls_left: f32,
    title_height: f32,
    scale: f32,
) -> [(LayoutControl, Rect); 4] {
    let width = BUTTON_WIDTH * scale;
    let first_x = controls_left - width * LAYOUT_CONTROLS.len() as f32 - 2.0 * scale;
    LAYOUT_CONTROLS.map(|control| {
        let index = LAYOUT_CONTROLS
            .iter()
            .position(|item| *item == control)
            .unwrap() as f32;
        (control, (first_x + index * width, 0.0, width, title_height))
    })
}

impl App {
    /// Runs a button's action from the title bar. Customize opens the layout menu under its
    /// button.
    pub(crate) fn run_layout_control(&mut self, control: LayoutControl) {
        if control == LayoutControl::Customize {
            self.customize_menu_requested.set(true);
        } else {
            self.run_ui_command(control.command());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_sit_left_of_the_window_controls_in_order() {
        let rects = layout_control_rects(900.0, 30.0, 1.0);
        let controls: Vec<LayoutControl> = rects.iter().map(|(control, _)| *control).collect();
        assert_eq!(controls, LAYOUT_CONTROLS.to_vec());
        let last = rects[3].1;
        assert!(last.0 + last.2 <= 900.0);
        for pair in rects.windows(2) {
            assert!((pair[1].1 .0 - (pair[0].1 .0 + pair[0].1 .2)).abs() < 0.01);
        }
    }

    #[test]
    fn every_button_names_its_command_and_tooltip() {
        assert_eq!(
            LayoutControl::Panel.command(),
            "graphite.layout.togglePanel"
        );
        assert_eq!(
            LayoutControl::Customize.tooltip_key(),
            "titlebar.layout.customize"
        );
    }
}

#[cfg(test)]
mod command_tests {
    use super::*;

    #[test]
    fn each_toggle_command_flips_its_panel_and_keeps_the_others() {
        let dir = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        let panel = app.view_preferences.panel_visible;
        let primary = app.view_preferences.primary_sidebar_visible;
        let secondary = app.view_preferences.secondary_sidebar_visible;

        app.run_ui_command("graphite.layout.togglePanel");
        assert_eq!(app.view_preferences.panel_visible, !panel);
        assert_eq!(app.view_preferences.primary_sidebar_visible, primary);

        app.run_ui_command("graphite.layout.togglePrimarySidebar");
        assert_eq!(app.view_preferences.primary_sidebar_visible, !primary);

        app.run_ui_command("graphite.layout.toggleSecondarySidebar");
        assert_eq!(app.view_preferences.secondary_sidebar_visible, !secondary);
        assert_eq!(app.view_preferences.panel_visible, !panel);
    }
}
