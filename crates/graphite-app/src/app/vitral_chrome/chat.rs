//! The native chat: Graphite's drawing of the chat panel, the inline chat and the connection
//! form, with their buttons reachable from the keyboard, and the message, the inline prompt and
//! the connection details typed in real text fields with selection, clipboard, undo and input
//! method support. The keys that act on the chat (send, close, history, menus) reach Graphite.

use super::field_skin::FieldHandlers;
use super::look::palette;
use super::painted::{build_painted_view, PaintedHandlers};
use super::{run_app_action, ChromeState};
use crate::app::chat::native_view::{ChatField, ChatFieldView};
use crate::app::vitral_host::{vitral_key_event_to_app, vitral_modifiers_to_winit};
use crate::app::vitral_theme_adapter::color_from_hex_u32;
use crate::app::window::theme::Theme as GraphiteTheme;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use vitral::core::Edges;
use vitral::layout::{Align, Inset, Length};
use vitral::prelude::{
    container, dynamic, effect, memo, row, signal, text_field, Element, FocusHandle,
    GpuSurfaceHandle, Memo,
};
use vitral::view::Propagation;

type App = Rc<RefCell<crate::App>>;

fn fill_parent(element: Element) -> Element {
    element.absolute(Inset {
        top: Some(0.0),
        left: Some(0.0),
        right: Some(0.0),
        bottom: Some(0.0),
    })
}

/// One text field of the chat over its view, while `source` holds it. `leave` takes the
/// keyboard when a key Graphite handles takes it from the field, such as Escape.
fn chat_field(
    app: &App,
    chrome: &ChromeState,
    surface: GpuSurfaceHandle,
    source: Memo<Option<ChatFieldView>>,
    field: ChatField,
    leave: FocusHandle,
) -> Element {
    let first = source.get_untracked();
    let text = signal(first.as_ref().map(|v| v.text.clone()).unwrap_or_default());
    let focus = FocusHandle::new();
    // Graphite giving the field the keyboard moves the focus to it, once each time it does.
    let was_focused = Cell::new(false);
    effect(move || {
        let Some((current, focused)) =
            source.with(|view| view.as_ref().map(|view| (view.text.clone(), view.focused)))
        else {
            return;
        };
        if current != text.get_untracked() {
            text.set(current);
        }
        if focused && !was_focused.replace(true) {
            if !focus.is_focused() {
                focus.focus();
            }
        } else if !focused {
            was_focused.set(false);
        }
    });
    let label = first.as_ref().map(|v| v.label.clone()).unwrap_or_default();
    let placeholder = move || {
        source
            .with(|view| view.as_ref().map(|view| view.placeholder.clone()))
            .unwrap_or_default()
    };
    let (change_app, change_chrome) = (Rc::clone(app), chrome.clone());
    let (focus_app, focus_chrome) = (Rc::clone(app), chrome.clone());
    let (blur_app, blur_chrome) = (Rc::clone(app), chrome.clone());
    let (key_app, key_chrome) = (Rc::clone(app), chrome.clone());
    let handlers = FieldHandlers::default()
        .on_focus(move || {
            run_app_action(&focus_app, &focus_chrome, surface, |app| {
                app.chat_field_focused(field);
            });
        })
        .on_blur(move || {
            run_app_action(&blur_app, &blur_chrome, surface, |app| {
                app.chat_field_blurred(field);
            });
        });
    let input = text_field(text)
        .skin(handlers.skin())
        .focus(focus)
        .placeholder(placeholder)
        .accessible_label(label)
        .read_only(move || source.with(|view| view.as_ref().is_some_and(|view| view.read_only)))
        .password(move || source.with(|view| view.as_ref().is_some_and(|view| view.password)))
        .on_change(move |text| {
            run_app_action(&change_app, &change_chrome, surface, |app| {
                app.chat_field_set(field, text);
            });
        });
    let rect = move || {
        source
            .with(|view| view.as_ref().map(|view| view.rect))
            .unwrap_or_default()
    };
    // Keys reach the frame after the field has had them, so a key that closes what the field
    // belongs to is handled outside the field.
    row(input)
        .on_key_down(move |event| {
            let forwards = key_app.try_borrow().is_ok_and(|app| {
                app.chat_field_forwards(field, &vitral_key_event_to_app(event).logical_key)
            });
            if !forwards {
                return Propagation::Continue;
            }
            let mut still_typing = true;
            run_app_action(&key_app, &key_chrome, surface, |app| {
                app.chat_field_focused(field);
                app.modifiers = vitral_modifiers_to_winit(event.modifiers);
                app.refresh_command_context();
                app.handle_app_key_press(&vitral_key_event_to_app(event));
                still_typing = app.chat_field_active(field);
            });
            // The field may be gone with what it belonged to.
            if !still_typing {
                leave.focus();
            }
            Propagation::Stop
        })
        .align_items(Align::Center)
        .padding(Edges::new(0.0, 0.0, 0.0, 4.0))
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

/// A field over a view, built while `source` holds one.
fn field_while_open(
    app: &App,
    chrome: &ChromeState,
    surface: GpuSurfaceHandle,
    source: Memo<Option<ChatFieldView>>,
    field: ChatField,
    leave: FocusHandle,
) -> Element {
    let open = memo(move || source.with(Option::is_some));
    let (app, chrome) = (Rc::clone(app), chrome.clone());
    fill_parent(dynamic(move || {
        if open.get() {
            vitral::reactive::untrack(|| {
                container(chat_field(&app, &chrome, surface, source, field, leave))
                    .width(Length::Percent(1.0))
                    .height(Length::Percent(1.0))
            })
        } else {
            vitral::view::empty()
        }
    }))
}

fn label(app: &App, key: &str) -> String {
    app.try_borrow()
        .map(|app| app.t(key).to_owned())
        .unwrap_or_default()
}

/// The chat panel, with its composer, while it is open.
pub(crate) fn build_chat_panel(
    app: App,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Element {
    let panel_focus = FocusHandle::new();
    let composer = chrome.chat_composer;
    let source = memo(move || composer.get());
    let field = field_while_open(
        &app,
        &chrome,
        surface,
        source,
        ChatField::Composer,
        panel_focus,
    );
    build_painted_view(
        chrome.chat_panel,
        PaintedHandlers {
            app: Rc::clone(&app),
            chrome: chrome.clone(),
            surface,
        },
        label(&app, "chat.panel"),
        panel_focus,
        field,
    )
}

/// The inline chat over the editor, with its prompt, while it is open. Closing it gives the
/// keyboard back to the editor area.
pub(crate) fn build_inline_chat(
    app: App,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
    surface_focus: FocusHandle,
) -> Element {
    let prompt = chrome.inline_prompt;
    let source = memo(move || prompt.get());
    let field = field_while_open(
        &app,
        &chrome,
        surface,
        source,
        ChatField::Inline,
        surface_focus,
    );
    build_painted_view(
        chrome.inline_chat,
        PaintedHandlers {
            app: Rc::clone(&app),
            chrome: chrome.clone(),
            surface,
        },
        label(&app, "chat.inline.prompt"),
        FocusHandle::new(),
        field,
    )
}

/// The connection form, with its text rows, while it is open. It takes the keyboard when it
/// opens; closing it gives the keyboard back to the editor area.
pub(crate) fn build_connection_form(
    app: App,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
    surface_focus: FocusHandle,
) -> Element {
    let form_focus = FocusHandle::new();
    let fields = chrome.connection_fields;
    let form = chrome.connection_form;
    // Which rows are fields: they change with the provider and while a list is open.
    let rows =
        memo(move || fields.with(|fields| fields.iter().map(|f| f.field).collect::<Vec<_>>()));
    let open = memo(move || form.with(Option::is_some));
    let was_open = Cell::new(false);
    effect(move || {
        let now = open.get();
        if now && !was_open.replace(true) {
            // A row that is a field takes the keyboard itself; otherwise the form does.
            let field_focused = fields.with_untracked(|fields| fields.iter().any(|f| f.focused));
            if !field_focused {
                form_focus.focus();
            }
        } else if !now && was_open.replace(false) {
            surface_focus.focus();
        }
    });
    let contents = {
        let (app, chrome) = (Rc::clone(&app), chrome.clone());
        fill_parent(dynamic(move || {
            let rows = rows.get();
            vitral::reactive::untrack(|| {
                container(
                    rows.into_iter()
                        .map(|field| {
                            let source = memo(move || {
                                fields.with(|fields| {
                                    fields.iter().find(|f| f.field == field).cloned()
                                })
                            });
                            chat_field(&app, &chrome, surface, source, field, form_focus)
                        })
                        .collect::<Vec<_>>(),
                )
                .width(Length::Percent(1.0))
                .height(Length::Percent(1.0))
            })
        }))
    };
    build_painted_view(
        form,
        PaintedHandlers {
            app: Rc::clone(&app),
            chrome: chrome.clone(),
            surface,
        },
        label(&app, "chat.connection_form"),
        form_focus,
        contents,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use vitral::view::Role;
    use vitral_testing::TestHarness;

    fn app_with_chat() -> (crate::test_support::TempDir, App) {
        let dir = crate::test_support::TempDir::new();
        let mut app = crate::App::new_with_options(dir.path().to_path_buf(), None, true);
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 1.0;
        app.viewport_metrics = Some((1000.0, 700.0, 20.0, 9.0));
        (dir, Rc::new(RefCell::new(app)))
    }

    fn harness(
        app: &App,
        build: fn(App, ChromeState, GpuSurfaceHandle, FocusHandle) -> Element,
    ) -> (ChromeState, TestHarness) {
        let chrome = ChromeState::new();
        chrome.sync_from_app(&app.borrow());
        let (view_app, view_chrome) = (Rc::clone(app), chrome.clone());
        let ui = TestHarness::new(1000.0, 700.0, move || {
            vitral::prelude::provide_look(super::super::look::graphite_look());
            let surface_focus = FocusHandle::new();
            container((
                container(vitral::view::empty())
                    .focus(surface_focus)
                    .width(Length::Percent(1.0))
                    .height(Length::Percent(1.0)),
                build(
                    view_app,
                    view_chrome,
                    GpuSurfaceHandle::new(),
                    surface_focus,
                ),
            ))
            .width(Length::Percent(1.0))
            .height(Length::Percent(1.0))
        });
        (chrome, ui)
    }

    fn panel(app: App, chrome: ChromeState, surface: GpuSurfaceHandle, _: FocusHandle) -> Element {
        build_chat_panel(app, chrome, surface)
    }

    #[test]
    fn the_composer_is_a_real_field_and_the_panel_names_its_buttons() {
        let (_dir, app) = app_with_chat();
        app.borrow_mut().open_chat_sidebar();
        let (_chrome, mut ui) = harness(&app, panel);
        let new_chat = app.borrow().t("chat.new").to_owned();
        assert!(ui
            .all_by_role(Role::Button)
            .iter()
            .any(|button| button.name == new_chat));
        let composer = app.borrow().t("chat.composer").to_owned();
        ui.focus_role(Role::TextInput, &composer);
        assert!(
            app.borrow().chat.focused,
            "the field gives the chat the keyboard"
        );
        ui.type_text("hello");
        assert_eq!(ui.focused_text(), "hello", "the field edits its own text");
        assert_eq!(app.borrow().chat.input, "hello");
        ui.press("Escape");
        assert!(!app.borrow().chat.focused, "Escape leaves the chat");
    }

    fn inline(
        app: App,
        chrome: ChromeState,
        surface: GpuSurfaceHandle,
        focus: FocusHandle,
    ) -> Element {
        build_inline_chat(app, chrome, surface, focus)
    }

    #[test]
    fn the_inline_prompt_takes_the_keyboard_and_escape_closes_it() {
        let (_dir, app) = app_with_chat();
        app.borrow_mut().open_inline_chat();
        let (_chrome, mut ui) = harness(&app, inline);
        assert!(
            ui.focused_editor().is_some(),
            "the prompt has the keyboard when it opens"
        );
        ui.type_text("explain");
        assert_eq!(
            app.borrow()
                .chat
                .inline_chat
                .as_ref()
                .map(|chat| chat.prompt.clone()),
            Some("explain".to_owned())
        );
        ui.press("Escape");
        assert!(
            app.borrow().chat.inline_chat.is_none(),
            "Escape closes the inline chat"
        );
    }

    fn form(
        app: App,
        chrome: ChromeState,
        surface: GpuSurfaceHandle,
        focus: FocusHandle,
    ) -> Element {
        build_connection_form(app, chrome, surface, focus)
    }

    #[test]
    fn the_connection_form_types_its_details_in_fields_and_masks_the_key() {
        let (_dir, app) = app_with_chat();
        app.borrow_mut().open_chat_provider_dialog();
        let (_chrome, mut ui) = harness(&app, form);
        let model = app.borrow().t("chat.model").to_owned();
        ui.focus_role(Role::TextInput, &model);
        assert_eq!(
            app.borrow().connection_form_state().map(|(row, _, _)| row),
            Some(4),
            "the field is the form's current row"
        );
        ui.type_text("model-1");
        assert_eq!(
            app.borrow()
                .connection_form_state()
                .map(|(_, model, _)| model),
            Some("model-1".to_owned())
        );
        let key = app.borrow().t("chat.api_key").to_owned();
        ui.focus_role(Role::PasswordInput, &key);
        ui.type_text("secret");
        assert_eq!(
            app.borrow().connection_form_state().map(|(_, _, key)| key),
            Some("secret".to_owned())
        );
        assert!(!ui.has_text("secret"), "the key never shows in clear");
        ui.press("Escape");
        assert!(
            app.borrow().chat.provider_dialog.is_none(),
            "Escape closes the form"
        );
    }
}
