//! The native Source Control view: Graphite's drawing of the view shown with native elements,
//! its buttons and rows reachable from the keyboard, and the commit message typed in a real
//! text field with selection, clipboard, undo and input method support.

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

/// The keys the commit message hands to Graphite: commit, cancel, leave the field and walk the
/// message history.
fn graphite_key(event: &vitral::view::KeyEvent) -> bool {
    matches!(
        event.key,
        Key::Named(NamedKey::Enter | NamedKey::Escape | NamedKey::ArrowUp | NamedKey::ArrowDown)
    )
}

fn commit_field(
    app: &Rc<RefCell<crate::App>>,
    chrome: &ChromeState,
    surface: GpuSurfaceHandle,
    panel_focus: FocusHandle,
) -> Element {
    let view = chrome.scm_commit;
    let message = signal(
        view.with(|view| view.as_ref().map(|view| view.message.clone()))
            .unwrap_or_default(),
    );
    let focus = FocusHandle::new();
    effect(move || {
        let Some((current, focused)) = view.with(|view| {
            view.as_ref()
                .map(|view| (view.message.clone(), view.focused))
        }) else {
            return;
        };
        if current != message.get_untracked() {
            message.set(current);
        }
        // A command such as Focus Commit Message gives the field the keyboard.
        if focused && !focus.is_focused() {
            focus.focus();
        }
    });
    let placeholder = view
        .with(|view| view.as_ref().map(|view| view.placeholder.clone()))
        .unwrap_or_default();
    let (change_app, change_chrome) = (Rc::clone(app), chrome.clone());
    let (focus_app, focus_chrome) = (Rc::clone(app), chrome.clone());
    let (blur_app, blur_chrome) = (Rc::clone(app), chrome.clone());
    let (key_app, key_chrome) = (Rc::clone(app), chrome.clone());
    let handlers = FieldHandlers::default()
        .on_focus(move || {
            run_app_action(&focus_app, &focus_chrome, surface, |app| {
                app.scm.commit_prompt = true;
                app.scm.extension_input = None;
            });
        })
        .on_blur(move || {
            run_app_action(&blur_app, &blur_chrome, surface, |app| {
                app.scm.commit_prompt = false;
            });
        })
        .on_key_down(move |event| {
            if !graphite_key(event) {
                return Propagation::Continue;
            }
            let mut still_typing = true;
            run_app_action(&key_app, &key_chrome, surface, |app| {
                app.scm.commit_prompt = true;
                app.modifiers = vitral_modifiers_to_winit(event.modifiers);
                app.refresh_command_context();
                app.handle_app_key_press(&vitral_key_event_to_app(event));
                still_typing = app.scm.commit_prompt;
            });
            if !still_typing {
                panel_focus.focus();
            }
            Propagation::Stop
        });
    let field = text_field(message)
        .skin(handlers.skin())
        .focus(focus)
        .placeholder(placeholder.clone())
        .accessible_label(placeholder)
        .on_change(move |text| {
            run_app_action(&change_app, &change_chrome, surface, |app| {
                app.scm_set_commit_message(text);
            });
        });
    let rect = move || {
        view.with(|view| view.as_ref().map(|view| view.rect))
            .unwrap_or_default()
    };
    row(field)
        .align_items(Align::Center)
        .padding(Edges::new(0.0, 0.0, 0.0, 4.0))
        .clip()
        .color(palette::text)
        .background(|| color_from_hex_u32(GraphiteTheme::color(0x1f1f1f, 0xffffff)))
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

/// Source Control over the primary side bar, while it is the side bar's view.
pub(crate) fn build_scm(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Element {
    let label = app
        .try_borrow()
        .map(|app| app.t("scm.sidebar.title").to_owned())
        .unwrap_or_default();
    let commit = chrome.scm_commit;
    let open = memo(move || commit.with(Option::is_some));
    let panel_focus = FocusHandle::new();
    let field = {
        let (app, chrome) = (Rc::clone(&app), chrome.clone());
        dynamic(move || {
            if open.get() {
                commit_field(&app, &chrome, surface, panel_focus)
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
        chrome.scm,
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
    use vitral::core::Point;
    use vitral::view::Role;
    use vitral_testing::TestHarness;

    /// An app showing Source Control with one changed file, its chrome state, and a harness
    /// showing the native view beside a focusable area standing in for the editor surface.
    fn harness() -> (
        crate::test_support::TempDir,
        Rc<RefCell<crate::App>>,
        ChromeState,
        TestHarness,
    ) {
        let dir = crate::test_support::TempDir::new();
        let mut app = crate::App::new_with_options(dir.path().to_path_buf(), None, true);
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 1.0;
        app.viewport_metrics = Some((1000.0, 700.0, 20.0, 9.0));
        app.view_preferences.primary_sidebar_visible = true;
        app.scm.visible = true;
        app.scm.snapshot = crate::scm::Snapshot {
            branch: Some("main".into()),
            files: vec![crate::scm::FileStatus {
                path: "src/main.rs".into(),
                unstaged: true,
                ..Default::default()
            }],
            ..Default::default()
        };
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
                build_scm(view_app, view_chrome, GpuSurfaceHandle::new()),
            ))
            .width(Length::Percent(1.0))
            .height(Length::Percent(1.0))
        });
        (dir, app, chrome, ui)
    }

    fn names(ui: &mut TestHarness, role: Role) -> Vec<String> {
        ui.all_by_role(role)
            .into_iter()
            .map(|node| node.name)
            .collect()
    }

    #[test]
    fn the_view_shows_graphite_s_drawing_with_named_controls() {
        let (_dir, app, _chrome, mut ui) = harness();
        let app = app.borrow();
        assert!(ui.has_text(app.t("scm.sidebar.changes")));
        assert!(ui.has_text("main.rs"));
        let buttons = names(&mut ui, Role::Button);
        for key in [
            "scm.tip.refresh",
            "scm.tip.stage",
            "scm.tip.discard",
            "scm.tip.sync",
        ] {
            assert!(buttons.contains(&app.t(key).to_owned()), "{key}");
        }
        assert!(buttons.contains(&app.t("scm.sidebar.commit").to_owned()));
        assert!(names(&mut ui, Role::TreeItem)
            .iter()
            .any(|name| name.contains("main.rs")));
        assert_eq!(ui.all_by_role(Role::TextInput).len(), 1);
    }

    #[test]
    fn the_commit_message_is_typed_in_a_text_field() {
        let (_dir, app, chrome, mut ui) = harness();
        let field = chrome.scm_commit.get_untracked().expect("the field").rect;
        let panel = chrome.scm.get_untracked().expect("the view").rect;
        ui.click(Point::new(
            panel.x + field.x + field.width * 0.5,
            panel.y + field.y + field.height * 0.5,
        ));
        assert!(app.borrow().scm.commit_prompt);
        ui.type_text("fix: typo");
        assert_eq!(
            ui.focused_text(),
            "fix: typo",
            "the field edits its own text"
        );
        assert_eq!(app.borrow().scm.commit_message, "fix: typo");

        ui.press("Enter");
        assert!(!app.borrow().scm.commit_prompt, "Enter leaves the field");
        assert_eq!(app.borrow().scm.commit_message, "fix: typo");
    }

    #[test]
    fn a_heading_folds_from_the_keyboard_and_a_click_reaches_graphite() {
        let (_dir, app, chrome, mut ui) = harness();
        let changes = app.borrow().t("scm.sidebar.changes").to_owned();
        let heading = names(&mut ui, Role::TreeItem)
            .into_iter()
            .find(|name| name.starts_with(&changes))
            .expect("the Changes heading");
        ui.focus_role(Role::TreeItem, &heading);
        ui.press("Enter");
        assert!(app.borrow().scm.changes_collapsed);
        chrome.sync_from_app(&app.borrow());
        assert!(!ui.has_text("main.rs"));

        let refresh = app.borrow().t("scm.tip.refresh").to_owned();
        ui.focus_role(Role::Button, &refresh);
        ui.press("Space");
        assert!(
            app.borrow().scm.changes_collapsed,
            "refreshing keeps the fold"
        );
    }
}
