use super::*;
use winit::keyboard::{Key, NamedKey};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HelpCommand {
    Welcome,
    ShowAllCommands,
    EditorPlayground,
    OpenWalkthrough,
    ShowReleaseNotes,
    KeyboardShortcutsReference,
    ToggleDeveloperTools,
    OpenProcessExplorer,
    RestartToUpdate,
    About,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HelpRow {
    Separator,
    Item {
        command: HelpCommand,
        label: &'static str,
        shortcut: &'static str,
        enabled: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HelpPage {
    Welcome,
    Playground,
    Walkthrough,
    ReleaseNotes,
    KeyboardShortcuts,
    DeveloperTools,
    About,
}

#[derive(Clone, Debug)]
pub(crate) struct HelpModal {
    pub page: HelpPage,
    pub selected: usize,
    pub scroll: usize,
    pub query: String,
    pub walkthrough_step: usize,
}

impl App {
    pub(crate) fn help_menu_rows(&self) -> Vec<HelpRow> {
        use HelpCommand as C;
        use HelpRow::{Item as I, Separator as S};
        vec![
            I {
                command: C::Welcome,
                label: "help.welcome",
                shortcut: "",
                enabled: true,
            },
            I {
                command: C::ShowAllCommands,
                label: "help.show_all_commands",
                shortcut: "Ctrl+Shift+P",
                enabled: true,
            },
            I {
                command: C::EditorPlayground,
                label: "help.editor_playground",
                shortcut: "",
                enabled: true,
            },
            I {
                command: C::OpenWalkthrough,
                label: "help.open_walkthrough",
                shortcut: "",
                enabled: true,
            },
            I {
                command: C::ShowReleaseNotes,
                label: "help.release_notes",
                shortcut: "",
                enabled: true,
            },
            S,
            I {
                command: C::KeyboardShortcutsReference,
                label: "help.keyboard_shortcuts",
                shortcut: "Ctrl+K Ctrl+R",
                enabled: true,
            },
            S,
            I {
                command: C::ToggleDeveloperTools,
                label: "help.developer_tools",
                shortcut: "",
                enabled: true,
            },
            I {
                command: C::OpenProcessExplorer,
                label: "help.process_explorer",
                shortcut: "",
                enabled: true,
            },
            S,
            I {
                command: C::RestartToUpdate,
                label: "help.up_to_date",
                shortcut: "",
                enabled: false,
            },
            S,
            I {
                command: C::About,
                label: "help.about",
                shortcut: "",
                enabled: true,
            },
        ]
    }

    pub(crate) fn help_menu_visible_label(
        label: &str,
        char_width: f32,
        available_width: f32,
    ) -> String {
        let max_chars = (available_width.max(0.0) / char_width.max(1.0)).floor() as usize;
        let chars: Vec<_> = label.chars().collect();
        if chars.len() <= max_chars {
            return label.to_owned();
        }
        if max_chars == 0 {
            return String::new();
        }
        chars
            .into_iter()
            .take(max_chars.saturating_sub(1))
            .chain(std::iter::once('…'))
            .collect()
    }

    pub(crate) fn execute_help_command(&mut self, command: HelpCommand) {
        use HelpCommand as C;
        match command {
            C::Welcome => self.open_help_modal(HelpPage::Welcome),
            C::ShowAllCommands => self.open_command_palette(),
            C::EditorPlayground => self.open_help_modal(HelpPage::Playground),
            C::OpenWalkthrough => self.open_help_modal(HelpPage::Walkthrough),
            C::ShowReleaseNotes => self.open_help_modal(HelpPage::ReleaseNotes),
            C::KeyboardShortcutsReference => self.open_help_modal(HelpPage::KeyboardShortcuts),
            C::ToggleDeveloperTools => {
                if self
                    .help_modal
                    .as_ref()
                    .is_some_and(|modal| modal.page == HelpPage::DeveloperTools)
                {
                    self.close_help_modal();
                } else {
                    self.open_help_modal(HelpPage::DeveloperTools);
                }
            }
            C::OpenProcessExplorer => self.toggle_process_explorer(),
            C::RestartToUpdate => {}
            C::About => self.open_help_modal(HelpPage::About),
        }
    }

    pub(crate) fn open_help_modal(&mut self, page: HelpPage) {
        self.close_workbench_menu();
        self.help_modal = Some(HelpModal {
            page,
            selected: 0,
            scroll: 0,
            query: String::new(),
            walkthrough_step: 0,
        });
    }

    pub(crate) fn close_help_modal(&mut self) {
        self.help_modal = None;
    }

    fn load_playground_sample(&mut self, javascript: bool) {
        let sample = if javascript {
            "// Welcome to the Graphite editor\nconst greeting = \"Hello, Graphite!\";\nconsole.log(greeting);\n"
        } else {
            "fn main() {\n    println!(\"Hello, Graphite!\");\n}\n"
        };
        self.new_untitled_document();
        self.editor_mut().insert(sample);
    }

    pub(crate) fn activate_help_modal_accessibility_action(&mut self, index: usize) {
        let Some(modal) = self.help_modal.clone() else {
            return;
        };
        if index == 0 {
            self.close_help_modal();
            return;
        }
        match modal.page {
            HelpPage::Welcome => match index {
                1 => {
                    self.new_untitled_document();
                    self.close_help_modal();
                }
                2 => {
                    self.open_file_dialog();
                    self.close_help_modal();
                }
                3 => {
                    self.open_folder_dialog();
                    self.close_help_modal();
                }
                recent => {
                    let recent = recent - 4;
                    if recent < self.recent_workspaces.len() {
                        self.open_recent_workspace(recent);
                        self.close_help_modal();
                    }
                }
            },
            HelpPage::Playground if index == 1 || index == 2 => {
                self.load_playground_sample(index == 2);
                self.close_help_modal();
            }
            HelpPage::Walkthrough if index == 1 => {
                if let Some(state) = self.help_modal.as_mut() {
                    state.walkthrough_step = state.walkthrough_step.saturating_sub(1);
                }
            }
            HelpPage::Walkthrough if index == 2 => {
                if modal.walkthrough_step >= 3 {
                    self.close_help_modal();
                } else if let Some(state) = self.help_modal.as_mut() {
                    state.walkthrough_step += 1;
                }
            }
            _ => {}
        }
    }

    pub(crate) fn help_modal_key(&mut self, key: &Key, text: Option<&str>, ctrl: bool) -> bool {
        let Some(modal) = self.help_modal.as_mut() else {
            return false;
        };
        if matches!(key, Key::Named(NamedKey::Escape)) {
            self.help_modal = None;
            return true;
        }
        match modal.page {
            HelpPage::KeyboardShortcuts => match key {
                Key::Named(NamedKey::Backspace) => {
                    modal.query.pop();
                    modal.selected = 0;
                    modal.scroll = 0;
                }
                Key::Named(NamedKey::ArrowDown) => {
                    modal.selected = modal.selected.saturating_add(1);
                    if modal.selected >= modal.scroll + 11 {
                        modal.scroll = modal.selected - 10;
                    }
                }
                Key::Named(NamedKey::ArrowUp) => {
                    modal.selected = modal.selected.saturating_sub(1);
                    if modal.selected < modal.scroll {
                        modal.scroll = modal.selected;
                    }
                }
                _ if !ctrl => {
                    if let Some(text) = text {
                        if !text.chars().any(char::is_control) {
                            modal.query.push_str(text);
                            modal.selected = 0;
                            modal.scroll = 0;
                        }
                    }
                }
                _ => return false,
            },
            HelpPage::Walkthrough => match key {
                Key::Named(NamedKey::ArrowRight) | Key::Named(NamedKey::Enter) => {
                    modal.walkthrough_step = (modal.walkthrough_step + 1).min(3)
                }
                Key::Named(NamedKey::ArrowLeft) => {
                    modal.walkthrough_step = modal.walkthrough_step.saturating_sub(1)
                }
                _ => return false,
            },
            _ => return false,
        }
        true
    }

    pub(crate) fn help_page_title(&self, page: HelpPage) -> String {
        let key = match page {
            HelpPage::Welcome => "help.welcome",
            HelpPage::Playground => "help.editor_playground",
            HelpPage::Walkthrough => "help.open_walkthrough",
            HelpPage::ReleaseNotes => "help.release_notes",
            HelpPage::KeyboardShortcuts => "help.keyboard_shortcuts",
            HelpPage::DeveloperTools => "help.developer_tools",
            HelpPage::About => "help.about",
        };
        self.t(key).to_owned()
    }
    pub(crate) fn shortcut_reference(&self) -> Vec<(String, String)> {
        let mut entries = self
            .keymap
            .reference_bindings()
            .into_iter()
            .map(|(command, keys)| {
                let label = match command.as_str() {
                    "workbench.action.showCommands" => self.t("help.shortcut.palette").to_owned(),
                    "workbench.action.files.newUntitledFile" => {
                        self.t("help.shortcut.new_file").to_owned()
                    }
                    "workbench.action.files.openFile" => {
                        self.t("help.shortcut.open_file").to_owned()
                    }
                    "workbench.action.files.save" => self.t("help.shortcut.save").to_owned(),
                    "actions.find" => self.t("help.shortcut.find").to_owned(),
                    "actions.replace" => self.t("help.shortcut.replace").to_owned(),
                    "workbench.action.findInFiles" => self.t("help.shortcut.search").to_owned(),
                    "graphite.plugins.open" => self.t("help.shortcut.extensions").to_owned(),
                    "workbench.action.terminal.toggleTerminal" => {
                        self.t("help.shortcut.terminal").to_owned()
                    }
                    "workbench.action.closeActiveEditor" => {
                        self.t("help.shortcut.close_editor").to_owned()
                    }
                    _ => super::command_registry::registry()
                        .get(&command)
                        .map_or_else(
                            || command.clone(),
                            |descriptor| {
                                self.translator
                                    .text_or(&format!("command.{command}"), descriptor.title)
                                    .into()
                            },
                        ),
                };
                (label, keys)
            })
            .collect::<Vec<_>>();
        for (label, command, fallback) in [
            (
                "help.shortcut.new_file",
                "workbench.action.files.newUntitledFile",
                "Ctrl+N",
            ),
            (
                "help.shortcut.open_file",
                "workbench.action.files.openFile",
                "Ctrl+O",
            ),
            (
                "help.shortcut.open_folder",
                "workbench.action.files.openFolder",
                "Ctrl+K Ctrl+O",
            ),
            (
                "help.shortcut.save",
                "workbench.action.files.save",
                "Ctrl+S",
            ),
            (
                "help.shortcut.save_as",
                "workbench.action.files.saveAs",
                "Ctrl+Shift+S",
            ),
            (
                "help.shortcut.save_all",
                "workbench.action.files.saveAll",
                "Ctrl+K S",
            ),
            (
                "help.shortcut.new_window",
                "workbench.action.newWindow",
                "Ctrl+Shift+N",
            ),
        ] {
            entries.push((
                self.t(label).to_owned(),
                self.keymap
                    .configured_shortcut(command)
                    .unwrap_or_else(|| fallback.to_owned()),
            ));
        }
        entries.sort_by(|left, right| {
            left.0
                .to_lowercase()
                .cmp(&right.0.to_lowercase())
                .then(left.1.cmp(&right.1))
        });
        entries.dedup();
        entries
    }
    pub(crate) fn developer_diagnostics(&self, width: u32, height: u32) -> Vec<String> {
        vec![
            format!("Graphite {}", env!("CARGO_PKG_VERSION")),
            format!(
                "{}: {} {}",
                self.t("help.diagnostics.platform"),
                std::env::consts::OS,
                std::env::consts::ARCH
            ),
            format!(
                "{}: {} × {}",
                self.t("help.diagnostics.window"),
                width,
                height
            ),
            format!(
                "{}: {}",
                self.t("help.diagnostics.workspace"),
                self.tree.root().display()
            ),
            format!(
                "{}: {}",
                self.t("help.diagnostics.open_documents"),
                self.documents.len()
            ),
            format!(
                "{}: {}",
                self.t("help.diagnostics.plugins"),
                self.plugins.hosts.len()
            ),
            format!(
                "{}: {}",
                self.t("help.diagnostics.language_servers"),
                self.lsp_manager.server_count()
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp(std::path::PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn app() -> (Temp, App) {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "graphite-help-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).unwrap();
        let temp = Temp(path.clone());
        let app = App::new_with_options(path, None, true);
        (temp, app)
    }

    #[test]
    fn help_menu_has_only_requested_actions_and_restart_is_disabled() {
        let (_temp, app) = app();
        let items: Vec<_> = app
            .help_menu_rows()
            .into_iter()
            .filter_map(|row| match row {
                HelpRow::Item {
                    command, enabled, ..
                } => Some((command, enabled)),
                HelpRow::Separator => None,
            })
            .collect();
        assert_eq!(
            items
                .iter()
                .map(|(command, _)| *command)
                .collect::<Vec<_>>(),
            vec![
                HelpCommand::Welcome,
                HelpCommand::ShowAllCommands,
                HelpCommand::EditorPlayground,
                HelpCommand::OpenWalkthrough,
                HelpCommand::ShowReleaseNotes,
                HelpCommand::KeyboardShortcutsReference,
                HelpCommand::ToggleDeveloperTools,
                HelpCommand::OpenProcessExplorer,
                HelpCommand::RestartToUpdate,
                HelpCommand::About,
            ]
        );
        assert!(!items[8].1);
    }

    #[test]
    fn modal_pages_are_dismissed_with_escape_and_shortcut_search_accepts_text() {
        let (_temp, mut app) = app();
        app.open_help_modal(HelpPage::KeyboardShortcuts);
        assert!(app.help_modal_key(&Key::Character("s".into()), Some("save"), false));
        assert_eq!(app.help_modal.as_ref().unwrap().query, "save");
        assert!(app.help_modal_key(&Key::Named(NamedKey::Escape), None, false));
        assert!(app.help_modal.is_none());
    }

    #[test]
    fn welcome_creates_an_untitled_document_and_playground_loads_editable_sample() {
        let (_temp, mut app) = app();
        let initial_documents = app.documents.len();
        app.open_help_modal(HelpPage::Welcome);
        // New File, the first action after Close.
        app.activate_help_modal_accessibility_action(1);
        assert!(app.help_modal.is_none());
        assert_eq!(app.documents.len(), initial_documents + 1);

        app.open_help_modal(HelpPage::Playground);
        app.activate_help_modal_accessibility_action(1);
        let document = app.active_document();
        assert!(app.documents[document]
            .buffer
            .text()
            .contains("Hello, Graphite!"));
        assert!(app.help_modal.is_none());
    }

    #[test]
    fn modal_accessibility_actions_activate_welcome_and_playground_controls() {
        let (_temp, mut app) = app();
        let count = app.documents.len();
        app.open_help_modal(HelpPage::Welcome);
        app.activate_help_modal_accessibility_action(1);
        assert_eq!(app.documents.len(), count + 1);
        assert!(app.help_modal.is_none());

        app.open_help_modal(HelpPage::Playground);
        app.activate_help_modal_accessibility_action(1);
        let document = app.active_document();
        assert!(app.documents[document].buffer.text().contains("fn main()"));
        assert!(app.help_modal.is_none());
    }

    #[test]
    fn help_menu_update_row_uses_localized_up_to_date_placeholder() {
        let (_temp, app) = app();
        let update = app
            .help_menu_rows()
            .into_iter()
            .find_map(|row| match row {
                HelpRow::Item {
                    command: HelpCommand::RestartToUpdate,
                    label,
                    enabled,
                    ..
                } => Some((label, enabled)),
                _ => None,
            })
            .unwrap();
        assert_eq!(update.0, "help.up_to_date");
        assert!(!update.1);
        assert_ne!(app.t("help.up_to_date"), "help.up_to_date");
    }

    #[test]
    fn shortcut_reference_uses_a_profile_override_when_available() {
        let (_temp, mut app) = app();
        app.keymap
            .reload(
                r#"[{"key":"ctrl+alt+p","command":"workbench.action.showCommands"}]"#,
                &graphite_i18n::Translator::english(),
            )
            .unwrap();
        let palette = app.t("help.shortcut.palette").to_owned();
        assert!(app
            .shortcut_reference()
            .iter()
            .any(|(name, keys)| name == &palette && keys == "Ctrl+Alt+P"));
    }
}
