//! The menus Graphite opens itself after finding what is under the pointer (Explorer,
//! Extensions, Source Control and the terminal toolbar), shown as native menus where
//! Graphite placed them. Choosing a row runs what the same row runs in Graphite's menu.

use super::{run_app_action, ChromeState};
use crate::app::menus::context_menu_view::{ContextEntry, ContextMenuSnapshot};
use std::cell::RefCell;
use std::rc::Rc;
use vitral::core::Point;
use vitral::layout::{Inset, Length};
use vitral::prelude::{
    container, dynamic, effect, menu_popup, signal, Element, GpuSurfaceHandle, Menu, MenuItem, View,
};

fn build_menu(
    app: &Rc<RefCell<crate::App>>,
    chrome: &ChromeState,
    surface: GpuSurfaceHandle,
    snapshot: &Rc<ContextMenuSnapshot>,
    entries: &[ContextEntry],
    parent: &[usize],
) -> Menu {
    let mut menu = Menu::new();
    for (index, entry) in entries.iter().enumerate() {
        let ContextEntry::Item {
            label,
            shortcut,
            enabled,
            checked,
            children,
        } = entry
        else {
            menu = menu.separator();
            continue;
        };
        let mut path = parent.to_vec();
        path.push(index);
        let (app, chrome, snapshot) = (Rc::clone(app), chrome.clone(), Rc::clone(snapshot));
        let mut item = if children.is_empty() {
            let item = if *checked {
                MenuItem::checkbox(label.clone(), signal(true))
            } else {
                MenuItem::new(label.clone())
            };
            item.on_select(move || {
                run_app_action(&app, &chrome, surface, |app| {
                    app.run_context_menu(&snapshot, &path);
                });
            })
        } else {
            let children = children.clone();
            MenuItem::submenu(label.clone(), move || {
                build_menu(&app, &chrome, surface, &snapshot, &children, &path)
            })
        };
        if !shortcut.is_empty() {
            item = item.shortcut(shortcut.clone());
        }
        menu = menu.item(item.disabled(!enabled));
    }
    menu
}

/// The open context menu, rebuilt each time Graphite opens a different one. Closing it
/// without a choice closes Graphite's menu too.
pub(crate) fn build_context_menu(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Element {
    let view = chrome.context_menu;
    let contents = dynamic(move || {
        let Some(shown) = view.get() else {
            return vitral::view::empty();
        };
        let open = signal(true);
        let snapshot = Rc::new(shown.snapshot);
        {
            let (app, chrome, snapshot) = (Rc::clone(&app), chrome.clone(), Rc::clone(&snapshot));
            effect(move || {
                if !open.get() {
                    run_app_action(&app, &chrome, surface, |app| {
                        app.dismiss_context_menu(&snapshot);
                    });
                }
            });
        }
        let (menu_app, menu_chrome) = (Rc::clone(&app), chrome.clone());
        let entries = shown.entries;
        let at = Point::new(shown.x, shown.y);
        menu_popup(open, vitral::view::empty(), move || {
            build_menu(&menu_app, &menu_chrome, surface, &snapshot, &entries, &[])
        })
        .at_point(move || at)
        .into_element()
    });
    container(contents)
        .absolute(|| Inset {
            top: Some(0.0),
            left: Some(0.0),
            right: None,
            bottom: None,
        })
        .width(Length::Px(0.0))
        .height(Length::Px(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use vitral::prelude::FocusHandle;
    use vitral::view::Role;
    use vitral_testing::TestHarness;

    /// An app with a small workspace, its chrome state, and a harness showing the native
    /// context menu over a focusable area standing in for the editor surface.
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
                build_context_menu(view_app, view_chrome, GpuSurfaceHandle::new()),
            ))
            .width(Length::Percent(1.0))
            .height(Length::Percent(1.0))
        });
        (dir, app, chrome, ui)
    }

    fn sync(app: &Rc<RefCell<crate::App>>, chrome: &ChromeState) {
        chrome.sync_from_app(&app.borrow());
    }

    fn open_explorer_menu(
        dir: &crate::test_support::TempDir,
        app: &Rc<RefCell<crate::App>>,
        chrome: &ChromeState,
    ) {
        app.borrow_mut().open_explorer_context_menu(
            dir.path().join("src"),
            (120.0, 90.0),
            (1000.0, 700.0),
            18.0,
            8.0,
        );
        sync(app, chrome);
    }

    fn menu_items(ui: &mut TestHarness) -> Vec<String> {
        ui.all_by_role(Role::MenuItem)
            .into_iter()
            .map(|item| item.name)
            .collect()
    }

    #[test]
    fn the_explorer_menu_opens_natively_at_the_pointer() {
        let (dir, app, chrome, mut ui) = harness();
        assert!(ui.all_by_role(Role::Menu).is_empty());
        // The editor surface starts below a 30px title bar, and Graphite works in physical
        // pixels at 150%.
        {
            let mut app = app.borrow_mut();
            app.vitral_surface_origin = (0.0, 30.0);
            app.sidebar_scale_factor = 1.5;
        }
        open_explorer_menu(&dir, &app, &chrome);

        let menu = ui.all_by_role(Role::Menu).remove(0);
        // Asked for at (120, 90) physical: (80, 60) in the surface, (80, 90) in the window.
        let (x, y) = (80.0, 90.0);
        assert_eq!(menu.bounds.origin, vitral::core::Point::new(x, y));
        let find = app.borrow().t("explorer.menu.find_in_folder").to_owned();
        let new_file = app.borrow().t("explorer.menu.new_file").to_owned();
        let items = menu_items(&mut ui);
        assert!(items.contains(&find));
        assert_eq!(items.first(), Some(&new_file));
        let focused = ui.semantics().focused().map(|node| node.name.clone());
        assert_eq!(focused, Some(new_file));

        // The right button that asked for the menu is released over its first row.
        ui.pointer_up(
            vitral::core::Point::new(x + 12.0, y + 12.0),
            vitral::prelude::MouseButton::Right,
        );
        assert!(!ui.all_by_role(Role::Menu).is_empty());
        assert!(app.borrow().explorer_context_menu.is_some());
    }

    #[test]
    fn choosing_a_row_runs_the_explorer_action_and_closes_both_menus() {
        let (dir, app, chrome, mut ui) = harness();
        open_explorer_menu(&dir, &app, &chrome);
        let find = app.borrow().t("explorer.menu.find_in_folder").to_owned();
        ui.click_text(&find);

        let app = app.borrow();
        assert!(app.explorer_context_menu.is_none());
        assert_eq!(app.search_filters.include, "src");
        assert!(chrome.context_menu.get_untracked().is_none());
        drop(app);
        assert!(ui.all_by_role(Role::Menu).is_empty());
    }

    #[test]
    fn escape_and_a_press_outside_close_graphite_s_menu_without_running_anything() {
        let (dir, app, chrome, mut ui) = harness();
        open_explorer_menu(&dir, &app, &chrome);
        ui.press("Escape");
        assert!(ui.all_by_role(Role::Menu).is_empty());
        assert!(app.borrow().explorer_context_menu.is_none());
        assert!(chrome.context_menu.get_untracked().is_none());

        open_explorer_menu(&dir, &app, &chrome);
        assert!(!ui.all_by_role(Role::Menu).is_empty());
        ui.click(vitral::core::Point::new(900.0, 650.0));
        assert!(ui.all_by_role(Role::Menu).is_empty());
        assert!(app.borrow().explorer_context_menu.is_none());
        assert!(app.borrow().search_query.is_none());
    }

    #[test]
    fn the_source_control_menu_keeps_its_submenus_and_runs_top_level_rows() {
        let (_dir, app, chrome, mut ui) = harness();
        app.borrow_mut().open_scm_more_menu();
        sync(&app, &chrome);
        let (commit, commit_staged, view_as_tree) = {
            let app = app.borrow();
            (
                app.t("scm.more.commit").to_owned(),
                app.t("scm.more.commit_staged").to_owned(),
                app.t("scm.more.view_as_tree").to_owned(),
            )
        };
        assert!(!menu_items(&mut ui).contains(&commit_staged));
        let commit_row = ui.get_by_role(Role::MenuItem, &commit).bounds;
        ui.move_pointer(vitral::core::Point::new(
            commit_row.origin.x + 10.0,
            commit_row.origin.y + commit_row.size.height / 2.0,
        ));
        assert!(menu_items(&mut ui).contains(&commit_staged));

        assert!(!app.borrow().scm.view_as_tree);
        ui.click_text(&view_as_tree);
        assert!(app.borrow().scm.view_as_tree);
        assert!(app.borrow().scm.more_menu.is_none());
        assert!(ui.all_by_role(Role::Menu).is_empty());
    }

    #[test]
    fn the_terminal_profile_picker_marks_the_active_profile() {
        let (_dir, app, chrome, mut ui) = harness();
        {
            let mut app = app.borrow_mut();
            app.terminal_profiles = ["PowerShell", "Command Prompt"]
                .into_iter()
                .map(|name| crate::config::TerminalProfile {
                    name: name.into(),
                    path: "shell".into(),
                    args: Vec::new(),
                })
                .collect();
            app.selected_terminal_profile = 1;
            app.toggle_terminal_profile_menu((800.0, 620.0, 16.0, 22.0), 1000.0, 700.0);
        }
        sync(&app, &chrome);
        let view = chrome
            .context_menu
            .get_untracked()
            .expect("the menu is shown");
        assert!(matches!(
            &view.entries[1],
            ContextEntry::Item { label, checked: true, .. } if label == "Command Prompt"
        ));
        assert!(matches!(
            &view.entries[0],
            ContextEntry::Item { checked: false, .. }
        ));
        assert_eq!(menu_items(&mut ui), ["PowerShell".to_owned()]);
        let checked = ui.get_by_role(Role::MenuItemCheckBox, "Command Prompt");
        assert_eq!(checked.data.toggled, Some(vitral::view::Toggled::On));
    }

    /// Renders the Explorer menu over the dark editor background to
    /// `GRAPHITE_SNAPSHOT_DIR/context_menu.png`, to look at it next to Graphite's own menu:
    /// `GRAPHITE_SNAPSHOT_DIR=<dir> cargo test -p graphite-app context_menu_snapshot
    /// -- --ignored`.
    #[test]
    #[ignore]
    fn context_menu_snapshot() {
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
        open_explorer_menu(&dir, &app, &chrome);
        let image = ui.render_image(1.0).expect("a GPU to render with");
        image::save_buffer(
            std::path::Path::new(&out).join("context_menu.png"),
            &image.pixels,
            image.width,
            image.height,
            image::ColorType::Rgba8,
        )
        .unwrap();
    }
}
