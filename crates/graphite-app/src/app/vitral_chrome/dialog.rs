//! The dialogs and prompts Graphite opens over the workbench, shown as native modal dialogs
//! in Graphite's look. Buttons, the text field and the keys a dialog leaves to Graphite run
//! what the same dialog runs in Graphite.

use super::look::palette;
use super::{run_app_action, ChromeState};
use crate::app::menus::workbench_dialog_view::{
    ButtonStyle, DialogBlock, DialogButton, DialogSource, DialogView, LineStyle,
};
use crate::app::vitral_host::{vitral_key_event_to_app, vitral_modifiers_to_winit};
use crate::app::vitral_theme_adapter::color_from_hex_u32;
use crate::app::window::theme::Theme as GraphiteTheme;
use std::cell::RefCell;
use std::rc::Rc;
use vitral::core::{Border, Color, Edges};
use vitral::layout::{Align, Justify, Length};
use vitral::prelude::{
    button, column, container, dynamic, effect, memo, row, signal, text, text_field, Element,
    FocusHandle, GpuSurfaceHandle, Propagation, View,
};
use vitral::view::{ElementRef, Key, KeyEvent, NamedKey, OutsidePress, Overlay, Role, Semantics};
use vitral::widgets::{ButtonParts, TextFieldParts};

/// Graphite's danger red, the same in every theme.
const DANGER: u32 = 0xb42318;
const BUTTON_HEIGHT: f32 = 28.0;
const PADDING: f32 = 16.0;

/// Whether `event`, pressed in a dialog of `view`, belongs to Graphite.
fn forwarded(view: &DialogView, event: &KeyEvent) -> bool {
    let has_input = view
        .blocks
        .iter()
        .any(|block| matches!(block, DialogBlock::Input { .. }));
    let modifiers = event.modifiers;
    match &event.key {
        Key::Named(NamedKey::Escape) => true,
        Key::Named(NamedKey::Enter) => view.keys.enter,
        Key::Named(NamedKey::ArrowUp | NamedKey::ArrowDown) => view.keys.arrows,
        Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowRight) => view.keys.arrows && !has_input,
        Key::Character(_) => {
            view.keys.characters && !modifiers.control && !modifiers.alt && !modifiers.meta
        }
        _ => false,
    }
}

pub(crate) fn button_skin(style: ButtonStyle) -> impl Fn(ButtonParts) -> Element + 'static {
    move |parts: ButtonParts| {
        let state = parts.state;
        let background = move || match style {
            ButtonStyle::Primary => palette::accent(),
            ButtonStyle::Danger => color_from_hex_u32(DANGER),
            ButtonStyle::Secondary if state.is_hovered() => palette::hover(),
            ButtonStyle::Secondary => {
                color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::ACTIVE_ROW, 0xe4e6f1))
            }
        };
        let foreground = move || match style {
            ButtonStyle::Primary | ButtonStyle::Danger => Color::WHITE,
            ButtonStyle::Secondary => palette::text(),
        };
        row(parts.content)
            .align_items(Align::Center)
            .justify(Justify::Center)
            .height(Length::Px(BUTTON_HEIGHT))
            .padding(Edges::symmetric(0.0, 12.0))
            .color(foreground)
            .background(background)
            .border(move || {
                let current = state.get();
                if current.focused {
                    Border::new(1.0, palette::text())
                } else {
                    Border::new(1.0, Color::TRANSPARENT)
                }
            })
    }
}

fn dialog_button(
    app: &Rc<RefCell<crate::App>>,
    chrome: &ChromeState,
    surface: GpuSurfaceHandle,
    source: DialogSource,
    spec: &DialogButton,
) -> Element {
    let (app, chrome) = (Rc::clone(app), chrome.clone());
    let action = spec.action;
    button(text(spec.label.clone()))
        .skin(button_skin(spec.style))
        .on_click(move || {
            run_app_action(&app, &chrome, surface, |app| {
                // Commands check the context keys, which must already say a dialog is open.
                app.refresh_command_context();
                app.dialog_activate(source, action);
            });
        })
        .into_element()
}

fn line(text_value: &str, detail: &str, style: LineStyle) -> Element {
    let color = move || match style {
        LineStyle::Dim => palette::dim(),
        LineStyle::Text | LineStyle::Selected => palette::text(),
    };
    let mut content = vec![text(text_value.to_owned()).color(color).grow(1.0)];
    if !detail.is_empty() {
        content.push(text(detail.to_owned()).color(palette::dim).shrink(0.0));
    }
    let element = row(content)
        .align_items(Align::Center)
        .gap(12.0)
        .padding(Edges::symmetric(3.0, 4.0));
    let element = if style == LineStyle::Selected {
        element
            .background(palette::hover)
            .semantics(Semantics::new(Role::ListBoxOption).selected(true))
    } else {
        element
    };
    element.into_element()
}

fn bare_field(parts: TextFieldParts) -> Element {
    row(parts.input.grow(1.0))
        .align_items(Align::Center)
        .grow(1.0)
}

/// The blocks of `view` other than its text field, built again when they change.
fn blocks(
    app: &Rc<RefCell<crate::App>>,
    chrome: &ChromeState,
    surface: GpuSurfaceHandle,
    view: &DialogView,
    range: std::ops::Range<usize>,
) -> Element {
    let elements: Vec<Element> = view.blocks[range]
        .iter()
        .filter_map(|block| match block {
            DialogBlock::Line {
                text: value,
                detail,
                style,
            } => Some(line(value, detail, *style)),
            DialogBlock::Code(code) => Some(
                container(text(code.clone()).font_size(36.0).color(palette::text))
                    .padding(Edges::symmetric(14.0, 14.0))
                    .border(|| Border::new(1.0, palette::border()))
                    .into_element(),
            ),
            DialogBlock::Buttons(buttons) => Some(
                row(buttons
                    .iter()
                    .map(|spec| dialog_button(app, chrome, surface, view.source, spec).grow(1.0))
                    .collect::<Vec<_>>())
                .gap(8.0)
                .into_element(),
            ),
            DialogBlock::Input { .. } => None,
        })
        .collect();
    column(elements).gap(8.0).into_element()
}

/// The panel of one open dialog. It is built when a dialog of a new kind opens; its parts
/// follow the dialog as Graphite changes it.
fn panel(
    app: &Rc<RefCell<crate::App>>,
    chrome: &ChromeState,
    surface: GpuSurfaceHandle,
    first: &DialogView,
) -> Element {
    let view = chrome.dialog;
    let source = first.source;
    let input_at = first
        .blocks
        .iter()
        .position(|block| matches!(block, DialogBlock::Input { .. }));
    let current = memo(move || view.get().filter(|view| view.source == source));

    let title_row = {
        let (app, chrome) = (Rc::clone(app), chrome.clone());
        dynamic(move || {
            let Some(view) = current.get() else {
                return vitral::view::empty();
            };
            let header: Vec<Element> = view
                .header
                .iter()
                .map(|spec| dialog_button(&app, &chrome, surface, source, spec))
                .collect();
            row((
                text(view.title.clone()).color(palette::text).grow(1.0),
                row(header).gap(8.0),
            ))
            .align_items(Align::Center)
            .into_element()
        })
    };

    let part = |range: fn(&DialogView, Option<usize>) -> std::ops::Range<usize>| {
        let (app, chrome) = (Rc::clone(app), chrome.clone());
        let shown = memo(move || current.get().map(|view| (view.blocks.clone(), view.keys)));
        dynamic(move || {
            shown.with(|_| ());
            let Some(view) = current.get_untracked() else {
                return vitral::view::empty();
            };
            let span = range(&view, input_at);
            blocks(&app, &chrome, surface, &view, span)
        })
    };
    let before = part(|view, input| 0..input.unwrap_or(view.blocks.len()));
    let after = part(|view, input| match input {
        Some(index) => (index + 1).min(view.blocks.len())..view.blocks.len(),
        None => view.blocks.len()..view.blocks.len(),
    });

    let mut parts = vec![title_row, before];
    if let Some(index) = input_at {
        let initial = match &first.blocks[index] {
            DialogBlock::Input { value } => value.clone(),
            _ => String::new(),
        };
        // The field's text follows Graphite when Graphite changes it.
        let value = signal(initial);
        effect(move || {
            let latest = current.with(|view| {
                view.as_ref().and_then(|view| {
                    view.blocks.iter().find_map(|block| match block {
                        DialogBlock::Input { value } => Some(value.clone()),
                        _ => None,
                    })
                })
            });
            if let Some(latest) = latest {
                if latest != value.get_untracked() {
                    value.set(latest);
                }
            }
        });
        let focus = FocusHandle::new();
        let (change_app, change_chrome) = (Rc::clone(app), chrome.clone());
        let field = text_field(value)
            .skin(bare_field)
            .focus(focus)
            .accessible_label(first.title.clone())
            .on_change(move |text| {
                run_app_action(&change_app, &change_chrome, surface, |app| {
                    app.dialog_set_input(source, text);
                });
            });
        focus.focus();
        parts.push(
            row(field)
                .height(Length::Px(BUTTON_HEIGHT))
                .padding(Edges::symmetric(0.0, 6.0))
                .color(palette::text)
                .background(|| {
                    color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::BG, 0xffffff))
                })
                .border(|| Border::new(1.0, palette::accent()))
                .into_element(),
        );
        parts.push(after);
    }

    let (key_app, key_chrome) = (Rc::clone(app), chrome.clone());
    column(parts)
        .gap(10.0)
        .width(Length::Px(first.width))
        .padding(Edges::all(PADDING))
        .color(palette::text)
        .background(palette::sidebar)
        .border(|| Border::new(1.0, palette::border()))
        .on_key_down(move |event| {
            let Some(view) = current.get_untracked() else {
                return Propagation::Continue;
            };
            if !forwarded(&view, event) {
                return Propagation::Continue;
            }
            run_app_action(&key_app, &key_chrome, surface, |app| {
                app.modifiers = vitral_modifiers_to_winit(event.modifiers);
                app.refresh_command_context();
                app.handle_app_key_press(&vitral_key_event_to_app(event));
            });
            Propagation::Stop
        })
        .into_element()
}

/// The open dialog, rebuilt each time a dialog of another kind opens.
pub(crate) fn build_dialog(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Element {
    let view = chrome.dialog;
    let source = memo(move || view.with(|view| view.as_ref().map(|view| view.source)));
    let contents = dynamic(move || {
        let Some(source) = source.get() else {
            return vitral::view::empty();
        };
        let Some(first) = view.get_untracked() else {
            return vitral::view::empty();
        };
        let open = signal(true);
        let title = ElementRef::new();
        let (panel_app, panel_chrome) = (Rc::clone(&app), chrome.clone());
        let label = first.title.clone();
        let opaque = first.opaque_backdrop;
        let overlay = Overlay::new(open, move || {
            panel(&panel_app, &panel_chrome, surface, &first)
                .focusable()
                .tab_stop(false)
                .element_ref(title)
                .semantics(
                    Semantics::new(Role::Dialog)
                        .modal(true)
                        .label(label.clone()),
                )
        })
        .centered()
        .modal(move || {
            if opaque {
                color_from_hex_u32(0x111111)
            } else {
                Color::TRANSPARENT
            }
        })
        .focus_first()
        .close_on_escape(false)
        .outside_press(
            if view.with_untracked(|view| view.as_ref().is_some_and(|view| view.close_on_outside)) {
                OutsidePress::Consume
            } else {
                OutsidePress::Ignore
            },
        );
        let (dismiss_app, dismiss_chrome) = (Rc::clone(&app), chrome.clone());
        let overlay = overlay.on_dismiss(move |_| {
            run_app_action(&dismiss_app, &dismiss_chrome, surface, |app| {
                app.dialog_dismiss(source);
            });
        });
        container(()).size(0.0, 0.0).overlay(overlay).into_element()
    });
    container(contents)
        .absolute(vitral::layout::Inset::default())
        .size(0.0, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vitral_testing::TestHarness;

    /// An app with a small workspace, its chrome state, and a harness showing the native
    /// dialog over a focusable area standing in for the editor surface.
    fn harness() -> (
        crate::test_support::TempDir,
        Rc<RefCell<crate::App>>,
        ChromeState,
        TestHarness,
    ) {
        let dir = crate::test_support::TempDir::new();
        std::fs::create_dir(dir.path().join("src")).unwrap();
        std::fs::write(dir.path().join("src/main.rs"), "fn main() {}\n").unwrap();
        let mut app = crate::App::new_with_options(dir.path().to_path_buf(), None, true);
        app.tree.refresh();
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 1.0;
        app.viewport_metrics = Some((1000.0, 700.0, 20.0, 9.0));
        let app = Rc::new(RefCell::new(app));
        let chrome = ChromeState::new();
        let (view_app, view_chrome) = (Rc::clone(&app), chrome.clone());
        let ui = TestHarness::new(1000.0, 700.0, move || {
            vitral::prelude::provide_look(super::super::look::graphite_look());
            container((
                container(vitral::view::empty())
                    .focus(FocusHandle::new())
                    .width(Length::Percent(1.0))
                    .height(Length::Percent(1.0)),
                build_dialog(view_app, view_chrome, GpuSurfaceHandle::new()),
            ))
            .width(Length::Percent(1.0))
            .height(Length::Percent(1.0))
        });
        (dir, app, chrome, ui)
    }

    fn sync(app: &Rc<RefCell<crate::App>>, chrome: &ChromeState) {
        chrome.sync_from_app(&app.borrow());
    }

    fn t(app: &Rc<RefCell<crate::App>>, key: &str) -> String {
        app.borrow().t(key).to_owned()
    }

    fn dialog_is_open(ui: &mut TestHarness) -> bool {
        !ui.all_by_role(Role::Dialog).is_empty()
    }

    #[test]
    fn a_delete_confirmation_runs_its_buttons_and_closes_on_a_press_outside() {
        let (dir, app, chrome, mut ui) = harness();
        let file = dir.path().join("src/main.rs");
        app.borrow_mut().explorer_delete_confirm = Some(file.clone());
        sync(&app, &chrome);
        assert!(dialog_is_open(&mut ui));
        let title = t(&app, "explorer.delete.title");
        assert!(ui.has_text(&title));

        ui.click_text(&t(&app, "explorer.delete.cancel"));
        assert!(app.borrow().explorer_delete_confirm.is_none());
        assert!(!dialog_is_open(&mut ui));
        assert!(file.exists());

        app.borrow_mut().explorer_delete_confirm = Some(file.clone());
        sync(&app, &chrome);
        ui.click(vitral::core::Point::new(20.0, 20.0));
        assert!(app.borrow().explorer_delete_confirm.is_none());
        assert!(file.exists());

        app.borrow_mut().explorer_delete_confirm = Some(file.clone());
        sync(&app, &chrome);
        let delete = ui
            .all_by_role(Role::Button)
            .into_iter()
            .find(|node| node.name == title)
            .expect("the delete button");
        let center = vitral::core::Point::new(
            delete.bounds.origin.x + delete.bounds.size.width / 2.0,
            delete.bounds.origin.y + delete.bounds.size.height / 2.0,
        );
        ui.click(center);
        assert!(!file.exists());
        assert!(!dialog_is_open(&mut ui));
    }

    #[test]
    fn a_name_prompt_edits_in_the_field_and_enter_creates_the_file() {
        let (dir, app, chrome, mut ui) = harness();
        {
            let mut app = app.borrow_mut();
            app.view_preferences.primary_sidebar_visible = false;
            app.explorer_select(dir.path().join("src"));
            app.explorer_new_entry(false);
        }
        sync(&app, &chrome);
        assert!(dialog_is_open(&mut ui));
        assert!(ui.focused_editor().is_some(), "the field has the focus");
        ui.type_text("notes.txt");
        assert_eq!(
            app.borrow().explorer_prompt.as_ref().unwrap().value,
            "notes.txt"
        );
        ui.press("Enter");
        assert!(dir.path().join("src/notes.txt").is_file());
        assert!(app.borrow().explorer_prompt.is_none());
        assert!(!dialog_is_open(&mut ui));
    }

    #[test]
    fn escape_cancels_a_prompt_in_graphite() {
        let (_dir, app, chrome, mut ui) = harness();
        app.borrow_mut()
            .open_name_prompt(crate::app::scm_branch_ui::NameTarget::Branch);
        sync(&app, &chrome);
        assert!(ui.has_text(&t(&app, "scm.prompt.new_branch")));
        ui.type_text("topic");
        assert_eq!(
            app.borrow().branch_name_prompt.as_ref().unwrap().value,
            "topic"
        );
        ui.press("Escape");
        assert!(app.borrow().branch_name_prompt.is_none());
        assert!(!dialog_is_open(&mut ui));
    }

    #[test]
    fn the_shortcut_reference_filters_as_typed_and_the_arrows_move_its_selection() {
        let (_dir, app, chrome, mut ui) = harness();
        app.borrow_mut()
            .open_help_modal(crate::app::help_menu::HelpPage::KeyboardShortcuts);
        sync(&app, &chrome);
        assert!(dialog_is_open(&mut ui));
        let all = ui.all_by_role(Role::ListBoxOption).len();
        assert_eq!(all, 1, "only the selected row is marked");
        ui.type_text("save");
        assert_eq!(app.borrow().help_modal.as_ref().unwrap().query, "save");
        ui.press("ArrowDown");
        assert_eq!(app.borrow().help_modal.as_ref().unwrap().selected, 1);
        ui.press("Escape");
        assert!(app.borrow().help_modal.is_none());
        assert!(!dialog_is_open(&mut ui));
    }

    #[test]
    fn the_welcome_page_buttons_run_their_command_and_close() {
        let (_dir, app, chrome, mut ui) = harness();
        app.borrow_mut()
            .open_help_modal(crate::app::help_menu::HelpPage::Welcome);
        sync(&app, &chrome);
        let documents = app.borrow().documents.len();
        ui.click_text(&t(&app, "help.new_file"));
        assert_eq!(app.borrow().documents.len(), documents + 1);
        assert!(app.borrow().help_modal.is_none());
        assert!(!dialog_is_open(&mut ui));
    }

    #[test]
    fn the_unsaved_question_lists_the_files_and_answers_with_its_buttons() {
        let (dir, app, chrome, mut ui) = harness();
        {
            let mut app = app.borrow_mut();
            let file = dir.path().join("notes.txt");
            std::fs::write(&file, "").unwrap();
            app.scm.commit_message = "message".into();
            app.open_file(file);
            app.editor_mut().insert("changed");
            app.perform_scm_action(crate::app::scm_ui::ScmAction::Commit(
                crate::scm_commit::CommitOptions::PLAIN,
            ));
        }
        sync(&app, &chrome);
        assert!(dialog_is_open(&mut ui));
        assert!(ui.has_text("• notes.txt"));
        ui.click_text(&t(&app, "unsaved_modal.cancel"));
        assert!(!app.borrow().unsaved_modal_visible());
        assert!(app.borrow().pending_commit_save.is_none());
        assert!(!dialog_is_open(&mut ui));
    }

    /// Renders a confirmation and a name prompt to `GRAPHITE_SNAPSHOT_DIR`, to look at them
    /// next to Graphite's own: `GRAPHITE_SNAPSHOT_DIR=<dir> cargo test -p graphite-app
    /// dialog_snapshots -- --ignored`.
    #[test]
    #[ignore]
    fn dialog_snapshots() {
        use crate::app::vitral_theme_adapter::{
            vitral_theme_choice, GraphiteThemePalette, GraphiteVitralThemeMode,
        };
        let Ok(out) = std::env::var("GRAPHITE_SNAPSHOT_DIR") else {
            return;
        };
        let (dir, app, chrome, mut ui) = harness();
        ui.set_theme(vitral_theme_choice(
            GraphiteVitralThemeMode::Graphite,
            &GraphiteThemePalette::current(),
            &crate::visual_themes::active(),
            14.0,
            100,
        ));
        let save = |ui: &mut TestHarness, name: &str| {
            let image = ui.render_image(1.0).expect("a GPU to render with");
            image::save_buffer(
                std::path::Path::new(&out).join(name),
                &image.pixels,
                image.width,
                image.height,
                image::ColorType::Rgba8,
            )
            .unwrap();
        };
        app.borrow_mut().explorer_delete_confirm = Some(dir.path().join("src/main.rs"));
        sync(&app, &chrome);
        save(&mut ui, "dialog_confirm.png");
        app.borrow_mut().explorer_delete_confirm = None;
        app.borrow_mut()
            .open_name_prompt(crate::app::scm_branch_ui::NameTarget::Branch);
        sync(&app, &chrome);
        ui.type_text("feature/native-dialogs");
        save(&mut ui, "dialog_prompt.png");
    }
}
