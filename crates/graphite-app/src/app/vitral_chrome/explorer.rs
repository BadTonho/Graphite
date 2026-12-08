//! The native explorer: the workspace tree in the primary side bar, laid out with Graphite's
//! row height, indentation and icons. Graphite keeps the tree, the selection and the scroll
//! position; the panel shows the rows in view and hands presses, drags, the wheel, the keyboard
//! and the name field of a new or renamed entry back to it.

use super::look::palette;
use super::{icons, run_app_action, ChromeState};
use crate::app::menus::workbench_dialog_view::DialogSource;
use crate::app::navigation::explorer_view::{
    EntryIconView, ExplorerRowKey, ExplorerRowView, ExplorerView,
};
use crate::app::vitral_host::{
    vitral_key_event_to_app, vitral_modifiers_to_winit, vitral_scroll_to_winit,
};
use crate::app::vitral_theme_adapter::color_from_hex_u32;
use crate::app::window::theme::Theme as GraphiteTheme;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use vitral::core::{Bitmap, Border, Color, Point};
use vitral::layout::{Align, Inset, Length};
use vitral::prelude::{
    bitmap, container, dynamic, effect, memo, row, signal, text, text_field, Element, FocusHandle,
    GpuSurfaceHandle, MouseButton,
};
use vitral::view::{Key, NamedKey, Propagation, Role, Semantics};
use vitral::widgets::TextFieldParts;

fn color(dark: u32, light: u32) -> Color {
    color_from_hex_u32(GraphiteTheme::color(dark, light))
}

/// Places `element` at `(x, y)` with the given size, relative to its parent.
fn place(x: f32, y: f32, width: f32, height: f32, element: Element) -> Element {
    element
        .absolute(Inset {
            top: Some(y),
            left: Some(x),
            right: None,
            bottom: None,
        })
        .width(Length::Px(width))
        .height(Length::Px(height))
}

fn entry_icon(icon: &EntryIconView, size: f32) -> Element {
    let picture = |image: &graphite_render::Image| {
        Bitmap::from_rgba8(image.width, image.height, image.rgba.to_vec())
            .ok()
            .map(|picture| {
                bitmap(picture)
                    .width(Length::Px(size))
                    .height(Length::Px(size))
            })
    };
    match icon {
        EntryIconView::None => None,
        EntryIconView::Glyph { glyph, color } => {
            Some(icons::glyph(*glyph, size, color_from_hex_u32(*color)))
        }
        EntryIconView::Image(image) => picture(image),
        EntryIconView::Mask { image, color } => {
            picture(image).map(|picture| picture.tint(color_from_hex_u32(*color)))
        }
    }
    .unwrap_or_else(vitral::view::empty)
}

/// Where the name of a row at `depth` starts, from the side bar's left edge.
fn name_left(view: &ExplorerView, depth: usize) -> f32 {
    view.pad
        + depth as f32 * view.indent
        + view.chevron_slot
        + view.row_height
        + 2.0 / scale_of(view)
}

/// Physical pixels per logical pixel, read back from the row height Graphite gave.
fn scale_of(view: &ExplorerView) -> f32 {
    let scale = crate::PAD / view.pad.max(f32::EPSILON);
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}

fn row_element(view: &ExplorerView, index: usize, entry: &ExplorerRowView) -> Element {
    let height = view.row_height;
    let top = height * 1.5 + index as f32 * height;
    let indent = view.pad + entry.depth as f32 * view.indent;
    let mut layers = Vec::new();
    if entry.highlighted {
        layers.push(place(
            0.0,
            0.0,
            view.rect.width,
            height,
            container(vitral::view::empty())
                .background(|| color(GraphiteTheme::ACTIVE_ROW, 0xd6ebff)),
        ));
    }
    if entry.dir && view.show_chevrons {
        let size = (height * 0.72).round();
        let chevron = if entry.expanded {
            crate::file_icons::CHEVRON_DOWN
        } else {
            crate::file_icons::CHEVRON_RIGHT
        };
        layers.push(place(
            indent + (view.chevron_slot - size) * 0.5,
            (height - size) * 0.5,
            size,
            size,
            icons::glyph(chevron, size, palette::dim()),
        ));
    }
    let icon_x = indent + view.chevron_slot;
    layers.push(place(
        icon_x + (height - view.icon_size) * 0.5,
        (height - view.icon_size) * 0.5,
        view.icon_size,
        view.icon_size,
        entry_icon(&entry.icon, view.icon_size),
    ));
    if !entry.editing {
        let left = icon_x + height + 4.0 / scale_of(view);
        layers.push(place(
            left,
            0.0,
            (view.rect.width - left).max(0.0),
            height,
            row(text(entry.name.clone()).color(palette::text()))
                .align_items(Align::Center)
                .clip(),
        ));
    }
    let mut semantics = Semantics::new(Role::TreeItem)
        .label(entry.name.clone())
        .selected(entry.highlighted)
        .level(entry.depth + 1);
    if entry.dir {
        semantics = semantics.expanded(entry.expanded);
    }
    place(0.0, top, view.rect.width, height, container(layers)).semantics(semantics)
}

/// The rows, the title and the scroll bar's thumb.
fn contents(view: &ExplorerView) -> Element {
    let unit = 1.0 / scale_of(view);
    let mut layers = vec![place(
        view.pad,
        view.row_height * 0.25,
        (view.rect.width - view.pad).max(0.0),
        view.row_height,
        row(text(view.title.clone()).color(palette::dim())).clip(),
    )];
    layers.extend(
        view.rows
            .iter()
            .enumerate()
            .map(|(index, row)| row_element(view, index, row)),
    );
    if let Some((top, height)) = view.thumb {
        layers.push(place(
            view.rect.width - 3.0 * unit,
            view.row_height * 1.5 + top,
            3.0 * unit,
            height,
            container(vitral::view::empty()).background(palette::dim),
        ));
    }
    container(layers)
        .width(Length::Percent(1.0))
        .height(Length::Percent(1.0))
}

/// The row under `y`, measured from the side bar's top edge.
fn row_at(view: &ExplorerView, y: f32) -> Option<ExplorerRowKey> {
    let first = view.row_height * 1.5;
    if y < first || view.row_height <= 0.0 {
        return None;
    }
    let index = ((y - first) / view.row_height) as usize;
    view.rows.get(index).map(|row| row.key)
}

fn bare_field(parts: TextFieldParts) -> Element {
    row(parts.input.grow(1.0))
        .align_items(Align::Center)
        .grow(1.0)
}

/// Where the name field goes, while one is open: `(left, top, width)` in the side bar.
fn field_slot(view: &ExplorerView) -> Option<(f32, f32, f32)> {
    view.prompt.as_ref()?;
    let (index, row) = view.rows.iter().enumerate().find(|(_, row)| row.editing)?;
    let left = name_left(view, row.depth);
    let unit = 1.0 / scale_of(view);
    Some((
        left,
        view.row_height * 1.5 + index as f32 * view.row_height,
        (view.rect.width - 8.0 * unit - left).max(40.0 * unit),
    ))
}

/// The name field of a new or renamed entry: Enter applies it, Escape cancels it.
fn name_field(
    app: &Rc<RefCell<crate::App>>,
    chrome: &ChromeState,
    surface: GpuSurfaceHandle,
    panel_focus: FocusHandle,
    (left, top, width): (f32, f32, f32),
    row_height: f32,
) -> Element {
    let view = chrome.explorer;
    let value = signal(
        view.with(|view| view.as_ref().and_then(|view| view.prompt.clone()))
            .unwrap_or_default(),
    );
    effect(move || {
        if let Some(current) = view.with(|view| view.as_ref().and_then(|view| view.prompt.clone()))
        {
            if current != value.get_untracked() {
                value.set(current);
            }
        }
    });
    let focus = FocusHandle::new();
    focus.focus();
    let (change_app, change_chrome) = (Rc::clone(app), chrome.clone());
    let (key_app, key_chrome) = (Rc::clone(app), chrome.clone());
    let label = app
        .try_borrow()
        .map(|app| app.t("explorer.name_field").to_owned())
        .unwrap_or_default();
    let field = text_field(value)
        .skin(bare_field)
        .focus(focus)
        .accessible_label(label)
        .on_change(move |text| {
            run_app_action(&change_app, &change_chrome, surface, |app| {
                app.dialog_set_input(DialogSource::ExplorerPrompt, text);
            });
        });
    place(
        left,
        top,
        width,
        row_height,
        row(field)
            .align_items(Align::Center)
            .clip()
            .color(palette::text())
            .background(|| color(GraphiteTheme::BG, 0xffffff))
            .border(|| Border::new(1.0, palette::accent())),
    )
    .on_key_down(move |event| match &event.key {
        Key::Named(named @ (NamedKey::Enter | NamedKey::Escape)) => {
            let key = winit::keyboard::Key::Named(match named {
                NamedKey::Enter => winit::keyboard::NamedKey::Enter,
                _ => winit::keyboard::NamedKey::Escape,
            });
            run_app_action(&key_app, &key_chrome, surface, |app| {
                app.handle_explorer_prompt_key(&key, None);
            });
            panel_focus.focus();
            Propagation::Stop
        }
        _ => Propagation::Continue,
    })
}

/// The explorer over the primary side bar, while it is the side bar's view.
pub(crate) fn build_explorer(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Element {
    let view = chrome.explorer;
    let rect = move || {
        view.with(|view| view.as_ref().map(|view| view.rect))
            .unwrap_or_default()
    };
    let panel_focus = FocusHandle::new();
    let rows = dynamic(move || match view.get() {
        Some(view) => contents(&view),
        None => vitral::view::empty(),
    })
    .width(Length::Percent(1.0))
    .height(Length::Percent(1.0));

    let slot = memo(move || {
        view.with(|view| {
            view.as_ref()
                .and_then(|view| field_slot(view).map(|slot| (slot, view.row_height)))
        })
    });
    // Built again only when the field moves, so typing keeps its caret.
    let field = {
        let (app, chrome) = (Rc::clone(&app), chrome.clone());
        dynamic(move || match slot.get() {
            Some((at, row_height)) => {
                name_field(&app, &chrome, surface, panel_focus, at, row_height)
            }
            None => vitral::view::empty(),
        })
        .width(Length::Percent(1.0))
        .height(Length::Percent(1.0))
        .pointer_transparent()
    };

    let label = app
        .try_borrow()
        .map(|app| app.t("activity.explorer").to_owned())
        .unwrap_or_default();
    // Where the panel starts in the window, from the last pointer event, so a point the
    // context menu receives can be read in the panel.
    let origin = Rc::new(Cell::new(Point::new(0.0, 0.0)));
    let row_under = move |y: f32| view.with(|view| view.as_ref().and_then(|view| row_at(view, y)));

    let (down_app, down_chrome, down_origin) =
        (Rc::clone(&app), chrome.clone(), Rc::clone(&origin));
    let (up_app, up_chrome) = (Rc::clone(&app), chrome.clone());
    let move_origin = Rc::clone(&origin);
    let (menu_app, menu_chrome) = (Rc::clone(&app), chrome.clone());
    let (wheel_app, wheel_chrome) = (Rc::clone(&app), chrome.clone());
    let (key_app, key_chrome) = (Rc::clone(&app), chrome.clone());
    let (focus_app, focus_chrome) = (Rc::clone(&app), chrome.clone());
    let scale = chrome.scale;

    container((rows, field))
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
        .clip()
        .background(palette::sidebar)
        .focus(panel_focus)
        .semantics(Semantics::new(Role::Tree).label(label))
        .on_focus(move || {
            run_app_action(&focus_app, &focus_chrome, surface, |app| {
                app.focus_region(crate::app::focus_regions::FocusRegion::Explorer);
            });
        })
        .on_pointer_move(move |event| {
            move_origin.set(Point::new(
                event.position.x - event.local.x,
                event.position.y - event.local.y,
            ));
        })
        .on_pointer_down(move |event| {
            down_origin.set(Point::new(
                event.position.x - event.local.x,
                event.position.y - event.local.y,
            ));
            if event.button != Some(MouseButton::Left) {
                return;
            }
            if let Some(key) = row_under(event.local.y) {
                run_app_action(&down_app, &down_chrome, surface, |app| {
                    app.explorer_row_pressed(key);
                });
            }
        })
        .on_pointer_up(move |event| {
            if event.button != Some(MouseButton::Left) {
                return;
            }
            let key = row_under(event.local.y);
            run_app_action(&up_app, &up_chrome, surface, |app| {
                app.explorer_row_released(key);
            });
        })
        .on_context_menu(move |point| {
            let start = origin.get();
            let local = Point::new(point.x - start.x, point.y - start.y);
            let key = row_under(local.y);
            let scale = scale.get_untracked();
            let side_bar = rect();
            let anchor = (
                (side_bar.x + local.x) * scale,
                (side_bar.y + local.y) * scale,
            );
            run_app_action(&menu_app, &menu_chrome, surface, |app| {
                app.explorer_row_context_menu(key, anchor);
            });
        })
        .on_wheel(move |event| {
            let (_, lines) = vitral_scroll_to_winit(event.delta, scale.get_untracked());
            let rows = if lines.round() == 0.0 && lines != 0.0 {
                lines.signum() as isize
            } else {
                lines.round() as isize
            };
            if rows != 0 {
                run_app_action(&wheel_app, &wheel_chrome, surface, |app| {
                    app.explorer_scroll_by(rows);
                });
            }
            Propagation::Stop
        })
        .on_key_down(move |event| {
            if matches!(event.key, Key::Named(NamedKey::Tab)) {
                return Propagation::Continue;
            }
            run_app_action(&key_app, &key_chrome, surface, |app| {
                app.modifiers = vitral_modifiers_to_winit(event.modifiers);
                app.refresh_command_context();
                app.handle_app_key_press(&vitral_key_event_to_app(event));
            });
            Propagation::Stop
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use vitral_testing::TestHarness;

    /// An app with a small workspace, its chrome state, and a harness showing the native
    /// explorer beside a focusable area standing in for the editor surface.
    fn harness() -> (
        crate::test_support::TempDir,
        Rc<RefCell<crate::App>>,
        ChromeState,
        TestHarness,
    ) {
        let dir = crate::test_support::TempDir::new();
        std::fs::create_dir(dir.path().join("src")).unwrap();
        std::fs::write(dir.path().join("src/main.rs"), "fn main() {}\n").unwrap();
        std::fs::write(dir.path().join("readme.md"), "# readme\n").unwrap();
        let mut app = crate::App::new_with_options(dir.path().to_path_buf(), None, true);
        app.tree.refresh();
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 1.0;
        app.viewport_metrics = Some((1000.0, 700.0, 20.0, 9.0));
        app.view_preferences.primary_sidebar_visible = true;
        let app = Rc::new(RefCell::new(app));
        let chrome = ChromeState::new();
        chrome.sync_from_app(&app.borrow());
        let (view_app, view_chrome) = (Rc::clone(&app), chrome.clone());
        let ui = TestHarness::new(1000.0, 700.0, move || {
            vitral::prelude::provide_look(super::super::look::graphite_look());
            container((
                container(vitral::view::empty())
                    .focus(FocusHandle::new())
                    .width(Length::Percent(1.0))
                    .height(Length::Percent(1.0)),
                build_explorer(view_app, view_chrome, GpuSurfaceHandle::new()),
            ))
            .width(Length::Percent(1.0))
            .height(Length::Percent(1.0))
        });
        (dir, app, chrome, ui)
    }

    fn sync(app: &Rc<RefCell<crate::App>>, chrome: &ChromeState, _ui: &mut TestHarness) {
        chrome.sync_from_app(&app.borrow());
    }

    /// The middle of row `index` of the list, in the window.
    fn row_point(chrome: &ChromeState, index: usize) -> Point {
        let view = chrome.explorer.get_untracked().expect("the explorer");
        Point::new(
            view.rect.x + view.rect.width * 0.5,
            view.rect.y + view.row_height * (1.5 + index as f32 + 0.5),
        )
    }

    fn items(ui: &mut TestHarness) -> Vec<String> {
        ui.all_by_role(Role::TreeItem)
            .into_iter()
            .map(|item| item.name)
            .collect()
    }

    #[test]
    fn the_tree_shows_the_workspace_rows() {
        let (_dir, _app, _chrome, mut ui) = harness();
        assert_eq!(ui.all_by_role(Role::Tree).len(), 1);
        assert_eq!(items(&mut ui), vec!["src", "readme.md"]);
    }

    #[test]
    fn a_click_opens_a_folder_and_a_file() {
        let (_dir, app, chrome, mut ui) = harness();
        ui.click(row_point(&chrome, 0));
        sync(&app, &chrome, &mut ui);
        assert_eq!(items(&mut ui), vec!["src", "main.rs", "readme.md"]);
        assert!(app.borrow().explorer_focused);

        let point = row_point(&chrome, 1);
        ui.click(point);
        let app = app.borrow();
        let open = app.documents[app.active_document()].buffer.path().unwrap();
        assert!(open.ends_with("main.rs"));
    }

    #[test]
    fn the_wheel_scrolls_and_the_keyboard_moves_the_selection() {
        let (_dir, app, chrome, mut ui) = harness();
        let point = row_point(&chrome, 1);
        ui.click(point);
        sync(&app, &chrome, &mut ui);
        ui.press("ArrowUp");
        sync(&app, &chrome, &mut ui);
        assert!(app
            .borrow()
            .explorer_selected
            .as_deref()
            .is_some_and(|path| path.ends_with("src")));

        ui.scroll(
            point,
            vitral::prelude::ScrollDelta::Lines { x: 0.0, y: 1.0 },
        );
        sync(&app, &chrome, &mut ui);
        assert_eq!(app.borrow().explorer_scroll, 1);
    }

    #[test]
    fn the_name_field_creates_the_typed_file() {
        let (dir, app, chrome, mut ui) = harness();
        app.borrow_mut().explorer_new_entry(false);
        sync(&app, &chrome, &mut ui);
        let field = ui.all_by_role(Role::TextInput);
        assert_eq!(field.len(), 1, "the name field is open");
        ui.type_text("notes.txt");
        sync(&app, &chrome, &mut ui);
        assert_eq!(
            app.borrow()
                .explorer_prompt
                .as_ref()
                .map(|prompt| prompt.value.as_str()),
            Some("notes.txt")
        );
        ui.press("Enter");
        sync(&app, &chrome, &mut ui);
        assert!(app.borrow().explorer_prompt.is_none());
        assert!(dir.path().join("notes.txt").is_file());
        assert!(ui.all_by_role(Role::TextInput).is_empty());
    }

    #[test]
    fn escape_cancels_the_name_field() {
        let (_dir, app, chrome, mut ui) = harness();
        app.borrow_mut().explorer_new_entry(true);
        sync(&app, &chrome, &mut ui);
        ui.type_text("draft");
        ui.press("Escape");
        sync(&app, &chrome, &mut ui);
        assert!(app.borrow().explorer_prompt.is_none());
        assert!(ui.all_by_role(Role::TextInput).is_empty());
    }

    #[test]
    fn the_context_menu_opens_for_the_row_under_the_pointer() {
        let (_dir, app, chrome, mut ui) = harness();
        let point = row_point(&chrome, 1);
        ui.pointer_down(point, MouseButton::Right);
        ui.pointer_up(point, MouseButton::Right);
        let app = app.borrow();
        assert!(app.explorer_context_menu.is_some());
        assert!(app
            .explorer_selected
            .as_deref()
            .is_some_and(|path| path.ends_with("readme.md")));
    }

    #[test]
    fn the_panel_hides_when_another_view_covers_the_side_bar() {
        let (_dir, app, chrome, mut ui) = harness();
        app.borrow_mut().scm.visible = true;
        sync(&app, &chrome, &mut ui);
        assert!(ui.all_by_role(Role::Tree).is_empty());
    }
}
