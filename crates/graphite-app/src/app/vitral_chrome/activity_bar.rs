//! Native activity bar, drawn over the viewport exactly where Graphite lays its bar out, in
//! every position and size. Clicks, drags (also to and from the secondary side bar) and the
//! drop preview go through Graphite's own bar logic; the context menu, the settings gear and
//! the profile button open native menus.

use super::look::palette;
use super::{icons, menus, run_app_action, ChromeState};
use crate::app::menus::menu_bar::ChromeRect;
use crate::app::vitral_theme_adapter::color_from_hex_u32;
use crate::app::window::activity_bar_view::{ActivityBarView, ActivityIconView, ActivityItemView};
use crate::app::window::theme::Theme as GraphiteTheme;
use crate::config::{ActivityBarPosition, ActivityBarSize};
use std::cell::RefCell;
use std::rc::Rc;
use vitral::core::{Bitmap, Border, Color, Edges};
use vitral::layout::{Align, Inset, Justify, Length};
use vitral::prelude::{
    bitmap, container, context_menu, dynamic, menu_button, row, signal, text, Element, FocusHandle,
    GpuSurfaceHandle, Menu, MenuItem, MouseButton, PointerEvent, Signal, View,
};
use vitral::view::{
    Interaction, Key, NamedKey, OverlayAlign, Placement, Propagation, Role, Semantics, Side,
};
use vitral::widgets::ButtonParts;

/// The key of the bar item to give the focus back to when the bar is built again.
type Refocus = Rc<RefCell<Option<String>>>;

/// Places `element` at `rect`, relative to its parent.
fn at(rect: ChromeRect, element: Element) -> Element {
    element
        .absolute(Inset {
            top: Some(rect.y),
            left: Some(rect.x),
            right: None,
            bottom: None,
        })
        .width(Length::Px(rect.width))
        .height(Length::Px(rect.height))
}

fn centered(content: Element) -> Element {
    row(content)
        .align_items(Align::Center)
        .justify(Justify::Center)
        .width(Length::Percent(1.0))
        .height(Length::Percent(1.0))
}

fn item_icon(icon: &ActivityIconView, size: f32, color: Color) -> Element {
    match icon {
        ActivityIconView::Glyph(glyph) => icons::glyph(*glyph, size, color),
        ActivityIconView::Image {
            width,
            height,
            rgba,
            tinted,
            ..
        } => match Bitmap::from_rgba8(*width, *height, bitmap_pixels(rgba, *tinted)) {
            Ok(picture) => {
                let picture = bitmap(picture)
                    .width(Length::Px(size))
                    .height(Length::Px(size));
                if *tinted {
                    picture.tint(color)
                } else {
                    picture
                }
            }
            Err(_) => vitral::view::empty(),
        },
        ActivityIconView::Initial(initial) => text(initial.clone()).color(color),
    }
}

/// Pixels for an activity icon. A tinted icon is an alpha mask, as in the legacy
/// renderer: its color comes only from the tint, so the source RGB is made white
/// (alpha kept) and the tint multiplies it into the glyph color.
fn bitmap_pixels(rgba: &[u8], tinted: bool) -> Vec<u8> {
    if !tinted {
        return rgba.to_vec();
    }
    rgba.chunks_exact(4)
        .flat_map(|pixel| [255, 255, 255, pixel[3]])
        .collect()
}

fn item_element(
    item: &ActivityItemView,
    icon_size: f32,
    hovered: Signal<Option<String>>,
    refocus: &Refocus,
    activate: impl Fn() + 'static,
) -> Element {
    let key = item.key.clone();
    let leave_key = item.key.clone();
    let is_hovered = {
        let key = item.key.clone();
        move || hovered.with(|current| current.as_deref() == Some(key.as_str()))
    };
    let active = item.active;
    let preview_target = item.preview_target;
    let color = if active {
        color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::TEXT, 0x1e1e1e))
    } else {
        color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::DIM, 0x616161))
    };
    let highlight =
        || color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::ACTIVE_ROW, 0xd6ebff));
    let mut layers = vec![
        // The hover and drop-preview background.
        container(vitral::view::empty())
            .absolute(move || {
                let inset = if preview_target { 2.0 } else { 0.0 };
                Inset {
                    top: Some(inset),
                    left: Some(inset),
                    right: Some(inset),
                    bottom: Some(inset),
                }
            })
            .background(move || {
                if preview_target || (is_hovered() && !active) {
                    highlight()
                } else {
                    Color::TRANSPARENT
                }
            }),
    ];
    if let Some(indicator) = item.indicator {
        layers.push(at(
            indicator,
            container(vitral::view::empty()).background(palette::status),
        ));
    }
    layers.push(centered(item_icon(&item.icon, icon_size, color)));
    if let Some((count, rect)) = &item.badge {
        layers.push(at(
            *rect,
            centered(text(count.clone()).color(Color::WHITE).into_element())
                .background(palette::accent),
        ));
    }
    let interaction = Interaction::new();
    let focus = FocusHandle::new();
    // The bar is built again when an item opens its view; the item opened from the keyboard
    // keeps the focus.
    if refocus.borrow().as_deref() == Some(item.key.as_str()) {
        refocus.borrow_mut().take();
        focus.focus();
    }
    let (refocus, focused_key) = (Rc::clone(refocus), item.key.clone());
    at(item.rect, container(layers))
        .accessible_label(item.label.clone())
        // A tab of the bar: Tab reaches it, and Enter or Space opens its view as a click does.
        .focus(focus)
        .interaction(interaction)
        .semantics(Semantics::new(Role::Tab).selected(active))
        .border(move || {
            if interaction.is_focus_visible() {
                Border::new(1.0, palette::accent())
            } else {
                Border::new(1.0, Color::TRANSPARENT)
            }
        })
        .on_key_down(move |event| match &event.key {
            Key::Named(NamedKey::Enter | NamedKey::Space) => {
                *refocus.borrow_mut() = Some(focused_key.clone());
                activate();
                Propagation::Stop
            }
            _ => Propagation::Continue,
        })
        .on_pointer_enter(move |_| hovered.set(Some(key.clone())))
        .on_pointer_leave(move |_| {
            if hovered.with(|current| current.as_deref() == Some(leave_key.as_str())) {
                hovered.set(None);
            }
        })
}

/// The skin of the settings gear and profile buttons: the hover color under the pointer and
/// the icon `draw` makes from the foreground and background colors.
fn bottom_button_skin(
    draw: fn(Color, Color, f32) -> Element,
    scale: Signal<f32>,
) -> impl Fn(ButtonParts) -> Element + 'static {
    move |parts: ButtonParts| {
        let state = parts.state;
        container(
            dynamic(move || {
                let hovered = state.is_hovered();
                let foreground = if hovered {
                    color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::TEXT, 0xcccccc))
                } else {
                    palette::dim()
                };
                let background = if hovered {
                    color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::ACTIVE_ROW, 0xd6ebff))
                } else {
                    palette::activity_bar()
                };
                draw(foreground, background, scale.get())
            })
            .width(Length::Percent(1.0))
            .height(Length::Percent(1.0)),
        )
        .width(Length::Percent(1.0))
        .height(Length::Percent(1.0))
        .background(move || {
            if state.is_hovered() {
                color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::ACTIVE_ROW, 0xd6ebff))
            } else {
                Color::TRANSPARENT
            }
        })
    }
}

fn bar_contents(
    view: &ActivityBarView,
    app: &Rc<RefCell<crate::App>>,
    chrome: &ChromeState,
    surface: GpuSurfaceHandle,
    hovered: Signal<Option<String>>,
    refocus: &Refocus,
) -> Element {
    let mut layers: Vec<Element> = view
        .items
        .iter()
        .map(|item| {
            // A click in the middle of the item, in the viewport's pixels.
            let point = (
                (view.bar.x + item.rect.x + item.rect.width / 2.0) * view.scale,
                (view.bar.y + item.rect.y + item.rect.height / 2.0) * view.scale,
            );
            let (app, chrome) = (Rc::clone(app), chrome.clone());
            item_element(item, view.icon_size, hovered, refocus, move || {
                run_app_action(&app, &chrome, surface, |app| {
                    app.activity_bar_click_at(point.0, point.1);
                });
            })
        })
        .collect();
    if let Some(indicator) = view.drop_indicator {
        layers.push(at(
            indicator,
            container(vitral::view::empty()).background(palette::accent),
        ));
    }
    let side = if view.horizontal {
        Side::Bottom
    } else {
        Side::Right
    };
    let scale = chrome.scale;
    let profile = {
        let (app, chrome) = (Rc::clone(app), chrome.clone());
        menu_button(vitral::view::empty(), move || {
            menus::build_profile_menu(Rc::clone(&app), chrome.clone(), surface)
        })
        .placement(Placement::new(side, OverlayAlign::End).offset(0.0))
        .accessible_label(view.profile_label.clone())
        .skin(bottom_button_skin(
            |foreground, _, scale| icons::profile(foreground, scale),
            scale,
        ))
        .into_element()
    };
    layers.push(at(view.profile, profile));
    let gear = {
        let (app, chrome) = (Rc::clone(app), chrome.clone());
        menu_button(vitral::view::empty(), move || {
            menus::build_settings_menu(Rc::clone(&app), chrome.clone(), surface)
        })
        .placement(Placement::new(side, OverlayAlign::End).offset(0.0))
        .accessible_label(view.gear_label.clone())
        .skin(bottom_button_skin(icons::settings_gear, scale))
        .into_element()
    };
    layers.push(at(view.gear, gear));
    container(layers)
        .width(Length::Percent(1.0))
        .height(Length::Percent(1.0))
}

/// The bar's context menu: show or hide each item, and choose where the bar goes and how big
/// it is.
fn context_menu_items(
    app: &Rc<RefCell<crate::App>>,
    chrome: &ChromeState,
    surface: GpuSurfaceHandle,
) -> Menu {
    let Ok(model) = app.try_borrow().map(|app| app.activity_bar_menu_model()) else {
        return Menu::new();
    };
    let label = |key: &str| {
        app.try_borrow()
            .map(|app| app.t(key).to_owned())
            .unwrap_or_default()
    };
    let check = |text: String, checked: bool| {
        if checked {
            MenuItem::checkbox(text, signal(true))
        } else {
            MenuItem::new(text)
        }
    };
    let mut menu = Menu::new();
    for (activity, text, visible) in model.builtins {
        let (app, chrome) = (Rc::clone(app), chrome.clone());
        menu = menu.item(check(text, visible).on_select(move || {
            run_app_action(&app, &chrome, surface, |app| {
                app.toggle_activity_visibility(activity);
            });
        }));
    }
    for (entry, visible) in model.extensions {
        let (app, chrome) = (Rc::clone(app), chrome.clone());
        menu = menu.item(check(entry.title.clone(), visible).on_select(move || {
            run_app_action(&app, &chrome, surface, |app| {
                app.toggle_extension_activity_visibility(&entry);
            });
        }));
    }
    menu = menu.separator();

    let positions = [
        (
            ActivityBarPosition::Default,
            label("activity.position.default"),
        ),
        (ActivityBarPosition::Top, label("activity.position.top")),
        (
            ActivityBarPosition::Bottom,
            label("activity.position.bottom"),
        ),
        (
            ActivityBarPosition::Hidden,
            label("activity.position.hidden"),
        ),
    ];
    let current_position = model.position;
    let position_app = Rc::clone(app);
    let position_chrome = chrome.clone();
    menu = menu.item(MenuItem::submenu(label("activity.position"), move || {
        let mut submenu = Menu::new();
        for (position, text) in positions.clone() {
            let (app, chrome) = (Rc::clone(&position_app), position_chrome.clone());
            submenu = submenu.item(check(text, position == current_position).on_select(
                move || {
                    run_app_action(&app, &chrome, surface, |app| {
                        app.set_activity_bar_position(position);
                    });
                },
            ));
        }
        submenu
    }));

    let sizes = [
        (ActivityBarSize::Default, label("activity.size.default")),
        (ActivityBarSize::Compact, label("activity.size.compact")),
    ];
    let current_size = model.size;
    let size_app = Rc::clone(app);
    let size_chrome = chrome.clone();
    menu = menu.item(MenuItem::submenu(label("activity.size"), move || {
        let mut submenu = Menu::new();
        for (size, text) in sizes.clone() {
            let (app, chrome) = (Rc::clone(&size_app), size_chrome.clone());
            submenu = submenu.item(check(text, size == current_size).on_select(move || {
                run_app_action(&app, &chrome, surface, |app| {
                    app.set_activity_bar_size(size)
                });
            }));
        }
        submenu
    }));

    let (side_app, side_chrome) = (Rc::clone(app), chrome.clone());
    menu.item(
        check(label("activity.move_sidebar_right"), model.sidebar_right).on_select(move || {
            run_app_action(&side_app, &side_chrome, surface, |app| {
                app.toggle_primary_sidebar_side();
            });
        }),
    )
}

/// Turns a pointer position inside the bar into the viewport's physical pixels.
fn viewport_point(chrome: &ChromeState, event: &PointerEvent) -> Option<(f32, f32)> {
    chrome.activity_bar.with(|view| {
        view.as_ref().map(|view| {
            (
                (view.bar.x + event.local.x) * view.scale,
                (view.bar.y + event.local.y) * view.scale,
            )
        })
    })
}

/// Hands a pointer event in the bar to Graphite's bar logic.
fn forward_pointer(
    app: &Rc<RefCell<crate::App>>,
    chrome: &ChromeState,
    surface: GpuSurfaceHandle,
    event: &PointerEvent,
    handle: impl FnOnce(&mut crate::App, f32, f32) -> bool,
) {
    let Some((x, y)) = viewport_point(chrome, event) else {
        return;
    };
    if let Ok(mut app) = app.try_borrow_mut() {
        app.mouse = winit::dpi::PhysicalPosition::new(f64::from(x), f64::from(y));
        if handle(&mut app, x, y) {
            chrome.sync_from_app(&app);
            surface.request_redraw();
        }
    }
}

pub(crate) fn build_activity_bar(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Element {
    let view = chrome.activity_bar;
    let hovered: Signal<Option<String>> = signal(None);
    let rect = move || {
        view.with(|view| view.as_ref().map(|view| view.bar))
            .unwrap_or_default()
    };

    let contents = {
        let (app, chrome) = (Rc::clone(&app), chrome.clone());
        let refocus = Refocus::default();
        dynamic(move || match view.get() {
            Some(view) => bar_contents(&view, &app, &chrome, surface, hovered, &refocus),
            None => vitral::view::empty(),
        })
        .width(Length::Percent(1.0))
        .height(Length::Percent(1.0))
    };
    let bar_label = app
        .try_borrow()
        .map(|app| app.t("activity.bar").to_owned())
        .unwrap_or_default();
    let bar = container(contents)
        .width(Length::Percent(1.0))
        .height(Length::Percent(1.0))
        .background(palette::activity_bar)
        .semantics(Semantics::new(Role::TabList).label(bar_label));

    let menu_app = Rc::clone(&app);
    let menu_chrome = chrome.clone();
    let (down_app, down_chrome) = (Rc::clone(&app), chrome.clone());
    let (move_app, move_chrome) = (Rc::clone(&app), chrome.clone());
    let (up_app, up_chrome) = (Rc::clone(&app), chrome.clone());
    context_menu(bar, move || {
        context_menu_items(&menu_app, &menu_chrome, surface)
    })
    .absolute(move || {
        let rect = rect();
        Inset {
            top: Some(rect.y),
            left: Some(rect.x),
            right: None,
            bottom: None,
        }
    })
    .width(move || Length::Px(rect().width))
    .height(move || Length::Px(rect().height))
    .hidden(move || view.with(Option::is_none))
    .on_pointer_down(move |event| {
        if event.button == Some(MouseButton::Left) {
            forward_pointer(&down_app, &down_chrome, surface, event, |app, x, y| {
                app.bar_drag_mouse_down(x, y)
            });
        }
    })
    .on_pointer_move(move |event| {
        forward_pointer(&move_app, &move_chrome, surface, event, |app, x, y| {
            app.bar_drag.is_some() && app.bar_drag_pointer_moved(x, y)
        });
    })
    .on_pointer_up(move |event| {
        if event.button == Some(MouseButton::Left) {
            forward_pointer(&up_app, &up_chrome, surface, event, |app, x, y| {
                app.bar_drag.is_some() && app.bar_drag_mouse_up(x, y)
            });
        }
    })
}

/// The pill that follows the pointer while a bar item is dragged.
pub(crate) fn build_drag_ghost(chrome: ChromeState) -> Element {
    let ghost = chrome.drag_ghost;
    let scale = chrome.scale;
    let rect = move || {
        ghost
            .with(|ghost| ghost.as_ref().map(|ghost| ghost.rect))
            .unwrap_or_default()
    };
    let foreground = || color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::TEXT, 0x1e1e1e));
    let pill = dynamic(move || {
        let Some(ghost) = ghost.get() else {
            return vitral::view::empty();
        };
        let pad = crate::PAD / scale.get().max(0.5);
        let icon = match ghost.icon {
            Some(glyph) => icons::glyph(glyph, ghost.icon_size, foreground()),
            None => text(ghost.label.chars().next().unwrap_or('?').to_string()).color(foreground()),
        };
        row((icon, text(ghost.label.clone()).color(foreground())))
            .align_items(Align::Center)
            .gap(pad * 0.6)
            .padding(Edges::new(0.0, 0.0, 0.0, pad))
            .width(Length::Percent(1.0))
            .height(Length::Percent(1.0))
    });
    pill.absolute(move || {
        let rect = rect();
        Inset {
            top: Some(rect.y),
            left: Some(rect.x),
            right: None,
            bottom: None,
        }
    })
    .width(move || Length::Px(rect().width))
    .height(move || Length::Px(rect().height))
    .hidden(move || ghost.with(Option::is_none))
    .background(|| color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::ACTIVE_ROW, 0xd6ebff)))
    .border(|| Border::new(1.0, palette::accent()))
}

#[cfg(test)]
mod tests {
    use super::bitmap_pixels;
    use super::*;
    use vitral::prelude::FocusHandle;
    use vitral::view::Role;
    use vitral_testing::TestHarness;

    /// An app showing the native activity bar in a harness, with a focusable area standing in
    /// for the editor surface.
    fn harness() -> (
        crate::test_support::TempDir,
        Rc<RefCell<crate::App>>,
        TestHarness,
    ) {
        let dir = crate::test_support::TempDir::new();
        let mut app = crate::App::new_with_options(dir.path().to_path_buf(), None, true);
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 1.0;
        app.viewport_metrics = Some((1000.0, 700.0, 20.0, 9.0));
        let app = Rc::new(RefCell::new(app));
        let chrome = ChromeState::new();
        chrome.sync_from_app(&app.borrow());
        let view_app = Rc::clone(&app);
        let ui = TestHarness::new(1000.0, 700.0, move || {
            vitral::prelude::provide_look(super::super::look::graphite_look());
            container((
                container(vitral::view::empty())
                    .focus(FocusHandle::new())
                    .width(Length::Percent(1.0))
                    .height(Length::Percent(1.0)),
                build_activity_bar(view_app, chrome, GpuSurfaceHandle::new()),
            ))
            .width(Length::Percent(1.0))
            .height(Length::Percent(1.0))
        });
        (dir, app, ui)
    }

    #[test]
    fn the_items_are_tabs_the_keyboard_opens_and_shift_f10_opens_the_bar_menu() {
        use crate::app::activity_bar::Activity;
        let (_dir, app, mut ui) = harness();
        let items = app.borrow().activity_bar_view().expect("the bar").items;
        let tabs = ui.all_by_role(Role::Tab);
        assert_eq!(tabs.len(), items.len());
        assert!(!ui.all_by_role(Role::TabList).is_empty());
        let scm = items
            .iter()
            .find(|item| item.key.contains("scm") || item.key.contains("source"))
            .expect("a Source Control item");
        assert_ne!(app.borrow().active_activity(), Activity::SourceControl);

        ui.focus_role(Role::Tab, &scm.label);
        ui.press("Enter");
        assert_eq!(app.borrow().active_activity(), Activity::SourceControl);

        ui.press("Shift+F10");
        assert!(
            !ui.all_by_role(Role::Menu).is_empty(),
            "the bar's menu opened"
        );
    }

    #[test]
    fn the_gear_and_profile_buttons_are_named_and_open_their_menus_from_the_keyboard() {
        let (_dir, app, mut ui) = harness();
        let gear = app.borrow().t("settings_menu.gear_label").to_owned();
        let profile = app.borrow().profile_button_accessible_label();
        assert!(ui
            .all_by_role(Role::Button)
            .iter()
            .any(|node| node.name == gear));
        assert!(ui
            .all_by_role(Role::Button)
            .iter()
            .any(|node| node.name == profile));

        ui.focus_role(Role::Button, &gear);
        ui.press("Enter");
        let palette = app.borrow().t("settings_menu.command_palette").to_owned();
        assert!(
            !ui.all_by_role(Role::Menu).is_empty(),
            "the settings menu opened"
        );
        assert!(ui.has_text(&palette));
        assert!(
            app.borrow().settings_menu.is_none(),
            "Graphite's own menu stays closed"
        );
        ui.press("Escape");
        assert!(ui.all_by_role(Role::Menu).is_empty());

        ui.focus_role(Role::Button, &profile);
        ui.press("Enter");
        assert!(
            !ui.all_by_role(Role::Menu).is_empty(),
            "the profile menu opened"
        );
        assert!(app.borrow().profile_menu.is_none());
    }

    #[test]
    fn tinted_icons_become_white_alpha_masks() {
        let source = [200, 80, 10, 128, 0, 0, 0, 0];
        assert_eq!(
            bitmap_pixels(&source, true),
            vec![255, 255, 255, 128, 255, 255, 255, 0]
        );
        assert_eq!(bitmap_pixels(&source, false), source.to_vec());
    }
}
