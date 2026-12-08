//! The outline as the native chrome shows it in the secondary side bar.

use super::*;
use crate::app::menus::menu_bar::ChromeRect;

/// One declaration of the outline, as the side bar shows it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OutlineRowView {
    /// The row's text: its indentation, chevron, line number and declaration.
    pub label: String,
    /// The declaration's own name, for assistive technology.
    pub name: String,
    pub depth: usize,
    pub expandable: bool,
    pub collapsed: bool,
    /// The cursor is inside this declaration.
    pub current: bool,
}

/// The outline while it is the view of the secondary side bar. Sizes are logical pixels.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OutlineView {
    /// Where the outline is, relative to the workbench area.
    pub rect: ChromeRect,
    pub title: String,
    /// The text typed to filter the outline, while filtering on type is on.
    pub filter: Option<String>,
    /// The rows that fit, from the first.
    pub rows: Vec<OutlineRowView>,
    pub row_height: f32,
    pub pad: f32,
    /// The width of one character: rows indent two of them per level.
    pub char_width: f32,
}

impl OutlineView {
    /// Where the first row starts, below the title and the filter.
    pub(crate) fn first_row(&self) -> f32 {
        self.row_height * if self.filter.is_some() { 2.5 } else { 1.5 }
    }

    /// The row under `y` and whether `x` is on its chevron, from the outline's top-left corner.
    pub(crate) fn row_at(&self, x: f32, y: f32) -> Option<(usize, bool)> {
        let y = y - self.first_row();
        if y < 0.0 || self.row_height <= 0.0 {
            return None;
        }
        let index = (y / self.row_height) as usize;
        let row = self.rows.get(index)?;
        let chevron_end = self.pad + (row.depth as f32 + 1.0) * 2.0 * self.char_width;
        Some((index, x < chevron_end))
    }
}

impl App {
    /// Whether the outline is what the secondary side bar shows.
    pub(crate) fn outline_shown(&self) -> bool {
        self.outline_visible
            && self.view_preferences.secondary_sidebar_visible
            && !self.zen_mode
            && !(self.chat.visible && self.chat.surface == crate::app::chat::ChatSurface::SideBar)
            && self.secondary_plugin.is_none()
    }

    /// The outline for the native chrome, while it is the secondary side bar's view.
    pub(crate) fn outline_view(&self) -> Option<OutlineView> {
        if !self.outline_shown() {
            return None;
        }
        let (width, height, lh, cw) = self.viewport_geometry()?;
        let scale = self.sidebar_scale_factor.max(0.5);
        let outline_width = self.secondary_sidebar_width();
        let top = self.secondary_sidebar_top(lh);
        let rect_height = (height - top - lh).max(0.0);
        if outline_width <= 0.0 {
            return None;
        }
        let first_row = if self.outline.filter_on_type {
            2.5
        } else {
            1.5
        };
        let rows = self
            .outline_rows()
            .into_iter()
            .enumerate()
            .take_while(|(index, _)| {
                let y = top + lh * (*index as f32 + first_row);
                y + lh <= height - lh
            })
            .map(|(_, row)| {
                let chevron = if !row.expandable {
                    "  "
                } else if row.collapsed {
                    "\u{25b8} "
                } else {
                    "\u{25be} "
                };
                OutlineRowView {
                    label: format!(
                        "{}{}{}  {}",
                        "  ".repeat(row.depth),
                        chevron,
                        row.line + 1,
                        row.text
                    ),
                    name: row.name,
                    depth: row.depth,
                    expandable: row.expandable,
                    collapsed: row.collapsed,
                    current: row.current,
                }
            })
            .collect();
        // The border the editor is on is left to the handle that resizes the side bar.
        let grip = crate::app::navigation::explorer_view::RESIZE_GRIP;
        let left = self.secondary_sidebar_x(width)
            + if self.activity_bar_preferences.primary_sidebar_right {
                0.0
            } else {
                grip
            };
        Some(OutlineView {
            rect: ChromeRect::from_physical(
                (left, top, (outline_width - grip).max(0.0), rect_height),
                scale,
            ),
            title: self.t("scm.outline.title").to_owned(),
            filter: self
                .outline
                .filter_on_type
                .then(|| self.outline.filter.clone()),
            rows,
            row_height: lh / scale,
            pad: crate::PAD / scale,
            char_width: cw / scale,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    const SOURCE: &str = "struct B;\n\nfn zebra() {\n    fn inner() {}\n}\n\nfn apple() {}\n";

    fn app() -> (App, TempDir) {
        let dir = TempDir::new();
        let file = dir.path().join("main.rs");
        std::fs::write(&file, SOURCE).unwrap();
        let mut app = App::new_with_options(dir.path().into(), None, true);
        app.open_file(file);
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 2.0;
        app.viewport_metrics = Some((2000.0, 1200.0, 40.0, 18.0));
        app.outline_visible = true;
        app.view_preferences.secondary_sidebar_visible = true;
        (app, dir)
    }

    #[test]
    fn the_view_lists_the_declarations_in_logical_pixels() {
        let (mut app, _dir) = app();
        let view = app.outline_view().expect("the outline is shown");
        assert_eq!(view.row_height, 20.0);
        assert_eq!(view.char_width, 9.0);
        let labels: Vec<_> = view.rows.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(labels, ["B", "zebra", "inner", "apple"]);
        assert!(view.rows[1].label.contains("3  fn zebra"));
        assert!(view.rows[1].expandable && view.filter.is_none());

        app.outline_visible = false;
        assert!(app.outline_view().is_none());
    }

    #[test]
    fn a_point_finds_its_row_and_whether_it_is_on_the_chevron() {
        let (app, _dir) = app();
        let view = app.outline_view().unwrap();
        let y = view.first_row() + view.row_height * 1.5;
        assert_eq!(view.row_at(view.pad + 2.0, y), Some((1, true)));
        assert_eq!(view.row_at(view.rect.width - 4.0, y), Some((1, false)));
        assert_eq!(view.row_at(10.0, 4.0), None, "the title");
    }
}
