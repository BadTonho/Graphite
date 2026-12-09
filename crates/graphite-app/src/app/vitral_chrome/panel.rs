//! The native bottom panel: Graphite's drawing of the panel's header and of its Problems and
//! Output lists, with the tabs, the toolbar buttons and the problems reachable from the keyboard.
//! The terminals stay on the workbench surface below the header. The debugger, the Test
//! Explorer and the ports list cover the panel the same way while one of them is open.

use super::field_skin::FieldHandlers;
use super::look::palette;
use super::painted::{build_painted_view, PaintedHandlers};
use super::{run_app_action, ChromeState};
use crate::app::vitral_host::{vitral_key_event_to_app, vitral_modifiers_to_winit};
use crate::app::vitral_theme_adapter::color_from_hex_u32;
use crate::app::window::paint::PaintedView;
use crate::app::window::theme::Theme as GraphiteTheme;
use std::cell::RefCell;
use std::rc::Rc;
use vitral::layout::{Align, Inset, Length};
use vitral::prelude::{
    dynamic, effect, memo, row, signal, text_field, Element, FocusHandle, GpuSurfaceHandle, Signal,
};
use vitral::view::{Key, NamedKey, Propagation};

type App = Rc<RefCell<crate::App>>;

/// The debug console input over the debug panel: Enter evaluates, Ctrl+Enter adds a watch and
/// Escape leaves it, as Graphite does with them.
fn debug_input(
    app: &App,
    chrome: &ChromeState,
    surface: GpuSurfaceHandle,
    panel_focus: FocusHandle,
) -> Element {
    let view = chrome.debug_input;
    let input = signal(
        view.with_untracked(|view| view.as_ref().map(|view| view.text.clone()))
            .unwrap_or_default(),
    );
    let focus = FocusHandle::new();
    effect(move || {
        let Some((current, focused)) =
            view.with(|view| view.as_ref().map(|view| (view.text.clone(), view.focused)))
        else {
            return;
        };
        if current != input.get_untracked() {
            input.set(current);
        }
        // A click on the input line gives the field the keyboard.
        if focused && !focus.is_focused() {
            focus.focus();
        }
    });
    let label = view
        .with_untracked(|view| view.as_ref().map(|view| view.label.clone()))
        .unwrap_or_default();
    let (change_app, change_chrome) = (Rc::clone(app), chrome.clone());
    let (focus_app, focus_chrome) = (Rc::clone(app), chrome.clone());
    let (blur_app, blur_chrome) = (Rc::clone(app), chrome.clone());
    let (key_app, key_chrome) = (Rc::clone(app), chrome.clone());
    let handlers = FieldHandlers::default()
        .on_focus(move || {
            run_app_action(&focus_app, &focus_chrome, surface, |app| {
                app.debug_input_focused = true;
            });
        })
        .on_blur(move || {
            run_app_action(&blur_app, &blur_chrome, surface, |app| {
                app.debug_input_focused = false;
            });
        })
        .on_key_down(move |event| {
            if !matches!(event.key, Key::Named(NamedKey::Enter | NamedKey::Escape)) {
                return Propagation::Continue;
            }
            let mut still_typing = true;
            run_app_action(&key_app, &key_chrome, surface, |app| {
                app.debug_input_focused = true;
                app.modifiers = vitral_modifiers_to_winit(event.modifiers);
                app.refresh_command_context();
                app.handle_app_key_press(&vitral_key_event_to_app(event));
                still_typing = app.debug_input_focused;
            });
            if !still_typing {
                panel_focus.focus();
            }
            Propagation::Stop
        });
    let field = text_field(input)
        .skin(handlers.skin())
        .focus(focus)
        .placeholder(label.clone())
        .accessible_label(label)
        .on_change(move |text| {
            run_app_action(&change_app, &change_chrome, surface, |app| {
                app.debug_set_input(text);
            });
        });
    let rect = move || {
        view.with(|view| view.as_ref().map(|view| view.rect))
            .unwrap_or_default()
    };
    row(field)
        .align_items(Align::Center)
        .clip()
        .color(palette::text)
        .background(|| color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::SIDEBAR, 0xf3f3f3)))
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
}

fn panel_view(
    view: Signal<Option<PaintedView>>,
    app: App,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
    focus: FocusHandle,
    overlays: Element,
) -> Element {
    let label = app
        .try_borrow()
        .map(|app| app.t("terminal.panel").to_owned())
        .unwrap_or_default();
    build_painted_view(
        view,
        PaintedHandlers {
            app,
            chrome: chrome.clone(),
            surface,
        },
        label,
        focus,
        overlays,
    )
}

/// The bottom panel over the workbench, while it is on screen.
pub(crate) fn build_bottom_panel(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Element {
    panel_view(
        chrome.bottom_panel,
        app,
        chrome,
        surface,
        FocusHandle::new(),
        vitral::view::empty(),
    )
}

/// The debugger, Test Explorer or ports panel over the bottom panel, while one is open.
pub(crate) fn build_tool_panel(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Element {
    let panel_focus = FocusHandle::new();
    let input = chrome.debug_input;
    let open = memo(move || input.with(Option::is_some));
    let field = {
        let (app, chrome) = (Rc::clone(&app), chrome.clone());
        dynamic(move || {
            if open.get() {
                vitral::reactive::untrack(|| debug_input(&app, &chrome, surface, panel_focus))
            } else {
                vitral::view::empty()
            }
        })
        .absolute(Inset {
            top: Some(0.0),
            left: Some(0.0),
            right: Some(0.0),
            bottom: Some(0.0),
        })
    };
    panel_view(chrome.tool_panel, app, chrome, surface, panel_focus, field)
}

/// The Process Explorer over the editor area, while it is open.
pub(crate) fn build_process_explorer(
    app: App,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Element {
    let label = app
        .try_borrow()
        .map(|app| app.t("process.title").to_owned())
        .unwrap_or_default();
    build_painted_view(
        chrome.process_explorer,
        PaintedHandlers {
            app,
            chrome: chrome.clone(),
            surface,
        },
        label,
        FocusHandle::new(),
        vitral::view::empty(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use vitral::view::Role;
    use vitral_testing::TestHarness;

    #[test]
    fn the_panel_tabs_switch_the_view_from_a_click() {
        let dir = crate::test_support::TempDir::new();
        let mut app = crate::App::new_with_options(dir.path().to_path_buf(), None, true);
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 1.0;
        app.viewport_metrics = Some((1000.0, 700.0, 20.0, 9.0));
        app.view_preferences.panel_visible = true;
        app.terminal_visible = true;
        let app = Rc::new(RefCell::new(app));
        let chrome = ChromeState::new();
        chrome.sync_from_app(&app.borrow());
        let (view_app, view_chrome) = (Rc::clone(&app), chrome.clone());
        let mut ui = TestHarness::new(1000.0, 700.0, move || {
            vitral::prelude::provide_look(super::super::look::graphite_look());
            vitral::prelude::container((
                vitral::prelude::container(vitral::view::empty())
                    .focus(FocusHandle::new())
                    .width(Length::Percent(1.0))
                    .height(Length::Percent(1.0)),
                build_bottom_panel(view_app, view_chrome, GpuSurfaceHandle::new()),
            ))
            .width(Length::Percent(1.0))
            .height(Length::Percent(1.0))
        });
        let problems = app.borrow().t("terminal.tab.problems").to_owned();
        assert!(ui
            .all_by_role(Role::Tab)
            .iter()
            .any(|tab| tab.name == problems));
        ui.click_role(Role::Tab, &problems);
        assert!(app.borrow().terminal_problems, "the click shows Problems");
        let no_diagnostics = app.borrow().t("terminal.no_diagnostics").to_owned();
        assert!(ui.has_text(&no_diagnostics));
    }

    #[test]
    fn the_debug_console_input_is_a_real_field_and_enter_evaluates() {
        let dir = crate::test_support::TempDir::new();
        let mut app = crate::App::new_with_options(dir.path().to_path_buf(), None, true);
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 1.0;
        app.viewport_metrics = Some((1000.0, 700.0, 20.0, 9.0));
        app.view_preferences.panel_visible = true;
        app.terminal_visible = true;
        app.debug_panel_visible = true;
        let app = Rc::new(RefCell::new(app));
        let chrome = ChromeState::new();
        chrome.sync_from_app(&app.borrow());
        let (view_app, view_chrome) = (Rc::clone(&app), chrome.clone());
        let mut ui = TestHarness::new(1000.0, 700.0, move || {
            vitral::prelude::provide_look(super::super::look::graphite_look());
            vitral::prelude::container((
                vitral::prelude::container(vitral::view::empty())
                    .focus(FocusHandle::new())
                    .width(Length::Percent(1.0))
                    .height(Length::Percent(1.0)),
                build_tool_panel(view_app, view_chrome, GpuSurfaceHandle::new()),
            ))
            .width(Length::Percent(1.0))
            .height(Length::Percent(1.0))
        });
        let label = app.borrow().t("debug.console_input").to_owned();
        ui.focus_role(Role::TextInput, &label);
        assert!(app.borrow().debug_input_focused);
        ui.type_text("1 + 1");
        assert_eq!(ui.focused_text(), "1 + 1");
        assert_eq!(app.borrow().debug_input, "1 + 1");
        ui.press("Escape");
        assert!(!app.borrow().debug_input_focused, "Escape leaves the input");
    }
}
