//! The native Extensions view: Graphite's drawing of the view shown with native elements, its
//! list bars, cards and toolbar reachable from the keyboard, and the search typed in a real text
//! field with selection, clipboard, undo and input method support.

use super::field_skin::FieldHandlers;
use super::look::palette;
use super::painted::{build_painted_view, PaintedHandlers};
use super::{run_app_action, ChromeState};
use crate::app::vitral_host::{vitral_key_event_to_app, vitral_modifiers_to_winit};
use crate::app::vitral_theme_adapter::color_from_hex_u32;
use crate::app::window::theme::Theme as GraphiteTheme;
use std::cell::RefCell;
use std::rc::Rc;
use vitral::core::Edges;
use vitral::layout::{Align, Inset, Length};
use vitral::prelude::{
    dynamic, effect, memo, row, signal, text_field, Element, FocusHandle, GpuSurfaceHandle,
};
use vitral::view::{Key, NamedKey, Propagation};

type App = Rc<RefCell<crate::App>>;

/// The keys the search hands to Graphite: search, and leave the field.
fn graphite_key(event: &vitral::view::KeyEvent) -> bool {
    matches!(event.key, Key::Named(NamedKey::Enter | NamedKey::Escape))
}

fn search_field(
    app: &App,
    chrome: &ChromeState,
    surface: GpuSurfaceHandle,
    panel_focus: FocusHandle,
) -> Element {
    let view = chrome.plugin_search;
    let query = signal(
        view.with_untracked(|view| view.as_ref().map(|view| view.text.clone()))
            .unwrap_or_default(),
    );
    let focus = FocusHandle::new();
    effect(move || {
        let Some((current, editing)) =
            view.with(|view| view.as_ref().map(|view| (view.text.clone(), view.editing)))
        else {
            return;
        };
        if current != query.get_untracked() {
            query.set(current);
        }
        // A key such as `/` in the view starts a search: the field takes the keyboard.
        if editing && !focus.is_focused() {
            focus.focus();
        }
    });
    let placeholder = memo(move || {
        view.with(|view| view.as_ref().map(|view| view.placeholder.clone()))
            .unwrap_or_default()
    });
    let (change_app, change_chrome) = (Rc::clone(app), chrome.clone());
    let (focus_app, focus_chrome) = (Rc::clone(app), chrome.clone());
    let (blur_app, blur_chrome) = (Rc::clone(app), chrome.clone());
    let (key_app, key_chrome) = (Rc::clone(app), chrome.clone());
    let handlers = FieldHandlers::default()
        .on_focus(move || {
            run_app_action(&focus_app, &focus_chrome, surface, |app| {
                app.plugins_focus_search();
            });
        })
        .on_blur(move || {
            run_app_action(&blur_app, &blur_chrome, surface, |app| {
                app.plugins_leave_search();
            });
        })
        .on_key_down(move |event| {
            if !graphite_key(event) {
                return Propagation::Continue;
            }
            let mut still_typing = true;
            run_app_action(&key_app, &key_chrome, surface, |app| {
                app.focus_plugins();
                app.modifiers = vitral_modifiers_to_winit(event.modifiers);
                app.refresh_command_context();
                app.handle_app_key_press(&vitral_key_event_to_app(event));
                still_typing = app.plugins_searching();
            });
            if !still_typing {
                panel_focus.focus();
            }
            Propagation::Stop
        });
    let field = text_field(query)
        .skin(handlers.skin())
        .focus(focus)
        .placeholder(move || placeholder.get())
        .accessible_label(placeholder.get_untracked())
        .on_change(move |text| {
            run_app_action(&change_app, &change_chrome, surface, |app| {
                app.plugins_set_query(text);
            });
        });
    let rect = move || {
        view.with(|view| view.as_ref().map(|view| view.rect))
            .unwrap_or_default()
    };
    row(field)
        .align_items(Align::Center)
        .padding(Edges::new(0.0, 0.0, 0.0, 2.0))
        .clip()
        .color(palette::text)
        .background(|| color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::BG, 0xffffff)))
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

/// Extensions over the primary side bar, while it is the side bar's view.
pub(crate) fn build_extensions(
    app: App,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Element {
    let label = app
        .try_borrow()
        .map(|app| app.t("plugins.sidebar.title").to_owned())
        .unwrap_or_default();
    let search = chrome.plugin_search;
    let open = memo(move || search.with(Option::is_some));
    let panel_focus = FocusHandle::new();
    let field = {
        let (app, chrome) = (Rc::clone(&app), chrome.clone());
        dynamic(move || {
            if open.get() {
                vitral::reactive::untrack(|| search_field(&app, &chrome, surface, panel_focus))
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
    build_painted_view(
        chrome.plugins,
        PaintedHandlers {
            app,
            chrome: chrome.clone(),
            surface,
        },
        label,
        panel_focus,
        field,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use vitral::view::Role;
    use vitral_testing::TestHarness;

    fn harness() -> (crate::test_support::TempDir, App, ChromeState, TestHarness) {
        let dir = crate::test_support::TempDir::new();
        let mut app = crate::App::new_with_options(dir.path().to_path_buf(), None, true);
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 1.0;
        app.viewport_metrics = Some((1000.0, 700.0, 20.0, 9.0));
        app.view_preferences.primary_sidebar_visible = true;
        app.plugins.visible = true;
        let app = Rc::new(RefCell::new(app));
        let chrome = ChromeState::new();
        chrome.sync_from_app(&app.borrow());
        let (view_app, view_chrome) = (Rc::clone(&app), chrome.clone());
        let ui = TestHarness::new(1000.0, 700.0, move || {
            vitral::prelude::provide_look(super::super::look::graphite_look());
            vitral::prelude::container((
                vitral::prelude::container(vitral::view::empty())
                    .focus(FocusHandle::new())
                    .width(Length::Percent(1.0))
                    .height(Length::Percent(1.0)),
                build_extensions(view_app, view_chrome, GpuSurfaceHandle::new()),
            ))
            .width(Length::Percent(1.0))
            .height(Length::Percent(1.0))
        });
        (dir, app, chrome, ui)
    }

    #[test]
    fn the_view_names_its_toolbar_and_types_the_search_in_a_real_field() {
        let (_dir, app, _chrome, mut ui) = harness();
        let install = app.borrow().t("plugins.toolbar.install").to_owned();
        assert!(ui
            .all_by_role(Role::Button)
            .iter()
            .any(|button| button.name == install));
        let fields = ui.all_by_role(Role::TextInput);
        assert_eq!(fields.len(), 1);
        let name = fields[0].name.clone();
        ui.focus_role(Role::TextInput, &name);
        assert!(
            app.borrow().plugins_searching(),
            "the field takes the keyboard"
        );
        ui.type_text("rust");
        assert_eq!(ui.focused_text(), "rust", "the field edits its own text");
        let app = app.borrow();
        assert_eq!(app.plugins_query(), "rust");
        assert!(app.plugins_searching());
    }
}
