use super::*;

#[derive(Clone)]
pub(crate) struct PaletteItem {
    pub id: String,
    pub title: String,
    pub source: String,
    pub enabled: bool,
}
#[derive(Default)]
pub(crate) struct CommandPalette {
    pub query: String,
    pub items: Vec<PaletteItem>,
    pub selected: usize,
    pub extension_prompt: Option<(String, bool)>,
}
impl App {
    pub(crate) fn open_command_palette(&mut self) {
        self.cancel_extension_prompt();
        self.quick_open = None;
        self.local_search = None;
        self.refresh_command_context();
        let target =
            super::command_registry::CommandTarget::View(self.editor_groups.active_view().id.0);
        let context = self.context_keys.resolve_target(target);
        let mut items: Vec<_> = super::command_registry::registry()
            .iter()
            .map(|entry| PaletteItem {
                id: entry.id.into(),
                title: self
                    .translator
                    .text_or(&format!("command.{}", entry.id), entry.title)
                    .into(),
                source: "Graphite".into(),
                enabled: super::command_registry::registry().enabled(entry.id, &context),
            })
            .collect();
        items.extend(self.extension_host.commands.values().map(|command| {
            PaletteItem {
                id: command.metadata.id.clone(),
                title: command.metadata.title.clone(),
                source: "Extension".into(),
                enabled: command
                    .metadata
                    .targets
                    .contains(&graphite_core_api::TargetKind::View)
                    && crate::keybindings::Condition::parse(&command.metadata.enablement)
                        .is_ok_and(|condition| condition.evaluate(&context)),
            }
        }));
        let menu_when: std::collections::HashMap<(&str, &str), Option<&str>> = self
            .plugins
            .installed
            .iter()
            .filter_map(|record| match &record.metadata {
                graphite_plugins::manifest::Metadata::Native(manifest) => Some(manifest),
                graphite_plugins::manifest::Metadata::Vsix(_) => None,
            })
            .flat_map(|manifest| {
                manifest.menus.command_palette.iter().map(move |item| {
                    (
                        (manifest.id.as_str(), item.command.as_str()),
                        item.when.as_deref(),
                    )
                })
            })
            .collect();
        items.extend(self.plugins.hosts.iter().flat_map(|(plugin_id, host)| {
            let context = &context;
            let menu_when = &menu_when;
            host.commands.values().map(move |command| {
                let menu_enabled = menu_when
                    .get(&(plugin_id.as_str(), command.metadata.id.as_str()))
                    .and_then(|when| *when)
                    .is_none_or(|when| {
                        crate::keybindings::Condition::parse(when)
                            .is_ok_and(|cond| cond.evaluate(context))
                    });
                PaletteItem {
                    id: command.metadata.id.clone(),
                    title: command.metadata.title.clone(),
                    source: format!("Plugin {plugin_id}"),
                    enabled: menu_enabled
                        && command
                            .metadata
                            .targets
                            .contains(&graphite_core_api::TargetKind::View)
                        && crate::keybindings::Condition::parse(&command.metadata.enablement)
                            .is_ok_and(|condition| condition.evaluate(context)),
                }
            })
        }));
        for record in &self.plugins.installed {
            let graphite_plugins::manifest::Metadata::Native(manifest) = &record.metadata else {
                continue;
            };
            if !record.enabled
                || record.trusted_version.as_deref() != Some(&manifest.version)
                || self
                    .plugins
                    .hosts
                    .get(&manifest.id)
                    .is_some_and(|h| h.native_active)
            {
                continue;
            }
            for cmd in &manifest.commands {
                if items.iter().any(|existing| existing.id == cmd.id) {
                    continue;
                }
                let menu_enabled = menu_when
                    .get(&(manifest.id.as_str(), cmd.id.as_str()))
                    .and_then(|when| *when)
                    .is_none_or(|when| {
                        crate::keybindings::Condition::parse(when)
                            .is_ok_and(|cond| cond.evaluate(&context))
                    });
                items.push(PaletteItem {
                    id: cmd.id.clone(),
                    title: cmd.title.clone(),
                    source: format!("Plugin {}", manifest.id),
                    enabled: menu_enabled,
                });
            }
        }
        let trusted = self
            .workspace_trust
            .as_ref()
            .is_some_and(|trust| trust.is_trusted(self.tree.root()));
        if let Ok(tasks) = self.task_file() {
            items.extend(tasks.tasks.into_iter().map(|task| PaletteItem {
                id: format!("graphite.tasks.run:{}", task.label),
                title: format!("Run Task: {}", task.label),
                source: "Task".into(),
                enabled: trusted && self.task_cancel.is_none(),
            }));
        }
        for name in self.launch_config_names() {
            items.push(PaletteItem {
                id: format!("graphite.debug.start:{name}"),
                title: format!("Start Debugging: {name}"),
                source: "Debug".into(),
                enabled: trusted,
            });
            items.push(PaletteItem {
                id: format!("graphite.debug.select:{name}"),
                title: format!("Select Debug Configuration: {name}"),
                source: "Debug".into(),
                enabled: true,
            });
        }
        items.extend(self.vsix_palette_items());
        items.sort_by(|a, b| {
            a.title
                .to_lowercase()
                .cmp(&b.title.to_lowercase())
                .then(a.id.cmp(&b.id))
        });
        self.command_palette = Some(CommandPalette {
            query: String::new(),
            items,
            selected: 0,
            extension_prompt: None,
        });
    }
    pub(crate) fn handle_command_palette(&mut self, event: &AppKeyEvent) {
        let Some(palette) = &mut self.command_palette else {
            return;
        };
        match event.logical_key {
            Key::Named(NamedKey::Escape) => {
                self.command_palette = None;
                self.cancel_extension_prompt();
            }
            Key::Named(NamedKey::ArrowDown) => {
                let count = palette
                    .items
                    .iter()
                    .filter(|item| matches(item, &palette.query))
                    .count();
                if count > 0 {
                    palette.selected = (palette.selected + 1) % count;
                }
            }
            Key::Named(NamedKey::ArrowUp) => {
                let count = palette
                    .items
                    .iter()
                    .filter(|item| matches(item, &palette.query))
                    .count();
                if count > 0 {
                    palette.selected = (palette.selected + count - 1) % count;
                }
            }
            Key::Named(NamedKey::Backspace) => {
                palette.query.pop();
                palette.selected = 0;
            }
            Key::Named(NamedKey::Enter) => self.execute_command_palette_selection(),
            _ if !self.modifiers.control_key() && !self.modifiers.alt_key() => {
                if let Some(text) = event
                    .text
                    .as_ref()
                    .filter(|text| !text.chars().any(char::is_control))
                {
                    palette.query.push_str(text);
                    palette.selected = 0;
                }
            }
            _ => {}
        }
    }
    pub(crate) fn execute_command_palette_selection(&mut self) {
        let Some(palette) = self.command_palette.as_ref() else {
            return;
        };
        let selected = palette
            .items
            .iter()
            .filter(|item| matches(item, &palette.query))
            .nth(palette.selected)
            .filter(|item| item.enabled || item.id.starts_with("graphite.vsix:"))
            .map(|item| item.id.clone());
        let answer = palette
            .extension_prompt
            .as_ref()
            .map(|_| (palette.query.clone(), selected.clone()));
        self.command_palette = None;
        if let Some(answer) = answer {
            self.answer_extension_prompt(Some(answer));
            return;
        }
        if let Some(id) = selected {
            if let Some(command) = id.strip_prefix("graphite.vsix:") {
                if let Err(error) = self.run_vsix_command(command) {
                    self.status = error;
                }
            } else if let Some(view_type) = id.strip_prefix("graphite.openWith:") {
                self.reopen_with(view_type);
            } else if let Some(label) = id.strip_prefix("graphite.tasks.run:") {
                if let Err(error) = self.run_task(label) {
                    self.status = error;
                }
            } else if let Some(name) = id.strip_prefix("graphite.debug.start:") {
                if let Err(error) = self.start_debug_configuration(name) {
                    self.status = error;
                }
            } else if let Some(name) = id.strip_prefix("graphite.debug.select:") {
                if let Err(error) = self.select_debug_configuration(name) {
                    self.status = error;
                }
            } else {
                self.run_ui_command(&id);
            }
        }
    }
}
pub(crate) fn matches(item: &PaletteItem, query: &str) -> bool {
    let query = query.to_lowercase();
    query.is_empty()
        || item.title.to_lowercase().contains(&query)
        || item.id.to_lowercase().contains(&query)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn palette_filters_builtin_commands_by_title_and_identifier() {
        let dir = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.open_command_palette();
        assert!(!app.quick_input_model().unwrap().rows.is_empty());
        app.command_palette.as_mut().unwrap().query = "quickOpen".into();
        // Many commands match, and only a page of them is shown, so look at all the matches.
        let palette = app.command_palette.as_ref().unwrap();
        assert!(palette
            .items
            .iter()
            .filter(|item| matches(item, &palette.query))
            .any(|item| item.title == "Quick open"));
    }

    #[test]
    fn arrow_keys_move_the_palette_selection_not_the_editor_cursor() {
        use winit::keyboard::{KeyCode, NamedKey, PhysicalKey};
        let dir = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.editor_mut().insert(
            "one
two
three
",
        );
        app.editor_mut().set_cursor_line_col(0, 0);
        app.open_command_palette();
        let down = AppKeyEvent {
            logical_key: Key::Named(NamedKey::ArrowDown),
            physical_key: PhysicalKey::Code(KeyCode::ArrowDown),
            text: None,
        };
        app.handle_app_key_press(&down);
        app.handle_app_key_press(&down);
        assert_eq!(app.command_palette.as_ref().unwrap().selected, 2);
        assert_eq!(app.editor().cursor_line_col(), (0, 0));
    }

    #[test]
    fn trust_command_persists_workspace_authorization() {
        let dir = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.workspace_trust =
            Some(crate::app::phase5::WorkspaceTrust::open(dir.path().join("trust.json")).unwrap());
        assert!(!app
            .workspace_trust
            .as_ref()
            .unwrap()
            .is_trusted(app.tree.root()));
        app.run_ui_command("graphite.security.trustWorkspace");
        assert!(app
            .workspace_trust
            .as_ref()
            .unwrap()
            .is_trusted(app.tree.root()));
        app.run_ui_command("graphite.security.revokeWorkspaceTrust");
        assert!(!app
            .workspace_trust
            .as_ref()
            .unwrap()
            .is_trusted(app.tree.root()));
    }

    #[test]
    fn revoking_workspace_trust_cancels_tasks_and_persists_restricted_state() {
        let dir = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.workspace_trust =
            Some(crate::app::phase5::WorkspaceTrust::open(dir.path().join("trust.json")).unwrap());
        let task_cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        app.task_cancel = Some(task_cancel.clone());
        app.run_ui_command("graphite.security.trustWorkspace");
        app.run_ui_command("graphite.security.revokeWorkspaceTrust");
        assert!(task_cancel.load(std::sync::atomic::Ordering::Acquire));
        assert!(!app
            .workspace_trust
            .as_ref()
            .unwrap()
            .is_trusted(app.tree.root()));
    }

    #[test]
    fn profile_commands_create_and_switch_isolated_profile_state() {
        let dir = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.profiles = Some(crate::app::phase5::Profiles::open(dir.path()).unwrap());
        app.profile_root = app.profiles.as_ref().unwrap().path("Default").unwrap();
        app.run_ui_command_args(
            "graphite.profiles.create",
            serde_json::json!({"text":"Work"}),
        );
        assert!(app.profiles.as_ref().unwrap().path("Work").is_ok());
        let work_profile = app.profiles.as_ref().unwrap().path("Work").unwrap();
        config::save_sidebar_width(&work_profile, 340.0).unwrap();
        app.run_ui_command_args(
            "graphite.profiles.switch",
            serde_json::json!({"text":"Work"}),
        );
        assert_eq!(app.profiles.as_ref().unwrap().active(), "Work");
        assert_eq!(app.profile_root, dir.path().join("profiles/Work"));
        assert_eq!(app.sidebar_width, 340.0);
        assert_eq!(
            app.plugin_store_root().unwrap(),
            dir.path().join("profiles/Work/plugins").as_path()
        );
    }
}
