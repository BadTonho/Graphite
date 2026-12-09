//! The chrome the native workbench composes around Graphite's text editors, which keep their
//! own engine on the workbench surface: each group's breadcrumbs as buttons, a vertical scroll
//! bar beside its text, and the suggestion and quick fix lists as lists that take a click.

use super::look::palette;
use super::{run_app_action, ChromeState};
use crate::app::editing::editor_chrome_view::{
    BreadcrumbView, GroupChromeView, ScrollbarView, SuggestListView,
};
use crate::app::vitral_theme_adapter::color_from_hex_u32;
use crate::app::window::theme::Theme as GraphiteTheme;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use vitral::core::{Border, Color, Edges, Point};
use vitral::layout::{Align, Inset, Length};
use vitral::prelude::{
    column, container, dynamic, memo, row, text, Element, FocusHandle, GpuSurfaceHandle, Memo,
};
use vitral::view::{
    Control, ControlCx, ControlEvent, Interaction, Key, NamedKey, NumericValue, Orientation,
    Propagation, Role, Semantics,
};

type App = Rc<RefCell<crate::App>>;

/// The thumb never gets shorter than this, in logical pixels.
const MIN_THUMB: f32 = 18.0;

#[derive(Clone)]
struct Actions {
    app: App,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
    /// The editor area, which keeps the keyboard while the chrome around it is used.
    editor_focus: FocusHandle,
}

impl Actions {
    fn run(&self, action: impl FnOnce(&mut crate::App)) {
        run_app_action(&self.app, &self.chrome, self.surface, action);
    }
}

fn place(element: Element, x: f32, y: f32) -> Element {
    element.absolute(Inset {
        top: Some(y),
        left: Some(x),
        right: None,
        bottom: None,
    })
}

fn dim() -> Color {
    color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::DIM, 0x858585))
}

/// One breadcrumb: a button that opens what it leads to.
fn crumb_button(label: String, activate: Rc<dyn Fn()>) -> Element {
    let interaction = Interaction::new();
    let key_activate = Rc::clone(&activate);
    row(text(label.clone()).color(dim()))
        .align_items(Align::Center)
        .padding(Edges::symmetric(0.0, 3.0))
        .height(Length::Percent(1.0))
        .interaction(interaction)
        .focus(FocusHandle::new())
        .semantics(Semantics::new(Role::Button).label(label))
        .background(move || {
            if interaction.is_hovered() {
                palette::hover()
            } else {
                Color::TRANSPARENT
            }
        })
        .border(move || {
            if interaction.is_focus_visible() {
                Border::new(1.0, palette::accent())
            } else {
                Border::new(1.0, Color::TRANSPARENT)
            }
        })
        .on_click(move |_| activate())
        .on_key_down(move |event| match event.key {
            Key::Named(NamedKey::Enter | NamedKey::Space) => {
                key_activate();
                Propagation::Stop
            }
            _ => Propagation::Continue,
        })
}

fn breadcrumbs(group: u64, view: &BreadcrumbView, actions: &Actions) -> Element {
    let mut parts = Vec::new();
    for (index, crumb) in view.crumbs.iter().enumerate() {
        if index > 0 {
            parts.push(text("›").color(dim()).shrink(0.0));
        }
        let (actions, target) = (actions.clone(), crumb.target.clone());
        parts.push(crumb_button(
            crumb.label.clone(),
            Rc::new(move || actions.run(|app| app.open_breadcrumb(group, &target))),
        ));
    }
    place(
        row(parts)
            .align_items(Align::Center)
            .gap(2.0)
            .padding(Edges::symmetric(0.0, 4.0))
            .clip()
            .background(|| color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::BG, 0xffffff)))
            .semantics(Semantics::new(Role::Group).label(view.label.clone()))
            .width(Length::Px(view.rect.width))
            .height(Length::Px(view.rect.height)),
        view.rect.x,
        view.rect.y,
    )
}

/// Dragging the thumb, or pressing the track to jump there.
struct ScrollbarBehavior {
    view: ScrollbarView,
    /// Where the pointer took the thumb, from the thumb's top; `None` while not dragging.
    grab: Cell<Option<f32>>,
    actions: Actions,
}

impl ScrollbarBehavior {
    fn scroll_to(&self, cx: &ControlCx<'_>, position: Point) {
        let (Some(rect), Some(grab)) = (cx.rect(), self.grab.get()) else {
            return;
        };
        let line = self
            .view
            .line_at(position.y - rect.origin.y - grab, MIN_THUMB);
        let id = self.view.view;
        self.actions.run(|app| app.editor_scroll_view_to(id, line));
    }
}

impl Control for ScrollbarBehavior {
    fn event(&self, cx: &mut ControlCx<'_>, event: &ControlEvent<'_>) -> Propagation {
        match event {
            ControlEvent::PointerDown(pointer) => {
                let (top, height) = self.view.thumb(MIN_THUMB);
                let y = pointer.local.y;
                // A press beside the thumb brings its middle there.
                let grab = if y >= top && y < top + height {
                    y - top
                } else {
                    height * 0.5
                };
                self.grab.set(Some(grab));
                cx.capture_pointer();
                self.scroll_to(cx, pointer.position);
                Propagation::Stop
            }
            ControlEvent::PointerDrag(pointer) => {
                self.scroll_to(cx, pointer.position);
                Propagation::Stop
            }
            ControlEvent::PointerUp { .. } | ControlEvent::PointerCancel => {
                self.grab.set(None);
                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }
}

fn scrollbar(view: &ScrollbarView, label: &str, actions: &Actions) -> Element {
    let interaction = Interaction::new();
    let (top, height) = view.thumb(MIN_THUMB);
    let thumb = place(
        container(vitral::view::empty())
            .width(Length::Px(view.rect.width - 4.0))
            .height(Length::Px(height))
            .corner_radius(3.0)
            .background(move || {
                let alpha = if interaction.is_hovered() { 0.55 } else { 0.35 };
                let base = dim();
                Color::rgba(base.r, base.g, base.b, alpha)
            })
            .pointer_transparent(),
        2.0,
        top,
    );
    place(
        container(thumb)
            .width(Length::Px(view.rect.width))
            .height(Length::Px(view.rect.height))
            .interaction(interaction)
            .semantics(
                Semantics::new(Role::Slider)
                    .label(label.to_owned())
                    .orientation(Orientation::Vertical)
                    .numeric({
                        let (first, max) = (view.first_line as f64, view.max_line as f64);
                        move || NumericValue {
                            value: Some(first),
                            min: Some(0.0),
                            max: Some(max),
                            step: Some(1.0),
                        }
                    }),
            )
            .control(ScrollbarBehavior {
                view: view.clone(),
                grab: Cell::new(None),
                actions: actions.clone(),
            }),
        view.rect.x,
        view.rect.y,
    )
}

fn group_chrome(group: &GroupChromeView, scrollbar_label: &str, actions: &Actions) -> Element {
    let mut parts = Vec::new();
    if let Some(view) = &group.breadcrumb {
        parts.push(breadcrumbs(group.group, view, actions));
    }
    if let Some(view) = &group.scrollbar {
        parts.push(scrollbar(view, scrollbar_label, actions));
    }
    origin(container(parts))
}

/// `element` as a point at the workbench's corner: what it holds is placed from there, and the
/// pointer reaches what is under it everywhere but over what it holds.
fn origin(element: Element) -> Element {
    element.width(Length::Px(0.0)).height(Length::Px(0.0))
}

/// A suggestion list. Rows take a click without taking the keyboard, which stays with the
/// editor, where the arrows and Enter already move through the list and accept.
fn suggest_list(view: &SuggestListView, actions: &Actions) -> Element {
    let kind = view.kind;
    let row_height = view.row_height;
    let mut rows = Vec::new();
    if let Some(title) = &view.title {
        rows.push(
            row(text(title.clone()).color(palette::text))
                .align_items(Align::Center)
                .padding(Edges::symmetric(0.0, 6.0))
                .height(Length::Px(row_height)),
        );
    }
    if view.items.is_empty() {
        if let Some(empty) = &view.empty {
            rows.push(
                row(text(empty.clone()).color(dim()))
                    .align_items(Align::Center)
                    .padding(Edges::symmetric(0.0, 6.0))
                    .height(Length::Px(row_height)),
            );
        }
    }
    for (index, item) in view.items.iter().enumerate() {
        let selected = index == view.selected;
        let interaction = Interaction::new();
        let actions = actions.clone();
        rows.push(
            row(text(item.clone()).color(palette::text))
                .align_items(Align::Center)
                .padding(Edges::symmetric(0.0, 6.0))
                .height(Length::Px(row_height))
                .clip()
                .interaction(interaction)
                .semantics(
                    Semantics::new(Role::ListBoxOption)
                        .label(item.clone())
                        .selected(selected),
                )
                .background(move || {
                    if selected {
                        color_from_hex_u32(GraphiteTheme::color(
                            GraphiteTheme::ACTIVE_ROW,
                            0xd6ebff,
                        ))
                    } else if interaction.is_hovered() {
                        palette::hover()
                    } else {
                        Color::TRANSPARENT
                    }
                })
                .on_click(move |_| {
                    actions.run(|app| app.accept_suggestion(kind, index));
                    actions.editor_focus.focus();
                }),
        );
    }
    let label = view
        .title
        .clone()
        .unwrap_or_else(|| view.items.get(view.selected).cloned().unwrap_or_default());
    place(
        column(rows)
            .width(Length::Px(view.rect.width))
            .height(Length::Px(view.rect.height))
            .clip()
            .background(palette::sidebar)
            .border(|| Border::new(1.0, palette::border()))
            .semantics(Semantics::new(Role::ListBox).label(label)),
        view.rect.x,
        view.rect.y,
    )
}

/// The chrome around the editors, over the workbench surface. `editor_focus` is the editor
/// area's focus, given back after a suggestion is picked with the pointer.
pub(crate) fn build_editor_chrome(
    app: App,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
    editor_focus: FocusHandle,
) -> Element {
    let scrollbar_label = app
        .try_borrow()
        .map(|app| app.t("editor.scrollbar").to_owned())
        .unwrap_or_default();
    let actions = Actions {
        app,
        chrome: chrome.clone(),
        surface,
        editor_focus,
    };
    let view = chrome.editor_chrome;
    let groups: Memo<Vec<GroupChromeView>> = memo(move || view.with(|view| view.groups.clone()));
    let lists: Memo<(Option<SuggestListView>, Option<SuggestListView>)> =
        memo(move || view.with(|view| (view.completion.clone(), view.quick_fix.clone())));
    let groups_layer = {
        let actions = actions.clone();
        dynamic(move || {
            let groups = groups.get();
            vitral::reactive::untrack(|| {
                origin(container(
                    groups
                        .iter()
                        .map(|group| group_chrome(group, &scrollbar_label, &actions))
                        .collect::<Vec<_>>(),
                ))
            })
        })
    };
    let lists_layer = dynamic(move || {
        let (completion, quick_fix) = lists.get();
        vitral::reactive::untrack(|| {
            origin(container(
                completion
                    .iter()
                    .chain(quick_fix.iter())
                    .map(|list| suggest_list(list, &actions))
                    .collect::<Vec<_>>(),
            ))
        })
    });
    // The layers are points at the corner, so the pointer reaches the editors everywhere but
    // over the chrome itself.
    origin(container((origin(groups_layer), origin(lists_layer)))).absolute(Inset {
        top: Some(0.0),
        left: Some(0.0),
        right: None,
        bottom: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use vitral_testing::TestHarness;

    fn harness(
        lines: usize,
    ) -> (
        crate::test_support::TempDir,
        App,
        ChromeState,
        Rc<Cell<u32>>,
        TestHarness,
    ) {
        let dir = crate::test_support::TempDir::new();
        let path = dir.path().join("src").join("main.rs");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let text: String = (0..lines).map(|i| format!("let x{i} = {i};\n")).collect();
        std::fs::write(&path, text).unwrap();
        let mut app = crate::App::new_with_options(dir.path().to_path_buf(), None, true);
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 1.0;
        app.viewport_metrics = Some((1000.0, 700.0, 20.0, 9.0));
        app.view_preferences.breadcrumbs_visible = true;
        app.open_file(path);
        let app = Rc::new(RefCell::new(app));
        let chrome = ChromeState::new();
        chrome.sync_from_app(&app.borrow());
        // Counts the presses that reach the editor area under the chrome.
        let presses = Rc::new(Cell::new(0));
        let (view_app, view_chrome, view_presses) =
            (Rc::clone(&app), chrome.clone(), Rc::clone(&presses));
        let ui = TestHarness::new(1000.0, 700.0, move || {
            vitral::prelude::provide_look(super::super::look::graphite_look());
            let editor_focus = FocusHandle::new();
            container((
                container(vitral::view::empty())
                    .focus(editor_focus)
                    .on_click(move |_| view_presses.set(view_presses.get() + 1))
                    .width(Length::Percent(1.0))
                    .height(Length::Percent(1.0)),
                build_editor_chrome(view_app, view_chrome, GpuSurfaceHandle::new(), editor_focus),
            ))
            .width(Length::Percent(1.0))
            .height(Length::Percent(1.0))
        });
        (dir, app, chrome, presses, ui)
    }

    #[test]
    fn breadcrumbs_are_buttons_and_the_editor_still_takes_presses_beside_them() {
        let (_dir, _app, _chrome, presses, mut ui) = harness(5);
        for name in ["src", "main.rs"] {
            assert!(
                ui.find_role(Role::Button, name).is_some(),
                "{name} is a button"
            );
        }
        ui.click(Point::new(500.0, 400.0));
        assert_eq!(
            presses.get(),
            1,
            "the chrome lets the pointer through to the editor"
        );
    }

    #[test]
    fn pressing_the_scroll_bar_track_scrolls_the_text_there() {
        let (_dir, app, _chrome, _presses, mut ui) = harness(300);
        let label = app.borrow().t("editor.scrollbar").to_owned();
        let bar = ui.get_by_role(Role::Slider, &label);
        let bottom = Point::new(
            bar.bounds.origin.x + bar.bounds.size.width * 0.5,
            bar.bounds.origin.y + bar.bounds.size.height - 2.0,
        );
        ui.click(bottom);
        let line = app.borrow().editor_groups.active_view().scroll_line;
        assert!(line > 250, "the text scrolled to its end, at line {line}");
    }

    #[test]
    fn a_suggestion_is_accepted_with_a_click_and_the_editor_keeps_the_keyboard() {
        let (_dir, app, chrome, _presses, mut ui) = harness(0);
        {
            let mut app = app.borrow_mut();
            for label in ["alpha", "beta"] {
                app.completion_items.push(lsp_types::CompletionItem {
                    label: label.into(),
                    ..Default::default()
                });
            }
            chrome.sync_from_app(&app);
        }
        let found = ui.find_role(Role::ListBoxOption, "beta");
        assert!(found.is_some(), "the suggestions are listed");
        ui.click_role(Role::ListBoxOption, "beta");
        assert!(app.borrow().editor().text().starts_with("beta"));
        assert!(ui.focused().is_some(), "the editor area has the keyboard");
    }
}
