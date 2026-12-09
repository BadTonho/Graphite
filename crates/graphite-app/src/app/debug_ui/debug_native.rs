//! The debug panel as the native chrome shows it: the call stack, variables, watches and
//! exception breakpoints marked for the keyboard and assistive technology, and the console
//! input as a real text field.

use super::debug_panel::{
    debug_columns, visible_range, DebugPanelGeometry, DebugRowAction, DebugRowStyle,
};
use super::editor_groups::GroupRect;
use super::*;
use crate::app::menus::menu_bar::ChromeRect;
use crate::app::navigation::explorer_view::RESIZE_GRIP;
use crate::app::paint::{Paint, PaintRegion, RegionRole};

/// The debug console input. Sizes are logical pixels from the corner of the panel's view.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DebugInputView {
    pub rect: ChromeRect,
    pub text: String,
    pub label: String,
    /// Typing goes to the input: the field has the keyboard.
    pub focused: bool,
}

impl App {
    /// Marks the rows of the debug panel that do something when clicked.
    pub(crate) fn debug_regions(
        &self,
        paint: &mut impl Paint,
        bounds: &GroupRect,
        line_height: f32,
        char_width: f32,
    ) {
        let geometry = DebugPanelGeometry::new(bounds, line_height);
        let columns = debug_columns(&self.debug);
        for (index, rows) in columns.iter().enumerate() {
            let (left, width) = geometry.columns[index];
            let range = visible_range(
                index,
                rows.len(),
                geometry.body_rows,
                self.debug_scroll[index],
            );
            for (line, row) in rows[range].iter().enumerate() {
                let Some(action) = &row.action else {
                    continue;
                };
                let y = geometry.body_top + line as f32 * line_height;
                let text = row.text.trim().to_owned();
                let (x, region_width, role, label) = match action {
                    DebugRowAction::SelectFrame(_) => (
                        left,
                        width,
                        RegionRole::Row {
                            selected: row.style == DebugRowStyle::Selected,
                        },
                        text,
                    ),
                    DebugRowAction::ToggleVariable(_) => {
                        (left, width, RegionRole::Row { selected: false }, text)
                    }
                    DebugRowAction::RemoveWatch(_) => {
                        let chars = row.hot_chars.unwrap_or(1) as f32;
                        let name = row
                            .text
                            .chars()
                            .skip(row.hot_chars.unwrap_or(0))
                            .collect::<String>();
                        (
                            left + PAD,
                            (chars * char_width).min(width),
                            RegionRole::Button,
                            self.tf("debug.remove_watch", &[("name", &name.trim())]),
                        )
                    }
                    DebugRowAction::ToggleException(_) => (left, width, RegionRole::Button, text),
                };
                paint.region(PaintRegion {
                    x,
                    y,
                    width: region_width,
                    height: line_height,
                    role,
                    label,
                });
            }
        }
    }

    /// The debug console input, while the debug panel is open.
    pub(crate) fn debug_input_view(&self) -> Option<DebugInputView> {
        if !self.phase6_panel_view_shown() || !self.debug_panel_visible {
            return None;
        }
        let (width, height, lh, cw) = self.viewport_geometry()?;
        let scale = self.sidebar_scale_factor.max(0.5);
        let bounds = self.panel_bounds(width, height, lh);
        let prompt = PAD + cw * 2.0;
        let y = bounds.y + bounds.height - lh * 1.7;
        Some(DebugInputView {
            rect: ChromeRect::from_physical(
                (
                    prompt,
                    y - bounds.y - RESIZE_GRIP,
                    (bounds.width - prompt - PAD).max(0.0),
                    lh,
                ),
                scale,
            ),
            text: self.debug_input.clone(),
            label: self.t("debug.console_input").to_owned(),
            focused: self.debug_input_focused,
        })
    }

    /// Puts `text` in the debug console input, as typing there does.
    pub(crate) fn debug_set_input(&mut self, text: &str) {
        self.debug_input = text.to_owned();
        self.debug_input_focused = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::debugger::WatchExpression;
    use crate::test_support::TempDir;

    #[test]
    fn the_debug_panel_marks_watches_and_offers_its_input() {
        let dir = TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 2.0;
        app.viewport_metrics = Some((2000.0, 1200.0, 40.0, 18.0));
        app.view_preferences.panel_visible = true;
        app.terminal_visible = true;
        assert!(app.debug_input_view().is_none());

        app.debug_panel_visible = true;
        app.debug.watches.push(WatchExpression {
            expression: "total".into(),
            result: None,
        });
        let view = app.phase6_panel_view().expect("the debug panel");
        let remove = view
            .list
            .regions
            .iter()
            .find(|region| region.label.contains("total"))
            .expect("the watch's remove button");
        assert_eq!(remove.role, RegionRole::Button);
        assert!(
            view.list
                .ops
                .iter()
                .any(|op| matches!(op, crate::app::paint::DrawOp::Clip(Some(_)))),
            "each column is clipped"
        );

        let input = app.debug_input_view().expect("the console input");
        assert!(!input.focused);
        assert!(input.rect.y > 0.0 && input.rect.width > 0.0);
        app.debug_set_input("total * 2");
        let input = app.debug_input_view().unwrap();
        assert_eq!(input.text, "total * 2");
        assert!(input.focused);
    }
}
