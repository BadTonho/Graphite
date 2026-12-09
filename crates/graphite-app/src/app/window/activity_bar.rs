//! Activity bar on the far left of the workbench.
//!
//! The bar owns a fixed-width column; the Explorer, Source Control and Plugins
//! panels start after it. Geometry is intentionally independent of the font
//! metrics so hit testing and drawing share the same slots.

use super::*;
use crate::config::{ActivityBarPosition, ActivityBarSize};

pub(crate) const ACTIVITY_BAR_ITEM_HEIGHT: f32 = 48.0;
const ACTIVITY_BAR_TOP: f32 = 8.0;
pub(super) const ACTIVITY_BAR_ICON_SIZE: f32 = 24.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PluginActivityEntry {
    pub key: String,
    pub plugin_id: String,
    pub container_id: String,
    pub title: String,
    pub icon: Option<String>,
    pub plugin_root: Option<PathBuf>,
    pub views: Vec<graphite_plugins::manifest::ActivityBarView>,
}

impl PluginActivityEntry {
    /// Whether every view of the container is a webview, so the page can fill the side bar
    /// without the native container header.
    pub(crate) fn only_webviews(&self) -> bool {
        !self.views.is_empty() && self.views.iter().all(|view| view.kind == "webview")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum VisibleActivityItem {
    Builtin(Activity),
    Plugin(PluginActivityEntry),
}

impl VisibleActivityItem {
    pub(super) fn key(&self) -> &str {
        match self {
            Self::Builtin(activity) => activity.preference_id(),
            Self::Plugin(entry) => &entry.key,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct MenuRect {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) width: f32,
    pub(super) height: f32,
}

impl MenuRect {
    fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ActivityBarLayout {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) width: f32,
    pub(super) height: f32,
    pub(super) item_size: f32,
    pub(super) compact: bool,
    pub(super) position: ActivityBarPosition,
}

impl ActivityBarLayout {
    pub(super) fn new(
        preferences: &config::ActivityBarPreferences,
        width: f32,
        height: f32,
        menu_bar_height: f32,
    ) -> Option<Self> {
        if preferences.position == ActivityBarPosition::Hidden {
            return None;
        }
        let compact = preferences.size == ActivityBarSize::Compact;
        let item_size = if compact {
            40.0
        } else {
            ACTIVITY_BAR_ITEM_HEIGHT
        };
        let horizontal = matches!(
            preferences.position,
            ActivityBarPosition::Top | ActivityBarPosition::Bottom
        );
        Some(Self {
            x: 0.0,
            y: if preferences.position == ActivityBarPosition::Bottom {
                height - item_size - 20.0
            } else {
                menu_bar_height
            },
            width: if horizontal {
                width
            } else if compact {
                36.0
            } else {
                ACTIVITY_BAR_WIDTH
            },
            height: if horizontal {
                item_size
            } else {
                height - menu_bar_height
            },
            item_size,
            compact,
            position: preferences.position,
        })
    }

    pub(super) fn item_rect(self, index: usize) -> MenuRect {
        match self.position {
            ActivityBarPosition::Top | ActivityBarPosition::Bottom => MenuRect {
                x: 4.0 + index as f32 * self.item_size,
                y: self.y,
                width: self.item_size,
                height: self.item_size,
            },
            _ => MenuRect {
                x: 0.0,
                y: self.y + ACTIVITY_BAR_TOP + index as f32 * self.item_size,
                width: self.width,
                height: self.item_size,
            },
        }
    }

    fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Activity {
    Explorer,
    Search,
    SourceControl,
    Plugins,
}

impl Activity {
    pub(crate) const ALL: [Activity; 4] = [
        Activity::Explorer,
        Activity::Search,
        Activity::SourceControl,
        Activity::Plugins,
    ];

    pub(crate) fn glyph(self) -> char {
        match self {
            Activity::Explorer => '\u{eaf0}',      // cod-files
            Activity::Search => '\u{ea6d}',        // cod-search
            Activity::SourceControl => '\u{ea68}', // cod-source_control
            Activity::Plugins => '\u{eae6}',       // cod-extensions
        }
    }

    pub(crate) fn label_key(self) -> &'static str {
        match self {
            Activity::Explorer => "activity.explorer",
            Activity::Search => "activity.search",
            Activity::SourceControl => "activity.source_control",
            Activity::Plugins => "activity.plugins",
        }
    }

    pub(crate) fn preference_id(self) -> &'static str {
        match self {
            Activity::Explorer => "explorer",
            Activity::Search => "search",
            Activity::SourceControl => "source_control",
            Activity::Plugins => "plugins",
        }
    }
}

#[cfg(test)]
/// Top edge of the item at `index`, in physical pixels.
pub(crate) fn activity_top(index: usize) -> f32 {
    ACTIVITY_BAR_TOP + index as f32 * ACTIVITY_BAR_ITEM_HEIGHT
}

#[cfg(test)]
/// Returns the item under `y`, or `None` outside every slot.
pub(crate) fn activity_at(y: f32) -> Option<Activity> {
    if y < ACTIVITY_BAR_TOP {
        return None;
    }
    let index = ((y - ACTIVITY_BAR_TOP) / ACTIVITY_BAR_ITEM_HEIGHT) as usize;
    Activity::ALL.get(index).copied()
}

impl App {
    pub(crate) fn raw_primary_plugin_entries(&self) -> Vec<PluginActivityEntry> {
        let store_root = self
            .plugins
            .store
            .as_ref()
            .map(|store| store.root.as_path());
        self.plugins
            .installed_plugins()
            .iter()
            .filter(|record| {
                record.enabled
                    && record.trusted_version.as_deref() == Some(record.metadata.version())
            })
            .flat_map(|record| {
                let plugin_id = record.metadata.id().to_owned();
                let (containers, plugin_root) = match &record.metadata {
                    graphite_plugins::manifest::Metadata::Native(manifest) => (
                        &manifest.activity_bar,
                        store_root.map(|root| root.join(&record.directory)),
                    ),
                    graphite_plugins::manifest::Metadata::Vsix(vsix) => (
                        &vsix.activity_bar,
                        store_root.map(|root| root.join(&record.directory).join("extension")),
                    ),
                };
                containers
                    .iter()
                    .map(move |container| PluginActivityEntry {
                        key: format!("plugin:{plugin_id}:{}", container.id),
                        plugin_id: plugin_id.clone(),
                        container_id: container.id.clone(),
                        title: container.title.clone(),
                        icon: container.icon.clone(),
                        plugin_root: plugin_root.clone(),
                        views: container.views.clone(),
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    pub(crate) fn plugin_activity_entries(&self) -> Vec<PluginActivityEntry> {
        let mut entries: Vec<PluginActivityEntry> = self
            .raw_primary_plugin_entries()
            .into_iter()
            .filter(|entry| {
                !self
                    .activity_bar_preferences
                    .moved_to_secondary
                    .iter()
                    .any(|k| k == &entry.key)
            })
            .collect();
        for entry in self.raw_secondary_plugin_entries() {
            if self
                .activity_bar_preferences
                .moved_to_primary
                .iter()
                .any(|k| k == &entry.key)
                && !entries.iter().any(|existing| existing.key == entry.key)
            {
                entries.push(entry);
            }
        }
        entries
    }

    fn visible_activity_items(&self) -> Vec<VisibleActivityItem> {
        let mut items = Activity::ALL
            .into_iter()
            .filter(|activity| {
                !self
                    .activity_bar_preferences
                    .hidden_items
                    .contains(activity.preference_id())
            })
            .map(VisibleActivityItem::Builtin)
            .collect::<Vec<_>>();
        items.extend(
            self.plugin_activity_entries()
                .into_iter()
                .filter(|entry| {
                    !self
                        .activity_bar_preferences
                        .hidden_items
                        .contains(&entry.key)
                })
                .map(VisibleActivityItem::Plugin),
        );
        crate::app::bar_drag::sort_by_order(
            items,
            &self.activity_bar_preferences.item_order,
            VisibleActivityItem::key,
        )
    }

    pub(crate) fn primary_activity_keys(&self) -> Vec<String> {
        self.visible_activity_items()
            .into_iter()
            .map(|item| item.key().to_owned())
            .collect()
    }

    pub(crate) fn save_activity_bar_preferences(&mut self) {
        if self.profiles.is_some() {
            if let Err(error) = config::save_activity_bar_preferences(
                &self.profile_root,
                &self.activity_bar_preferences,
            ) {
                self.status = format!("{}: {error}", self.t("activity.preferences.save_error"));
            }
        }
    }

    pub(crate) fn set_activity_bar_position(&mut self, position: ActivityBarPosition) {
        self.activity_bar_preferences.position = position;
        self.save_activity_bar_preferences();
    }

    pub(crate) fn set_activity_bar_size(&mut self, size: ActivityBarSize) {
        self.activity_bar_preferences.size = size;
        self.save_activity_bar_preferences();
    }

    pub(crate) fn toggle_primary_sidebar_side(&mut self) {
        self.activity_bar_preferences.primary_sidebar_right =
            !self.activity_bar_preferences.primary_sidebar_right;
        self.save_activity_bar_preferences();
    }

    pub(crate) fn toggle_activity_visibility(&mut self, activity: Activity) {
        let id = activity.preference_id();
        if self.activity_bar_preferences.hidden_items.remove(id) {
            // Revealed.
        } else {
            let visible = Activity::ALL
                .iter()
                .filter(|item| {
                    !self
                        .activity_bar_preferences
                        .hidden_items
                        .contains(item.preference_id())
                })
                .count();
            if visible <= 1 {
                self.status = self.t("activity.visibility.last_item").to_owned();
                return;
            }
            self.activity_bar_preferences
                .hidden_items
                .insert(id.to_owned());
            if self.active_activity() == activity {
                self.activate_fallback_activity(activity);
            }
        }
        self.save_activity_bar_preferences();
    }

    pub(crate) fn toggle_extension_activity_visibility(&mut self, entry: &PluginActivityEntry) {
        if self
            .activity_bar_preferences
            .hidden_items
            .remove(&entry.key)
        {
            // Revealed.
        } else {
            self.activity_bar_preferences
                .hidden_items
                .insert(entry.key.clone());
            if self.active_plugin_activity.as_deref() == Some(&entry.key) {
                self.active_plugin_activity = None;
                self.activate_fallback_activity(Activity::Plugins);
            }
        }
        self.save_activity_bar_preferences();
    }

    pub(crate) fn activate_plugin_activity(&mut self, entry: PluginActivityEntry) {
        if !self
            .plugin_activity_entries()
            .iter()
            .any(|current| current.key == entry.key)
        {
            return;
        }
        self.close_plugins();
        self.close_project_search();
        self.scm.visible = false;
        self.active_plugin_activity = Some(entry.key.clone());
        let is_native = self.plugins.installed_plugins().iter().any(|record| {
            record.metadata.id() == entry.plugin_id
                && matches!(
                    record.metadata,
                    graphite_plugins::manifest::Metadata::Native(_)
                )
        });
        if is_native {
            for view in &entry.views {
                self.activate_plugins_for_event(&format!("onView:{}", view.id));
            }
            if !self.plugins.hosts.contains_key(&entry.plugin_id) {
                self.start_plugin(entry.plugin_id);
            } else {
                for view in &entry.views {
                    if view.kind == "tree" {
                        self.request_native_tree_children(&view.id, None);
                    }
                }
            }
        } else {
            for view in &entry.views {
                self.activate_plugins_for_event(&format!("onView:{}", view.id));
            }
            if self.plugins.vsix.is_none() && self.vsix_workspace_trusted() {
                let runtime_path = graphite_extension_host::code_oss::Session::bundled_runtime();
                if runtime_path.is_some() {
                    let _ = self.start_vsix_host(runtime_path);
                }
            }
            for view in &entry.views {
                if self.is_vsix_tree_view(&view.id) {
                    self.notify_vsix_tree_visible(&view.id, true);
                    self.request_vsix_tree_children(&view.id, None);
                }
            }
            self.status = format!("{} · {}", entry.title, entry.plugin_id);
        }
    }

    pub(crate) fn draw_plugin_activity_sidebar(
        &self,
        renderer: &mut Renderer,
        height: f32,
        line_height: f32,
        cell_width: f32,
    ) {
        let Some(key) = self.active_plugin_activity.as_deref() else {
            return;
        };
        let Some(entry) = self
            .plugin_activity_entries()
            .into_iter()
            .find(|entry| entry.key == key)
        else {
            return;
        };
        let width = self.sidebar_layout_width_px() - ACTIVITY_BAR_WIDTH;
        self.draw_plugin_container(
            renderer,
            &entry,
            height,
            height,
            width,
            line_height,
            cell_width,
            false,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_plugin_container(
        &self,
        renderer: &mut Renderer,
        entry: &PluginActivityEntry,
        height: f32,
        slot_window_height: f32,
        width: f32,
        line_height: f32,
        cell_width: f32,
        compact: bool,
    ) {
        renderer.draw_rect(
            ACTIVITY_BAR_WIDTH,
            0.0,
            width,
            height,
            rgb(Theme::color(Theme::SIDEBAR, 0xf3f3f3)),
        );
        if !compact {
            renderer.draw_text(
                self.t("activity.plugin_view"),
                ACTIVITY_BAR_WIDTH + PAD,
                line_height * 0.25,
                rgb(Theme::color(Theme::DIM, 0x616161)),
            );
            renderer.draw_text(
                &entry.title,
                ACTIVITY_BAR_WIDTH + PAD,
                line_height * 1.6,
                rgb(Theme::color(Theme::TEXT, 0x1e1e1e)),
            );
            renderer.draw_text(
                &entry.plugin_id,
                ACTIVITY_BAR_WIDTH + PAD,
                line_height * 2.8,
                rgb(Theme::color(Theme::DIM, 0x858585)),
            );
        }
        let chars_per_row = ((width - PAD * 2.0) / cell_width.max(1.0)).max(1.0) as usize;
        let mut row = 0usize;
        for view in entry.views.iter().filter(|view| view.kind != "webview") {
            let y = line_height * (4.0 + row as f32);
            if y + line_height >= height {
                break;
            }
            let chars = ((width - PAD * 2.0) / cell_width.max(1.0)).max(1.0) as usize;
            let tree_rows = if view.kind == "tree" {
                self.plugin_tree_items(&view.id)
            } else {
                Vec::new()
            };
            let header = if tree_rows.is_empty() {
                format!("{}  ({})", view.title, view.kind)
            } else {
                view.title.clone()
            };
            renderer.draw_text(
                &header.chars().take(chars).collect::<String>(),
                ACTIVITY_BAR_WIDTH + PAD,
                y,
                rgb(Theme::color(Theme::TEXT, 0x1e1e1e)),
            );
            row += 1;
            let expanded = self
                .plugins
                .native_tree_views
                .get(&view.id)
                .map(|t| &t.expanded);
            for item in tree_rows {
                let item_y = line_height * (4.0 + row as f32);
                if item_y + line_height >= height {
                    break;
                }
                let glyph = match item.item.collapsible_state {
                    graphite_core_api::TreeCollapsibleState::None => "•",
                    _ if expanded.is_some_and(|set| set.contains(&item.item.id)) => "▾",
                    _ => "▸",
                };
                let indent = "  ".repeat(item.depth);
                let desc = item
                    .item
                    .description
                    .as_deref()
                    .map(|d| format!("  {d}"))
                    .unwrap_or_default();
                let line = format!("{indent}{glyph} {}{desc}", item.item.label);
                renderer.draw_text(
                    &line.chars().take(chars).collect::<String>(),
                    ACTIVITY_BAR_WIDTH + PAD,
                    item_y,
                    rgb(Theme::color(Theme::TEXT, 0x1e1e1e)),
                );
                row += 1;
            }
        }
        if let Some(lh) = self.viewport_line_height().filter(|_| !compact) {
            for slot in self.webview_slots_for(entry, slot_window_height, lh, false) {
                let fallback = entry
                    .views
                    .iter()
                    .find(|view| view.id == slot.view_id)
                    .map(|view| view.title.as_str())
                    .unwrap_or_default();
                let header = self.webview_view_header(&slot.view_id, fallback);
                renderer.draw_text(
                    &header.chars().take(chars_per_row).collect::<String>(),
                    ACTIVITY_BAR_WIDTH + PAD,
                    slot.header_y,
                    rgb(Theme::color(Theme::TEXT, 0x1e1e1e)),
                );
            }
        }
        if entry.views.is_empty() {
            renderer.draw_text(
                self.t("activity.plugin_view.empty"),
                ACTIVITY_BAR_WIDTH + PAD,
                line_height * 4.0,
                rgb(Theme::color(Theme::DIM, 0x858585)),
            );
        }
    }

    /// Shows the next (or previous) side bar view, skipping the ones hidden from the activity
    /// bar, and makes the side bar visible.
    pub(crate) fn cycle_side_bar_view(&mut self, reverse: bool) {
        let visible: Vec<Activity> = Activity::ALL
            .into_iter()
            .filter(|item| {
                !self
                    .activity_bar_preferences
                    .hidden_items
                    .contains(item.preference_id())
            })
            .collect();
        if visible.is_empty() {
            return;
        }
        let current = self.active_activity();
        let next = match visible.iter().position(|item| *item == current) {
            Some(index) if reverse => visible[(index + visible.len() - 1) % visible.len()],
            Some(index) => visible[(index + 1) % visible.len()],
            None => visible[0],
        };
        if !self.view_preferences.primary_sidebar_visible {
            self.view_preferences.primary_sidebar_visible = true;
            self.save_view_preferences_for_command();
        }
        self.activate_activity(next);
    }

    fn activate_fallback_activity(&mut self, hidden: Activity) {
        if let Some(next) = Activity::ALL.into_iter().find(|item| {
            *item != hidden
                && !self
                    .activity_bar_preferences
                    .hidden_items
                    .contains(item.preference_id())
        }) {
            self.activate_activity(next);
        }
    }

    /// The view represented by the activity bar's current selection.
    pub(crate) fn active_activity(&self) -> Activity {
        if self.plugins.visible {
            Activity::Plugins
        } else if self.search_query.is_some() {
            Activity::Search
        } else if self.scm.visible {
            Activity::SourceControl
        } else {
            Activity::Explorer
        }
    }

    pub(crate) fn activate_activity(&mut self, activity: Activity) {
        self.active_plugin_activity = None;
        match activity {
            Activity::Explorer => {
                self.close_plugins();
                self.scm.visible = false;
                self.close_project_search();
            }
            Activity::Search => {
                self.close_plugins();
                if self.search_query.is_some() {
                    self.close_project_search();
                } else {
                    self.scm.visible = false;
                    self.open_project_search();
                }
            }
            Activity::SourceControl => {
                self.close_plugins();
                if self.scm.visible {
                    self.scm.visible = false;
                } else {
                    self.close_project_search();
                    self.scm.visible = true;
                    self.scm.focused = true;
                    self.refresh_scm_async();
                }
            }
            Activity::Plugins => {
                if !self.plugins.visible {
                    self.open_plugins();
                } else if self.plugins.focused {
                    self.close_plugins();
                } else {
                    self.focus_plugins();
                }
            }
        }
    }

    #[cfg(test)]
    /// Handles a click inside the bar. Returns `false` when `y` misses an item.
    pub(crate) fn activity_bar_click(&mut self, y: f32) -> bool {
        let Some(activity) = activity_at(y).filter(|activity| {
            !self
                .activity_bar_preferences
                .hidden_items
                .contains(activity.preference_id())
        }) else {
            return false;
        };
        self.activate_activity(activity);
        true
    }

    pub(crate) fn activity_bar_click_at(&mut self, x: f32, y: f32) -> bool {
        let Some((width, height)) = self.viewport_size() else {
            return false;
        };
        let entries = self.visible_activity_items();
        let Some(layout) = ActivityBarLayout::new(
            &self.activity_bar_preferences,
            width,
            height,
            self.top_menu_height(),
        ) else {
            return false;
        };
        let gear = settings_gear_rect(layout, width, height, 0.0);
        let Some((_, selected)) = entries.iter().enumerate().find(|(index, _)| {
            let rect = layout.item_rect(*index);
            rect.contains(x, y)
                && !gear.contains(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5)
        }) else {
            return false;
        };
        match selected {
            VisibleActivityItem::Builtin(activity) => self.activate_activity(*activity),
            VisibleActivityItem::Plugin(entry) => self.activate_plugin_activity(entry.clone()),
        }
        true
    }

    pub(crate) fn activity_bar_press_target(
        &self,
        x: f32,
        y: f32,
    ) -> Option<(String, bool, String, Option<char>)> {
        let (width, height) = self.viewport_size()?;
        let layout = ActivityBarLayout::new(
            &self.activity_bar_preferences,
            width,
            height,
            self.top_menu_height(),
        )?;
        if !layout.contains(x, y) {
            return None;
        }
        let gear = settings_gear_rect(layout, width, height, 0.0);
        let profile = profile_button_rect(layout, gear);
        if gear.contains(x, y) || profile.contains(x, y) {
            return None;
        }
        let entries = self.visible_activity_items();
        entries.iter().enumerate().find_map(|(index, item)| {
            let rect = layout.item_rect(index);
            (rect.contains(x, y)
                && !gear.contains(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5))
            .then(|| match item {
                VisibleActivityItem::Builtin(activity) => (
                    activity.preference_id().to_owned(),
                    false,
                    self.t(activity.label_key()).to_owned(),
                    Some(activity.glyph()),
                ),
                VisibleActivityItem::Plugin(entry) => {
                    (entry.key.clone(), true, entry.title.clone(), None)
                }
            })
        })
    }

    pub(super) fn previewed_activity_items(&self) -> Vec<VisibleActivityItem> {
        crate::app::bar_drag::apply_bar_preview(
            self.visible_activity_items(),
            crate::app::bar_drag::BarKind::Primary,
            self.bar_drag.as_ref(),
            VisibleActivityItem::key,
            |key| {
                self.raw_secondary_plugin_entries()
                    .into_iter()
                    .chain(self.raw_primary_plugin_entries())
                    .find(|entry| entry.key == key)
                    .map(VisibleActivityItem::Plugin)
            },
        )
    }

    pub(crate) fn activity_bar_drop_index(&self, x: f32, y: f32) -> Option<usize> {
        let (width, height) = self.viewport_size()?;
        let layout = ActivityBarLayout::new(
            &self.activity_bar_preferences,
            width,
            height,
            self.top_menu_height(),
        )?;
        if !layout.contains(x, y) {
            return None;
        }
        let count = self.visible_activity_items().len();
        if count == 0 {
            return Some(0);
        }
        let horizontal = matches!(
            layout.position,
            ActivityBarPosition::Top | ActivityBarPosition::Bottom
        );
        for index in 0..count {
            let rect = layout.item_rect(index);
            let before_midpoint = if horizontal {
                x < rect.x + rect.width * 0.5
            } else {
                y < rect.y + rect.height * 0.5
            };
            if before_midpoint {
                return Some(index);
            }
        }
        Some(count)
    }
}

pub(super) fn settings_gear_rect(
    layout: ActivityBarLayout,
    width: f32,
    height: f32,
    status_height: f32,
) -> MenuRect {
    match layout.position {
        ActivityBarPosition::Top | ActivityBarPosition::Bottom => MenuRect {
            x: (width - layout.item_size - 4.0).max(0.0),
            y: layout.y,
            width: layout.item_size,
            height: layout.item_size,
        },
        _ => MenuRect {
            x: layout.x,
            y: (height - status_height - layout.item_size).max(layout.y),
            width: layout.width,
            height: layout.item_size,
        },
    }
}

pub(super) fn profile_button_rect(layout: ActivityBarLayout, gear: MenuRect) -> MenuRect {
    match layout.position {
        ActivityBarPosition::Top | ActivityBarPosition::Bottom => MenuRect {
            x: (gear.x - layout.item_size).max(0.0),
            y: gear.y,
            width: layout.item_size,
            height: layout.item_size,
        },
        _ => MenuRect {
            x: gear.x,
            y: (gear.y - layout.item_size).max(layout.y),
            width: layout.width,
            height: layout.item_size,
        },
    }
}

pub(super) fn item_overlaps(a: MenuRect, b: MenuRect) -> bool {
    a.x < b.x + b.width && a.x + a.width > b.x && a.y < b.y + b.height && a.y + a.height > b.y
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_testing_maps_each_vertical_slot() {
        assert_eq!(activity_at(activity_top(0) + 1.0), Some(Activity::Explorer));
        assert_eq!(activity_at(activity_top(1) + 1.0), Some(Activity::Search));
        assert_eq!(
            activity_at(activity_top(2) + ACTIVITY_BAR_ITEM_HEIGHT - 1.0),
            Some(Activity::SourceControl)
        );
        assert_eq!(activity_at(activity_top(3) + 1.0), Some(Activity::Plugins));
        assert_eq!(activity_at(ACTIVITY_BAR_TOP - 1.0), None);
        assert_eq!(activity_at(activity_top(4)), None);
        assert_eq!(activity_at(-10.0), None);
    }

    #[test]
    fn active_activity_prefers_overlays_over_the_explorer() {
        let temp = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(temp.path().to_path_buf(), None, true);
        assert_eq!(app.active_activity(), Activity::Explorer);
        app.scm.visible = true;
        assert_eq!(app.active_activity(), Activity::SourceControl);
        app.search_query = Some(String::new());
        assert_eq!(app.active_activity(), Activity::Search);
        app.plugins.visible = true;
        assert_eq!(app.active_activity(), Activity::Plugins);
    }

    #[test]
    fn clicking_switches_views_and_toggles_search() {
        let temp = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(temp.path().to_path_buf(), None, true);

        assert!(app.activity_bar_click(activity_top(2) + 1.0));
        assert!(app.scm.visible);
        assert_eq!(app.active_activity(), Activity::SourceControl);

        assert!(app.activity_bar_click(activity_top(2) + 1.0));
        assert!(!app.scm.visible);
        assert_eq!(app.active_activity(), Activity::Explorer);
        assert!(app.activity_bar_click(activity_top(2) + 1.0));
        assert!(app.scm.visible);

        assert!(app.activity_bar_click(activity_top(1) + 1.0));
        assert!(!app.scm.visible);
        assert!(app.search_query.is_some());
        assert_eq!(app.active_activity(), Activity::Search);

        assert!(app.activity_bar_click(activity_top(1) + 1.0));
        assert!(app.search_query.is_none());
        assert_eq!(app.active_activity(), Activity::Explorer);

        assert!(app.activity_bar_click(activity_top(2) + 1.0));
        assert!(app.scm.visible);
        assert!(app.activity_bar_click(activity_top(0) + 1.0));
        assert!(!app.scm.visible);
        assert!(!app.activity_bar_click(activity_top(4)));
    }

    #[test]
    fn plugins_item_toggles_focus_and_other_views_close_it() {
        let temp = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(temp.path().to_path_buf(), None, true);
        app.use_plugin_store(temp.path().join("plugins"));

        assert!(app.activity_bar_click(activity_top(3) + 1.0));
        assert!(app.plugins.visible);
        assert!(app.plugins.focused);
        assert_eq!(app.active_activity(), Activity::Plugins);

        app.plugins.focused = false;
        assert!(app.activity_bar_click(activity_top(3) + 1.0));
        assert!(app.plugins.visible);
        assert!(app.plugins.focused);

        assert!(app.activity_bar_click(activity_top(3) + 1.0));
        assert!(!app.plugins.visible);
        assert!(!app.plugins.focused);
        assert_eq!(app.active_activity(), Activity::Explorer);

        assert!(app.activity_bar_click(activity_top(3) + 1.0));
        assert!(app.activity_bar_click(activity_top(2) + 1.0));
        assert!(!app.plugins.visible);
        assert!(app.scm.visible);

        assert!(app.activity_bar_click(activity_top(3) + 1.0));
        assert!(app.activity_bar_click(activity_top(1) + 1.0));
        assert!(!app.plugins.visible);
        assert!(app.search_query.is_some());
    }

    #[test]
    fn activity_bar_adds_to_the_existing_explorer_width() {
        assert_eq!(SIDEBAR_WIDTH - ACTIVITY_BAR_WIDTH, 260.0);
    }

    #[test]
    fn every_activity_glyph_exists_in_the_embedded_font() {
        for activity in Activity::ALL {
            assert!(
                graphite_render::icons::AVAILABLE_GLYPHS.contains(&activity.glyph()),
                "missing glyph U+{:04X} in the embedded icon font",
                activity.glyph() as u32
            );
        }
    }

    #[test]
    fn activity_bar_layout_modes_share_clickable_item_bounds() {
        let mut preferences = config::ActivityBarPreferences::default();
        let default = ActivityBarLayout::new(&preferences, 800.0, 600.0, 30.0).unwrap();
        assert_eq!(default.width, 48.0);
        assert!(default.item_rect(0).contains(20.0, 40.0));

        preferences.size = ActivityBarSize::Compact;
        let compact = ActivityBarLayout::new(&preferences, 800.0, 600.0, 30.0).unwrap();
        assert_eq!(compact.width, 36.0);
        assert_eq!(compact.item_size, 40.0);

        preferences.position = ActivityBarPosition::Top;
        let top = ActivityBarLayout::new(&preferences, 800.0, 600.0, 30.0).unwrap();
        assert!(top.item_rect(0).contains(10.0, 40.0));
        assert!(!top.item_rect(0).contains(50.0, 40.0));

        preferences.position = ActivityBarPosition::Bottom;
        let bottom = ActivityBarLayout::new(&preferences, 800.0, 600.0, 30.0).unwrap();
        assert!(bottom.item_rect(0).contains(10.0, 550.0));

        preferences.position = ActivityBarPosition::Hidden;
        assert!(ActivityBarLayout::new(&preferences, 800.0, 600.0, 30.0).is_none());
    }

    #[test]
    fn enabled_plugin_activity_entries_are_toggled_without_disabling_the_extension() {
        let temp = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(temp.path().to_path_buf(), None, true);
        app.plugins
            .installed_plugins_mut()
            .push(graphite_plugins::store::Installed {
                metadata: graphite_plugins::manifest::Metadata::Native(
                    graphite_plugins::manifest::Manifest {
                        id: "sample.plugin".into(),
                        version: "1.0.0".into(),
                        api_version: 1,
                        main: "main.js".into(),
                        description: "Test plugin".into(),
                        runtime: Default::default(),
                        permissions: vec![],
                        commands: vec![],
                        activity_bar: vec![graphite_plugins::manifest::ActivityBarContainer {
                            when: None,
                            id: "sample.plugin.tools".into(),
                            title: "Tools".into(),
                            icon: None,
                            views: vec![graphite_plugins::manifest::ActivityBarView {
                                when: None,
                                id: "sample.plugin.items".into(),
                                title: "Items".into(),
                                kind: "tree".into(),
                            }],
                        }],
                        activation_events: vec![],
                        keybindings: vec![],
                        menus: Default::default(),
                        themes: vec![],
                        snippets: vec![],
                        languages: vec![],
                    },
                ),
                enabled: true,
                trusted_version: Some("1.0.0".into()),
                directory: "sample.plugin@1.0.0".into(),
                dev_path: None,
            });
        let entries = app.plugin_activity_entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].title, "Tools");

        // Hiding the entry from the activity bar menu leaves the extension enabled.
        app.toggle_extension_activity_visibility(&entries[0]);
        assert!(app
            .activity_bar_preferences
            .hidden_items
            .contains(&entries[0].key));
        assert!(app.plugins.installed_plugins()[0].enabled);

        app.toggle_extension_activity_visibility(&entries[0]);
        app.activate_plugin_activity(entries[0].clone());
        assert_eq!(
            app.active_plugin_activity.as_deref(),
            Some(entries[0].key.as_str())
        );
    }

    #[test]
    fn extension_activity_items_require_enabled_version_trust_and_are_removed_when_uninstalled() {
        let temp = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(temp.path().to_path_buf(), None, true);
        let record = graphite_plugins::store::Installed {
            metadata: graphite_plugins::manifest::Metadata::Vsix(
                graphite_plugins::manifest::Vsix {
                    id: "sample.publisher.extension".into(),
                    version: "2.0.0".into(),
                    description: "VSIX contribution".into(),
                    engines: serde_json::json!({"vscode": "*"}),
                    main: None,
                    contributions: vec![],
                    commands: vec![],
                    activity_bar: vec![graphite_plugins::manifest::ActivityBarContainer {
                        when: None,
                        id: "sample.tools".into(),
                        title: "Tools".into(),
                        icon: None,
                        views: vec![graphite_plugins::manifest::ActivityBarView {
                            when: None,
                            id: "sample.tools.tree".into(),
                            title: "Tree".into(),
                            kind: "tree".into(),
                        }],
                    }],
                    language_comments: vec![],
                    snippets: vec![],
                    debuggers: vec![],
                    ..Default::default()
                },
            ),
            enabled: true,
            trusted_version: None,
            directory: "sample.publisher.extension@2.0.0".into(),
            dev_path: None,
        };
        app.plugins.installed_plugins_mut().push(record.clone());
        assert!(app.plugin_activity_entries().is_empty());

        app.plugins.installed_plugins_mut()[0].trusted_version = Some("2.0.0".into());
        assert_eq!(app.plugin_activity_entries().len(), 1);
        app.plugins.installed_plugins_mut()[0].enabled = false;
        assert!(app.plugin_activity_entries().is_empty());
        app.plugins.installed_plugins_mut().clear();
        assert!(app.plugin_activity_entries().is_empty());
    }

    #[test]
    fn plugin_activity_entries_propagate_icon_and_load_from_extension_root() {
        let temp = crate::test_support::TempDir::new();
        let store_root = temp.path().join("plugins");
        let ext_root = store_root.join("sample.ext@1.0.0").join("extension");
        std::fs::create_dir_all(ext_root.join("media")).unwrap();
        std::fs::write(
            ext_root.join("media/sidebar.svg"),
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M2 2h20v20H2z"/></svg>"##,
        )
        .unwrap();

        let mut app = App::new_with_options(temp.path().to_path_buf(), None, true);
        app.use_plugin_store(store_root);
        app.plugins
            .installed_plugins_mut()
            .push(graphite_plugins::store::Installed {
                metadata: graphite_plugins::manifest::Metadata::Vsix(
                    graphite_plugins::manifest::Vsix {
                        id: "sample.ext".into(),
                        version: "1.0.0".into(),
                        description: "Icon test".into(),
                        engines: serde_json::json!({"vscode": "*"}),
                        activity_bar: vec![graphite_plugins::manifest::ActivityBarContainer {
                            when: None,
                            id: "sample.panel".into(),
                            title: "Custom Panel".into(),
                            icon: Some("media/sidebar.svg".into()),
                            views: vec![graphite_plugins::manifest::ActivityBarView {
                                when: None,
                                id: "sample.panel.view".into(),
                                title: "View".into(),
                                kind: "tree".into(),
                            }],
                        }],
                        ..Default::default()
                    },
                ),
                enabled: true,
                trusted_version: Some("1.0.0".into()),
                directory: "sample.ext@1.0.0".into(),
                dev_path: None,
            });

        let entries = app.plugin_activity_entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].icon.as_deref(), Some("media/sidebar.svg"));
        assert_eq!(entries[0].plugin_root.as_deref(), Some(ext_root.as_path()));

        let loaded = app.plugins.activity_bar_icons.get_or_load(
            &entries[0].plugin_id,
            entries[0].plugin_root.as_deref(),
            entries[0].icon.as_deref(),
        );
        assert!(matches!(
            loaded,
            Some(super::activity_bar_icons::ActivityBarIcon::Image { tinted: true, .. })
        ));
    }
}
