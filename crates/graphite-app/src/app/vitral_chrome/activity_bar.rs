//! Native Vitral Activity Bar: crisp SVG icons, distinct `#333333` background, left active
//! indicator bar, SCM change badge, dynamic plugin activities, and live Profile/Settings menus.

use super::{icons, menus, ChromeState};
use crate::app::vitral_bridge::VitralBridge;
use crate::app::vitral_theme_adapter::color_from_hex_u32;
use crate::app::window::activity_bar::Activity;
use crate::app::window::theme::Theme as GraphiteTheme;
use std::cell::RefCell;
use std::rc::Rc;
use vitral::core::Color;
use vitral::layout::{Align, Justify, Length};
use vitral::prelude::{
    column, container, dynamic, menu_button, row, text, use_theme, CursorIcon, Edges, Element,
    GpuSurfaceHandle, View,
};
use vitral::widgets::Emphasis;

pub(crate) const ACTIVITY_BAR_WIDTH: f32 = 48.0;

pub(crate) fn build_activity_bar(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    bridge: VitralBridge,
    surface: GpuSurfaceHandle,
) -> impl View {
    let theme = use_theme();
    let active = chrome.active_activity;
    let scm_badge = chrome.scm_badge_count;
    let ext_sig = chrome.extension_activities;

    let explorer_label = bridge.translate("activity.explorer", "Explorer");
    let search_label = bridge.translate("activity.search", "Search");
    let scm_label = bridge.translate("activity.source_control", "Source Control");
    let ext_label = bridge.translate("activity.plugins", "Extensions");

    let nav_item = move |id: &'static str,
                         label: String,
                         make_icon: fn(bool) -> Element,
                         activity: Activity,
                         app_c: Rc<RefCell<crate::App>>,
                         chrome_c: ChromeState,
                         badge: Option<vitral::prelude::Signal<usize>>| {
        let active_sig = active;
        let theme_sig = theme;
        row((
            // 2px left active indicator bar
            container(vitral::view::empty())
                .width(Length::Px(2.0))
                .height(Length::Px(32.0))
                .background(move || {
                    if active_sig.get() == id {
                        theme_sig.get().colors.accent
                    } else {
                        Color::TRANSPARENT
                    }
                }),
            // Icon + compact inline badge
            row((
                dynamic(move || make_icon(active_sig.get() == id)),
                dynamic(move || {
                    let count = badge.map_or(0, |sig| sig.get());
                    if count > 0 {
                        let text_label = if count > 99 {
                            "99+".to_owned()
                        } else {
                            count.to_string()
                        };
                        container(text(text_label).font_size(9.5).color(Color::WHITE))
                            .padding(Edges::symmetric(1.0, 4.0))
                            .corner_radius(7.0)
                            .background(move || theme_sig.get().colors.accent)
                            .into_element()
                    } else {
                        vitral::view::empty().into_element()
                    }
                }),
            ))
            .grow(1.0)
            .align_items(Align::Center)
            .justify(Justify::Center)
            .gap(1.0),
        ))
        .align_items(Align::Center)
        .width(Length::Px(ACTIVITY_BAR_WIDTH))
        .height(Length::Px(46.0))
        .cursor(CursorIcon::Pointer)
        .accessible_label(label)
        .on_click(move |_| {
            if let Ok(mut guard) = app_c.try_borrow_mut() {
                guard.activate_activity(activity);
                chrome_c.sync_from_app(&guard);
                surface.request_redraw();
            }
        })
    };

    let ext_app = Rc::clone(&app);
    let ext_chrome = chrome.clone();
    let prof_app = Rc::clone(&app);
    let prof_chrome = chrome.clone();
    let set_app = Rc::clone(&app);
    let set_chrome = chrome.clone();

    row((
        column((
            column((
                nav_item(
                    "explorer",
                    explorer_label,
                    icons::explorer,
                    Activity::Explorer,
                    Rc::clone(&app),
                    chrome.clone(),
                    None,
                ),
                nav_item(
                    "search",
                    search_label,
                    icons::search,
                    Activity::Search,
                    Rc::clone(&app),
                    chrome.clone(),
                    None,
                ),
                nav_item(
                    "scm",
                    scm_label,
                    icons::scm,
                    Activity::SourceControl,
                    Rc::clone(&app),
                    chrome.clone(),
                    Some(scm_badge),
                ),
                nav_item(
                    "plugins",
                    ext_label,
                    icons::extensions,
                    Activity::Plugins,
                    Rc::clone(&app),
                    chrome.clone(),
                    None,
                ),
                // Dynamic extension activities (e.g. Claude Code, Codex, installed plugins)
                dynamic(move || {
                    let titles = ext_sig.get();
                    if titles.is_empty() {
                        return vitral::view::empty().into_element();
                    }
                    let mut items = Vec::with_capacity(titles.len());
                    for (idx, title) in titles.into_iter().enumerate() {
                        let a_item = Rc::clone(&ext_app);
                        let c_item = ext_chrome.clone();
                        let el = container(icons::chat(false))
                            .width(Length::Px(ACTIVITY_BAR_WIDTH))
                            .height(Length::Px(44.0))
                            .align_items(Align::Center)
                            .justify(Justify::Center)
                            .cursor(CursorIcon::Pointer)
                            .accessible_label(title)
                            .on_click(move |_| {
                                if let Ok(mut guard) = a_item.try_borrow_mut() {
                                    if let Some(entry) =
                                        guard.visible_extension_activities().get(idx).cloned()
                                    {
                                        guard.activate_plugin_activity(entry);
                                        c_item.sync_from_app(&guard);
                                        surface.request_redraw();
                                    }
                                }
                            });
                        items.push(el);
                    }
                    column(items).align_items(Align::Center).gap(2.0)
                }),
            ))
            .align_items(Align::Center)
            .gap(2.0),
            container(vitral::view::empty()).grow(1.0),
            column((
                menu_button(icons::profile(), move || {
                    menus::build_profile_menu(Rc::clone(&prof_app), prof_chrome.clone(), surface)
                })
                .emphasis(Emphasis::Subtle),
                menu_button(icons::settings(), move || {
                    menus::build_settings_menu(Rc::clone(&set_app), set_chrome.clone(), surface)
                })
                .emphasis(Emphasis::Subtle),
            ))
            .align_items(Align::Center)
            .gap(6.0),
        ))
        .align_items(Align::Center)
        .padding(Edges::symmetric(6.0, 0.0))
        .width(Length::Px(ACTIVITY_BAR_WIDTH))
        .height(Length::Percent(1.0))
        .background(move || {
            color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::ACTIVITY_BAR, 0xe8e8e8))
        }),
        // 1px vertical separator between Activity Bar and Primary Sidebar
        container(vitral::view::empty())
            .width(Length::Px(1.0))
            .height(Length::Percent(1.0))
            .background(move || theme.get().colors.border),
    ))
    .height(Length::Percent(1.0))
}
