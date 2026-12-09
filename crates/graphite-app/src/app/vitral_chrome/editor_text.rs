//! The workbench surface described as the focused editor's text, for screen readers.
//!
//! The surface holds the keyboard focus while the editor is used, so it is what screen
//! readers announce: a multi-line text input named after the file, with the lines on screen,
//! the caret and the selection. Their requests to move the selection or change the text are
//! carried out by the editor, and input methods compose over its caret.

use super::{run_app_action, ChromeState};
use crate::app::editing::editor_text_view::EditorTextView;
use std::cell::RefCell;
use std::rc::Rc;
use vitral::prelude::{Element, GpuSurfaceHandle};
use vitral::view::{
    Control, ControlCx, ControlEvent, Propagation, Role, SemanticAction, Semantics, TextContent,
};

type App = Rc<RefCell<crate::App>>;

/// Carries out on the editor what assistive technologies ask of the surface.
struct EditorTextControl {
    app: App,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
}

impl EditorTextControl {
    fn act(&self, action: &SemanticAction) -> bool {
        let Some(view) = self.chrome.editor_text.get_untracked() else {
            return false;
        };
        let editable = !view.read_only;
        match action {
            SemanticAction::SetTextSelection { anchor, focus } => {
                let (anchor, focus) = (*anchor, *focus);
                run_app_action(&self.app, &self.chrome, self.surface, |app| {
                    app.set_described_selection(&view, anchor, focus);
                });
                true
            }
            SemanticAction::ReplaceSelectedText(text) if editable => {
                run_app_action(&self.app, &self.chrome, self.surface, |app| {
                    app.replace_described_selection(text);
                });
                true
            }
            SemanticAction::SetValue(text) if editable => {
                run_app_action(&self.app, &self.chrome, self.surface, |app| {
                    app.set_described_value(text);
                });
                true
            }
            _ => false,
        }
    }
}

impl Control for EditorTextControl {
    fn event(&self, _cx: &mut ControlCx<'_>, event: &ControlEvent<'_>) -> Propagation {
        match event {
            ControlEvent::Assistive(action) if self.act(action) => Propagation::Stop,
            _ => Propagation::Continue,
        }
    }
}

/// The text described when no editor shows a file, such as while a comparison is open.
fn no_text() -> TextContent {
    TextContent {
        text: String::new(),
        anchor: 0,
        focus: 0,
        lines: Vec::new(),
    }
}

/// `surface` described as the focused editor, with its requests carried out on it.
pub(crate) fn describe_editor_text(
    surface_element: Element,
    app: App,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Element {
    let text = chrome.editor_text;
    let fallback = app
        .try_borrow()
        .map(|app| app.t("accessibility.editor").to_owned())
        .unwrap_or_default();
    surface_element
        .semantics(
            Semantics::new(Role::MultilineTextInput)
                .label(move || {
                    text.with(|view| {
                        view.as_ref()
                            .map_or_else(|| fallback.clone(), |view| view.label.clone())
                    })
                })
                .read_only(move || {
                    text.with(|view| view.as_ref().is_none_or(|view| view.read_only))
                })
                .text(move || {
                    text.with(|view| {
                        view.as_ref()
                            .map_or_else(no_text, |view: &EditorTextView| view.content.clone())
                    })
                }),
        )
        // Input methods compose over the caret, which is drawn by the editor.
        .ime_area(move || text.with_untracked(|view| view.as_ref().and_then(|view| view.caret)))
        .on_ime_preedit({
            let (app, chrome) = (Rc::clone(&app), chrome.clone());
            move |composing, _| {
                run_app_action(&app, &chrome, surface, |app| {
                    app.ime_preedit(composing.to_owned());
                });
            }
        })
        .control(EditorTextControl {
            app,
            chrome,
            surface,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use vitral::layout::Length;
    use vitral::prelude::{container, FocusHandle};
    use vitral_testing::TestHarness;

    #[test]
    fn screen_readers_read_and_select_the_focused_editors_text() {
        let dir = crate::test_support::TempDir::new();
        let mut app = crate::App::new_with_options(dir.path().to_path_buf(), None, true);
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 1.0;
        app.viewport_metrics = Some((1000.0, 700.0, 20.0, 9.0));
        let path = dir.path().join("story.txt");
        std::fs::write(&path, "once upon\na time\n").unwrap();
        app.open_file(path);
        let label = app.tf("accessibility.editor_file", &[("name", &"story.txt")]);
        let app = Rc::new(RefCell::new(app));
        let chrome = ChromeState::new();
        chrome.sync_from_app(&app.borrow());
        let (view_app, view_chrome) = (Rc::clone(&app), chrome.clone());
        let mut ui = TestHarness::new(1000.0, 700.0, move || {
            let focus = FocusHandle::new();
            focus.focus();
            let surface = container(vitral::view::empty())
                .focus(focus)
                .width(Length::Percent(1.0))
                .height(Length::Percent(1.0));
            describe_editor_text(surface, view_app, view_chrome, GpuSurfaceHandle::new())
        });
        let node = ui.get_by_role(Role::MultilineTextInput, &label);
        let text = node.text.clone().expect("the editor's text is described");
        assert_eq!(text.text, "once upon\na time\n");
        assert_eq!(text.lines.len(), 3, "two lines and the empty last one");

        ui.perform(
            node.id,
            SemanticAction::SetTextSelection {
                anchor: 10,
                focus: 11,
            },
        );
        let selection = app
            .borrow()
            .editor_groups
            .active_view()
            .selection_state
            .selections()[0];
        assert_eq!((selection.anchor, selection.head), (10, 11));
        let node = ui.get_by_role(Role::MultilineTextInput, &label);
        let text = node.text.expect("still described");
        assert_eq!(
            (text.anchor, text.focus),
            (10, 11),
            "the selection is described again"
        );

        ui.perform(node.id, SemanticAction::ReplaceSelectedText("A".into()));
        let document = app.borrow().active_document();
        assert_eq!(
            app.borrow().documents[document].buffer.text(),
            "once upon\nA time\n"
        );

        // Input methods compose over the caret, after the "A".
        ui.ime_preedit("にほ");
        assert_eq!(app.borrow().editor_groups.active_view().ime_preedit, "にほ");
        let caret = chrome.editor_text.get_untracked().unwrap().caret.unwrap();
        assert_eq!(ui.tree().ime_cursor_area().unwrap().origin, caret.origin);
        assert!(caret.origin.x > 0.0 && caret.origin.y > 0.0);
    }
}
