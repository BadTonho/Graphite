//! Native quick-input box: the command palette, the file picker and the symbol pickers, drawn
//! by Vitral where and as Graphite's renderer draws them. The text is a native field (caret,
//! selection, clipboard, undo and input methods); the items, the selection and every command
//! stay Graphite's own, so keyboard shortcuts and accepting work as before.

use super::{icons, run_app_action, ChromeState};
use crate::app::command_system::quick_input_view::{
    QuickInputIcon, QuickInputKind, QuickInputRowView, QuickInputView,
};
use crate::app::vitral_host::{
    vitral_key_event_to_app, vitral_modifiers_to_winit, vitral_scroll_to_winit,
};
use crate::app::vitral_theme_adapter::{color_from_hex_alpha, color_from_hex_u32};
use crate::app::window::theme::Theme as GraphiteTheme;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use vitral::core::{Bitmap, Color, Edges};
use vitral::layout::{Align, Inset, Length};
use vitral::prelude::{
    bitmap, column, container, dynamic, effect, memo, row, signal, text, text_field, Element,
    FocusHandle, GpuSurfaceHandle, MouseButton, Propagation, Signal,
};
use vitral::view::{Key, KeyEvent, NamedKey, Role, Semantics};
use vitral::widgets::TextFieldParts;

fn color(dark: u32, light: u32) -> Color {
    color_from_hex_u32(GraphiteTheme::color(dark, light))
}

fn text_color() -> Color {
    color(GraphiteTheme::TEXT, 0x1e1e1e)
}

fn dim_color() -> Color {
    color(GraphiteTheme::DIM, 0x616161)
}

/// Places `element` at (`x`, `y`) with this size, relative to its parent.
fn place(x: f32, y: f32, width: f32, height: f32, element: Element) -> Element {
    element
        .absolute(Inset {
            top: Some(y),
            left: Some(x),
            right: None,
            bottom: None,
        })
        .width(Length::Px(width.max(0.0)))
        .height(Length::Px(height.max(0.0)))
}

fn fill_rect(x: f32, y: f32, width: f32, height: f32, background: Color) -> Element {
    place(
        x,
        y,
        width,
        height,
        container(vitral::view::empty()).background(background),
    )
}

/// Whether Graphite handles `event` instead of the text field: moving and accepting the
/// selection, closing, and shortcuts. Typing and text editing keys stay with the field.
pub(crate) fn forwarded(event: &KeyEvent) -> bool {
    let modifiers = event.modifiers;
    if let Key::Named(named) = &event.key {
        if matches!(
            named,
            NamedKey::ArrowUp
                | NamedKey::ArrowDown
                | NamedKey::PageUp
                | NamedKey::PageDown
                | NamedKey::Enter
                | NamedKey::Escape
                | NamedKey::Tab
                | NamedKey::F(_)
        ) {
            return true;
        }
    }
    if !(modifiers.control || modifiers.alt || modifiers.meta) {
        return false;
    }
    // Ctrl+Alt with text is AltGr typing a character on many layouts.
    if event.text.as_deref().is_some_and(|text| !text.is_empty())
        && modifiers.control
        && modifiers.alt
    {
        return false;
    }
    let editing = match &event.key {
        Key::Character(key) => {
            (modifiers.control || modifiers.meta)
                && !modifiers.alt
                && matches!(
                    key.to_lowercase().as_str(),
                    "a" | "c" | "v" | "x" | "z" | "y"
                )
        }
        Key::Named(named) => {
            !modifiers.alt
                && matches!(
                    named,
                    NamedKey::ArrowLeft
                        | NamedKey::ArrowRight
                        | NamedKey::Home
                        | NamedKey::End
                        | NamedKey::Backspace
                        | NamedKey::Delete
                )
        }
        _ => false,
    };
    !editing
}

thread_local! {
    /// Icon theme pictures by image id, so a row keeps its texture between rebuilds.
    static BITMAPS: RefCell<HashMap<u64, Bitmap>> = RefCell::new(HashMap::new());
}

fn row_bitmap(id: u64, width: u32, height: u32, rgba: &[u8]) -> Option<Bitmap> {
    BITMAPS.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(found) = cache.get(&id) {
            return Some(found.clone());
        }
        let picture = Bitmap::from_rgba8(width, height, rgba.to_vec()).ok()?;
        if cache.len() >= 256 {
            cache.clear();
        }
        cache.insert(id, picture.clone());
        Some(picture)
    })
}

fn row_icon(icon: &QuickInputIcon, size: f32) -> Element {
    let image = match icon {
        QuickInputIcon::Glyph { glyph, color } => {
            icons::glyph(*glyph, size, color_from_hex_u32(*color))
        }
        QuickInputIcon::Image {
            id,
            width,
            height,
            rgba,
        } => match row_bitmap(*id, *width, *height, rgba) {
            Some(picture) => bitmap(picture)
                .width(Length::Px(size))
                .height(Length::Px(size)),
            None => vitral::view::empty(),
        },
    };
    container(image)
        .width(Length::Px(size))
        .height(Length::Px(size))
        .shrink(0.0)
        .align_items(Align::Center)
}

fn row_element(
    index: usize,
    item: &QuickInputRowView,
    view: &QuickInputView,
    selected: bool,
    hovered: Signal<Option<usize>>,
    accept: Rc<dyn Fn(usize)>,
) -> Element {
    let base = if item.enabled {
        text_color()
    } else {
        dim_color()
    };
    let highlight = if item.enabled {
        color(0x2aaaff, 0x0066bf)
    } else {
        dim_color()
    };
    let pad = view.pad;
    let mut parts: Vec<Element> = Vec::new();
    if let Some(icon) = &item.icon {
        parts.push(
            container(row_icon(icon, view.icon_size))
                .padding(Edges {
                    top: 0.0,
                    bottom: 0.0,
                    left: 0.0,
                    right: pad,
                })
                .shrink(0.0),
        );
    }
    for (segment, color) in [
        (&item.head, base),
        (&item.matched, highlight),
        (&item.tail, base),
    ] {
        if !segment.is_empty() {
            parts.push(text(segment.clone()).color(color).shrink(0.0));
        }
    }
    parts.push(container(vitral::view::empty()).grow(1.0));
    if !item.detail.is_empty() {
        parts.push(text(item.detail.clone()).color(dim_color()).shrink(0.0));
    }
    let active_row = GraphiteTheme::color(GraphiteTheme::ACTIVE_ROW, 0xd6ebff);
    row(parts)
        .align_items(Align::Center)
        .padding(Edges {
            top: 0.0,
            bottom: 0.0,
            left: pad * 2.0,
            right: pad * 2.0,
        })
        .clip()
        .width(Length::Percent(1.0))
        .height(Length::Px(view.row))
        .shrink(0.0)
        .background(move || {
            if selected {
                color_from_hex_u32(active_row)
            } else if hovered.get() == Some(index) {
                color_from_hex_alpha(active_row, 0.55)
            } else {
                Color::TRANSPARENT
            }
        })
        .semantics(
            Semantics::new(Role::ListBoxOption)
                .label(item.accessible.clone())
                .selected(selected),
        )
        .on_pointer_enter(move |_| hovered.set(Some(index)))
        .on_pointer_leave(move |_| {
            if hovered.get_untracked() == Some(index) {
                hovered.set(None);
            }
        })
        .on_pointer_down(move |event| {
            if event.button == Some(MouseButton::Left) {
                accept(index);
            }
        })
}

/// The list under the input: the visible rows, or the message shown when there are none.
fn list(view: Signal<Option<QuickInputView>>, accept: Rc<dyn Fn(usize)>) -> Element {
    let hovered: Signal<Option<usize>> = signal(None);
    dynamic(move || {
        let Some(view) = view.get() else {
            return vitral::view::empty();
        };
        if view.rows.is_empty() {
            let Some(message) = view.message.clone() else {
                return vitral::view::empty();
            };
            return row(text(message).color(dim_color()))
                .align_items(Align::Center)
                .padding(Edges {
                    top: 0.0,
                    bottom: 0.0,
                    left: view.pad * 2.0,
                    right: view.pad * 2.0,
                })
                .clip()
                .width(Length::Percent(1.0))
                .height(Length::Px(view.row));
        }
        let rows: Vec<Element> = view
            .rows
            .iter()
            .enumerate()
            .map(|(index, item)| {
                row_element(
                    index,
                    item,
                    &view,
                    view.selected == Some(index),
                    hovered,
                    Rc::clone(&accept),
                )
            })
            .collect();
        column(rows).semantics(Semantics::new(Role::ListBox))
    })
    .width(Length::Percent(1.0))
    .height(Length::Percent(1.0))
}

/// The text field without a frame of its own: the input box around it is drawn by the box.
fn bare_field(parts: TextFieldParts) -> Element {
    row(parts.input.grow(1.0))
        .align_items(Align::Center)
        .grow(1.0)
}

/// One open picker: built when it opens, it takes the keyboard focus.
fn picker_box(
    app: &Rc<RefCell<crate::App>>,
    chrome: &ChromeState,
    surface: GpuSurfaceHandle,
    first: QuickInputView,
) -> Element {
    let view = chrome.quick_input;
    let (w, h) = (first.rect.width, first.rect.height);
    let unit = 1.0 / first.scale;
    let pad = first.pad;
    let input_height = first.input_height;

    // The field's text follows Graphite's query when Graphite changes it.
    let query = signal(first.query.clone());
    effect(move || {
        if let Some(current) = view.with(|view| view.as_ref().map(|view| view.query.clone())) {
            if current != query.get_untracked() {
                query.set(current);
            }
        }
    });

    let field_focus = FocusHandle::new();
    let (change_app, change_chrome) = (Rc::clone(app), chrome.clone());
    let mut field = text_field(query)
        .skin(bare_field)
        .focus(field_focus)
        .accessible_label(first.placeholder.clone())
        .password(move || view.with(|view| view.as_ref().is_some_and(|view| view.masked)))
        .on_change(move |text| {
            run_app_action(&change_app, &change_chrome, surface, |app| {
                app.quick_input_set_query(text);
            });
        });
    if first.prefix.is_empty() {
        field = field.placeholder(first.placeholder.clone());
    }
    field_focus.focus();

    let (key_app, key_chrome) = (Rc::clone(app), chrome.clone());
    let input = row((
        text(first.prefix.clone()).color(text_color()).shrink(0.0),
        field,
    ))
    .align_items(Align::Center)
    .padding(Edges {
        top: 0.0,
        bottom: 0.0,
        left: pad,
        right: pad,
    })
    .clip()
    .color(text_color())
    .background(color(0x3c3c3c, 0xffffff))
    .on_key_down(move |event| {
        if !forwarded(event) {
            return Propagation::Continue;
        }
        run_app_action(&key_app, &key_chrome, surface, |app| {
            app.modifiers = vitral_modifiers_to_winit(event.modifiers);
            // Shortcuts are matched against the context keys, which must already say that a
            // picker is open.
            app.refresh_command_context();
            app.handle_app_key_press(&vitral_key_event_to_app(event));
        });
        Propagation::Stop
    });

    let accept: Rc<dyn Fn(usize)> = {
        let (app, chrome) = (Rc::clone(app), chrome.clone());
        Rc::new(move |index| {
            run_app_action(&app, &chrome, surface, |app| {
                app.quick_input_accept_row(index);
            });
        })
    };
    let height = memo(move || view.with(|view| view.as_ref().map_or(h, |view| view.rect.height)));
    let (wheel_app, wheel_chrome) = (Rc::clone(app), chrome.clone());
    let scale = first.scale;

    container((
        // Graphite's soft shadow and one-pixel border around the box.
        place(
            -4.0 * unit,
            0.0,
            w + 8.0 * unit,
            h + 6.0 * unit,
            container(vitral::view::empty()).background(Color::rgba(0.0, 0.0, 0.0, 0.18)),
        )
        .height(move || Length::Px(height.get() + 6.0 * unit)),
        place(
            -2.0 * unit,
            0.0,
            w + 4.0 * unit,
            h + 3.0 * unit,
            container(vitral::view::empty()).background(Color::rgba(0.0, 0.0, 0.0, 0.22)),
        )
        .height(move || Length::Px(height.get() + 3.0 * unit)),
        place(
            -unit,
            -unit,
            w + 2.0 * unit,
            h + 2.0 * unit,
            container(vitral::view::empty()).background(move || color(0x454545, 0xc8c8c8)),
        )
        .height(move || Length::Px(height.get() + 2.0 * unit)),
        place(
            0.0,
            0.0,
            w,
            h,
            container(vitral::view::empty())
                .background(move || color(GraphiteTheme::SIDEBAR, 0xf3f3f3)),
        )
        .height(move || Length::Px(height.get())),
        fill_rect(
            pad - unit,
            pad - unit,
            w - pad * 2.0 + 2.0 * unit,
            input_height + 2.0 * unit,
            color(GraphiteTheme::STATUS, 0x005a9e),
        ),
        place(pad, pad, w - pad * 2.0, input_height, input),
        place(0.0, first.header, w, h - first.header, list(view, accept))
            .height(move || Length::Px((height.get() - first.header).max(0.0))),
    ))
    .width(Length::Px(w))
    .height(move || Length::Px(height.get()))
    .on_wheel(move |event| {
        let (_, lines) = vitral_scroll_to_winit(event.delta, scale);
        let delta = lines.round() as isize;
        if delta != 0 {
            run_app_action(&wheel_app, &wheel_chrome, surface, |app| {
                app.quick_input_move_selection(delta);
            });
        }
        Propagation::Stop
    })
}

/// The quick-input box over the editor area, while a picker is open.
pub(crate) fn build_quick_input(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
    surface_focus: FocusHandle,
) -> Element {
    let view = chrome.quick_input;
    // Rebuilt, and focused, each time a different picker opens.
    let kind = memo(move || view.with(|view| view.as_ref().map(|view| view.kind)));
    let rect = move || {
        view.with(|view| view.as_ref().map(|view| view.rect))
            .unwrap_or_default()
    };
    // Whether a picker was open, so closing it gives the keyboard back to the editor area.
    let was_open = std::cell::Cell::new(false);
    let contents = dynamic(move || {
        let Some(_kind): Option<QuickInputKind> = kind.get() else {
            if was_open.replace(false) {
                surface_focus.focus();
            }
            return vitral::view::empty();
        };
        was_open.set(true);
        match view.get_untracked() {
            Some(first) => picker_box(&app, &chrome, surface, first),
            None => vitral::view::empty(),
        }
    })
    .width(Length::Percent(1.0))
    .height(Length::Percent(1.0));
    container(contents)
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use vitral::view::{Code, Modifiers};
    use vitral_testing::TestHarness;

    /// An app with the editor area's metrics set, its chrome state, and a harness showing the
    /// native box over an empty area as the shell does.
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
        let app = Rc::new(RefCell::new(app));
        let chrome = ChromeState::new();
        let (view_app, view_chrome) = (Rc::clone(&app), chrome.clone());
        let ui = TestHarness::new(1000.0, 700.0, move || {
            let surface_focus = FocusHandle::new();
            container((
                container(vitral::view::empty())
                    .focus(surface_focus)
                    .width(Length::Percent(1.0))
                    .height(Length::Percent(1.0)),
                build_quick_input(
                    view_app,
                    view_chrome,
                    GpuSurfaceHandle::new(),
                    surface_focus,
                ),
            ))
            .width(Length::Percent(1.0))
            .height(Length::Percent(1.0))
        });
        (dir, app, chrome, ui)
    }

    fn open_palette(app: &Rc<RefCell<crate::App>>, chrome: &ChromeState) {
        let mut app = app.borrow_mut();
        app.open_command_palette();
        app.refresh_command_context();
        chrome.sync_from_app(&app);
    }

    fn named(key: NamedKey) -> KeyEvent {
        KeyEvent::new(Key::Named(key), Code::Named(key))
    }

    #[test]
    fn the_palette_opens_focused_and_typing_filters_graphite_commands() {
        let (_dir, app, chrome, mut ui) = harness();
        assert!(!ui.has_text(">"));
        open_palette(&app, &chrome);
        assert!(ui.has_text(">"));
        assert!(
            ui.focused_editor().is_some(),
            "the field has the keyboard focus"
        );
        ui.type_text("trust");
        assert_eq!(
            app.borrow().command_palette.as_ref().unwrap().query,
            "trust"
        );
        let options = ui.all_by_role(Role::ListBoxOption);
        assert!(!options.is_empty());
        assert!(options.len() <= crate::app::command_system::quick_input::MAX_ROWS);
        let view = chrome.quick_input.get_untracked().unwrap();
        assert!(view
            .rows
            .iter()
            .all(|row| row.accessible.to_lowercase().contains("trust") || row.matched.is_empty()));
    }

    #[test]
    fn arrows_move_the_selection_and_escape_closes_and_returns_the_focus() {
        let (_dir, app, chrome, mut ui) = harness();
        open_palette(&app, &chrome);
        ui.key(named(NamedKey::ArrowDown));
        ui.key(named(NamedKey::ArrowDown));
        assert_eq!(app.borrow().command_palette.as_ref().unwrap().selected, 2);
        ui.key(named(NamedKey::ArrowUp));
        assert_eq!(app.borrow().command_palette.as_ref().unwrap().selected, 1);
        // Editing keys stay with the field.
        ui.type_text("ab");
        ui.key(named(NamedKey::Backspace));
        assert_eq!(app.borrow().command_palette.as_ref().unwrap().query, "a");
        ui.key(named(NamedKey::Escape));
        assert!(app.borrow().command_palette.is_none());
        assert!(chrome.quick_input.get_untracked().is_none());
        assert!(!ui.has_text(">"));
        assert!(ui.focused_editor().is_none());
        assert!(ui.focused().is_some(), "the editor area has the focus back");
    }

    #[test]
    fn enter_and_clicking_a_row_run_the_command() {
        let (dir, app, chrome, mut ui) = harness();
        app.borrow_mut().workspace_trust =
            Some(crate::app::phase5::WorkspaceTrust::open(dir.path().join("trust.json")).unwrap());
        let trusted = |app: &Rc<RefCell<crate::App>>| {
            let app = app.borrow();
            app.workspace_trust
                .as_ref()
                .unwrap()
                .is_trusted(app.tree.root())
        };
        open_palette(&app, &chrome);
        ui.type_text("graphite.security.trustWorkspace");
        ui.key(named(NamedKey::Enter));
        assert!(app.borrow().command_palette.is_none());
        assert!(trusted(&app));

        open_palette(&app, &chrome);
        ui.type_text("graphite.security.revokeWorkspaceTrust");
        let bounds = ui.all_by_role(Role::ListBoxOption)[0].bounds;
        ui.click(vitral::core::Point::new(
            bounds.origin.x + bounds.size.width * 0.5,
            bounds.origin.y + bounds.size.height * 0.5,
        ));
        assert!(app.borrow().command_palette.is_none());
        assert!(!trusted(&app));
    }

    #[test]
    fn the_file_picker_reuses_the_box_with_its_placeholder() {
        let (dir, app, chrome, mut ui) = harness();
        std::fs::write(
            dir.path().join("hello.rs"),
            "fn main() {}
",
        )
        .unwrap();
        {
            let mut app = app.borrow_mut();
            app.start_quick_open();
            app.quick_open.as_mut().unwrap().paths = vec![dir.path().join("hello.rs")];
            chrome.sync_from_app(&app);
        }
        assert!(ui.has_text("hello.rs"));
        assert!(ui.focused_editor().is_some());
        ui.key(named(NamedKey::Enter));
        assert!(app.borrow().quick_open.is_none());
    }

    /// Draws the open palette to `GRAPHITE_SNAPSHOT_DIR/quick_input.png` to compare it by eye
    /// with Graphite's renderer. Needs a GPU: `cargo test -p graphite-app quick_input_snapshot
    /// -- --ignored`.
    #[test]
    #[ignore]
    fn quick_input_snapshot() {
        let Ok(dir) = std::env::var("GRAPHITE_SNAPSHOT_DIR") else {
            return;
        };
        let (_temp, app, chrome, mut ui) = harness();
        open_palette(&app, &chrome);
        ui.type_text("open");
        let image = ui.render_image(1.0).expect("a GPU to render with");
        image::save_buffer(
            std::path::Path::new(&dir).join("quick_input.png"),
            &image.pixels,
            image.width,
            image.height,
            image::ColorType::Rgba8,
        )
        .unwrap();
    }

    fn key(key: Key, modifiers: Modifiers) -> KeyEvent {
        let mut event = KeyEvent::new(key, Code::Minus);
        event.modifiers = modifiers;
        event
    }

    fn ctrl() -> Modifiers {
        Modifiers {
            control: true,
            ..Modifiers::default()
        }
    }

    #[test]
    fn navigation_closing_and_shortcuts_go_to_graphite_while_editing_stays_in_the_field() {
        let none = Modifiers::default();
        for named in [
            NamedKey::ArrowUp,
            NamedKey::ArrowDown,
            NamedKey::PageDown,
            NamedKey::Enter,
            NamedKey::Escape,
            NamedKey::F(1),
        ] {
            assert!(forwarded(&key(Key::Named(named), none)), "{named:?}");
        }
        assert!(forwarded(&key(
            Key::Character("p".into()),
            Modifiers {
                control: true,
                shift: true,
                ..Modifiers::default()
            }
        )));
        for edit in ["a", "c", "v", "x", "z", "y"] {
            assert!(
                !forwarded(&key(Key::Character(edit.into()), ctrl())),
                "{edit}"
            );
        }
        for named in [
            NamedKey::ArrowLeft,
            NamedKey::Backspace,
            NamedKey::Home,
            NamedKey::Delete,
        ] {
            assert!(!forwarded(&key(Key::Named(named), none)), "{named:?}");
            assert!(!forwarded(&key(Key::Named(named), ctrl())), "{named:?}");
        }
        assert!(!forwarded(&key(Key::Character("q".into()), none)));
        // AltGr typing a character.
        let mut altgr = key(
            Key::Character("@".into()),
            Modifiers {
                control: true,
                alt: true,
                ..Modifiers::default()
            },
        );
        altgr.text = Some("@".into());
        assert!(!forwarded(&altgr));
    }
}
