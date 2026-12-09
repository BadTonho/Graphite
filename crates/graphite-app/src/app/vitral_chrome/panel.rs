//! The native bottom panel: Graphite's drawing of the panel's header and of its Problems and
//! Output lists, with the tabs, the toolbar buttons and the problems reachable from the keyboard.
//! The terminals stay on the workbench surface below the header. The debugger, the Test
//! Explorer and the ports list cover the panel the same way while one of them is open.

use super::painted::{build_painted_view, PaintedHandlers};
use super::ChromeState;
use crate::app::window::paint::PaintedView;
use std::cell::RefCell;
use std::rc::Rc;
use vitral::prelude::{Element, FocusHandle, GpuSurfaceHandle, Signal};

fn panel_view(
    view: Signal<Option<PaintedView>>,
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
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
        FocusHandle::new(),
        vitral::view::empty(),
    )
}

/// The bottom panel over the workbench, while it is on screen.
pub(crate) fn build_bottom_panel(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Element {
    panel_view(chrome.bottom_panel, app, chrome, surface)
}

/// The debugger, Test Explorer or ports panel over the bottom panel, while one is open.
pub(crate) fn build_tool_panel(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Element {
    panel_view(chrome.tool_panel, app, chrome, surface)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vitral::layout::Length;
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
}
