//! The Extensions view as the native chrome shows it: Graphite's drawing of the view, with its
//! list bars, cards and toolbar marked for the keyboard and assistive technology, and the
//! search as a real text field.

use super::layout::PluginsTab;
use super::*;
use crate::app::menus::menu_bar::ChromeRect;
use crate::app::navigation::explorer_view::RESIZE_GRIP;
use crate::app::window::paint::{DrawList, Paint, PaintRegion, PaintedView, RegionRole};

/// The search field of the Extensions view. Sizes are logical pixels from the view's corner.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PluginSearchView {
    pub rect: ChromeRect,
    pub text: String,
    pub placeholder: String,
    /// Typing goes to the search: the field has the keyboard.
    pub editing: bool,
}

/// The Extensions view, while it is the primary side bar's view.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PluginsPanelView {
    pub painted: PaintedView,
    pub search: PluginSearchView,
}

impl App {
    /// Whether Extensions is what the primary side bar shows.
    pub(crate) fn plugins_shown(&self) -> bool {
        !self.zen_mode && self.view_preferences.primary_sidebar_visible && self.plugins.visible
    }

    /// Marks the list bars, the cards and the toolbar.
    fn plugin_regions(&self, paint: &mut impl Paint, height: f32, lh: f32) {
        let layout = self.plugin_layout(height, lh);
        for tab in PluginsTab::ALL {
            let index = tab.index();
            if !layout.bar_visible(index) {
                continue;
            }
            let (title, count) = self.plugin_bar_info(tab);
            paint.region(PaintRegion {
                x: layout.sidebar_x,
                y: layout.bar_y(index),
                width: layout.width,
                height: layout.bar_height,
                role: RegionRole::Heading {
                    expanded: index == self.plugins.tab.index() && !self.plugin_section_collapsed(),
                },
                label: format!("{title} ({count})"),
            });
        }
        if !self.plugin_details_open() && !self.plugin_section_collapsed() {
            let count = self.plugin_row_count();
            let rows = layout.visible_rows();
            let offset = self.plugins.scroll.min(count.saturating_sub(rows));
            for index in offset..(offset + rows).min(count) {
                let y = layout.list_y + (index - offset) as f32 * layout.card_height;
                if y + layout.card_height > layout.list_bottom + 0.5 {
                    break;
                }
                let Some(label) = self.plugin_card_label(index) else {
                    continue;
                };
                paint.region(PaintRegion {
                    x: layout.sidebar_x,
                    y,
                    width: layout.width,
                    height: layout.card_height,
                    role: RegionRole::Row {
                        selected: index == self.plugins.index,
                    },
                    label,
                });
            }
        }
        self.plugin_toolbar_regions(paint, &layout, lh, height);
    }

    /// What the search field shows: the query while it is typed or searched for.
    fn plugin_search_text(&self) -> String {
        if self.plugins.editing
            || self.plugins.tab != PluginsTab::Installed
            || self.plugins.path_input
        {
            self.plugins.query.clone()
        } else {
            String::new()
        }
    }

    /// The Extensions view for the native chrome, while it is the side bar's view.
    pub(crate) fn plugins_panel_view(&self) -> Option<PluginsPanelView> {
        if !self.plugins_shown() {
            return None;
        }
        let (width, height, lh, cw) = self.viewport_geometry()?;
        let scale = self.sidebar_scale_factor.max(0.5);
        let top = self.activity_bar_vertical_offset();
        let sidebar_width = self.sidebar_layout_width_px();
        let right = self.activity_bar_preferences.primary_sidebar_right;
        // The view draws from the activity bar's edge; the native view leaves the border the
        // side bar is resized by to the workbench.
        let origin_x = ACTIVITY_BAR_WIDTH + if right { RESIZE_GRIP } else { 0.0 };
        let view_width = (sidebar_width - ACTIVITY_BAR_WIDTH - RESIZE_GRIP).max(0.0);
        if view_width <= 0.0 {
            return None;
        }
        let mut list = DrawList::new((origin_x, 0.0), (width, height), lh, cw);
        self.draw_plugins_sidebar(&mut list, height, lh, cw);
        self.plugin_regions(&mut list, height, lh);

        let layout = self.plugin_layout(height, lh);
        let icon = (lh * 0.8).round();
        let field_x = layout.sidebar_x + PAD + PAD * 0.75 + icon + PAD * 0.5;
        let field_right = layout.sidebar_x + layout.width - PAD - 1.0;
        let placeholder = if self.plugins.path_input {
            self.t("plugins.sidebar.search_path")
        } else if self.plugins.tab == PluginsTab::Graphite {
            self.t("plugins.sidebar.search_graphite")
        } else {
            self.t("plugins.sidebar.search_open_vsx")
        };
        let search = PluginSearchView {
            rect: ChromeRect::from_physical(
                (
                    field_x - origin_x,
                    layout.search_y + 1.0,
                    (field_right - field_x).max(0.0),
                    (layout.search_height - 2.0).max(0.0),
                ),
                scale,
            ),
            text: self.plugin_search_text(),
            placeholder: placeholder.to_owned(),
            editing: self.plugins.editing,
        };
        Some(PluginsPanelView {
            painted: PaintedView {
                rect: ChromeRect::from_physical(
                    (
                        self.sidebar_translation(width) + origin_x,
                        top,
                        view_width,
                        (height - top - lh).max(0.0),
                    ),
                    scale,
                ),
                scale,
                list,
            },
            search,
        })
    }

    /// Gives the Extensions search the keyboard, as a click on it does, keeping what it holds.
    pub(crate) fn plugins_focus_search(&mut self) {
        self.focus_plugins();
        if !self.plugins.editing {
            self.leave_plugin_details();
            self.plugins.query = self.plugin_search_text();
            self.plugins.editing = true;
        }
    }

    /// Puts `text` in the Extensions search, as typing there does.
    pub(crate) fn plugins_set_query(&mut self, text: &str) {
        self.plugins_focus_search();
        self.plugins.query = text.to_owned();
    }

    /// Whether typing goes to the Extensions search.
    pub(crate) fn plugins_searching(&self) -> bool {
        self.plugins.editing
    }

    /// What the Extensions search holds.
    #[cfg(test)]
    pub(crate) fn plugins_query(&self) -> &str {
        &self.plugins.query
    }

    /// Leaves the Extensions search, as a click elsewhere in the view does.
    pub(crate) fn plugins_leave_search(&mut self) {
        self.plugins.editing = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    fn app() -> (App, TempDir) {
        let dir = TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 2.0;
        app.viewport_metrics = Some((2000.0, 1200.0, 40.0, 18.0));
        app.view_preferences.primary_sidebar_visible = true;
        app.plugins.visible = true;
        (app, dir)
    }

    #[test]
    fn the_view_records_the_drawing_and_marks_bars_and_toolbar() {
        let (app, _dir) = app();
        let view = app.plugins_panel_view().expect("Extensions is shown");
        assert!(view
            .painted
            .list
            .texts()
            .contains(&app.t("plugins.sidebar.title")));
        let labels: Vec<_> = view
            .painted
            .list
            .regions
            .iter()
            .map(|region| region.label.as_str())
            .collect();
        assert!(labels.contains(&app.t("plugins.toolbar.install")));
        assert!(labels.contains(&app.t("plugins.toolbar.more")));
        let installed = app.t("plugins.sidebar.installed");
        assert!(labels.iter().any(|label| label.starts_with(installed)));
        assert!(view
            .painted
            .list
            .regions
            .iter()
            .all(|region| region.x >= 0.0));
        assert!(!view.search.editing);
        assert!(view.search.rect.width > 0.0);
    }

    #[test]
    fn typing_in_the_search_keeps_the_query_and_leaving_ends_the_edit() {
        let (mut app, _dir) = app();
        app.plugins_set_query("rust");
        assert!(app.plugins.editing && app.plugins.focused);
        assert_eq!(app.plugins.query, "rust");
        let search = app.plugins_panel_view().unwrap().search;
        assert_eq!(search.text, "rust");
        assert!(search.editing);

        app.plugins_leave_search();
        app.plugins_focus_search();
        assert_eq!(app.plugins.query, "", "the Installed list shows no query");

        app.plugins.visible = false;
        assert!(app.plugins_panel_view().is_none());
    }
}
