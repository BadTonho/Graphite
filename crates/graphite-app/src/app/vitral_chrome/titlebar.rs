//! Native title bar, laid out by Graphite's own title bar layout: the icon, the top-level
//! menus (with More for those that do not fit), Back and Forward, the search field, the layout
//! buttons, the update, Return to Review and mode buttons, and the window controls.

use super::look::palette;
use super::pressable::{pressable, Pressable};
use super::{icons, menus, run_app_action, ChromeState};
use crate::app::menus::menu_bar::{ChromeRect, TitlebarGeometry, WorkbenchMenu};
use crate::app::vitral_bridge::VitralBridge;
use crate::app::vitral_theme_adapter::color_from_hex_u32;
use crate::app::window::titlebar_layout_controls::{LayoutControl, LAYOUT_CONTROLS};
use std::cell::RefCell;
use std::rc::Rc;
use vitral::core::{Bitmap, Border, Color, Edges, Point};
use vitral::layout::{Align, Inset, Justify, Length};
use vitral::prelude::{
    bitmap, container, dynamic, menu_button, menu_popup, row, signal, text, CursorIcon, Element,
    GpuSurfaceHandle, Menu, MenuItem, Signal, View, WindowHandle,
};
use vitral::reactive::on_cleanup;
use vitral::view::{IntoText, OutsidePress, Overlay, OverlayAlign, Placement, Side};
use vitral::widgets::ButtonParts;

/// Background of a hovered window close button.
const CLOSE_HOVER: u32 = 0xc42b1c;

type Pick = fn(&TitlebarGeometry) -> Option<ChromeRect>;

/// Places `element` at the rectangle `pick` finds in the title bar geometry, hiding it while
/// there is none.
fn place(geometry: Signal<TitlebarGeometry>, pick: Pick, element: Element) -> Element {
    place_with(geometry, pick, element)
}

fn place_with(
    geometry: Signal<TitlebarGeometry>,
    pick: impl Fn(&TitlebarGeometry) -> Option<ChromeRect> + Copy + 'static,
    element: Element,
) -> Element {
    let rect = move || geometry.with(|geometry| pick(geometry)).unwrap_or_default();
    element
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
        .hidden(move || geometry.with(|geometry| pick(geometry)).is_none())
}

/// `rect`, unless the title bar had no room for it.
fn shown(rect: ChromeRect) -> Option<ChromeRect> {
    (rect.width > 0.0).then_some(rect)
}

/// Tracks whether the pointer is over `element` in `hovered`.
fn hoverable(element: Element, hovered: Signal<bool>) -> Element {
    element
        .on_pointer_enter(move |_| hovered.set(true))
        .on_pointer_leave(move |_| hovered.set(false))
}

/// Makes `element` fill its parent.
fn fill(element: Element) -> Element {
    element
        .width(Length::Percent(1.0))
        .height(Length::Percent(1.0))
}

/// A box filling its slot, centering `content`.
fn centered(content: Element) -> Element {
    row(content)
        .align_items(Align::Center)
        .justify(Justify::Center)
        .width(Length::Percent(1.0))
        .height(Length::Percent(1.0))
}

/// A tooltip under the title bar, shown while `open`.
fn tooltip(open: Signal<bool>, label: impl Fn() -> String + 'static) -> Overlay {
    Overlay::new(open, move || {
        container(text(label()).color(palette::text))
            .padding(Edges::symmetric(4.0, 6.0))
            .background(palette::sidebar)
            .border(|| Border::new(1.0, palette::border()))
    })
    .placement(Placement::new(Side::Bottom, OverlayAlign::Center).offset(4.0))
    .outside_press(OutsidePress::PassThrough)
}

/// The skin of a top-level menu: its label `8` pixels in, on the hover color while the
/// pointer is over it or its menu is open.
fn menu_title_skin(open: Signal<bool>) -> impl Fn(ButtonParts) -> Element + 'static {
    move |parts: ButtonParts| {
        let state = parts.state;
        container(
            row(parts.content)
                .align_items(Align::Center)
                .padding(Edges::new(0.0, 0.0, 0.0, 8.0))
                .width(Length::Percent(1.0))
                .height(Length::Percent(1.0))
                .color(palette::text)
                .background(move || {
                    if open.get() {
                        palette::selected()
                    } else if state.is_hovered() {
                        palette::hover()
                    } else {
                        Color::TRANSPARENT
                    }
                }),
        )
        .padding(Edges::symmetric(1.0, 0.0))
        .width(Length::Percent(1.0))
        .height(Length::Percent(1.0))
        .cursor(CursorIcon::Default)
    }
}

fn build_menu(
    menu: WorkbenchMenu,
    app: &Rc<RefCell<crate::App>>,
    chrome: &ChromeState,
    surface: GpuSurfaceHandle,
) -> Menu {
    let (app, chrome) = (Rc::clone(app), chrome.clone());
    match menu {
        WorkbenchMenu::File => menus::build_file_menu(app, chrome, surface),
        WorkbenchMenu::Edit => menus::build_edit_menu(app, chrome, surface),
        WorkbenchMenu::Selection => menus::build_selection_menu(app, chrome, surface),
        WorkbenchMenu::View => menus::build_view_menu(app, chrome, surface),
        WorkbenchMenu::Go => menus::build_go_menu(app, chrome, surface),
        WorkbenchMenu::Run => menus::build_run_menu(app, chrome, surface),
        WorkbenchMenu::Terminal => menus::build_terminal_menu(app, chrome, surface),
        WorkbenchMenu::Help => menus::build_help_menu(app, chrome, surface),
        WorkbenchMenu::More => {
            let overflowed = chrome.titlebar.get_untracked().overflowed;
            let mut more = Menu::new();
            for hidden in overflowed {
                let label = app
                    .try_borrow()
                    .map(|app| app.t(hidden.label_key()).to_owned())
                    .unwrap_or_default();
                let (app, chrome) = (Rc::clone(&app), chrome.clone());
                more = more.item(MenuItem::submenu(label, move || {
                    build_menu(hidden, &app, &chrome, surface)
                }));
            }
            more
        }
    }
}

fn top_level_menu(
    menu: WorkbenchMenu,
    label: String,
    app: &Rc<RefCell<crate::App>>,
    chrome: &ChromeState,
    surface: GpuSurfaceHandle,
) -> Element {
    let open = signal(false);
    let (app, menu_chrome) = (Rc::clone(app), chrome.clone());
    let button = menu_button(text(label), move || {
        open.set(true);
        on_cleanup(move || {
            if open.is_alive() {
                open.set(false);
            }
        });
        build_menu(menu, &app, &menu_chrome, surface)
    })
    .placement(Placement::new(Side::Bottom, OverlayAlign::Start).offset(0.0))
    .skin(menu_title_skin(open))
    .into_element();
    place_with(
        chrome.titlebar,
        move |geometry| {
            geometry
                .menus
                .iter()
                .find(|(item, _)| *item == menu)
                .map(|(_, rect)| *rect)
        },
        button,
    )
}

/// A flat button on the title bar background that takes the hover color under the pointer.
fn flat_button(
    content: impl Fn(bool) -> Element + 'static,
    label: impl IntoText,
    on_click: impl Fn() + 'static,
    hover_color: fn() -> Color,
) -> Element {
    let hovered = signal(false);
    hoverable(
        pressable(
            container(fill(dynamic(move || centered(content(hovered.get())))))
                .width(Length::Percent(1.0))
                .height(Length::Percent(1.0))
                .background(move || {
                    if hovered.get() {
                        hover_color()
                    } else {
                        Color::TRANSPARENT
                    }
                }),
            label,
            on_click,
        ),
        hovered,
    )
}

pub(crate) fn build_titlebar(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    _bridge: VitralBridge,
    window: WindowHandle,
    surface: GpuSurfaceHandle,
) -> impl View {
    let geometry = chrome.titlebar;
    let scale = chrome.scale;
    let label = |key: &str| {
        app.try_borrow()
            .map(|app| app.t(key).to_owned())
            .unwrap_or_default()
    };

    let mut parts: Vec<Element> = Vec::new();

    // The empty title bar moves the window, and a double click maximizes it.
    let drag_window = window.clone();
    parts.push(
        container(vitral::view::empty())
            .absolute(Inset {
                top: Some(0.0),
                left: Some(0.0),
                right: Some(0.0),
                bottom: Some(0.0),
            })
            .on_pointer_down(move |event| {
                if event.click_count >= 2 {
                    drag_window.toggle_maximized();
                } else {
                    drag_window.drag_window();
                }
            }),
    );
    // The line under the title bar.
    parts.push(
        container(vitral::view::empty())
            .absolute(Inset {
                top: None,
                left: Some(0.0),
                right: Some(0.0),
                bottom: Some(0.0),
            })
            .height(Length::Px(1.0))
            .background(palette::border),
    );

    if let Ok(logo) = Bitmap::from_rgba8(
        crate::branding::ICON_SIZE,
        crate::branding::ICON_SIZE,
        crate::branding::icon_rgba_bytes().to_vec(),
    ) {
        parts.push(place(
            geometry,
            |geometry| (geometry.icon.width > 0.0).then_some(geometry.icon),
            bitmap(logo)
                .width(Length::Percent(1.0))
                .height(Length::Percent(1.0))
                .semantics_hidden(),
        ));
    }

    for menu in WorkbenchMenu::ALL.into_iter().chain([WorkbenchMenu::More]) {
        parts.push(top_level_menu(
            menu,
            label(menu.label_key()),
            &app,
            &chrome,
            surface,
        ));
    }

    // Back and Forward.
    for (pick, glyph, name, enabled, command) in [
        (
            (|geometry: &TitlebarGeometry| shown(geometry.back)) as Pick,
            "←",
            label("command_center.back"),
            chrome.can_go_back,
            "workbench.action.navigateBack",
        ),
        (
            (|geometry: &TitlebarGeometry| shown(geometry.forward)) as Pick,
            "→",
            label("command_center.forward"),
            chrome.can_go_forward,
            "workbench.action.navigateForward",
        ),
    ] {
        let (app, chrome) = (Rc::clone(&app), chrome.clone());
        parts.push(place(
            geometry,
            pick,
            flat_button(
                move |_| {
                    text(glyph)
                        .color(move || {
                            if enabled.get() {
                                palette::text()
                            } else {
                                palette::dim()
                            }
                        })
                        .into_element()
                },
                name,
                move || {
                    run_app_action(&app, &chrome, surface, |app| app.run_ui_command(command));
                },
                palette::selected,
            ),
        ));
    }

    // The search field.
    {
        let hovered = signal(false);
        let center = chrome.command_center;
        let name = label("command_center.accessible_label");
        let (app, chrome) = (Rc::clone(&app), chrome.clone());
        parts.push(place(
            geometry,
            |geometry| shown(geometry.search_field),
            hoverable(
                pressable(
                    container(
                        text(move || center.with(|center| center.text.clone())).color(move || {
                            if center.with(|center| center.placeholder) {
                                palette::dim()
                            } else {
                                palette::text()
                            }
                        }),
                    )
                    .align_items(Align::Center)
                    .padding(Edges::new(0.0, 8.0, 0.0, 8.0))
                    .clip()
                    .background(palette::sidebar)
                    .border(move || {
                        let color = if center.with(|center| center.active) {
                            palette::accent()
                        } else if hovered.get() {
                            palette::dim()
                        } else {
                            palette::border()
                        };
                        Border::new(1.0, color)
                    }),
                    name,
                    move || {
                        run_app_action(&app, &chrome, surface, |app| app.open_command_center());
                    },
                ),
                hovered,
            ),
        ));
    }

    // The layout buttons, which AI mode hides.
    for (index, control) in LAYOUT_CONTROLS.into_iter().enumerate() {
        let active = match control {
            LayoutControl::Customize => None,
            LayoutControl::PrimarySidebar => Some(chrome.primary_sidebar_visible),
            LayoutControl::Panel => Some(chrome.panel_visible),
            LayoutControl::SecondarySidebar => Some(chrome.secondary_sidebar_visible),
        };
        let ai_mode = chrome.ai_mode_active;
        let pick = move |geometry: &TitlebarGeometry| {
            geometry
                .layout_controls
                .get(index)
                .map(|(_, rect)| *rect)
                .filter(|_| !ai_mode.get())
        };
        let hovered = signal(false);
        let tip = label(control.tooltip_key());
        let icon = move || {
            let is_active = active.is_some_and(|active| active.get());
            let background = if hovered.get() {
                palette::hover()
            } else {
                palette::sidebar()
            };
            icons::layout_control(control, is_active, palette::text(), background, scale.get())
        };
        let button = if control == LayoutControl::Customize {
            let (app, chrome) = (Rc::clone(&app), chrome.clone());
            menu_button(fill(dynamic(icon)), move || {
                menus::build_view_menu(Rc::clone(&app), chrome.clone(), surface)
            })
            .accessible_label(tip.clone())
            .placement(Placement::new(Side::Bottom, OverlayAlign::Start).offset(0.0))
            .skin(move |parts: ButtonParts| {
                container(
                    row(parts.content)
                        .width(Length::Percent(1.0))
                        .height(Length::Percent(1.0)),
                )
                .width(Length::Percent(1.0))
                .height(Length::Percent(1.0))
                .background(move || {
                    if hovered.get() {
                        palette::hover()
                    } else {
                        palette::sidebar()
                    }
                })
            })
            .into_element()
        } else {
            let (app, chrome) = (Rc::clone(&app), chrome.clone());
            pressable(
                container(fill(dynamic(icon)))
                    .width(Length::Percent(1.0))
                    .height(Length::Percent(1.0))
                    .background(move || {
                        if hovered.get() {
                            palette::hover()
                        } else {
                            palette::sidebar()
                        }
                    }),
                tip.clone(),
                move || {
                    run_app_action(&app, &chrome, surface, |app| {
                        app.run_ui_command(control.command());
                    });
                },
            )
        };
        parts.push(place_with(
            geometry,
            pick,
            hoverable(button, hovered).overlay(tooltip(hovered, move || tip.clone())),
        ));
    }

    // The layout menu Customize Layout opens under the Customize button.
    {
        let (app, chrome) = (Rc::clone(&app), chrome.clone());
        let open = chrome.customize_menu;
        let below_customize = move || {
            geometry.with(|geometry| {
                geometry
                    .layout_controls
                    .iter()
                    .find(|(control, _)| *control == LayoutControl::Customize)
                    .map_or(Point::new(0.0, 0.0), |(_, rect)| {
                        Point::new(rect.x, rect.y + rect.height)
                    })
            })
        };
        parts.push(
            container(
                menu_popup(open, vitral::view::empty(), move || {
                    menus::build_view_menu(Rc::clone(&app), chrome.clone(), surface)
                })
                .at_point(below_customize),
            )
            .absolute(|| Inset {
                top: Some(0.0),
                left: Some(0.0),
                right: None,
                bottom: None,
            })
            .width(Length::Px(0.0))
            .height(Length::Px(0.0))
            .into_element(),
        );
    }

    // The update button, while an update is available, downloading or ready.
    {
        let hovered = signal(false);
        let update = chrome.update_button;
        let (app, chrome) = (Rc::clone(&app), chrome.clone());
        parts.push(place(
            geometry,
            |geometry| geometry.update_button,
            hoverable(
                container(centered(
                    text(move || {
                        update.with(|button| {
                            button
                                .as_ref()
                                .map(|button| button.label.clone())
                                .unwrap_or_default()
                        })
                    })
                    .color(Color::WHITE)
                    .into_element(),
                ))
                .background(move || {
                    update.with(|button| {
                        button.as_ref().map_or(Color::TRANSPARENT, |button| {
                            color_from_hex_u32(if hovered.get() {
                                button.hover
                            } else {
                                button.background
                            })
                        })
                    })
                })
                .into_element()
                .pressable(
                    move || {
                        update.with(|button| {
                            button
                                .as_ref()
                                .map(|button| button.tooltip.clone())
                                .unwrap_or_default()
                        })
                    },
                    move || {
                        run_app_action(&app, &chrome, surface, |app| {
                            app.click_titlebar_update_button();
                        });
                    },
                ),
                hovered,
            )
            .overlay(tooltip(hovered, move || {
                update.with(|button| {
                    button
                        .as_ref()
                        .map(|button| button.tooltip.clone())
                        .unwrap_or_default()
                })
            })),
        ));
    }

    // Return to Review and the Editor / AI mode button.
    for (pick, caption, command) in [
        (
            (|geometry: &TitlebarGeometry| geometry.return_button) as Pick,
            chrome.return_label,
            "graphite.workbench.returnToReview",
        ),
        (
            (|geometry: &TitlebarGeometry| Some(geometry.mode_button)) as Pick,
            chrome.mode_label,
            "graphite.workbench.toggleMode",
        ),
    ] {
        let hovered = signal(false);
        let (app, chrome) = (Rc::clone(&app), chrome.clone());
        parts.push(place(
            geometry,
            pick,
            hoverable(
                container(centered(
                    text(move || caption.get())
                        .color(palette::text)
                        .into_element(),
                ))
                .clip()
                .background(move || {
                    if hovered.get() {
                        palette::selected()
                    } else {
                        palette::sidebar()
                    }
                })
                .border(|| Border::new(1.0, palette::border()))
                .into_element()
                .pressable(
                    move || caption.get(),
                    move || {
                        run_app_action(&app, &chrome, surface, |app| app.run_ui_command(command));
                    },
                ),
                hovered,
            ),
        ));
    }

    // The window controls.
    let minimize_window = window.clone();
    parts.push(place(
        geometry,
        |geometry| Some(geometry.minimize),
        flat_button(
            move |_| icons::minimize(palette::text(), scale.get()),
            label("titlebar.minimize"),
            move || minimize_window.minimize(),
            palette::hover,
        ),
    ));
    let maximize_window = window.clone();
    let maximized = chrome.maximized;
    parts.push(place(
        geometry,
        |geometry| Some(geometry.maximize),
        flat_button(
            move |hovered| {
                let background = if hovered {
                    palette::hover()
                } else {
                    palette::sidebar()
                };
                icons::maximize(maximized.get(), palette::text(), background, scale.get())
            },
            {
                let (maximize, restore) = (label("titlebar.maximize"), label("titlebar.restore"));
                move || {
                    if maximized.get() {
                        restore.clone()
                    } else {
                        maximize.clone()
                    }
                }
            },
            move || maximize_window.toggle_maximized(),
            palette::hover,
        ),
    ));
    {
        let (app, chrome) = (Rc::clone(&app), chrome.clone());
        parts.push(place(
            geometry,
            |geometry| Some(geometry.close),
            flat_button(
                |_| text("×").color(palette::text).into_element(),
                label("titlebar.close"),
                move || {
                    run_app_action(&app, &chrome, surface, |app| {
                        app.run_ui_command("workbench.action.quit");
                    });
                },
                || color_from_hex_u32(CLOSE_HOVER),
            ),
        ));
    }

    container(parts)
        .width(Length::Percent(1.0))
        .height(move || Length::Px(geometry.with(|geometry| geometry.height)))
        .shrink(0.0)
        .background(palette::sidebar)
        // A click on the title bar, outside its menus and fields, leaves the keys with the
        // editor.
        .focus_on_click(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vitral::view::Role;
    use vitral_testing::TestHarness;

    #[test]
    fn customize_layout_opens_the_layout_menu_under_its_button() {
        let dir = crate::test_support::TempDir::new();
        let mut app = crate::App::new_with_options(dir.path().to_path_buf(), None, true);
        app.sidebar_scale_factor = 1.0;
        app.viewport_metrics = Some((1200.0, 760.0, 20.0, 9.0));
        let app = Rc::new(RefCell::new(app));
        let chrome = ChromeState::new();
        chrome.sync_from_app(&app.borrow());
        let (view_app, view_chrome) = (Rc::clone(&app), chrome.clone());
        let mut ui = TestHarness::new(1200.0, 760.0, move || {
            vitral::prelude::provide_look(super::super::look::graphite_look());
            build_titlebar(
                Rc::clone(&view_app),
                view_chrome.clone(),
                VitralBridge::new(graphite_i18n::Language::fallback(), "Graphite", "Dark+"),
                vitral::prelude::use_window(),
                GpuSurfaceHandle::new(),
            )
        });
        assert!(ui.all_by_role(Role::Menu).is_empty());

        app.borrow_mut()
            .run_ui_command("workbench.action.customizeLayout");
        chrome.sync_from_app(&app.borrow());

        assert!(
            !ui.all_by_role(Role::Menu).is_empty(),
            "the layout menu opened"
        );
        let appearance = app.borrow().t("view.appearance").to_owned();
        assert!(ui.has_text(&appearance));
    }
}
