//! What the activity bar shows, laid out exactly as Graphite's own bar is, for a bar drawn
//! outside Graphite's renderer. Positions are logical pixels; the bar's own rectangle is
//! relative to the viewport, and everything inside it is relative to the bar.

use super::activity_bar::{
    item_overlaps, profile_button_rect, settings_gear_rect, Activity, ActivityBarLayout,
    PluginActivityEntry, VisibleActivityItem, ACTIVITY_BAR_ICON_SIZE,
};
use super::activity_bar_icons::ActivityBarIcon;
use super::*;
use crate::app::menus::menu_bar::ChromeRect;
use crate::config::{ActivityBarPosition, ActivityBarSize};
use std::sync::Arc;

/// How an item's icon is drawn.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ActivityIconView {
    /// A glyph of Graphite's icon font.
    Glyph(char),
    /// A picture; `tinted` pictures are masks colored like glyphs.
    Image {
        id: u64,
        width: u32,
        height: u32,
        rgba: Arc<[u8]>,
        tinted: bool,
    },
    /// The first letter of the item's title, for items without an icon.
    Initial(String),
}

/// One item of the bar.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ActivityItemView {
    pub(crate) key: String,
    pub(crate) label: String,
    pub(crate) icon: ActivityIconView,
    pub(crate) rect: ChromeRect,
    pub(crate) active: bool,
    /// The accent line marking the active item, relative to the item.
    pub(crate) indicator: Option<ChromeRect>,
    /// Where a dragged item will land, shown while it is dragged over this bar.
    pub(crate) preview_target: bool,
    /// The Source Control change count and where its badge goes inside the item.
    pub(crate) badge: Option<(String, ChromeRect)>,
}

/// The whole bar.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ActivityBarView {
    pub(crate) bar: ChromeRect,
    pub(crate) horizontal: bool,
    pub(crate) icon_size: f32,
    pub(crate) items: Vec<ActivityItemView>,
    pub(crate) gear: ChromeRect,
    pub(crate) profile: ChromeRect,
    /// What assistive technologies call the settings gear and the profile button.
    pub(crate) gear_label: String,
    pub(crate) profile_label: String,
    /// The line showing where a dragged item will be dropped.
    pub(crate) drop_indicator: Option<ChromeRect>,
    /// Physical pixels per logical pixel, to turn pointer positions back into the viewport's.
    pub(crate) scale: f32,
}

/// A dragged item following the pointer.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BarDragGhostView {
    /// Position and size relative to the viewport.
    pub(crate) rect: ChromeRect,
    pub(crate) icon: Option<char>,
    pub(crate) label: String,
    pub(crate) icon_size: f32,
}

/// The items of the bar's context menu, and their state.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ActivityBarMenuModel {
    pub(crate) builtins: Vec<(Activity, String, bool)>,
    pub(crate) extensions: Vec<(PluginActivityEntry, bool)>,
    pub(crate) position: ActivityBarPosition,
    pub(crate) size: ActivityBarSize,
    pub(crate) sidebar_right: bool,
}

fn logical(rect: (f32, f32, f32, f32), origin: (f32, f32), scale: f32) -> ChromeRect {
    ChromeRect::from_physical(
        (rect.0 - origin.0, rect.1 - origin.1, rect.2, rect.3),
        scale,
    )
}

impl App {
    /// The activity bar as Graphite draws it in the current viewport, or `None` while it is
    /// hidden or the viewport size is not known yet.
    pub(crate) fn activity_bar_view(&self) -> Option<ActivityBarView> {
        if self.zen_mode {
            return None;
        }
        let (width, height) = self.viewport_size()?;
        let line_height = self.viewport_line_height().unwrap_or(20.0);
        let char_width = self.viewport_char_width().unwrap_or(self.font_size * 0.6);
        let scale = self.sidebar_scale_factor.max(0.5);
        let layout = ActivityBarLayout::new(
            &self.activity_bar_preferences,
            width,
            height,
            self.top_menu_height(),
        )?;
        let origin = (layout.x, layout.y);
        let gear = settings_gear_rect(
            layout,
            width,
            height,
            self.activity_bar_bottom_reserve(line_height),
        );
        let profile = profile_button_rect(layout, gear);
        let active = self.active_activity();
        let entries = self.previewed_activity_items();
        let dragged_key = self
            .bar_drag
            .as_ref()
            .filter(|drag| {
                drag.active
                    && drag
                        .target
                        .is_some_and(|target| target.bar == super::bar_drag::BarKind::Primary)
            })
            .map(|drag| drag.source_key.as_str());
        let icon_size = if layout.compact {
            20.0
        } else {
            ACTIVITY_BAR_ICON_SIZE
        };
        let mut items = Vec::new();
        for (index, entry) in entries.iter().enumerate() {
            let item = layout.item_rect(index);
            if item.y + item.height > height
                || item_overlaps(item, gear)
                || item_overlaps(item, profile)
            {
                break;
            }
            let (key, label, icon, is_active) = match entry {
                VisibleActivityItem::Builtin(activity) => (
                    activity.preference_id().to_owned(),
                    self.t(activity.label_key()).to_owned(),
                    ActivityIconView::Glyph(activity.glyph()),
                    *activity == active && self.active_plugin_activity.is_none(),
                ),
                VisibleActivityItem::Plugin(plugin) => {
                    let icon = self.plugins.activity_bar_icons.get_or_load(
                        &plugin.plugin_id,
                        plugin.plugin_root.as_deref(),
                        plugin.icon.as_deref(),
                    );
                    let icon = match icon {
                        Some(ActivityBarIcon::Glyph(glyph)) => ActivityIconView::Glyph(glyph),
                        Some(ActivityBarIcon::Image { image, tinted }) => ActivityIconView::Image {
                            id: image.id,
                            width: image.width,
                            height: image.height,
                            rgba: Arc::clone(&image.rgba),
                            tinted,
                        },
                        None => ActivityIconView::Initial(
                            plugin.title.chars().next().unwrap_or('?').to_string(),
                        ),
                    };
                    (
                        plugin.key.clone(),
                        plugin.title.clone(),
                        icon,
                        self.active_plugin_activity.as_deref() == Some(plugin.key.as_str()),
                    )
                }
            };
            let badge = matches!(entry, VisibleActivityItem::Builtin(Activity::SourceControl))
                .then(|| self.scm_badge_count())
                .filter(|count| *count > 0)
                .map(|count| {
                    let text = crate::app::source_control::scm_progress::badge_text(count);
                    let badge_height = (line_height * 0.78).round().max(12.0);
                    let badge_width =
                        (text.chars().count() as f32 * char_width + 6.0).max(badge_height);
                    let right = item.width - 3.0;
                    let rect = (
                        (right - badge_width).max(0.0),
                        item.height - badge_height - 5.0,
                        badge_width,
                        badge_height,
                    );
                    (text, ChromeRect::from_physical(rect, scale))
                });
            let indicator = is_active.then(|| {
                let rect = if layout.position == ActivityBarPosition::Default || layout.compact {
                    (0.0, 0.0, 2.0, item.height)
                } else if layout.position == ActivityBarPosition::Top {
                    (0.0, item.height - 2.0, item.width, 2.0)
                } else {
                    (0.0, 0.0, item.width, 2.0)
                };
                ChromeRect::from_physical(rect, scale)
            });
            items.push(ActivityItemView {
                indicator,
                preview_target: dragged_key == Some(key.as_str()),
                key,
                label,
                icon,
                rect: logical((item.x, item.y, item.width, item.height), origin, scale),
                active: is_active,
                badge,
            });
        }
        let horizontal = matches!(
            layout.position,
            ActivityBarPosition::Top | ActivityBarPosition::Bottom
        );
        Some(ActivityBarView {
            bar: ChromeRect::from_physical(
                (layout.x, layout.y, layout.width, layout.height),
                scale,
            ),
            horizontal,
            icon_size: icon_size / scale,
            drop_indicator: self.activity_bar_drop_indicator(layout, &entries, horizontal, scale),
            items,
            gear: logical((gear.x, gear.y, gear.width, gear.height), origin, scale),
            profile: logical(
                (profile.x, profile.y, profile.width, profile.height),
                origin,
                scale,
            ),
            gear_label: self.t("settings_menu.gear_label").to_owned(),
            profile_label: self.profile_button_accessible_label(),
            scale,
        })
    }

    fn activity_bar_drop_indicator(
        &self,
        layout: ActivityBarLayout,
        entries: &[VisibleActivityItem],
        horizontal: bool,
        scale: f32,
    ) -> Option<ChromeRect> {
        let drag = self.bar_drag.as_ref().filter(|drag| drag.active)?;
        let target = drag
            .target
            .filter(|target| target.bar == super::bar_drag::BarKind::Primary)?;
        let position = if target.index < entries.len() {
            let rect = layout.item_rect(target.index);
            if horizontal {
                rect.x
            } else {
                rect.y
            }
        } else if let Some(last) = entries.len().checked_sub(1) {
            let rect = layout.item_rect(last);
            if horizontal {
                rect.x + rect.width
            } else {
                rect.y + rect.height
            }
        } else {
            let rect = layout.item_rect(0);
            if horizontal {
                rect.x
            } else {
                rect.y
            }
        };
        let rect = if horizontal {
            (
                (position - 1.0).max(layout.x),
                layout.y + 4.0,
                2.0,
                layout.item_size - 8.0,
            )
        } else {
            (
                layout.x + 6.0,
                (position - 1.0).max(layout.y),
                layout.width - 12.0,
                2.0,
            )
        };
        Some(logical(rect, (layout.x, layout.y), scale))
    }

    /// The pill that follows the pointer while a bar item is dragged.
    pub(crate) fn bar_drag_ghost_view(&self) -> Option<BarDragGhostView> {
        let drag = self.bar_drag.as_ref().filter(|drag| drag.active)?;
        let (width, height) = self.viewport_size()?;
        let line_height = self.viewport_line_height().unwrap_or(20.0);
        let char_width = self.viewport_char_width().unwrap_or(self.font_size * 0.6);
        let scale = self.sidebar_scale_factor.max(0.5);
        let (mx, my) = drag.current_pos;
        let icon_size = (line_height * 0.9).clamp(14.0, 20.0);
        let pill_width =
            (drag.label.chars().count() as f32 * char_width + icon_size + PAD * 3.0).max(40.0);
        let pill_height = (line_height * 1.6).max(28.0);
        let x = (mx + 10.0).clamp(4.0, (width - pill_width - 4.0).max(4.0));
        let y = (my - pill_height * 0.5).clamp(4.0, (height - pill_height - 4.0).max(4.0));
        Some(BarDragGhostView {
            rect: ChromeRect::from_physical((x, y, pill_width, pill_height), scale),
            icon: drag.icon,
            label: drag.label.clone(),
            icon_size: icon_size / scale,
        })
    }

    /// The bar's context menu: which items show, where the bar goes and how big it is.
    pub(crate) fn activity_bar_menu_model(&self) -> ActivityBarMenuModel {
        let hidden = &self.activity_bar_preferences.hidden_items;
        ActivityBarMenuModel {
            builtins: Activity::ALL
                .into_iter()
                .map(|activity| {
                    (
                        activity,
                        self.t(activity.label_key()).to_owned(),
                        !hidden.contains(activity.preference_id()),
                    )
                })
                .collect(),
            extensions: self
                .plugin_activity_entries()
                .into_iter()
                .map(|entry| {
                    let visible = !hidden.contains(&entry.key);
                    (entry, visible)
                })
                .collect(),
            position: self.activity_bar_preferences.position,
            size: self.activity_bar_preferences.size,
            sidebar_right: self.activity_bar_preferences.primary_sidebar_right,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    fn app() -> (TempDir, App) {
        let temp = TempDir::new();
        let mut app = App::new_with_options(temp.path().to_path_buf(), None, true);
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 1.0;
        app.viewport_metrics = Some((1000.0, 700.0, 21.0, 9.0));
        (temp, app)
    }

    #[test]
    fn view_matches_the_drawn_bar_in_every_position_and_size() {
        let (_temp, mut app) = app();
        let view = app.activity_bar_view().expect("bar is visible by default");
        assert!(!view.horizontal);
        assert_eq!(view.bar.x, 0.0);
        assert_eq!(view.bar.width, ACTIVITY_BAR_WIDTH);
        assert_eq!(view.bar.height, 700.0);
        let keys: Vec<&str> = view.items.iter().map(|item| item.key.as_str()).collect();
        assert_eq!(keys, ["explorer", "search", "source_control", "plugins"]);
        assert!(view.items[0].active);
        assert_eq!(view.items[0].indicator.map(|rect| rect.width), Some(2.0));
        assert!(view.items[1].indicator.is_none());
        assert_eq!(view.items[0].icon, ActivityIconView::Glyph('\u{eaf0}'));
        assert_eq!(view.items[1].rect.y - view.items[0].rect.y, 48.0);
        // Without a status bar inside the viewport, the gear sits on the bottom edge.
        assert_eq!(view.gear.y + view.gear.height, 700.0);
        assert_eq!(view.profile.y + view.profile.height, view.gear.y);

        app.set_activity_bar_size(ActivityBarSize::Compact);
        let compact = app.activity_bar_view().unwrap();
        assert_eq!(compact.bar.width, 36.0);
        assert_eq!(compact.icon_size, 20.0);

        app.set_activity_bar_position(ActivityBarPosition::Top);
        let top = app.activity_bar_view().unwrap();
        assert!(top.horizontal);
        assert_eq!(top.bar.width, 1000.0);

        app.set_activity_bar_position(ActivityBarPosition::Hidden);
        assert!(app.activity_bar_view().is_none());
    }

    #[test]
    fn view_converts_physical_pixels_to_logical_ones() {
        let (_temp, mut app) = app();
        app.sidebar_scale_factor = 2.0;
        app.viewport_metrics = Some((2000.0, 1400.0, 42.0, 18.0));
        let view = app.activity_bar_view().unwrap();
        assert_eq!(view.bar.width, ACTIVITY_BAR_WIDTH / 2.0);
        assert_eq!(view.bar.height, 700.0);
        assert_eq!(view.scale, 2.0);
    }

    #[test]
    fn menu_model_reflects_preferences() {
        let (_temp, mut app) = app();
        app.toggle_activity_visibility(Activity::Search);
        let model = app.activity_bar_menu_model();
        let search = model
            .builtins
            .iter()
            .find(|(activity, _, _)| *activity == Activity::Search)
            .unwrap();
        assert!(!search.2);
        assert_eq!(model.position, ActivityBarPosition::Default);
        assert!(!model.sidebar_right);
    }

    #[test]
    fn a_press_and_release_on_an_item_activates_it_through_the_bar_logic() {
        let (_temp, mut app) = app();
        let view = app.activity_bar_view().unwrap();
        let scm = view
            .items
            .iter()
            .find(|item| item.key == "source_control")
            .unwrap();
        let (x, y) = (scm.rect.x + 10.0, scm.rect.y + 10.0);
        assert!(app.bar_drag_mouse_down(x, y));
        assert!(app.bar_drag_mouse_up(x, y));
        assert!(app.scm.visible);
        let view = app.activity_bar_view().unwrap();
        assert!(view
            .items
            .iter()
            .any(|item| item.key == "source_control" && item.active));
    }
}
