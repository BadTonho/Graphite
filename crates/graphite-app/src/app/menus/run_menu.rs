use super::*;
use crate::debugger::DebugState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RunMenuCommand {
    StartDebugging,
    RunWithoutDebugging,
    StopDebugging,
    RestartDebugging,
    OpenConfigurations,
    AddConfiguration,
    StepOver,
    StepInto,
    StepOut,
    Continue,
    ToggleBreakpoint,
    NewBreakpoint,
    ConditionalBreakpoint,
    EditBreakpoint,
    InlineBreakpoint,
    FunctionBreakpoint,
    Logpoint,
    TriggeredBreakpoint,
    EnableAllBreakpoints,
    DisableAllBreakpoints,
    RemoveAllBreakpoints,
    InstallDebuggers,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RunMenuRow {
    Separator,
    Item {
        command: RunMenuCommand,
        label: &'static str,
        shortcut: &'static str,
        enabled: bool,
        submenu: bool,
        unavailable_reason: Option<&'static str>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BreakpointPromptKind {
    Conditional,
    Edit,
    Logpoint,
}

#[derive(Clone, Debug)]
pub(crate) struct BreakpointPrompt {
    pub kind: BreakpointPromptKind,
    pub path: std::path::PathBuf,
    pub line: u32,
    pub value: String,
}

impl App {
    /// Reads the launch configurations again, as the Run menu does each time it opens, so its
    /// rows follow edits to the configuration file.
    pub(crate) fn refresh_run_menu_configs(&mut self) {
        self.debug.launch_configs.clear();
        let _ = self.debug.refresh_configs(self.tree.root());
    }

    pub(crate) fn run_menu_rows(&self) -> Vec<RunMenuRow> {
        use RunMenuCommand as C;
        use RunMenuRow::{Item as I, Separator as S};
        let trusted = self
            .workspace_trust
            .as_ref()
            .is_some_and(|trust| trust.is_trusted(self.tree.root()));
        let has_session = self.debug.session.is_some();
        let paused = matches!(self.debug.state, DebugState::Paused { .. });
        let config_exists = self.tree.root().join(".vscode/launch.json").is_file();
        let has_config = self.debug.launch_config().is_some();
        let active_path = self.documents[self.active_document()].buffer.path();
        let has_saved_file = active_path.is_some();
        let any_breakpoints = self
            .debug
            .breakpoints
            .values()
            .any(|points| !points.is_empty());
        let row = |command, label, shortcut, enabled, submenu, unavailable_reason| I {
            command,
            label,
            shortcut,
            enabled,
            submenu,
            unavailable_reason,
        };
        vec![
            row(
                C::StartDebugging,
                "run.start_debugging",
                "F5",
                trusted && has_config && !has_session && !paused,
                false,
                (!trusted)
                    .then_some("run.reason.workspace_untrusted")
                    .or_else(|| {
                        (!has_config)
                            .then_some("run.reason.no_configuration")
                            .or_else(|| has_session.then_some("run.reason.session_active"))
                    }),
            ),
            row(
                C::RunWithoutDebugging,
                "run.without_debugging",
                "Ctrl+F5",
                false,
                false,
                Some("run.reason.not_supported"),
            ),
            row(
                C::StopDebugging,
                "run.stop_debugging",
                "Shift+F5",
                has_session,
                false,
                Some("run.reason.no_session"),
            ),
            row(
                C::RestartDebugging,
                "run.restart_debugging",
                "Ctrl+Shift+F5",
                has_session,
                false,
                Some("run.reason.no_session"),
            ),
            S,
            row(
                C::OpenConfigurations,
                "run.open_configurations",
                "",
                config_exists,
                false,
                Some("run.reason.no_configuration"),
            ),
            row(
                C::AddConfiguration,
                "run.add_configuration",
                "",
                true,
                false,
                None,
            ),
            S,
            row(
                C::StepOver,
                "run.step_over",
                "F10",
                paused,
                false,
                Some("run.reason.not_paused"),
            ),
            row(
                C::StepInto,
                "run.step_into",
                "F11",
                paused,
                false,
                Some("run.reason.not_paused"),
            ),
            row(
                C::StepOut,
                "run.step_out",
                "Shift+F11",
                paused,
                false,
                Some("run.reason.not_paused"),
            ),
            row(
                C::Continue,
                "run.continue",
                "F5",
                paused,
                false,
                Some("run.reason.not_paused"),
            ),
            S,
            row(
                C::ToggleBreakpoint,
                "run.toggle_breakpoint",
                "F9",
                trusted && has_saved_file,
                false,
                (!trusted)
                    .then_some("run.reason.workspace_untrusted")
                    .or_else(|| (!has_saved_file).then_some("run.reason.saved_file_required")),
            ),
            row(C::NewBreakpoint, "run.new_breakpoint", "", true, true, None),
            S,
            row(
                C::EnableAllBreakpoints,
                "run.enable_all_breakpoints",
                "",
                any_breakpoints && self.debug.breakpoints_disabled,
                false,
                Some(if any_breakpoints {
                    "run.reason.breakpoints_already_enabled"
                } else {
                    "run.reason.no_breakpoints"
                }),
            ),
            row(
                C::DisableAllBreakpoints,
                "run.disable_all_breakpoints",
                "",
                any_breakpoints && !self.debug.breakpoints_disabled,
                false,
                Some(if any_breakpoints {
                    "run.reason.breakpoints_already_disabled"
                } else {
                    "run.reason.no_breakpoints"
                }),
            ),
            row(
                C::RemoveAllBreakpoints,
                "run.remove_all_breakpoints",
                "",
                any_breakpoints,
                false,
                Some("run.reason.no_breakpoints"),
            ),
            S,
            row(
                C::InstallDebuggers,
                "run.install_debuggers",
                "",
                false,
                false,
                Some("run.reason.not_supported"),
            ),
        ]
    }

    pub(crate) fn run_breakpoint_rows(&self) -> Vec<RunMenuRow> {
        use RunMenuCommand as C;
        use RunMenuRow::Item as I;
        let trusted = self
            .workspace_trust
            .as_ref()
            .is_some_and(|trust| trust.is_trusted(self.tree.root()));
        let path = self.documents[self.active_document()].buffer.path();
        let line = self.editor().cursor_line_col().0 as u32 + 1;
        let saved = path.is_some();
        let has_breakpoint = path
            .and_then(|path| self.debug.breakpoints.get(path))
            .is_some_and(|points| {
                points
                    .iter()
                    .any(|point| point["line"].as_u64() == Some(line as u64))
            });
        let supported = trusted && saved;
        let row = |command, label, shortcut, enabled, reason| I {
            command,
            label,
            shortcut,
            enabled,
            submenu: false,
            unavailable_reason: reason,
        };
        vec![
            row(
                C::ConditionalBreakpoint,
                "run.conditional_breakpoint",
                "",
                supported,
                (!trusted)
                    .then_some("run.reason.workspace_untrusted")
                    .or_else(|| (!saved).then_some("run.reason.saved_file_required")),
            ),
            row(
                C::EditBreakpoint,
                "run.edit_breakpoint",
                "",
                supported && has_breakpoint,
                (!trusted)
                    .then_some("run.reason.workspace_untrusted")
                    .or_else(|| (!has_breakpoint).then_some("run.reason.breakpoint_required")),
            ),
            row(
                C::InlineBreakpoint,
                "run.inline_breakpoint",
                "Shift+F9",
                false,
                Some("run.reason.not_supported"),
            ),
            row(
                C::FunctionBreakpoint,
                "run.function_breakpoint",
                "",
                false,
                Some("run.reason.not_supported"),
            ),
            row(
                C::Logpoint,
                "run.logpoint",
                "",
                supported,
                (!trusted)
                    .then_some("run.reason.workspace_untrusted")
                    .or_else(|| (!saved).then_some("run.reason.saved_file_required")),
            ),
            row(
                C::TriggeredBreakpoint,
                "run.triggered_breakpoint",
                "",
                false,
                Some("run.reason.not_supported"),
            ),
        ]
    }

    pub(crate) fn execute_run_menu_command(&mut self, command: RunMenuCommand) {
        use RunMenuCommand as C;
        match command {
            C::StartDebugging => self.run_ui_command("workbench.action.debug.start"),
            C::RunWithoutDebugging
            | C::InlineBreakpoint
            | C::FunctionBreakpoint
            | C::TriggeredBreakpoint
            | C::InstallDebuggers
            | C::NewBreakpoint => {}
            C::StopDebugging => self.run_ui_command("workbench.action.debug.stop"),
            C::RestartDebugging => self.run_ui_command("workbench.action.debug.restart"),
            C::OpenConfigurations => self.open_debug_configuration(false),
            C::AddConfiguration => self.open_debug_configuration(true),
            C::StepOver => self.run_ui_command("workbench.action.debug.stepOver"),
            C::StepInto => self.run_ui_command("workbench.action.debug.stepInto"),
            C::StepOut => self.run_ui_command("workbench.action.debug.stepOut"),
            C::Continue => self.run_ui_command("workbench.action.debug.continue"),
            C::ToggleBreakpoint => self.run_ui_command("editor.debug.action.toggleBreakpoint"),
            C::ConditionalBreakpoint => {
                self.begin_breakpoint_prompt(BreakpointPromptKind::Conditional)
            }
            C::EditBreakpoint => self.begin_breakpoint_prompt(BreakpointPromptKind::Edit),
            C::Logpoint => self.begin_breakpoint_prompt(BreakpointPromptKind::Logpoint),
            C::EnableAllBreakpoints => self.set_all_breakpoints_enabled(true),
            C::DisableAllBreakpoints => self.set_all_breakpoints_enabled(false),
            C::RemoveAllBreakpoints => self.remove_all_breakpoints(),
        }
    }

    pub(crate) fn open_debug_configuration(&mut self, create: bool) {
        let path = self.tree.root().join(".vscode/launch.json");
        if let Some(parent) = path.parent() {
            if let Err(error) = std::fs::create_dir_all(parent) {
                self.status = error.to_string();
                return;
            }
        }
        if create && !path.exists() {
            let contents = "{\n  \"version\": \"0.2.0\",\n  \"configurations\": [\n    {\n      \"name\": \"Debug\",\n      \"type\": \"adapter-id\",\n      \"request\": \"launch\",\n      \"adapter\": { \"command\": \"path/to/debug-adapter\" }\n    }\n  ]\n}\n";
            if let Err(error) = std::fs::write(&path, contents) {
                self.status = error.to_string();
                return;
            }
        }
        self.open_file(path);
    }

    fn begin_breakpoint_prompt(&mut self, kind: BreakpointPromptKind) {
        let Some(path) = self.documents[self.active_document()]
            .buffer
            .path()
            .map(ToOwned::to_owned)
        else {
            return;
        };
        let line = self.editor().cursor_line_col().0 as u32 + 1;
        let existing = self.debug.breakpoints.get(&path).and_then(|points| {
            points
                .iter()
                .find(|point| point["line"].as_u64() == Some(line as u64))
        });
        let value = match kind {
            BreakpointPromptKind::Conditional => existing
                .and_then(|point| point["condition"].as_str())
                .unwrap_or("")
                .to_owned(),
            BreakpointPromptKind::Logpoint => existing
                .and_then(|point| point["logMessage"].as_str())
                .unwrap_or("")
                .to_owned(),
            BreakpointPromptKind::Edit => existing
                .map(|point| {
                    let mut object = point.as_object().cloned().unwrap_or_default();
                    object.remove("line");
                    serde_json::Value::Object(object).to_string()
                })
                .unwrap_or_else(|| "{}".into()),
        };
        self.run_breakpoint_prompt = Some(BreakpointPrompt {
            kind,
            path,
            line,
            value,
        });
        self.close_workbench_menu();
    }

    pub(crate) fn handle_breakpoint_prompt_key(
        &mut self,
        key: &winit::keyboard::Key,
        text: Option<&str>,
    ) -> bool {
        let Some(prompt) = self.run_breakpoint_prompt.as_mut() else {
            return false;
        };
        match key {
            winit::keyboard::Key::Named(winit::keyboard::NamedKey::Escape) => {
                self.run_breakpoint_prompt = None
            }
            winit::keyboard::Key::Named(winit::keyboard::NamedKey::Enter) => {
                let prompt = self.run_breakpoint_prompt.take().unwrap();
                let value = match prompt.kind {
                    BreakpointPromptKind::Conditional => {
                        serde_json::json!({"condition":prompt.value})
                    }
                    BreakpointPromptKind::Logpoint => {
                        serde_json::json!({"logMessage":prompt.value})
                    }
                    BreakpointPromptKind::Edit => {
                        match serde_json::from_str::<serde_json::Value>(&prompt.value) {
                            Ok(value) if value.is_object() => value,
                            _ => {
                                self.status = self.t("run.invalid_breakpoint_json").into();
                                self.run_breakpoint_prompt = Some(prompt);
                                return true;
                            }
                        }
                    }
                };
                if let Err(error) = self.configure_breakpoint_at(&prompt.path, prompt.line, &value)
                {
                    self.status = error;
                    self.run_breakpoint_prompt = Some(prompt);
                }
            }
            winit::keyboard::Key::Named(winit::keyboard::NamedKey::Backspace) => {
                prompt.value.pop();
            }
            _ => {
                if let Some(text) = text.filter(|text| !text.chars().any(char::is_control)) {
                    prompt.value.push_str(text);
                }
            }
        }
        true
    }

    pub(crate) fn set_all_breakpoints_enabled(&mut self, enabled: bool) {
        self.debug.breakpoints_disabled = !enabled;
        if self.debug.session.is_some() {
            let files: Vec<_> = self.debug.breakpoints.keys().cloned().collect();
            for file in files {
                let points = self
                    .debug
                    .breakpoints
                    .get(&file)
                    .cloned()
                    .unwrap_or_default();
                if let Err(error) = self.debug.set_breakpoints(&file, points) {
                    self.status = error.to_string();
                    break;
                }
            }
        }
    }

    pub(crate) fn remove_all_breakpoints(&mut self) {
        let files: Vec<_> = self.debug.breakpoints.keys().cloned().collect();
        self.debug.breakpoints.clear();
        if self.debug.session.is_some() {
            for file in files {
                if let Err(error) = self.debug.set_breakpoints(&file, Vec::new()) {
                    self.status = error.to_string();
                    break;
                }
                self.debug.breakpoints.remove(&file);
            }
        }
        self.debug.breakpoints_disabled = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::keyboard::{Key, NamedKey};

    fn app() -> (crate::test_support::TempDir, App) {
        let root = crate::test_support::TempDir::new();
        let app = App::new_with_options(root.path().to_path_buf(), None, true);
        (root, app)
    }

    fn row(app: &App, command: RunMenuCommand) -> Option<(bool, Option<&'static str>)> {
        app.run_menu_rows().into_iter().find_map(|row| match row {
            RunMenuRow::Item {
                command: candidate,
                enabled,
                unavailable_reason,
                ..
            } if candidate == command => Some((enabled, unavailable_reason)),
            _ => None,
        })
    }

    #[test]
    fn run_menu_matches_reference_order_and_marks_unsupported_features_disabled() {
        let (_temp, app) = app();
        let commands: Vec<_> = app
            .run_menu_rows()
            .into_iter()
            .filter_map(|row| match row {
                RunMenuRow::Item { command, .. } => Some(command),
                RunMenuRow::Separator => None,
            })
            .collect();
        assert_eq!(
            commands,
            vec![
                RunMenuCommand::StartDebugging,
                RunMenuCommand::RunWithoutDebugging,
                RunMenuCommand::StopDebugging,
                RunMenuCommand::RestartDebugging,
                RunMenuCommand::OpenConfigurations,
                RunMenuCommand::AddConfiguration,
                RunMenuCommand::StepOver,
                RunMenuCommand::StepInto,
                RunMenuCommand::StepOut,
                RunMenuCommand::Continue,
                RunMenuCommand::ToggleBreakpoint,
                RunMenuCommand::NewBreakpoint,
                RunMenuCommand::EnableAllBreakpoints,
                RunMenuCommand::DisableAllBreakpoints,
                RunMenuCommand::RemoveAllBreakpoints,
                RunMenuCommand::InstallDebuggers,
            ]
        );
        assert_eq!(
            row(&app, RunMenuCommand::RunWithoutDebugging),
            Some((false, Some("run.reason.not_supported")))
        );
        assert_eq!(
            row(&app, RunMenuCommand::InstallDebuggers),
            Some((false, Some("run.reason.not_supported")))
        );
    }

    #[test]
    fn adding_and_opening_debug_configuration_creates_a_starter_profile() {
        let (temp, mut app) = app();
        app.open_debug_configuration(true);
        let path = temp.path().join(".vscode/launch.json");
        assert!(path.is_file());
        let profiles = crate::debugger::load_launch_configs(temp.path()).unwrap();
        assert_eq!(profiles[0].name, "Debug");
        assert_eq!(
            app.documents[app.active_document()].buffer.path(),
            Some(path.canonicalize().unwrap().as_path())
        );
        app.open_debug_configuration(false);
        assert_eq!(
            app.documents[app.active_document()].buffer.path(),
            Some(path.canonicalize().unwrap().as_path())
        );
    }

    #[test]
    fn start_requires_trust_and_configuration() {
        let (temp, mut app) = app();
        app.refresh_run_menu_configs();
        assert!(!row(&app, RunMenuCommand::StartDebugging).unwrap().0);
        let launch_path = temp.path().join(".vscode/launch.json");
        std::fs::create_dir_all(launch_path.parent().unwrap()).unwrap();
        std::fs::write(
            &launch_path,
            r#"{"configurations":[{"name":"Debug","type":"fixture","request":"launch","adapter":{"command":"adapter"}}]}"#,
        )
        .unwrap();
        app.refresh_run_menu_configs();
        assert!(!row(&app, RunMenuCommand::StartDebugging).unwrap().0);
        app.workspace_trust = Some(crate::app::phase5::WorkspaceTrust::restricted(
            temp.path().join("trust.json"),
        ));
        app.refresh_run_menu_configs();
        assert_eq!(
            row(&app, RunMenuCommand::StartDebugging),
            Some((false, Some("run.reason.workspace_untrusted")))
        );
        app.workspace_trust
            .as_mut()
            .unwrap()
            .trust(temp.path())
            .unwrap();
        app.refresh_run_menu_configs();
        assert!(row(&app, RunMenuCommand::StartDebugging).unwrap().0);
        assert!(!row(&app, RunMenuCommand::Continue).unwrap().0);
    }

    #[test]
    fn conditional_breakpoint_prompt_and_bulk_actions_update_state() {
        let (temp, mut app) = app();
        let path = temp.path().join("main.rs");
        std::fs::write(&path, "fn main() {}\n").unwrap();
        app.open_file(path.clone());
        app.workspace_trust = Some(crate::app::phase5::WorkspaceTrust::restricted(
            temp.path().join("trust.json"),
        ));
        app.workspace_trust
            .as_mut()
            .unwrap()
            .trust(temp.path())
            .unwrap();
        app.begin_breakpoint_prompt(BreakpointPromptKind::Conditional);
        assert!(app.handle_breakpoint_prompt_key(&Key::Character("n".into()), Some("n")));
        assert!(app.handle_breakpoint_prompt_key(&Key::Named(NamedKey::Enter), None));
        assert_eq!(app.debug.breakpoints[&path][0]["condition"], "n");
        app.set_all_breakpoints_enabled(false);
        assert!(app.debug.breakpoints_disabled);
        app.set_all_breakpoints_enabled(true);
        assert!(!app.debug.breakpoints_disabled);
        app.remove_all_breakpoints();
        assert!(app.debug.breakpoints.is_empty());
    }
}
