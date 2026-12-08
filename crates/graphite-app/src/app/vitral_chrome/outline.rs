//! The native outline: the declarations of the active file in the secondary side bar. A press
//! on a row goes to its declaration, a press on its chevron folds it, and typing filters the
//! outline while filtering on type is on.

use super::look::palette;
use super::{run_app_action, ChromeState};
use crate::app::editing::outline_view::OutlineView;
use crate::app::vitral_host::{vitral_key_event_to_app, vitral_modifiers_to_winit};
use crate::app::vitral_theme_adapter::color_from_hex_u32;
use crate::app::window::theme::Theme as GraphiteTheme;
use std::cell::RefCell;
use std::rc::Rc;
use vitral::layout::{Align, Inset, Length};
use vitral::prelude::{
    container, dynamic, row, text, Element, FocusHandle, GpuSurfaceHandle, MouseButton,
};
use vitral::view::{Key, NamedKey, Propagation, Role, Semantics};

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

fn line(view: &OutlineView, y: f32, content: String, color: vitral::core::Color) -> Element {
    place(
        view.pad,
        y,
        (view.rect.width - view.pad * 2.0).max(0.0),
        view.row_height,
        row(text(content).color(color))
            .align_items(Align::Center)
            .clip(),
    )
}

fn contents(view: &OutlineView) -> Element {
    let mut layers = vec![line(view, view.pad, view.title.clone(), palette::dim())];
    if let Some(filter) = &view.filter {
        layers.push(line(
            view,
            view.row_height * 1.5,
            format!("\u{2315} {filter}\u{258f}"),
            palette::text(),
        ));
    }
    let first = view.first_row();
    for (index, entry) in view.rows.iter().enumerate() {
        let top = first + index as f32 * view.row_height;
        let mut row_layers = Vec::new();
        if entry.current {
            row_layers.push(
                container(vitral::view::empty())
                    .width(Length::Percent(1.0))
                    .height(Length::Percent(1.0))
                    .background(|| {
                        color_from_hex_u32(GraphiteTheme::color(
                            GraphiteTheme::ACTIVE_ROW,
                            0xd6ebff,
                        ))
                    }),
            );
        }
        row_layers.push(line(view, 0.0, entry.label.clone(), palette::text()));
        let mut semantics = Semantics::new(Role::TreeItem)
            .label(entry.name.clone())
            .selected(entry.current)
            .level(entry.depth + 1);
        if entry.expandable {
            semantics = semantics.expanded(!entry.collapsed);
        }
        layers.push(
            place(
                0.0,
                top,
                view.rect.width,
                view.row_height,
                container(row_layers),
            )
            .semantics(semantics),
        );
    }
    container(layers)
        .width(Length::Percent(1.0))
        .height(Length::Percent(1.0))
}

/// The outline over the secondary side bar, while it is the side bar's view.
pub(crate) fn build_outline(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Element {
    let view = chrome.outline;
    let rect = move || {
        view.with(|view| view.as_ref().map(|view| view.rect))
            .unwrap_or_default()
    };
    let rows = dynamic(move || match view.get() {
        Some(view) => contents(&view),
        None => vitral::view::empty(),
    })
    .width(Length::Percent(1.0))
    .height(Length::Percent(1.0));
    let label = app
        .try_borrow()
        .map(|app| app.t("scm.outline.title").to_owned())
        .unwrap_or_default();
    let (down_app, down_chrome) = (Rc::clone(&app), chrome.clone());
    let (key_app, key_chrome) = (Rc::clone(&app), chrome.clone());

    container(rows)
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
        .focus(FocusHandle::new())
        .semantics(Semantics::new(Role::Tree).label(label))
        .on_pointer_down(move |event| {
            if event.button != Some(MouseButton::Left) {
                return;
            }
            let hit = view.with(|view| {
                view.as_ref()
                    .and_then(|view| view.row_at(event.local.x, event.local.y))
            });
            run_app_action(&down_app, &down_chrome, surface, |app| match hit {
                Some((row, on_chevron)) => app.outline_click(row, on_chevron),
                // A press elsewhere in the outline still sends typing to its filter.
                None => app.outline.focused = true,
            });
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
    use vitral::core::Point;
    use vitral_testing::TestHarness;

    const SOURCE: &str = "struct B;\n\nfn zebra() {\n    fn inner() {}\n}\n\nfn apple() {}\n";

    fn harness() -> (
        crate::test_support::TempDir,
        Rc<RefCell<crate::App>>,
        ChromeState,
        TestHarness,
    ) {
        let dir = crate::test_support::TempDir::new();
        let file = dir.path().join("main.rs");
        std::fs::write(&file, SOURCE).unwrap();
        let mut app = crate::App::new_with_options(dir.path().to_path_buf(), None, true);
        app.open_file(file);
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 1.0;
        app.viewport_metrics = Some((1000.0, 700.0, 20.0, 9.0));
        app.outline_visible = true;
        app.view_preferences.secondary_sidebar_visible = true;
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
                build_outline(view_app, view_chrome, GpuSurfaceHandle::new()),
            ))
            .width(Length::Percent(1.0))
            .height(Length::Percent(1.0))
        });
        (dir, app, chrome, ui)
    }

    fn row_point(chrome: &ChromeState, index: usize, on_chevron: bool) -> Point {
        let view = chrome.outline.get_untracked().expect("the outline");
        let x = if on_chevron {
            view.pad + 1.0
        } else {
            view.rect.width - 4.0
        };
        Point::new(
            view.rect.x + x,
            view.rect.y + view.first_row() + view.row_height * (index as f32 + 0.5),
        )
    }

    fn names(ui: &mut TestHarness) -> Vec<String> {
        ui.all_by_role(Role::TreeItem)
            .into_iter()
            .map(|item| item.name)
            .collect()
    }

    #[test]
    fn a_click_goes_to_the_declaration_and_the_chevron_folds_it() {
        let (_dir, app, chrome, mut ui) = harness();
        assert_eq!(names(&mut ui), ["B", "zebra", "inner", "apple"]);
        ui.click(row_point(&chrome, 3, false));
        assert_eq!(app.borrow().editor().cursor_line_col().0, 6);

        ui.click(row_point(&chrome, 1, true));
        chrome.sync_from_app(&app.borrow());
        assert_eq!(names(&mut ui), ["B", "zebra", "apple"]);
    }

    #[test]
    fn typing_filters_while_filtering_on_type() {
        let (_dir, app, chrome, mut ui) = harness();
        app.borrow_mut().outline_toggle_filter_on_type();
        chrome.sync_from_app(&app.borrow());
        ui.click(row_point(&chrome, 0, false));
        ui.type_text("ze");
        chrome.sync_from_app(&app.borrow());
        assert_eq!(app.borrow().outline.filter, "ze");
        assert_eq!(names(&mut ui), ["zebra"]);
        assert!(ui.has_text("\u{2315} ze\u{258f}"));
    }
}
