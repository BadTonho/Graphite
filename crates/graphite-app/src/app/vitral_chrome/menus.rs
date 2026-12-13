//! Live 1:1 adapters converting Graphite's native menu models (`file_menu`, `edit_menu`,
//! `selection_menu`, `view_menu`, `go_menu`, `run_menu`, `terminal_menu`, `help_menu`,
//! `settings_menu`, `profile_menu`) into `vitral::widgets::Menu` with full parity for items,
//! submenus, shortcuts, checkmarks, disabled states and dynamic plugin entries.

use super::ChromeState;
use crate::app::menus::edit_menu::EditMenuRow;
use crate::app::menus::file_menu::{FileMenuCommand, FileMenuRow, FileMenuSubmenu};
use crate::app::menus::go_menu::{GoMenuRow, GoSubmenu, GoSubmenuRow};
use crate::app::menus::help_menu::HelpRow;
use crate::app::menus::profile_menu::ProfileMenuRow;
use crate::app::menus::run_menu::RunMenuRow;
use crate::app::menus::selection_menu::SelectionMenuRow;
use crate::app::menus::settings_menu::{SettingsMenuRow, SettingsSubmenu, SettingsSubmenuRow};
use crate::app::menus::terminal_menu::TerminalMenuRow;
use crate::app::menus::view_menu::{ViewMenuRows, ViewPage};
use std::cell::RefCell;
use std::rc::Rc;
use vitral::prelude::{signal, GpuSurfaceHandle, Menu, MenuItem};

fn with_app_redraw(
    app: &Rc<RefCell<crate::App>>,
    chrome: &ChromeState,
    surface: GpuSurfaceHandle,
    action: impl FnOnce(&mut crate::App),
) {
    if let Ok(mut guard) = app.try_borrow_mut() {
        action(&mut guard);
        chrome.sync_from_app(&guard);
        surface.request_redraw();
    }
}

/// A command, or a check item showing its mark in the menu's mark column when `checked`.
fn command_item(label: String, checked: bool) -> MenuItem {
    if checked {
        MenuItem::checkbox(label, signal(true))
    } else {
        MenuItem::new(label)
    }
}

fn build_item(
    label: String,
    shortcut: &str,
    enabled: bool,
    on_select: impl FnMut() + 'static,
) -> MenuItem {
    build_checked_item(label, false, shortcut, enabled, on_select)
}

fn build_checked_item(
    label: String,
    checked: bool,
    shortcut: &str,
    enabled: bool,
    on_select: impl FnMut() + 'static,
) -> MenuItem {
    let mut item = command_item(label, checked).disabled(!enabled);
    if !shortcut.is_empty() {
        item = item.shortcut(shortcut);
    }
    if enabled {
        item = item.on_select(on_select);
    }
    item
}

fn build_settings_submenu_rows(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
    rows: Vec<SettingsSubmenuRow>,
) -> Menu {
    let mut menu = Menu::new();
    for row in rows {
        match row {
            SettingsSubmenuRow::Separator => menu = menu.separator(),
            SettingsSubmenuRow::Item {
                command,
                label,
                shortcut,
                enabled,
                checked,
            } => {
                let app_c = Rc::clone(&app);
                let chrome_c = chrome.clone();
                menu = menu.item(build_checked_item(
                    label,
                    checked,
                    &shortcut,
                    enabled,
                    move || {
                        let cmd = command.clone();
                        with_app_redraw(&app_c, &chrome_c, surface, |app| {
                            app.execute_settings_subcommand(cmd);
                        });
                    },
                ));
            }
        }
    }
    menu
}

fn build_file_submenu(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
    submenu: FileMenuSubmenu,
) -> Menu {
    if matches!(submenu, FileMenuSubmenu::Profiles | FileMenuSubmenu::Themes) {
        let rows = app
            .try_borrow()
            .map(|a| a.file_nested_rows(submenu))
            .unwrap_or_default();
        return build_settings_submenu_rows(app, chrome, surface, rows);
    }
    let rows = app
        .try_borrow()
        .map(|a| a.file_menu_rows(Some(submenu)))
        .unwrap_or_default();
    build_file_rows(app, chrome, surface, rows, Some(submenu))
}

fn file_row_display_label(app: &crate::App, command: FileMenuCommand, label: &str) -> String {
    match command {
        FileMenuCommand::RecentPath(index) => app
            .recent_workspaces
            .get(index)
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| app.t(label).to_owned()),
        FileMenuCommand::SwitchProfile(index) => app
            .user_profiles()
            .ok()
            .and_then(|profiles| profiles.get(index).cloned())
            .unwrap_or_else(|| app.t(label).to_owned()),
        _ => app.t(label).to_owned(),
    }
}

fn build_file_rows(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
    rows: Vec<FileMenuRow>,
    parent_submenu: Option<FileMenuSubmenu>,
) -> Menu {
    let mut menu = Menu::new();
    for row in rows {
        match row {
            FileMenuRow::Separator => menu = menu.separator(),
            FileMenuRow::Item {
                command,
                label,
                shortcut,
                submenu,
                enabled,
                checked,
            } => {
                let text = app
                    .try_borrow()
                    .map(|a| file_row_display_label(&a, command, label))
                    .unwrap_or_else(|_| label.to_owned());
                if let Some(sub) = submenu {
                    let app_c = Rc::clone(&app);
                    let chrome_c = chrome.clone();
                    let mut item = MenuItem::submenu(text, move || {
                        build_file_submenu(Rc::clone(&app_c), chrome_c.clone(), surface, sub)
                    })
                    .disabled(!enabled);
                    if !shortcut.is_empty() {
                        item = item.shortcut(shortcut);
                    }
                    menu = menu.item(item);
                } else {
                    let app_c = Rc::clone(&app);
                    let chrome_c = chrome.clone();
                    menu = menu.item(build_checked_item(
                        text,
                        checked,
                        shortcut,
                        enabled,
                        move || {
                            with_app_redraw(&app_c, &chrome_c, surface, |app| {
                                app.file_menu_submenu = parent_submenu;
                                app.execute_file_menu_command(command);
                                app.file_menu_submenu = None;
                            });
                        },
                    ));
                }
            }
        }
    }
    menu
}

pub(crate) fn build_file_menu(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Menu {
    let rows = app
        .try_borrow()
        .map(|a| a.file_menu_rows(None))
        .unwrap_or_default();
    build_file_rows(app, chrome, surface, rows, None)
}

pub(crate) fn build_edit_menu(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Menu {
    let rows = app
        .try_borrow()
        .map(|a| a.edit_menu_rows())
        .unwrap_or_default();
    let mut menu = Menu::new();
    for row in rows {
        match row {
            EditMenuRow::Separator => menu = menu.separator(),
            EditMenuRow::Item {
                command,
                label,
                shortcut,
                enabled,
            } => {
                let text = app
                    .try_borrow()
                    .map(|a| a.t(label).to_owned())
                    .unwrap_or_else(|_| label.to_owned());
                let app_c = Rc::clone(&app);
                let chrome_c = chrome.clone();
                menu = menu.item(build_item(text, shortcut, enabled, move || {
                    with_app_redraw(&app_c, &chrome_c, surface, |app| {
                        app.execute_edit_menu_command(command);
                    });
                }));
            }
        }
    }
    menu
}

pub(crate) fn build_selection_menu(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Menu {
    let rows = app
        .try_borrow()
        .map(|a| a.selection_menu_rows())
        .unwrap_or_default();
    let mut menu = Menu::new();
    for row in rows {
        match row {
            SelectionMenuRow::Separator => menu = menu.separator(),
            SelectionMenuRow::Item {
                command,
                label,
                shortcut,
                enabled,
                checked,
            } => {
                let text = app
                    .try_borrow()
                    .map(|a| a.t(label).to_owned())
                    .unwrap_or_else(|_| label.to_owned());
                let app_c = Rc::clone(&app);
                let chrome_c = chrome.clone();
                menu = menu.item(build_checked_item(
                    text,
                    checked,
                    shortcut,
                    enabled,
                    move || {
                        with_app_redraw(&app_c, &chrome_c, surface, |app| {
                            app.execute_selection_menu_command(command);
                        });
                    },
                ));
            }
        }
    }
    menu
}

pub(crate) fn build_view_menu(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Menu {
    build_view_page(app, chrome, surface, ViewPage::Root)
}

fn build_view_page(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
    page: ViewPage,
) -> Menu {
    let (rows, extension_titles): (Vec<_>, Vec<String>) = app
        .try_borrow()
        .map(|a| {
            let titles = a
                .visible_extension_activities()
                .into_iter()
                .map(|entry| entry.title)
                .collect();
            (ViewMenuRows::rows_for(page, &a), titles)
        })
        .unwrap_or_default();

    let mut menu = Menu::new();
    for row in rows {
        if row.separator {
            menu = menu.separator();
            continue;
        }
        let label = row
            .extension_index
            .and_then(|idx| extension_titles.get(idx).cloned())
            .unwrap_or_else(|| {
                app.try_borrow()
                    .map(|a| a.t(row.label).to_owned())
                    .unwrap_or_else(|_| row.label.to_owned())
            });
        let text = label;
        if let Some(sub_page) = row.submenu {
            let app_c = Rc::clone(&app);
            let chrome_c = chrome.clone();
            let mut item = MenuItem::submenu(text, move || {
                build_view_page(Rc::clone(&app_c), chrome_c.clone(), surface, sub_page)
            })
            .disabled(!row.enabled);
            if !row.shortcut.is_empty() {
                item = item.shortcut(row.shortcut);
            }
            menu = menu.item(item);
        } else if let Some(action) = row.action {
            let app_c = Rc::clone(&app);
            let chrome_c = chrome.clone();
            let ext_idx = row.extension_index;
            menu = menu.item(build_checked_item(
                text,
                row.checked,
                row.shortcut,
                row.enabled,
                move || {
                    with_app_redraw(&app_c, &chrome_c, surface, |app| {
                        app.execute_view_action(action, ext_idx);
                    });
                },
            ));
        } else {
            let mut item = command_item(text, row.checked).disabled(true);
            if !row.shortcut.is_empty() {
                item = item.shortcut(row.shortcut);
            }
            menu = menu.item(item);
        }
    }
    menu
}

fn build_go_submenu(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
    submenu: GoSubmenu,
) -> Menu {
    let rows = app
        .try_borrow()
        .map(|a| a.go_submenu_rows(submenu))
        .unwrap_or_default();
    let mut menu = Menu::new();
    for row in rows {
        match row {
            GoSubmenuRow::Separator => menu = menu.separator(),
            GoSubmenuRow::Item {
                label,
                shortcut,
                command,
                enabled,
            } => {
                let text = app
                    .try_borrow()
                    .map(|a| a.t(label).to_owned())
                    .unwrap_or_else(|_| label.to_owned());
                let app_c = Rc::clone(&app);
                let chrome_c = chrome.clone();
                menu = menu.item(build_item(text, shortcut, enabled, move || {
                    with_app_redraw(&app_c, &chrome_c, surface, |app| {
                        app.go_submenu_execute(command);
                    });
                }));
            }
        }
    }
    menu
}

pub(crate) fn build_go_menu(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Menu {
    let rows = app
        .try_borrow()
        .map(|a| a.go_menu_rows())
        .unwrap_or_default();
    let mut menu = Menu::new();
    for row in rows {
        match row {
            GoMenuRow::Separator => menu = menu.separator(),
            GoMenuRow::Item {
                label,
                shortcut,
                command,
                enabled,
                submenu,
            } => {
                let text = app
                    .try_borrow()
                    .map(|a| a.t(label).to_owned())
                    .unwrap_or_else(|_| label.to_owned());
                if let Some(sub) = submenu {
                    let app_c = Rc::clone(&app);
                    let chrome_c = chrome.clone();
                    let mut item = MenuItem::submenu(text, move || {
                        build_go_submenu(Rc::clone(&app_c), chrome_c.clone(), surface, sub)
                    })
                    .disabled(!enabled);
                    if !shortcut.is_empty() {
                        item = item.shortcut(shortcut);
                    }
                    menu = menu.item(item);
                } else {
                    let app_c = Rc::clone(&app);
                    let chrome_c = chrome.clone();
                    menu = menu.item(build_item(text, shortcut, enabled, move || {
                        with_app_redraw(&app_c, &chrome_c, surface, |app| {
                            app.go_menu_execute(command);
                        });
                    }));
                }
            }
        }
    }
    menu
}

fn build_run_rows(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
    rows: Vec<RunMenuRow>,
) -> Menu {
    let mut menu = Menu::new();
    for row in rows {
        match row {
            RunMenuRow::Separator => menu = menu.separator(),
            RunMenuRow::Item {
                command,
                label,
                shortcut,
                enabled,
                submenu,
                ..
            } => {
                let text = app
                    .try_borrow()
                    .map(|a| a.t(label).to_owned())
                    .unwrap_or_else(|_| label.to_owned());
                if submenu {
                    let app_c = Rc::clone(&app);
                    let chrome_c = chrome.clone();
                    let mut item = MenuItem::submenu(text, move || {
                        let sub_rows = app_c
                            .try_borrow()
                            .map(|a| a.run_breakpoint_rows())
                            .unwrap_or_default();
                        build_run_rows(Rc::clone(&app_c), chrome_c.clone(), surface, sub_rows)
                    })
                    .disabled(!enabled);
                    if !shortcut.is_empty() {
                        item = item.shortcut(shortcut);
                    }
                    menu = menu.item(item);
                } else {
                    let app_c = Rc::clone(&app);
                    let chrome_c = chrome.clone();
                    menu = menu.item(build_item(text, shortcut, enabled, move || {
                        with_app_redraw(&app_c, &chrome_c, surface, |app| {
                            app.execute_run_menu_command(command);
                        });
                    }));
                }
            }
        }
    }
    menu
}

pub(crate) fn build_run_menu(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Menu {
    let rows = app
        .try_borrow_mut()
        .map(|mut a| {
            a.refresh_run_menu_configs();
            a.run_menu_rows()
        })
        .unwrap_or_default();
    build_run_rows(app, chrome, surface, rows)
}

pub(crate) fn build_terminal_menu(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Menu {
    let rows = app
        .try_borrow()
        .map(|a| a.terminal_menu_rows())
        .unwrap_or_default();
    let mut menu = Menu::new();
    for row in rows {
        match row {
            TerminalMenuRow::Separator => menu = menu.separator(),
            TerminalMenuRow::Item {
                command,
                label,
                shortcut,
                enabled,
            } => {
                let text = app
                    .try_borrow()
                    .map(|a| a.t(label).to_owned())
                    .unwrap_or_else(|_| label.to_owned());
                let app_c = Rc::clone(&app);
                let chrome_c = chrome.clone();
                menu = menu.item(build_item(text, shortcut, enabled, move || {
                    with_app_redraw(&app_c, &chrome_c, surface, |app| {
                        app.execute_terminal_menu_command(command);
                    });
                }));
            }
        }
    }
    menu
}

pub(crate) fn build_help_menu(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Menu {
    let rows = app
        .try_borrow()
        .map(|a| a.help_menu_rows())
        .unwrap_or_default();
    let mut menu = Menu::new();
    for row in rows {
        match row {
            HelpRow::Separator => menu = menu.separator(),
            HelpRow::Item {
                command,
                label,
                shortcut,
                enabled,
            } => {
                let text = app
                    .try_borrow()
                    .map(|a| a.t(label).to_owned())
                    .unwrap_or_else(|_| label.to_owned());
                let app_c = Rc::clone(&app);
                let chrome_c = chrome.clone();
                menu = menu.item(build_item(text, shortcut, enabled, move || {
                    with_app_redraw(&app_c, &chrome_c, surface, |app| {
                        app.execute_help_command(command);
                    });
                }));
            }
        }
    }
    menu
}

fn build_settings_submenu(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
    submenu: SettingsSubmenu,
) -> Menu {
    let rows = app
        .try_borrow()
        .map(|a| {
            let profiles = a.user_profiles().unwrap_or_default();
            a.settings_submenu_rows(submenu, &profiles)
        })
        .unwrap_or_default();
    build_settings_submenu_rows(app, chrome, surface, rows)
}

pub(crate) fn build_settings_menu(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Menu {
    let rows = app
        .try_borrow()
        .map(|a| a.settings_menu_rows())
        .unwrap_or_default();
    let mut menu = Menu::new();
    for row in rows {
        match row {
            SettingsMenuRow::Separator => menu = menu.separator(),
            SettingsMenuRow::Item {
                command,
                label,
                shortcut,
                enabled,
                submenu,
            } => {
                let text = app
                    .try_borrow()
                    .map(|a| a.t(label).to_owned())
                    .unwrap_or_else(|_| label.to_owned());
                if let Some(sub) = submenu {
                    let app_c = Rc::clone(&app);
                    let chrome_c = chrome.clone();
                    let mut item = MenuItem::submenu(text, move || {
                        build_settings_submenu(Rc::clone(&app_c), chrome_c.clone(), surface, sub)
                    })
                    .disabled(!enabled);
                    if !shortcut.is_empty() {
                        item = item.shortcut(shortcut);
                    }
                    menu = menu.item(item);
                } else {
                    let app_c = Rc::clone(&app);
                    let chrome_c = chrome.clone();
                    menu = menu.item(build_item(text, shortcut, enabled, move || {
                        with_app_redraw(&app_c, &chrome_c, surface, |app| {
                            app.execute_settings_command(command);
                        });
                    }));
                }
            }
        }
    }
    menu
}

pub(crate) fn build_profile_menu(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Menu {
    let rows = app
        .try_borrow()
        .map(|a| a.profile_menu_rows())
        .unwrap_or_default();
    let mut menu = Menu::new();
    for row in rows {
        match &row {
            ProfileMenuRow::Separator => menu = menu.separator(),
            ProfileMenuRow::Profile { name, active } => {
                let label = name.clone();
                let active = *active;
                let row_c = row.clone();
                let app_c = Rc::clone(&app);
                let chrome_c = chrome.clone();
                menu = menu.item(build_checked_item(label, active, "", true, move || {
                    with_app_redraw(&app_c, &chrome_c, surface, |app| {
                        app.execute_profile_menu_row(row_c.clone());
                    });
                }));
            }
            ProfileMenuRow::Create => {
                let label = app
                    .try_borrow()
                    .map(|a| a.t("profile_menu.create").to_owned())
                    .unwrap_or_else(|_| "Create Profile...".to_owned());
                let app_c = Rc::clone(&app);
                let chrome_c = chrome.clone();
                menu = menu.item(build_item(label, "", true, move || {
                    with_app_redraw(&app_c, &chrome_c, surface, |app| {
                        app.execute_profile_menu_row(ProfileMenuRow::Create);
                    });
                }));
            }
            ProfileMenuRow::Unavailable => {
                let label = app
                    .try_borrow()
                    .map(|a| a.t("profile_menu.unavailable").to_owned())
                    .unwrap_or_else(|_| "Profiles unavailable".to_owned());
                menu = menu.item(MenuItem::new(label).disabled(true));
            }
            ProfileMenuRow::GitHubSignIn => {
                let label = app
                    .try_borrow()
                    .map(|a| a.t("github.sign_in").to_owned())
                    .unwrap_or_else(|_| "Sign in with GitHub...".to_owned());
                let app_c = Rc::clone(&app);
                let chrome_c = chrome.clone();
                menu = menu.item(build_item(label, "", true, move || {
                    with_app_redraw(&app_c, &chrome_c, surface, |app| {
                        app.execute_profile_menu_row(ProfileMenuRow::GitHubSignIn);
                    });
                }));
            }
            ProfileMenuRow::GitHubAccount { login } => {
                let label = app
                    .try_borrow()
                    .map(|a| a.tf("github.signed_in_as", &[("login", login)]))
                    .unwrap_or_else(|_| format!("GitHub: {login}"));
                menu = menu.item(MenuItem::new(label).disabled(true));
            }
            ProfileMenuRow::GitHubSignOut => {
                let label = app
                    .try_borrow()
                    .map(|a| a.t("github.sign_out").to_owned())
                    .unwrap_or_else(|_| "Sign out of GitHub".to_owned());
                let app_c = Rc::clone(&app);
                let chrome_c = chrome.clone();
                menu = menu.item(build_item(label, "", true, move || {
                    with_app_redraw(&app_c, &chrome_c, surface, |app| {
                        app.execute_profile_menu_row(ProfileMenuRow::GitHubSignOut);
                    });
                }));
            }
            ProfileMenuRow::SyncStatus { text } => {
                menu = menu.item(MenuItem::new(text.clone()).disabled(true));
            }
            ProfileMenuRow::SyncTurnOn => {
                let label = app
                    .try_borrow()
                    .map(|a| a.t("sync_menu.turn_on").to_owned())
                    .unwrap_or_else(|_| "Turn On Settings Sync...".to_owned());
                let app_c = Rc::clone(&app);
                let chrome_c = chrome.clone();
                menu = menu.item(build_item(label, "", true, move || {
                    with_app_redraw(&app_c, &chrome_c, surface, |app| {
                        app.execute_profile_menu_row(ProfileMenuRow::SyncTurnOn);
                    });
                }));
            }
            ProfileMenuRow::SyncTurnOnRepository => {
                let label = app
                    .try_borrow()
                    .map(|a| a.t("sync_menu.turn_on_repository").to_owned())
                    .unwrap_or_else(|_| "Sync with Private Repository...".to_owned());
                let app_c = Rc::clone(&app);
                let chrome_c = chrome.clone();
                menu = menu.item(build_item(label, "", true, move || {
                    with_app_redraw(&app_c, &chrome_c, surface, |app| {
                        app.execute_profile_menu_row(ProfileMenuRow::SyncTurnOnRepository);
                    });
                }));
            }
            ProfileMenuRow::SyncNow => {
                let label = app
                    .try_borrow()
                    .map(|a| a.t("sync_menu.sync_now").to_owned())
                    .unwrap_or_else(|_| "Sync Now".to_owned());
                let app_c = Rc::clone(&app);
                let chrome_c = chrome.clone();
                menu = menu.item(build_item(label, "", true, move || {
                    with_app_redraw(&app_c, &chrome_c, surface, |app| {
                        app.execute_profile_menu_row(ProfileMenuRow::SyncNow);
                    });
                }));
            }
            ProfileMenuRow::SyncTurnOff => {
                let label = app
                    .try_borrow()
                    .map(|a| a.t("sync_menu.turn_off").to_owned())
                    .unwrap_or_else(|_| "Turn Off Settings Sync".to_owned());
                let app_c = Rc::clone(&app);
                let chrome_c = chrome.clone();
                menu = menu.item(build_item(label, "", true, move || {
                    with_app_redraw(&app_c, &chrome_c, surface, |app| {
                        app.execute_profile_menu_row(ProfileMenuRow::SyncTurnOff);
                    });
                }));
            }
        }
    }
    menu
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_ten_live_menus_build_from_app_without_panicking() {
        let temp = crate::test_support::TempDir::new();
        let app = Rc::new(RefCell::new(crate::App::new_with_options(
            temp.path().to_path_buf(),
            None,
            true,
        )));
        let chrome = ChromeState::new();
        let surface = GpuSurfaceHandle::new();

        let _ = build_file_menu(Rc::clone(&app), chrome.clone(), surface);
        let _ = build_edit_menu(Rc::clone(&app), chrome.clone(), surface);
        let _ = build_selection_menu(Rc::clone(&app), chrome.clone(), surface);
        let _ = build_view_menu(Rc::clone(&app), chrome.clone(), surface);
        let _ = build_go_menu(Rc::clone(&app), chrome.clone(), surface);
        let _ = build_run_menu(Rc::clone(&app), chrome.clone(), surface);
        let _ = build_terminal_menu(Rc::clone(&app), chrome.clone(), surface);
        let _ = build_help_menu(Rc::clone(&app), chrome.clone(), surface);
        let _ = build_settings_menu(Rc::clone(&app), chrome.clone(), surface);
        let _ = build_profile_menu(Rc::clone(&app), chrome.clone(), surface);
    }

    #[test]
    fn the_run_menu_reads_a_launch_configuration_written_after_startup() {
        let temp = crate::test_support::TempDir::new();
        let app = Rc::new(RefCell::new(crate::App::new_with_options(
            temp.path().to_path_buf(),
            None,
            true,
        )));
        assert!(app.borrow().debug.launch_config().is_none());
        let launch = temp.path().join(".vscode/launch.json");
        std::fs::create_dir_all(launch.parent().unwrap()).unwrap();
        std::fs::write(
            &launch,
            r#"{"configurations":[{"name":"Debug","type":"fixture","request":"launch"}]}"#,
        )
        .unwrap();

        let _ = build_run_menu(Rc::clone(&app), ChromeState::new(), GpuSurfaceHandle::new());

        assert_eq!(
            app.borrow()
                .debug
                .launch_config()
                .map(|config| config.name.as_str()),
            Some("Debug")
        );
    }
}
