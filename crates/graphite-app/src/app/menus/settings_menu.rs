use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettingsMenuCommand {
    CommandPalette,
    Profiles,
    Settings,
    Extensions,
    KeyboardShortcuts,
    Snippets,
    Tasks,
    Themes,
    LayoutDensity,
    Updated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettingsSubmenu {
    Profiles,
    Themes,
    Density,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SettingsSubcommand {
    Profile(String),
    CreateProfile,
    LightTheme,
    ColorTheme(String),
    FileIconTheme,
    ProductIconTheme,
    DensityDefault,
    DensityCompact,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettingsMenuRow {
    Separator,
    Item {
        command: SettingsMenuCommand,
        label: &'static str,
        shortcut: &'static str,
        enabled: bool,
        submenu: Option<SettingsSubmenu>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SettingsSubmenuRow {
    Separator,
    Item {
        command: SettingsSubcommand,
        label: String,
        shortcut: String,
        enabled: bool,
        checked: bool,
    },
}

impl App {
    pub(crate) fn settings_menu_rows(&self) -> Vec<SettingsMenuRow> {
        use SettingsMenuCommand as C;
        use SettingsMenuRow::{Item as I, Separator as S};
        vec![
            I {
                command: C::CommandPalette,
                label: "settings_menu.command_palette",
                shortcut: "Ctrl+Shift+P",
                enabled: true,
                submenu: None,
            },
            S,
            I {
                command: C::Profiles,
                label: "settings_menu.profiles",
                shortcut: "",
                enabled: true,
                submenu: Some(SettingsSubmenu::Profiles),
            },
            I {
                command: C::Settings,
                label: "settings_menu.settings",
                shortcut: "Ctrl+,",
                enabled: true,
                submenu: None,
            },
            I {
                command: C::Extensions,
                label: "settings_menu.extensions",
                shortcut: "Ctrl+Shift+X",
                enabled: true,
                submenu: None,
            },
            I {
                command: C::KeyboardShortcuts,
                label: "settings_menu.keyboard_shortcuts",
                shortcut: "Ctrl+K Ctrl+S",
                enabled: true,
                submenu: None,
            },
            I {
                command: C::Snippets,
                label: "settings_menu.snippets",
                shortcut: "",
                enabled: true,
                submenu: None,
            },
            I {
                command: C::Tasks,
                label: "settings_menu.tasks",
                shortcut: "",
                enabled: true,
                submenu: None,
            },
            I {
                command: C::Themes,
                label: "settings_menu.themes",
                shortcut: "",
                enabled: true,
                submenu: Some(SettingsSubmenu::Themes),
            },
            I {
                command: C::LayoutDensity,
                label: "settings_menu.layout_density",
                shortcut: "",
                enabled: true,
                submenu: Some(SettingsSubmenu::Density),
            },
            S,
            I {
                command: C::Updated,
                label: "settings_menu.updated",
                shortcut: "",
                enabled: false,
                submenu: None,
            },
        ]
    }

    pub(crate) fn settings_submenu_rows(
        &self,
        submenu: SettingsSubmenu,
        profiles: &[String],
    ) -> Vec<SettingsSubmenuRow> {
        use SettingsSubcommand as C;
        use SettingsSubmenuRow::{Item as I, Separator as S};
        match submenu {
            SettingsSubmenu::Profiles => {
                let current_name = self.profiles.as_ref().and_then(|manager| {
                    self.user_profiles().ok()?.into_iter().find(|name| {
                        manager.path(name).ok().as_deref() == Some(self.profile_root.as_path())
                    })
                });
                let mut rows = profiles
                    .iter()
                    .cloned()
                    .map(|name| I {
                        checked: current_name.as_deref() == Some(name.as_str()),
                        command: C::Profile(name.clone()),
                        label: name,
                        shortcut: String::new(),
                        enabled: true,
                    })
                    .collect::<Vec<_>>();
                if !rows.is_empty() {
                    rows.push(S);
                }
                rows.push(I {
                    command: C::CreateProfile,
                    label: self.t("settings_menu.create_profile").into(),
                    shortcut: String::new(),
                    enabled: true,
                    checked: false,
                });
                rows
            }
            SettingsSubmenu::Themes => {
                // The brightness saved in the profile, which the applied palette follows.
                let dark = config::load_dark_theme_from(&self.profile_root);
                let selected = config::selected_color_theme(
                    &self.profile_root,
                    self.tree.root(),
                    &self.translator,
                );
                let installed = config::list_color_themes(&self.profile_root);
                let visual = crate::visual_themes::Registry::load(&self.profile_root);
                // Visual themes first. With no selection the dark palette is the default
                // visual theme, Graphite Simple.
                let mut rows: Vec<_> = visual
                    .themes
                    .iter()
                    .enumerate()
                    .map(|(index, theme)| I {
                        checked: match selected.as_deref() {
                            Some(name) => theme.name.eq_ignore_ascii_case(name.trim()),
                            None => dark && index == 0,
                        },
                        command: C::ColorTheme(theme.name.clone()),
                        label: theme.name.clone(),
                        shortcut: String::new(),
                        enabled: true,
                    })
                    .collect();
                rows.push(I {
                    command: C::LightTheme,
                    label: self.t("settings_menu.theme_light").into(),
                    shortcut: String::new(),
                    enabled: true,
                    checked: selected.is_none() && !dark,
                });
                if !installed.is_empty() {
                    rows.push(S);
                    rows.extend(installed.into_iter().map(|theme| I {
                        checked: selected.as_deref() == Some(theme.name.as_str()),
                        command: C::ColorTheme(theme.name.clone()),
                        label: theme.name,
                        shortcut: String::new(),
                        enabled: true,
                    }));
                }
                rows.push(S);
                rows.push(I {
                    command: C::FileIconTheme,
                    label: self.t("settings_menu.file_icon_theme").into(),
                    shortcut: String::new(),
                    enabled: true,
                    checked: false,
                });
                rows.push(I {
                    command: C::ProductIconTheme,
                    label: self.t("settings_menu.product_icon_theme").into(),
                    shortcut: String::new(),
                    enabled: false,
                    checked: false,
                });
                rows
            }
            SettingsSubmenu::Density => vec![
                I {
                    command: C::DensityDefault,
                    label: self.t("settings_menu.density_default").into(),
                    shortcut: String::new(),
                    enabled: true,
                    checked: self.activity_bar_preferences.size == config::ActivityBarSize::Default,
                },
                I {
                    command: C::DensityCompact,
                    label: self.t("settings_menu.density_compact").into(),
                    shortcut: String::new(),
                    enabled: true,
                    checked: self.activity_bar_preferences.size == config::ActivityBarSize::Compact,
                },
            ],
        }
    }

    pub(crate) fn execute_settings_command(&mut self, command: SettingsMenuCommand) {
        match command {
            SettingsMenuCommand::CommandPalette => self.open_command_palette(),
            SettingsMenuCommand::Profiles
            | SettingsMenuCommand::Themes
            | SettingsMenuCommand::LayoutDensity
            | SettingsMenuCommand::Updated => {}
            SettingsMenuCommand::Settings => {
                self.open_settings_editor(crate::app::settings_editor::SettingsScope::User)
            }
            SettingsMenuCommand::Extensions => self.open_plugins(),
            SettingsMenuCommand::KeyboardShortcuts => self.open_preference_file("keybindings.json"),
            SettingsMenuCommand::Snippets => self.open_snippet_configuration(),
            SettingsMenuCommand::Tasks => self.open_task_configuration(),
        }
    }

    pub(crate) fn execute_settings_subcommand(&mut self, command: SettingsSubcommand) {
        match command {
            SettingsSubcommand::Profile(name) => {
                if let Err(error) = self.switch_user_profile(&name) {
                    self.status = error;
                }
            }
            SettingsSubcommand::CreateProfile => {
                if let Some(path) = crate::app::file_dialog::FileDialog::new()
                    .set_directory(&self.profile_root)
                    .save_file()
                {
                    if let Some(name) = path.file_stem().and_then(|name| name.to_str()) {
                        if let Err(error) = self.create_user_profile(name) {
                            self.status = error;
                        }
                    }
                }
            }
            SettingsSubcommand::LightTheme => self.select_builtin_theme(false),
            SettingsSubcommand::ColorTheme(name) => self.select_color_theme(&name),
            SettingsSubcommand::FileIconTheme => self.open_icon_theme_picker(),
            SettingsSubcommand::ProductIconTheme => {}
            SettingsSubcommand::DensityDefault => {
                self.set_activity_bar_size(config::ActivityBarSize::Default)
            }
            SettingsSubcommand::DensityCompact => {
                self.set_activity_bar_size(config::ActivityBarSize::Compact)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_rows_match_local_settings_actions_and_keep_update_state() {
        let temp = crate::test_support::TempDir::new();
        let app = App::new_with_options(temp.path().to_path_buf(), None, true);
        let rows = app.settings_menu_rows();
        let labels = rows
            .iter()
            .filter_map(|row| match row {
                SettingsMenuRow::Item { label, .. } => Some(*label),
                SettingsMenuRow::Separator => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(
            labels,
            [
                "settings_menu.command_palette",
                "settings_menu.profiles",
                "settings_menu.settings",
                "settings_menu.extensions",
                "settings_menu.keyboard_shortcuts",
                "settings_menu.snippets",
                "settings_menu.tasks",
                "settings_menu.themes",
                "settings_menu.layout_density",
                "settings_menu.updated",
            ]
        );
        assert!(matches!(
            rows.last(),
            Some(SettingsMenuRow::Item {
                command: SettingsMenuCommand::Updated,
                enabled: false,
                ..
            })
        ));
        assert_eq!(
            rows.iter()
                .filter(|row| matches!(row, SettingsMenuRow::Separator))
                .count(),
            2
        );
    }

    #[test]
    fn compact_density_shrinks_the_activity_bar_buttons_and_is_profile_persisted() {
        let temp = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(temp.path().to_path_buf(), None, true);
        app.profiles = Some(crate::app::phase5::Profiles::open(temp.path()).unwrap());
        app.profile_root = temp.path().join("profiles").join("Default");
        assert_eq!(
            app.activity_bar_preferences.size,
            config::ActivityBarSize::Default
        );
        app.execute_settings_subcommand(SettingsSubcommand::DensityCompact);
        assert_eq!(
            app.activity_bar_preferences.size,
            config::ActivityBarSize::Compact
        );
        let loaded = config::load_activity_bar_preferences(&app.profile_root);
        assert_eq!(loaded.size, config::ActivityBarSize::Compact);
        app.execute_settings_subcommand(SettingsSubcommand::DensityDefault);
        assert_eq!(
            app.activity_bar_preferences.size,
            config::ActivityBarSize::Default
        );
    }

    #[test]
    fn density_checks_follow_the_activity_bar_size_however_it_was_changed() {
        let temp = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(temp.path().to_path_buf(), None, true);
        app.profile_root = temp.path().join("profile");
        let checked = |app: &App| {
            app.settings_submenu_rows(SettingsSubmenu::Density, &[])
                .into_iter()
                .filter_map(|row| match row {
                    SettingsSubmenuRow::Item {
                        command,
                        checked: true,
                        ..
                    } => Some(command),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(checked(&app), [SettingsSubcommand::DensityDefault]);
        // The View menu changes the same setting.
        app.set_activity_bar_size(config::ActivityBarSize::Compact);
        assert_eq!(checked(&app), [SettingsSubcommand::DensityCompact]);
    }

    #[test]
    fn theme_submenu_lists_graphite_simple_first_and_selecting_it_applies_and_persists() {
        let temp = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(temp.path().to_path_buf(), None, true);
        app.profile_root = temp.path().join("profile");
        config::install_bundled_themes(&app.profile_root);
        let simple = SettingsSubcommand::ColorTheme("Graphite Simple".into());
        let checked_rows = |app: &App| -> Vec<SettingsSubcommand> {
            app.settings_submenu_rows(SettingsSubmenu::Themes, &[])
                .into_iter()
                .filter_map(|row| match row {
                    SettingsSubmenuRow::Item {
                        command,
                        checked: true,
                        ..
                    } => Some(command),
                    _ => None,
                })
                .collect()
        };
        app.execute_settings_subcommand(SettingsSubcommand::LightTheme);
        let rows = app.settings_submenu_rows(SettingsSubmenu::Themes, &[]);
        assert!(matches!(
            &rows[0],
            SettingsSubmenuRow::Item { command, checked: false, .. } if *command == simple
        ));
        assert_eq!(checked_rows(&app), [SettingsSubcommand::LightTheme]);

        app.execute_settings_subcommand(simple.clone());
        assert_eq!(checked_rows(&app), std::slice::from_ref(&simple));
        assert!(config::load_dark_theme_from(&app.profile_root));
        assert_eq!(crate::visual_themes::active().name, "Graphite Simple");
        assert!(
            std::fs::read_to_string(app.profile_root.join("settings.json"))
                .unwrap()
                .contains("Graphite Simple")
        );
        // The dark palette with no selection is Graphite Simple too.
        app.select_builtin_theme(true);
        assert!(
            !std::fs::read_to_string(app.profile_root.join("settings.json"))
                .unwrap()
                .contains("Graphite Simple")
        );
        assert_eq!(checked_rows(&app), [simple]);
    }

    #[test]
    fn theme_submenu_lists_graphite_classic_and_selecting_switches_dark_and_light() {
        let temp = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(temp.path().to_path_buf(), None, true);
        app.profile_root = temp.path().join("profile");
        config::install_bundled_themes(&app.profile_root);

        let classic_light = SettingsSubcommand::ColorTheme("Graphite Classic Light".into());
        let classic_dark = SettingsSubcommand::ColorTheme("Graphite Classic Dark".into());
        let rows = app.settings_submenu_rows(SettingsSubmenu::Themes, &[]);
        assert!(rows.iter().any(|row| matches!(
            row,
            SettingsSubmenuRow::Item { command, checked: false, .. } if *command == classic_light
        )));
        assert!(rows.iter().any(|row| matches!(
            row,
            SettingsSubmenuRow::Item { command, checked: false, .. } if *command == classic_dark
        )));

        app.execute_settings_subcommand(classic_light);
        assert!(!config::load_dark_theme_from(&app.profile_root));
        assert!(
            std::fs::read_to_string(app.profile_root.join("settings.json"))
                .unwrap()
                .contains("Graphite Classic Light")
        );

        app.execute_settings_subcommand(classic_dark);
        assert!(config::load_dark_theme_from(&app.profile_root));
        assert!(
            std::fs::read_to_string(app.profile_root.join("settings.json"))
                .unwrap()
                .contains("Graphite Classic Dark")
        );
    }

    #[test]
    fn selecting_an_unknown_color_theme_reports_it_and_keeps_settings() {
        let temp = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(temp.path().to_path_buf(), None, true);
        app.profile_root = temp.path().join("profile");
        app.execute_settings_subcommand(SettingsSubcommand::ColorTheme("Nope".into()));
        assert!(app.status.contains("Nope"), "{}", app.status);
        assert!(!app.profile_root.join("settings.json").exists());
    }

    #[test]
    fn theme_submenu_offers_file_icon_themes_but_not_product_icons() {
        let temp = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(temp.path().to_path_buf(), None, true);
        app.profile_root = temp.path().join("profile");
        let rows = app.settings_submenu_rows(SettingsSubmenu::Themes, &[]);
        assert!(matches!(
            rows[3],
            SettingsSubmenuRow::Item {
                enabled: true,
                command: SettingsSubcommand::FileIconTheme,
                ..
            }
        ));
        assert!(matches!(
            rows[4],
            SettingsSubmenuRow::Item {
                enabled: false,
                command: SettingsSubcommand::ProductIconTheme,
                ..
            }
        ));
    }
}
