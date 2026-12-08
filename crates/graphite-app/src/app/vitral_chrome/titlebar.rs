//! Native Vitral titlebar: Graphite logo, all 8 localized live dropdown menus (1:1 parity
//! with Graphite's menu models), navigation arrows, Command Center search bar, SVG layout
//! controls, AI mode toggle, window drag/double-click maximize, and window controls.

use super::{icons, menus, ChromeState};
use crate::app::vitral_bridge::VitralBridge;
use crate::app::vitral_theme_adapter::color_from_hex_u32;
use crate::app::window::theme::Theme as GraphiteTheme;
use std::cell::RefCell;
use std::rc::Rc;
use vitral::core::{Bitmap, Border, Color};
use vitral::layout::{Align, Justify, Length};
use vitral::prelude::{
    bitmap, container, dynamic, menu_button, row, text, use_theme, CursorIcon, Edges,
    GpuSurfaceHandle, View, WindowHandle,
};
use vitral::widgets::{button, Emphasis};

pub(crate) const TITLEBAR_HEIGHT: f32 = 34.0;

fn run_app_action(
    app: &Rc<RefCell<crate::App>>,
    chrome: &ChromeState,
    surface: GpuSurfaceHandle,
    action: impl FnOnce(&mut crate::App),
) {
    if let Ok(mut guard) = app.try_borrow_mut() {
        action(&mut guard);
        chrome.sync_from_app(&guard);
        surface.request_redraw();
    }
}

pub(crate) fn build_titlebar(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    bridge: VitralBridge,
    window: WindowHandle,
    surface: GpuSurfaceHandle,
) -> impl View {
    let theme = use_theme();

    let file_label = bridge.translate("menubar.file", "File");
    let edit_label = bridge.translate("menubar.edit", "Edit");
    let selection_label = bridge.translate("menubar.selection", "Selection");
    let view_label = bridge.translate("menubar.view", "View");
    let go_label = bridge.translate("menubar.go", "Go");
    let run_label = bridge.translate("menubar.run", "Run");
    let terminal_label = bridge.translate("menubar.terminal", "Terminal");
    let help_label = bridge.translate("menubar.help", "Help");
    let search_placeholder = bridge.translate(
        "command_center.placeholder",
        "Search files, commands, symbols...",
    );
    let ai_label = bridge.translate("workbench.mode.ai", "AI");

    let logo = Bitmap::from_rgba8(
        crate::branding::ICON_SIZE,
        crate::branding::ICON_SIZE,
        crate::branding::icon_rgba_bytes().to_vec(),
    )
    .ok();

    let logo_el = match logo {
        Some(bmp) => bitmap(bmp).width(Length::Px(18.0)).height(Length::Px(18.0)),
        None => vitral::view::empty()
            .width(Length::Px(18.0))
            .height(Length::Px(18.0)),
    };

    let a_file = Rc::clone(&app);
    let c_file = chrome.clone();
    let a_edit = Rc::clone(&app);
    let c_edit = chrome.clone();
    let a_sel = Rc::clone(&app);
    let c_sel = chrome.clone();
    let a_view = Rc::clone(&app);
    let c_view = chrome.clone();
    let a_go = Rc::clone(&app);
    let c_go = chrome.clone();
    let a_run = Rc::clone(&app);
    let c_run = chrome.clone();
    let a_term = Rc::clone(&app);
    let c_term = chrome.clone();
    let a_help = Rc::clone(&app);
    let c_help = chrome.clone();

    let a_back = Rc::clone(&app);
    let c_back = chrome.clone();
    let a_fwd = Rc::clone(&app);
    let c_fwd = chrome.clone();
    let a_search = Rc::clone(&app);
    let c_search = chrome.clone();
    let a_cust = Rc::clone(&app);
    let c_cust = chrome.clone();
    let a_prim = Rc::clone(&app);
    let c_prim = chrome.clone();
    let a_panel = Rc::clone(&app);
    let c_panel = chrome.clone();
    let a_sec = Rc::clone(&app);
    let c_sec = chrome.clone();
    let a_ai = Rc::clone(&app);
    let c_ai = chrome.clone();
    let a_quit = Rc::clone(&app);
    let c_quit = chrome.clone();

    let w_drag = window.clone();
    let w_min = window.clone();
    let w_max = window.clone();

    let primary_sig = chrome.primary_sidebar_visible;
    let panel_sig = chrome.panel_visible;
    let secondary_sig = chrome.secondary_sidebar_visible;
    let ai_sig = chrome.ai_mode_active;

    row((
        // Left: Graphite icon + all 8 localized live dropdown menus
        row((
            container(logo_el).padding(Edges::symmetric(0.0, 6.0)),
            menu_button(file_label, move || {
                menus::build_file_menu(Rc::clone(&a_file), c_file.clone(), surface)
            })
            .emphasis(Emphasis::Subtle),
            menu_button(edit_label, move || {
                menus::build_edit_menu(Rc::clone(&a_edit), c_edit.clone(), surface)
            })
            .emphasis(Emphasis::Subtle),
            menu_button(selection_label, move || {
                menus::build_selection_menu(Rc::clone(&a_sel), c_sel.clone(), surface)
            })
            .emphasis(Emphasis::Subtle),
            menu_button(view_label, move || {
                menus::build_view_menu(Rc::clone(&a_view), c_view.clone(), surface)
            })
            .emphasis(Emphasis::Subtle),
            menu_button(go_label, move || {
                menus::build_go_menu(Rc::clone(&a_go), c_go.clone(), surface)
            })
            .emphasis(Emphasis::Subtle),
            menu_button(run_label, move || {
                menus::build_run_menu(Rc::clone(&a_run), c_run.clone(), surface)
            })
            .emphasis(Emphasis::Subtle),
            menu_button(terminal_label, move || {
                menus::build_terminal_menu(Rc::clone(&a_term), c_term.clone(), surface)
            })
            .emphasis(Emphasis::Subtle),
            menu_button(help_label, move || {
                menus::build_help_menu(Rc::clone(&a_help), c_help.clone(), surface)
            })
            .emphasis(Emphasis::Subtle),
        ))
        .align_items(Align::Center)
        .gap(1.0),
        // Center: draggable area + Back/Forward + Command Center search bar
        row((
            button(icons::nav_back())
                .emphasis(Emphasis::Subtle)
                .on_click(move || {
                    run_app_action(&a_back, &c_back, surface, |app| {
                        app.run_ui_command("workbench.action.navigateBack");
                    });
                }),
            button(icons::nav_forward())
                .emphasis(Emphasis::Subtle)
                .on_click(move || {
                    run_app_action(&a_fwd, &c_fwd, surface, |app| {
                        app.run_ui_command("workbench.action.navigateForward");
                    });
                }),
            container(
                text(search_placeholder)
                    .font_size(12.5)
                    .color(move || theme.get().colors.muted_text),
            )
            .width(Length::Px(380.0))
            .height(Length::Px(24.0))
            .padding(Edges::symmetric(0.0, 10.0))
            .align_items(Align::Center)
            .cursor(CursorIcon::Pointer)
            .background(move || theme.get().colors.surface)
            .border(move || Border::new(1.0, theme.get().colors.border))
            .corner_radius(4.0)
            .on_click(move |_| {
                run_app_action(&a_search, &c_search, surface, |app| {
                    app.open_command_center();
                });
            }),
        ))
        .grow(1.0)
        .align_items(Align::Center)
        .justify(Justify::Center)
        .gap(4.0)
        .on_pointer_down(move |event| {
            if event.click_count >= 2 {
                w_drag.toggle_maximized();
            } else {
                w_drag.drag_window();
            }
        }),
        // Right: SVG layout controls + AI mode button + window controls
        row((
            menu_button(icons::layout_customize(), move || {
                menus::build_view_menu(Rc::clone(&a_cust), c_cust.clone(), surface)
            })
            .emphasis(Emphasis::Subtle),
            button(dynamic(move || {
                icons::layout_primary_sidebar(primary_sig.get())
            }))
            .emphasis(Emphasis::Subtle)
            .on_click(move || {
                run_app_action(&a_prim, &c_prim, surface, |app| {
                    app.run_ui_command("graphite.layout.togglePrimarySidebar");
                });
            }),
            button(dynamic(move || icons::layout_bottom_panel(panel_sig.get())))
                .emphasis(Emphasis::Subtle)
                .on_click(move || {
                    run_app_action(&a_panel, &c_panel, surface, |app| {
                        app.run_ui_command("graphite.layout.togglePanel");
                    });
                }),
            button(dynamic(move || {
                icons::layout_secondary_sidebar(secondary_sig.get())
            }))
            .emphasis(Emphasis::Subtle)
            .on_click(move || {
                run_app_action(&a_sec, &c_sec, surface, |app| {
                    app.run_ui_command("graphite.layout.toggleSecondarySidebar");
                });
            }),
            container(text(ai_label).font_size(12.5).color(move || {
                if ai_sig.get() {
                    Color::WHITE
                } else {
                    theme.get().colors.text
                }
            }))
            .padding(Edges::symmetric(3.0, 14.0))
            .corner_radius(4.0)
            .cursor(CursorIcon::Pointer)
            .background(move || {
                if ai_sig.get() {
                    theme.get().colors.accent
                } else {
                    theme.get().colors.surface
                }
            })
            .border(move || Border::new(1.0, theme.get().colors.border))
            .on_click(move |_| {
                run_app_action(&a_ai, &c_ai, surface, |app| {
                    app.run_ui_command("graphite.workbench.toggleMode");
                });
            }),
            button(icons::win_minimize())
                .emphasis(Emphasis::Subtle)
                .on_click(move || w_min.minimize()),
            button(icons::win_maximize())
                .emphasis(Emphasis::Subtle)
                .on_click(move || w_max.toggle_maximized()),
            button(icons::win_close())
                .emphasis(Emphasis::Subtle)
                .on_click(move || {
                    run_app_action(&a_quit, &c_quit, surface, |app| {
                        app.run_ui_command("workbench.action.quit");
                    });
                }),
        ))
        .align_items(Align::Center)
        .gap(3.0),
    ))
    .align_items(Align::Center)
    .padding(Edges::symmetric(0.0, 6.0))
    .width(Length::Percent(1.0))
    .height(Length::Px(TITLEBAR_HEIGHT))
    .background(move || {
        color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::ACTIVITY_BAR, 0xe8e8e8))
    })
}
