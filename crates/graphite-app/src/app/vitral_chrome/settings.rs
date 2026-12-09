//! The native Settings editor: a modal dialog with a real search field, the User and Workspace
//! scopes as tabs, the category tree, and a check box, a select or a number field for each
//! setting. Every change is written to the settings file of the scope at once.

use super::dialog::button_skin;
use super::field_skin::FieldHandlers;
use super::look::palette;
use super::{run_app_action, ChromeState};
use crate::app::menus::settings_editor::{
    SettingControl, SettingsCategoryView, SettingsEditorView, SettingsScope,
};
use crate::app::menus::workbench_dialog_view::ButtonStyle;
use crate::app::vitral_theme_adapter::color_from_hex_u32;
use crate::app::window::theme::Theme as GraphiteTheme;
use std::cell::RefCell;
use std::rc::Rc;
use vitral::core::{Border, Color, Edges};
use vitral::layout::{Align, Length};
use vitral::prelude::{
    button, checkbox, column, container, dynamic, effect, memo, number_field, row, select, signal,
    text, text_field, Element, FocusHandle, GpuSurfaceHandle, Memo, Propagation, ScrollAxes,
    SelectOption, Signal, View,
};
use vitral::view::{
    ElementRef, Interaction, Key, NamedKey, OutsidePress, Overlay, Role, Semantics,
};

type App = Rc<RefCell<crate::App>>;

const ROW_HEIGHT: f32 = 26.0;
const SIDEBAR_WIDTH: f32 = 210.0;

/// Runs `action` on the app from a control of the editor.
#[derive(Clone)]
struct Actions {
    app: App,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
}

impl Actions {
    fn run(&self, action: impl FnOnce(&mut crate::App)) {
        run_app_action(&self.app, &self.chrome, self.surface, action);
    }
}

/// A row that is picked with a click, Enter or Space, such as a scope tab or a category.
fn pickable(
    content: Element,
    semantics: Semantics,
    selected: impl Fn() -> bool + Copy + 'static,
    pick: impl Fn() + 'static,
) -> Element {
    let interaction = Interaction::new();
    let pick = Rc::new(pick);
    let key_pick = Rc::clone(&pick);
    row(content)
        .align_items(Align::Center)
        .height(Length::Px(ROW_HEIGHT))
        .padding(Edges::symmetric(0.0, 10.0))
        .interaction(interaction)
        .focus(FocusHandle::new())
        .semantics(semantics)
        .background(move || {
            if selected() {
                color_from_hex_u32(GraphiteTheme::color(GraphiteTheme::ACTIVE_ROW, 0xe4e6f1))
            } else if interaction.is_hovered() {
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
        .on_click(move |_| pick())
        .on_key_down(move |event| match event.key {
            Key::Named(NamedKey::Enter | NamedKey::Space) => {
                key_pick();
                Propagation::Stop
            }
            _ => Propagation::Continue,
        })
}

fn search_field(view: Signal<Option<SettingsEditorView>>, actions: &Actions) -> Element {
    let initial = view
        .with_untracked(|view| view.as_ref().map(|view| view.search.clone()))
        .unwrap_or_default();
    let query = signal(initial);
    effect(move || {
        let latest = view.with(|view| view.as_ref().map(|view| view.search.clone()));
        if let Some(latest) = latest {
            if latest != query.get_untracked() {
                query.set(latest);
            }
        }
    });
    let placeholder = view
        .with_untracked(|view| view.as_ref().map(|view| view.search_placeholder.clone()))
        .unwrap_or_default();
    let actions = actions.clone();
    let field = text_field(query)
        .skin(FieldHandlers::default().skin())
        .placeholder(placeholder.clone())
        .accessible_label(placeholder)
        .on_change(move |text| actions.run(|app| app.settings_set_search(text)));
    row(field)
        .align_items(Align::Center)
        .height(Length::Px(30.0))
        .padding(Edges::symmetric(0.0, 8.0))
        .background(palette::sidebar)
        .border(|| Border::new(1.0, palette::border()))
}

fn scope_tabs(view: Signal<Option<SettingsEditorView>>, actions: &Actions) -> Element {
    let labels = view
        .with_untracked(|view| view.as_ref().map(|view| view.scope_labels.clone()))
        .unwrap_or_default();
    let scope = memo(move || view.with(|view| view.as_ref().map(|view| view.scope)));
    let tab = |label: String, which: SettingsScope| {
        let actions = actions.clone();
        let selected = move || scope.get() == Some(which);
        pickable(
            text(label.clone()).into_element(),
            Semantics::new(Role::Tab)
                .label(label)
                .selected(move || scope.get() == Some(which)),
            selected,
            move || actions.run(|app| app.settings_set_scope(which)),
        )
    };
    let [user, workspace] = labels;
    row((
        tab(user, SettingsScope::User),
        tab(workspace, SettingsScope::Workspace),
    ))
    .gap(8.0)
    .semantics(Semantics::new(Role::TabList))
}

fn category_row(category: &SettingsCategoryView, actions: &Actions) -> Element {
    let id = category.id;
    let selected = category.selected;
    let mut semantics = Semantics::new(Role::TreeItem)
        .label(category.label.clone())
        .selected(selected)
        .level(if category.nested { 2 } else { 1 });
    if category.folds {
        semantics = semantics.expanded(category.expanded);
    }
    let marker = match (category.folds, category.expanded) {
        (true, true) => "▾ ",
        (true, false) => "▸ ",
        (false, _) => "  ",
    };
    let indent = if category.nested { 16.0 } else { 0.0 };
    let label = text(format!("{marker}{}", category.label)).color(move || {
        if selected {
            palette::accent()
        } else {
            palette::text()
        }
    });
    let actions = actions.clone();
    pickable(
        row(label)
            .padding(Edges::new(0.0, 0.0, 0.0, indent))
            .into_element(),
        semantics,
        move || selected,
        move || actions.run(|app| app.settings_select_category(id)),
    )
}

fn categories(view: Signal<Option<SettingsEditorView>>, actions: &Actions) -> Element {
    let label = view
        .with_untracked(|view| view.as_ref().map(|view| view.categories_label.clone()))
        .unwrap_or_default();
    let rows = memo(move || {
        view.with(|view| view.as_ref().map(|view| view.categories.clone()))
            .unwrap_or_default()
    });
    let actions = actions.clone();
    dynamic(move || {
        column(
            rows.get()
                .iter()
                .map(|category| category_row(category, &actions))
                .collect::<Vec<_>>(),
        )
        .into_element()
    })
    .width(Length::Px(SIDEBAR_WIDTH))
    .padding(Edges::all(4.0))
    .scroll(ScrollAxes::Vertical)
    .background(palette::sidebar)
    .semantics(Semantics::new(Role::Tree).label(label))
}

/// The control of setting `key`, which follows the setting when it changes elsewhere.
fn control(
    key: &'static str,
    title: String,
    current: Memo<Option<SettingControl>>,
    enabled: String,
    actions: &Actions,
) -> Element {
    let actions = actions.clone();
    match current.get_untracked() {
        Some(SettingControl::Toggle(on)) => {
            let checked = signal(on);
            effect(move || {
                if let Some(SettingControl::Toggle(on)) = current.get() {
                    if on != checked.get_untracked() {
                        checked.set(on);
                    }
                }
            });
            checkbox(checked, text(enabled))
                .accessible_label(title)
                .on_change(move |on| {
                    actions.run(|app| app.settings_set_value(key, &SettingControl::Toggle(on)));
                })
                .into_element()
        }
        Some(SettingControl::Choice { options, selected }) => {
            let chosen = signal(selected);
            effect(move || {
                if let Some(SettingControl::Choice { selected, .. }) = current.get() {
                    if selected != chosen.get_untracked() {
                        chosen.set(selected);
                    }
                }
            });
            let choices = options.clone();
            select(chosen, move || {
                choices
                    .iter()
                    .map(|option| SelectOption::new(option.clone(), option.clone()))
                    .collect()
            })
            .accessible_label(title)
            .on_change(move |selected: String| {
                let control = SettingControl::Choice {
                    options: options.clone(),
                    selected,
                };
                actions.run(|app| app.settings_set_value(key, &control));
            })
            .width(Length::Px(260.0))
            .into_element()
        }
        Some(SettingControl::Number(number)) => {
            let value = signal(number);
            effect(move || {
                if let Some(SettingControl::Number(number)) = current.get() {
                    if number != value.get_untracked() {
                        value.set(number);
                    }
                }
            });
            number_field(value)
                .range(0.0..=1000.0)
                .step(1.0)
                .accessible_label(title)
                .on_change(move |number: f64| {
                    actions.run(|app| app.settings_set_value(key, &SettingControl::Number(number)));
                })
                .width(Length::Px(160.0))
                .into_element()
        }
        None => vitral::view::empty(),
    }
}

fn settings_list(view: Signal<Option<SettingsEditorView>>, actions: &Actions) -> Element {
    // The cards are built again only when other settings are listed, so a control keeps the
    // focus while its value changes.
    let keys = memo(move || {
        view.with(|view| {
            view.as_ref()
                .map(|view| {
                    view.settings
                        .iter()
                        .map(|setting| setting.key)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        })
    });
    let actions = actions.clone();
    dynamic(move || {
        let keys = keys.get();
        let Some((settings, enabled, empty)) = view.with_untracked(|view| {
            view.as_ref().map(|view| {
                (
                    view.settings.clone(),
                    view.enabled.clone(),
                    view.empty.clone(),
                )
            })
        }) else {
            return vitral::view::empty();
        };
        if keys.is_empty() {
            return text(empty).color(palette::dim()).into_element();
        }
        column(
            settings
                .into_iter()
                .map(|setting| {
                    let key = setting.key;
                    let current = memo(move || {
                        view.with(|view| {
                            view.as_ref().and_then(|view| {
                                view.settings
                                    .iter()
                                    .find(|setting| setting.key == key)
                                    .map(|setting| setting.control.clone())
                            })
                        })
                    });
                    column((
                        text(setting.title.clone()),
                        text(setting.description).color(palette::dim()),
                        control(key, setting.title, current, enabled.clone(), &actions),
                    ))
                    .gap(4.0)
                    .padding(Edges::symmetric(6.0, 0.0))
                    .into_element()
                })
                .collect::<Vec<_>>(),
        )
        .gap(10.0)
        .into_element()
    })
    .grow(1.0)
    .padding(Edges::symmetric(4.0, 16.0))
    .scroll(ScrollAxes::Vertical)
}

fn panel(view: Signal<Option<SettingsEditorView>>, actions: &Actions) -> Element {
    let Some(first) = view.get_untracked() else {
        return vitral::view::empty();
    };
    let (json, close) = (actions.clone(), actions.clone());
    let header = row((
        text(first.title.clone()).grow(1.0),
        button(text(first.open_json.clone()))
            .skin(button_skin(ButtonStyle::Secondary))
            .on_click(move || json.run(|app| app.settings_open_json())),
        button(text("×"))
            .skin(button_skin(ButtonStyle::Secondary))
            .accessible_label(first.close.clone())
            .on_click(move || close.run(|app| app.settings_editor_close())),
    ))
    .align_items(Align::Center)
    .gap(8.0);
    let heading = text(move || {
        view.with(|view| view.as_ref().map(|view| view.heading.clone()))
            .unwrap_or_default()
    });
    column((
        header,
        search_field(view, actions),
        scope_tabs(view, actions),
        row((
            categories(view, actions),
            column((
                row(heading).padding(Edges::symmetric(4.0, 16.0)),
                settings_list(view, actions),
            ))
            .grow(1.0),
        ))
        .grow(1.0)
        .border(|| Border::new(1.0, palette::border())),
    ))
    .gap(10.0)
    .padding(Edges::all(16.0))
    .width(Length::Px(first.width))
    .height(Length::Px(first.height))
    .color(palette::text)
    .background(palette::sidebar)
    .border(|| Border::new(1.0, palette::border()))
    .into_element()
}

/// The Settings editor over the workbench, while it is open.
pub(crate) fn build_settings(app: App, chrome: ChromeState, surface: GpuSurfaceHandle) -> Element {
    let view = chrome.settings;
    let open = memo(move || view.with(Option::is_some));
    let actions = Actions {
        app,
        chrome,
        surface,
    };
    let contents = dynamic(move || {
        if !open.get() {
            return vitral::view::empty();
        }
        let shown = signal(true);
        let title = ElementRef::new();
        let label = view
            .with_untracked(|view| view.as_ref().map(|view| view.title.clone()))
            .unwrap_or_default();
        let panel_actions = actions.clone();
        let overlay = Overlay::new(shown, move || {
            vitral::reactive::untrack(|| panel(view, &panel_actions))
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
        .modal(|| color_from_hex_u32(0x111111).with_alpha(0.4))
        .focus_first()
        .close_on_escape(true)
        .outside_press(OutsidePress::Consume);
        let dismiss = actions.clone();
        let overlay = overlay.on_dismiss(move |_| {
            dismiss.run(|app| app.settings_editor_close());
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

    fn harness() -> (crate::test_support::TempDir, App, ChromeState, TestHarness) {
        let dir = crate::test_support::TempDir::new();
        let mut app = crate::App::new_with_options(dir.path().to_path_buf(), None, true);
        app.profile_root = dir.path().join("profile");
        std::fs::create_dir_all(&app.profile_root).unwrap();
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 1.0;
        app.viewport_metrics = Some((1200.0, 800.0, 20.0, 9.0));
        let app = Rc::new(RefCell::new(app));
        let chrome = ChromeState::new();
        let (view_app, view_chrome) = (Rc::clone(&app), chrome.clone());
        let ui = TestHarness::new(1200.0, 800.0, move || {
            vitral::prelude::provide_look(super::super::look::graphite_look());
            container((
                container(vitral::view::empty())
                    .focus(FocusHandle::new())
                    .width(Length::Percent(1.0))
                    .height(Length::Percent(1.0)),
                build_settings(view_app, view_chrome, GpuSurfaceHandle::new()),
            ))
            .width(Length::Percent(1.0))
            .height(Length::Percent(1.0))
        });
        (dir, app, chrome, ui)
    }

    fn open(app: &App, chrome: &ChromeState) {
        app.borrow_mut().open_settings_editor(SettingsScope::User);
        chrome.sync_from_app(&app.borrow());
    }

    #[test]
    fn the_editor_is_a_modal_dialog_with_a_search_scopes_and_categories() {
        let (_dir, app, chrome, mut ui) = harness();
        open(&app, &chrome);
        let title = app.borrow().t("settings_editor.title").to_owned();
        assert_eq!(ui.all_by_role(Role::Dialog).len(), 1);
        assert!(ui.has_text(&title));
        let workspace = app.borrow().t("settings_editor.scope_workspace").to_owned();
        ui.click_role(Role::Tab, &workspace);
        assert_eq!(
            app.borrow().settings_editor.as_ref().unwrap().scope,
            SettingsScope::Workspace
        );

        ui.click_role(Role::TreeItem, "Text Editor");
        let editor = app.borrow().settings_editor.clone().unwrap();
        assert_eq!(editor.selected_category, "text_editor");
        assert!(editor.expanded_categories.contains("text_editor"));
        assert!(ui
            .all_by_role(Role::TreeItem)
            .iter()
            .any(|item| item.name == "Font"));

        let search = app
            .borrow()
            .t("settings_editor.search_placeholder")
            .to_owned();
        ui.focus_role(Role::TextInput, &search);
        ui.type_text("channel");
        assert_eq!(
            app.borrow().settings_editor.as_ref().unwrap().search_query,
            "channel"
        );
        let results = app.borrow().t("settings_editor.search_results").to_owned();
        assert!(ui.has_text(&results));
    }

    #[test]
    fn a_check_box_writes_the_setting_and_escape_closes_the_editor() {
        let (_dir, app, chrome, mut ui) = harness();
        open(&app, &chrome);
        let insert_spaces = app.borrow().insert_spaces;
        ui.click_role(Role::TreeItem, "Text Editor");
        let title = ui
            .all_by_role(Role::CheckBox)
            .into_iter()
            .map(|node| node.name)
            .find(|name| name.contains("Insert Spaces"))
            .expect("the Insert Spaces check box");
        ui.click_role(Role::CheckBox, &title);
        assert_eq!(app.borrow().insert_spaces, !insert_spaces);
        let saved =
            std::fs::read_to_string(app.borrow().profile_root.join("settings.json")).unwrap();
        assert!(saved.contains("editor.insertSpaces"));

        ui.press("Escape");
        assert!(app.borrow().settings_editor.is_none());
    }
}
