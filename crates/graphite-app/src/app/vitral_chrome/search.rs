//! The native find bar and project search panel: real text fields for the query, the
//! replacement and the file filters, option check boxes, and the results as rows that open on a
//! click. Keys Graphite binds there (Enter, Escape, the arrows, shortcuts) still reach it.

use super::field_skin::FieldHandlers;
use super::look::palette;
use super::quick_input::forwarded;
use super::{run_app_action, ChromeState};
use crate::app::navigation::search_view::{SearchField, SearchToggleView};
use crate::app::vitral_host::{vitral_key_event_to_app, vitral_modifiers_to_winit};
use crate::app::vitral_theme_adapter::color_from_hex_u32;
use crate::app::window::theme::Theme as GraphiteTheme;
use std::cell::RefCell;
use std::rc::Rc;
use vitral::core::{Border, Color, Edges};
use vitral::layout::{Align, Inset, Length};
use vitral::prelude::{
    checkbox, column, dynamic, effect, memo, row, signal, text, text_field, Element, FocusHandle,
    GpuSurfaceHandle, Memo, Signal, View,
};
use vitral::view::{Interaction, Key, KeyEvent, NamedKey, Propagation, Role, Semantics};

type App = Rc<RefCell<crate::App>>;

fn surface_color(dark: u32, light: u32) -> Color {
    color_from_hex_u32(GraphiteTheme::color(dark, light))
}

/// Hands `event` to Graphite, as the editor area would, while a search field has the focus.
fn forward_key(app: &App, chrome: &ChromeState, surface: GpuSurfaceHandle, event: &KeyEvent) {
    run_app_action(app, chrome, surface, |app| {
        app.modifiers = vitral_modifiers_to_winit(event.modifiers);
        app.refresh_command_context();
        app.handle_app_key_press(&vitral_key_event_to_app(event));
    });
}

/// Keys that leave a search field for Graphite: Tab stays with the chrome, which moves the
/// focus to the next field.
fn graphite_key(event: &KeyEvent) -> bool {
    forwarded(event) && !matches!(event.key, Key::Named(NamedKey::Tab))
}

/// A labelled text field whose text follows `value` when Graphite changes it.
fn labelled_field(
    label: String,
    value: Memo<String>,
    focus: FocusHandle,
    width: f32,
    on_change: impl FnMut(&str) + 'static,
    on_focus: impl FnMut() + 'static,
    on_key: impl FnMut(&KeyEvent) -> Propagation + 'static,
) -> Element {
    let text_value = signal(value.get_untracked());
    effect(move || {
        let current = value.get();
        if current != text_value.get_untracked() {
            text_value.set(current);
        }
    });
    let handlers = FieldHandlers::default()
        .on_focus(on_focus)
        .on_key_down(on_key);
    let field = text_field(text_value)
        .skin(handlers.skin())
        .focus(focus)
        .placeholder(label.clone())
        .accessible_label(label.clone())
        .on_change(on_change);
    row((
        text(label)
            .color(palette::dim())
            .width(Length::Px(width))
            .shrink(0.0),
        row(field)
            .align_items(Align::Center)
            .padding(Edges::new(0.0, 4.0, 0.0, 4.0))
            .grow(1.0)
            .height(Length::Percent(1.0))
            .clip()
            .background(|| surface_color(0x1f1f1f, 0xffffff))
            .border(move || {
                if focus.is_focused() {
                    Border::new(1.0, palette::accent())
                } else {
                    Border::new(1.0, surface_color(0x454545, 0xc8c8c8))
                }
            }),
    ))
    .align_items(Align::Center)
    .gap(6.0)
}

/// The option check boxes; a change runs `run` with the toggle's command.
fn toggles(views: Vec<SearchToggleView>, run: Rc<dyn Fn(&'static str)>) -> Element {
    row(views
        .into_iter()
        .map(|toggle| {
            let run = Rc::clone(&run);
            let command = toggle.command;
            checkbox(signal(toggle.on), text(toggle.label))
                .on_change(move |_| run(command))
                .into_element()
        })
        .collect::<Vec<_>>())
    .align_items(Align::Center)
    .gap(12.0)
}

/// Places a panel over the editor area at `rect`, from `rect` of the panel's view.
fn placed(
    element: Element,
    rect: impl Fn() -> crate::app::menus::menu_bar::ChromeRect + Copy + 'static,
) -> Element {
    element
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

fn find_bar(app: &App, chrome: &ChromeState, surface: GpuSurfaceHandle) -> Element {
    let view = chrome.find_bar;
    let labels = view
        .with_untracked(|view| view.as_ref().map(|view| view.labels.clone()))
        .unwrap_or_default();
    let label_width = 90.0;
    let row_height = view
        .with_untracked(|view| view.as_ref().map(|view| view.row_height))
        .unwrap_or(20.0);
    let query_focus = FocusHandle::new();
    let replace_focus = FocusHandle::new();
    let query = memo(move || {
        view.with(|view| view.as_ref().map(|view| view.query.clone()))
            .unwrap_or_default()
    });
    let replacement = memo(move || {
        view.with(|view| view.as_ref().and_then(|view| view.replacement.clone()))
            .unwrap_or_default()
    });
    let replacing = memo(move || {
        view.with(|view| view.as_ref().is_some_and(|view| view.replacement.is_some()))
    });
    // Tab in the legacy bar swaps the fields; the field Graphite types into has the focus.
    effect(move || {
        let editing = view.with(|view| view.as_ref().is_some_and(|view| view.editing_replacement));
        if editing {
            replace_focus.focus();
        } else {
            query_focus.focus();
        }
    });
    let handlers = |replacement: bool| {
        let (change_app, change_chrome) = (Rc::clone(app), chrome.clone());
        let (focus_app, focus_chrome) = (Rc::clone(app), chrome.clone());
        let (key_app, key_chrome) = (Rc::clone(app), chrome.clone());
        (
            move |text: &str| {
                run_app_action(&change_app, &change_chrome, surface, |app| {
                    app.find_bar_set_text(replacement, text);
                });
            },
            move || {
                run_app_action(&focus_app, &focus_chrome, surface, |app| {
                    if let Some(search) = app.local_search.as_mut() {
                        search.edit_replacement = replacement && search.replace;
                    }
                });
            },
            move |event: &KeyEvent| {
                if !graphite_key(event) {
                    return Propagation::Continue;
                }
                forward_key(&key_app, &key_chrome, surface, event);
                Propagation::Stop
            },
        )
    };
    let (change, focus, key) = handlers(false);
    let find = labelled_field(
        labels.find.clone(),
        query,
        query_focus,
        label_width,
        change,
        focus,
        key,
    );
    let message = text(move || {
        view.with(|view| view.as_ref().map(|view| view.message.clone()))
            .unwrap_or_default()
    })
    .color(palette::dim());
    let replace_label = labels.replace.clone();
    let replace_row = {
        let (change, focus, key) = handlers(true);
        let cell = RefCell::new(Some((change, focus, key)));
        dynamic(move || {
            if !replacing.get() {
                return vitral::view::empty();
            }
            // Built once while the bar replaces; the handlers move into the field.
            match cell.borrow_mut().take() {
                Some((change, focus, key)) => labelled_field(
                    replace_label.clone(),
                    replacement,
                    replace_focus,
                    label_width,
                    change,
                    focus,
                    key,
                )
                .height(Length::Px(row_height)),
                None => vitral::view::empty(),
            }
        })
    };
    let run: Rc<dyn Fn(&'static str)> = {
        let (app, chrome) = (Rc::clone(app), chrome.clone());
        Rc::new(move |command| {
            run_app_action(&app, &chrome, surface, |app| {
                app.execute_find_command(command)
            });
        })
    };
    let options = dynamic(move || {
        let views = view
            .with(|view| view.as_ref().map(|view| view.toggles.clone()))
            .unwrap_or_default();
        toggles(views, Rc::clone(&run))
    });
    let bar = column((
        row((find.grow(1.0), message))
            .align_items(Align::Center)
            .gap(8.0)
            .height(Length::Px(row_height)),
        replace_row.height(Length::Auto),
        options.height(Length::Px(row_height)),
    ))
    // The view leaves two rows, three while replacing, and half a row around them.
    .gap(row_height * 0.1)
    .padding(Edges::symmetric(row_height * 0.15, 8.0))
    .color(palette::text)
    .background(|| surface_color(GraphiteTheme::SIDEBAR, 0xf3f3f3))
    .semantics(Semantics::new(Role::Group).label(labels.find));
    placed(bar, move || {
        view.with(|view| view.as_ref().map(|view| view.rect))
            .unwrap_or_default()
    })
}

/// One result row: a click opens it.
fn result_row(
    result: &crate::app::navigation::search_view::SearchResultView,
    row_height: f32,
    open: Rc<dyn Fn(usize)>,
) -> Element {
    let index = result.index;
    let interaction = Interaction::new();
    let key_open = Rc::clone(&open);
    let selected = result.selected;
    row((
        text(result.location.clone())
            .color(palette::dim())
            .shrink(0.0),
        text(result.text.clone()).color(palette::text()),
    ))
    .align_items(Align::Center)
    .gap(12.0)
    .padding(Edges::symmetric(0.0, 8.0))
    .height(Length::Px(row_height))
    .width(Length::Percent(1.0))
    .clip()
    .interaction(interaction)
    .focus(FocusHandle::new())
    .semantics(
        Semantics::new(Role::ListBoxOption)
            .selected(selected)
            .label(format!("{}  {}", result.location, result.text)),
    )
    .background(move || {
        if selected {
            surface_color(GraphiteTheme::ACTIVE_ROW, 0xd6ebff)
        } else if interaction.is_hovered() {
            palette::hover()
        } else {
            Color::TRANSPARENT
        }
    })
    .on_click(move |_| open(index))
    .on_key_down(move |event| match event.key {
        Key::Named(NamedKey::Enter | NamedKey::Space) => {
            key_open(index);
            Propagation::Stop
        }
        _ => Propagation::Continue,
    })
}

fn project_search(app: &App, chrome: &ChromeState, surface: GpuSurfaceHandle) -> Element {
    let view = chrome.project_search;
    let labels = view
        .with_untracked(|view| view.as_ref().map(|view| view.labels.clone()))
        .unwrap_or_default();
    let label_width = 130.0;
    let field_text = move |field: SearchField| {
        memo(move || {
            view.with(|view| {
                view.as_ref().map(|view| match field {
                    SearchField::Query => view.query.clone(),
                    SearchField::Replacement => view.replacement.clone().unwrap_or_default(),
                    SearchField::Include => view
                        .filters
                        .as_ref()
                        .map(|filters| filters.0.clone())
                        .unwrap_or_default(),
                    SearchField::Exclude => view
                        .filters
                        .as_ref()
                        .map(|filters| filters.1.clone())
                        .unwrap_or_default(),
                })
            })
            .unwrap_or_default()
        })
    };
    let focuses = [
        FocusHandle::new(),
        FocusHandle::new(),
        FocusHandle::new(),
        FocusHandle::new(),
    ];
    let focus_of = move |field: SearchField| {
        focuses[match field {
            SearchField::Query => 0,
            SearchField::Replacement => 1,
            SearchField::Include => 2,
            SearchField::Exclude => 3,
        }]
    };
    // The field Graphite types into has the focus.
    effect(move || {
        if let Some(field) = view.with(|view| view.as_ref().map(|view| view.focus)) {
            let focus = focus_of(field);
            if !focus.is_focused() {
                focus.focus();
            }
        }
    });
    let make_field: Rc<dyn Fn(SearchField, String) -> Element> = {
        let (app, chrome) = (Rc::clone(app), chrome.clone());
        Rc::new(move |field: SearchField, label: String| {
            let (change_app, change_chrome) = (Rc::clone(&app), chrome.clone());
            let (focus_app, focus_chrome) = (Rc::clone(&app), chrome.clone());
            let (key_app, key_chrome) = (Rc::clone(&app), chrome.clone());
            labelled_field(
                label,
                field_text(field),
                focus_of(field),
                label_width,
                move |text| {
                    run_app_action(&change_app, &change_chrome, surface, |app| {
                        app.project_search_set_text(field, text);
                    });
                },
                move || {
                    run_app_action(&focus_app, &focus_chrome, surface, |app| {
                        app.project_search_focus(field);
                    });
                },
                move |event| {
                    if !graphite_key(event) {
                        return Propagation::Continue;
                    }
                    forward_key(&key_app, &key_chrome, surface, event);
                    Propagation::Stop
                },
            )
        })
    };
    let row_height = view
        .with_untracked(|view| view.as_ref().map(|view| view.row_height))
        .unwrap_or(20.0);
    let has_replacement = memo(move || {
        view.with(|view| view.as_ref().is_some_and(|view| view.replacement.is_some()))
    });
    let has_filters =
        memo(move || view.with(|view| view.as_ref().is_some_and(|view| view.filters.is_some())));
    let replacement = {
        let make_field = Rc::clone(&make_field);
        let label = labels.replace.clone();
        dynamic(move || match has_replacement.get() {
            true => {
                make_field(SearchField::Replacement, label.clone()).height(Length::Px(row_height))
            }
            false => vitral::view::empty(),
        })
    };
    let filters = {
        let make_field = Rc::clone(&make_field);
        let (include, exclude) = (labels.include.clone(), labels.exclude.clone());
        dynamic(move || match has_filters.get() {
            true => column((
                make_field(SearchField::Include, include.clone()).height(Length::Px(row_height)),
                make_field(SearchField::Exclude, exclude.clone()).height(Length::Px(row_height)),
            ))
            .into_element(),
            false => vitral::view::empty(),
        })
    };
    let count_label = labels.matches.clone();
    let count = text(move || {
        let count = view
            .with(|view| view.as_ref().map(|view| view.count))
            .unwrap_or_default();
        count_label.replace("{count}", &count.to_string())
    })
    .color(palette::dim());
    let run: Rc<dyn Fn(&'static str)> = {
        let (app, chrome) = (Rc::clone(app), chrome.clone());
        Rc::new(move |command| {
            run_app_action(&app, &chrome, surface, |app| {
                app.execute_project_search_command(command);
            });
        })
    };
    let options = dynamic(move || {
        let views = view
            .with(|view| view.as_ref().map(|view| view.toggles.clone()))
            .unwrap_or_default();
        toggles(views, Rc::clone(&run))
    });
    let open: Rc<dyn Fn(usize)> = {
        let (app, chrome) = (Rc::clone(app), chrome.clone());
        Rc::new(move |index| {
            run_app_action(&app, &chrome, surface, |app| {
                app.project_search_open_result(index);
            });
        })
    };
    let results = dynamic(move || {
        let rows = view
            .with(|view| view.as_ref().map(|view| view.results.clone()))
            .unwrap_or_default();
        column(
            rows.iter()
                .map(|result| result_row(result, row_height, Rc::clone(&open)))
                .collect::<Vec<_>>(),
        )
        .width(Length::Percent(1.0))
    })
    .semantics(Semantics::new(Role::ListBox).label(labels.results.clone()));
    let panel = column((
        row((
            make_field(SearchField::Query, labels.search.clone()).grow(1.0),
            count,
            options,
        ))
        .align_items(Align::Center)
        .gap(12.0)
        .height(Length::Px(row_height)),
        replacement,
        filters,
        results.grow(1.0),
    ))
    // The view leaves a row per field and per result, and a fifth of a row around them.
    .padding(Edges::symmetric(row_height * 0.1, 8.0))
    .clip()
    .color(palette::text)
    .background(|| surface_color(GraphiteTheme::SIDEBAR, 0xf3f3f3))
    .semantics(Semantics::new(Role::Group).label(labels.search));
    placed(panel, move || {
        view.with(|view| view.as_ref().map(|view| view.rect))
            .unwrap_or_default()
    })
}

/// Shows `build` while `open` holds, built again each time it opens.
fn while_open(open: Memo<bool>, build: impl Fn() -> Element + 'static) -> Element {
    dynamic(move || {
        if open.get() {
            // Built once per opening: the panel's own closures follow its view.
            vitral::reactive::untrack(&build)
        } else {
            vitral::view::empty()
        }
    })
    .absolute(Inset {
        top: Some(0.0),
        left: Some(0.0),
        right: None,
        bottom: None,
    })
}

/// The find bar over the bottom of the editor area, while it is open.
pub(crate) fn build_find_bar(app: App, chrome: ChromeState, surface: GpuSurfaceHandle) -> Element {
    let view = chrome.find_bar;
    let open = memo(move || view.with(Option::is_some));
    while_open(open, move || find_bar(&app, &chrome, surface))
}

/// The project search panel over the bottom of the editor area, while it is open.
pub(crate) fn build_project_search(
    app: App,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Element {
    let view: Signal<_> = chrome.project_search;
    let open = memo(move || view.with(Option::is_some));
    while_open(open, move || project_search(&app, &chrome, surface))
}

#[cfg(test)]
mod tests {
    use super::*;
    use vitral::prelude::container;
    use vitral_testing::TestHarness;

    fn harness() -> (crate::test_support::TempDir, App, ChromeState, TestHarness) {
        let dir = crate::test_support::TempDir::new();
        let file = dir.path().join("main.rs");
        std::fs::write(&file, "fn main() {\n    let answer = 42;\n}\n").unwrap();
        let mut app = crate::App::new_with_options(dir.path().to_path_buf(), None, true);
        app.open_file(file);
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
                build_find_bar(
                    Rc::clone(&view_app),
                    view_chrome.clone(),
                    GpuSurfaceHandle::new(),
                ),
                build_project_search(view_app, view_chrome, GpuSurfaceHandle::new()),
            ))
            .width(Length::Percent(1.0))
            .height(Length::Percent(1.0))
        });
        (dir, app, chrome, ui)
    }

    fn sync(app: &App, chrome: &ChromeState) {
        chrome.sync_from_app(&app.borrow());
    }

    #[test]
    fn the_find_bar_types_into_real_fields_and_toggles_options() {
        let (_dir, app, chrome, mut ui) = harness();
        app.borrow_mut().open_local_search(true);
        sync(&app, &chrome);
        assert_eq!(ui.all_by_role(Role::TextInput).len(), 2);
        ui.type_text("answer");
        assert_eq!(app.borrow().local_search.as_ref().unwrap().query, "answer");

        let regex = app.borrow().t("search.option.regex").to_owned();
        ui.click_role(Role::CheckBox, &regex);
        assert!(app.borrow().local_search.as_ref().unwrap().options.regex);

        let replace = app.borrow().t("search.native.replace").to_owned();
        ui.focus_role(Role::TextInput, &replace);
        ui.type_text("value");
        let app_ref = app.borrow();
        let search = app_ref.local_search.as_ref().unwrap();
        assert_eq!(search.replacement, "value");
        assert!(search.edit_replacement);
    }

    #[test]
    fn the_project_search_takes_the_query_and_opens_a_clicked_result() {
        let (dir, app, chrome, mut ui) = harness();
        app.borrow_mut().open_project_search_mode(false);
        sync(&app, &chrome);
        ui.type_text("answer");
        assert_eq!(app.borrow().search_query.as_deref(), Some("answer"));

        app.borrow_mut().search_results = vec![graphite_workspace::SearchResult {
            path: dir.path().join("main.rs"),
            line: 1,
            start: 8,
            end: 14,
            text: "    let answer = 42;".into(),
        }];
        sync(&app, &chrome);
        let options = ui.all_by_role(Role::ListBoxOption);
        assert_eq!(options.len(), 1);
        let name = options[0].name.clone();
        ui.click_role(Role::ListBoxOption, &name);
        let app = app.borrow();
        assert!(
            app.search_query.is_none(),
            "opening a result closes the search"
        );
        assert_eq!(app.editor().cursor_line_col(), (1, 8));
    }
}
