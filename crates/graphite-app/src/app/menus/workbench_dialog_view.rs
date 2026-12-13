//! One model for the modal dialogs and prompts Graphite opens over the workbench: name
//! prompts, confirmations, the GitHub sign-in code, the unsaved-changes question and the Help
//! pages. The native chrome shows it as a real dialog; its buttons, text field and keys run
//! what the same dialog runs in Graphite.

use crate::app::help_menu::HelpPage;
use crate::app::run_menu::BreakpointPromptKind;
use crate::App;

/// The dialog a [`DialogView`] comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DialogSource {
    BreakpointPrompt,
    RenamePrompt,
    BranchNamePrompt,
    ExplorerPrompt,
    ExplorerDelete,
    ScmConfirm,
    ScmPublish,
    GitHubCode,
    Unsaved,
    Help,
}

/// How a line of a dialog is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LineStyle {
    Text,
    Dim,
    /// The highlighted row of a list.
    Selected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ButtonStyle {
    Primary,
    Danger,
    Secondary,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DialogButton {
    pub label: String,
    pub style: ButtonStyle,
    /// What the button runs, read by [`App::dialog_activate`].
    pub action: usize,
}

/// A part of a dialog's body, top to bottom.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum DialogBlock {
    /// A line of text, with `detail` at its right end when not empty.
    Line {
        text: String,
        detail: String,
        style: LineStyle,
    },
    /// The text field, holding `value`.
    Input { value: String },
    /// Text shown large in a band, to be read and copied.
    Code(String),
    /// Buttons side by side.
    Buttons(Vec<DialogButton>),
}

impl DialogBlock {
    fn line(text: impl Into<String>, style: LineStyle) -> Self {
        Self::Line {
            text: text.into(),
            detail: String::new(),
            style,
        }
    }
}

/// Which keys pressed in the dialog go to Graphite instead of its controls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DialogKeys {
    /// Enter accepts in Graphite rather than pressing the focused button.
    pub enter: bool,
    /// The arrows move a list or a page in Graphite.
    pub arrows: bool,
    /// Letters answer in Graphite, such as S to save.
    pub characters: bool,
}

/// The open dialog. `width` is in logical pixels.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DialogView {
    pub source: DialogSource,
    pub title: String,
    pub blocks: Vec<DialogBlock>,
    /// Buttons at the right of the title, such as Close.
    pub header: Vec<DialogButton>,
    pub keys: DialogKeys,
    /// A press outside closes it.
    pub close_on_outside: bool,
    /// Whether the editor behind is hidden, as the Help pages do.
    pub opaque_backdrop: bool,
    pub width: f32,
}

/// Width of a dialog `fraction` of the window wide, between `min` and `max`, as Graphite sizes
/// its dialogs.
fn dialog_width(window: f32, fraction: f32, min: f32, max: f32) -> f32 {
    (window * fraction)
        .clamp(min, max)
        .min((window - 24.0).max(0.0))
}

fn button(label: &str, style: ButtonStyle, action: usize) -> DialogButton {
    DialogButton {
        label: label.to_owned(),
        style,
        action,
    }
}

impl App {
    /// The window width in logical pixels.
    fn logical_window_width(&self) -> f32 {
        let scale = self.sidebar_scale_factor.max(0.5);
        self.viewport_geometry()
            .map(|(width, ..)| width / scale)
            .unwrap_or(1000.0)
    }

    fn prompt_view(
        &self,
        source: DialogSource,
        title: &str,
        value: &str,
        hint: &str,
    ) -> DialogView {
        DialogView {
            source,
            title: self.t(title).to_owned(),
            blocks: vec![
                DialogBlock::Input {
                    value: value.to_owned(),
                },
                DialogBlock::line(self.t(hint), LineStyle::Dim),
            ],
            header: Vec::new(),
            keys: DialogKeys {
                enter: true,
                ..DialogKeys::default()
            },
            close_on_outside: false,
            opaque_backdrop: false,
            width: dialog_width(self.logical_window_width(), 0.72, 360.0, 700.0),
        }
    }

    fn confirm_view(
        &self,
        source: DialogSource,
        title: String,
        message: String,
        confirm: &str,
        cancel: &str,
        max_width: f32,
    ) -> DialogView {
        DialogView {
            source,
            title,
            blocks: vec![
                DialogBlock::line(message, LineStyle::Dim),
                DialogBlock::Buttons(vec![
                    button(confirm, ButtonStyle::Danger, 0),
                    button(cancel, ButtonStyle::Secondary, 1),
                ]),
            ],
            header: Vec::new(),
            keys: DialogKeys::default(),
            close_on_outside: true,
            opaque_backdrop: false,
            width: dialog_width(self.logical_window_width(), 0.6, 340.0, max_width),
        }
    }

    /// What the native chrome shows for the open dialog, the one on top when several are.
    pub(crate) fn workbench_dialog_view(&self) -> Option<DialogView> {
        if let Some(modal) = &self.help_modal {
            return Some(self.help_dialog_view(modal));
        }
        if let Some(dialog) = &self.github_code_dialog {
            return Some(DialogView {
                source: DialogSource::GitHubCode,
                title: self.t("github.dialog.title").to_owned(),
                blocks: vec![
                    DialogBlock::line(
                        self.tf(
                            "github.dialog.instructions",
                            &[("uri", &dialog.verification_uri)],
                        ),
                        LineStyle::Dim,
                    ),
                    DialogBlock::Code(dialog.user_code.clone()),
                    DialogBlock::Buttons(vec![
                        button(self.t("github.dialog.copy"), ButtonStyle::Primary, 0),
                        button(self.t("github.dialog.close"), ButtonStyle::Secondary, 1),
                    ]),
                ],
                header: Vec::new(),
                keys: DialogKeys::default(),
                close_on_outside: false,
                opaque_backdrop: false,
                width: dialog_width(self.logical_window_width(), 0.6, 360.0, 620.0),
            });
        }
        if let Some(confirm) = &self.scm.confirm {
            return Some(self.confirm_view(
                DialogSource::ScmConfirm,
                self.t(confirm.title_key).to_owned(),
                confirm.message.clone(),
                self.t(confirm.confirm_key),
                self.t("scm.confirm.cancel"),
                560.0,
            ));
        }
        if let Some(prompt) = &self.branch_name_prompt {
            return Some(self.prompt_view(
                DialogSource::BranchNamePrompt,
                prompt.target.prompt_title_key(),
                &prompt.value,
                "scm.prompt.new_branch_hint",
            ));
        }
        if let Some(prompt) = &self.rename_prompt {
            return Some(self.prompt_view(
                DialogSource::RenamePrompt,
                "lsp.rename.prompt",
                &prompt.value,
                "lsp.rename.hint",
            ));
        }
        if let Some(modal) = &self.scm.publish_modal {
            return Some(DialogView {
                source: DialogSource::ScmPublish,
                title: self.t("scm.publish.title").to_owned(),
                blocks: vec![
                    DialogBlock::line(
                        self.tf("scm.publish.subtitle", &[("name", &modal.repo_name)]),
                        LineStyle::Dim,
                    ),
                    DialogBlock::Buttons(vec![button(
                        self.t("scm.publish.public"),
                        ButtonStyle::Primary,
                        0,
                    )]),
                    DialogBlock::Buttons(vec![button(
                        self.t("scm.publish.private"),
                        ButtonStyle::Primary,
                        1,
                    )]),
                    DialogBlock::Buttons(vec![button(
                        self.t("scm.publish.cancel"),
                        ButtonStyle::Secondary,
                        2,
                    )]),
                ],
                header: Vec::new(),
                keys: DialogKeys::default(),
                close_on_outside: true,
                opaque_backdrop: false,
                width: dialog_width(self.logical_window_width(), 0.62, 360.0, 500.0),
            });
        }
        if let Some(path) = &self.explorer_delete_confirm {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            return Some(self.confirm_view(
                DialogSource::ExplorerDelete,
                self.t("explorer.delete.title").to_owned(),
                self.tf("explorer.delete.confirm", &[("name", &name)]),
                self.t("explorer.delete.title"),
                self.t("explorer.delete.cancel"),
                520.0,
            ));
        }
        if let Some(prompt) = self
            .explorer_prompt
            .as_ref()
            .filter(|_| !self.explorer_inline_prompt_active())
        {
            use crate::app::explorer_files::ExplorerPromptKind;
            let (title, hint) = match prompt.kind {
                ExplorerPromptKind::Rename => ("explorer.rename.prompt", "explorer.rename.hint"),
                ExplorerPromptKind::NewFile => ("explorer.new_file.prompt", "explorer.new.hint"),
                ExplorerPromptKind::NewFolder => {
                    ("explorer.new_folder.prompt", "explorer.new.hint")
                }
            };
            return Some(self.prompt_view(
                DialogSource::ExplorerPrompt,
                title,
                &prompt.value,
                hint,
            ));
        }
        if let Some(prompt) = &self.run_breakpoint_prompt {
            let title = match prompt.kind {
                BreakpointPromptKind::Conditional => "run.prompt.conditional",
                BreakpointPromptKind::Edit => "run.prompt.edit",
                BreakpointPromptKind::Logpoint => "run.prompt.logpoint",
            };
            return Some(self.prompt_view(
                DialogSource::BreakpointPrompt,
                title,
                &prompt.value,
                "run.prompt.hint",
            ));
        }
        if self.unsaved_modal_visible() {
            return Some(self.unsaved_dialog_view());
        }
        None
    }

    fn unsaved_dialog_view(&self) -> DialogView {
        const MAX_LISTED: usize = 6;
        let names = self.unsaved_document_names();
        let mut blocks = vec![DialogBlock::line(
            self.tf("unsaved_modal.subtitle", &[("count", &names.len())]),
            LineStyle::Dim,
        )];
        blocks.extend(
            names
                .iter()
                .take(MAX_LISTED)
                .map(|name| DialogBlock::line(format!("• {name}"), LineStyle::Text)),
        );
        if names.len() > MAX_LISTED {
            blocks.push(DialogBlock::line(
                self.tf(
                    "unsaved_modal.more",
                    &[("count", &(names.len() - MAX_LISTED))],
                ),
                LineStyle::Dim,
            ));
        }
        let (save, discard) = if self.pending_commit_save.is_some() {
            ("unsaved_modal.commit_save", "unsaved_modal.commit_anyway")
        } else {
            ("unsaved_modal.save_all", "unsaved_modal.discard")
        };
        blocks.push(DialogBlock::Buttons(vec![
            button(self.t(save), ButtonStyle::Primary, 0),
            button(self.t(discard), ButtonStyle::Secondary, 1),
            button(self.t("unsaved_modal.cancel"), ButtonStyle::Secondary, 2),
        ]));
        DialogView {
            source: DialogSource::Unsaved,
            title: self.t(self.unsaved_modal_title_key()).to_owned(),
            blocks,
            header: Vec::new(),
            keys: DialogKeys {
                characters: true,
                ..DialogKeys::default()
            },
            close_on_outside: false,
            opaque_backdrop: false,
            width: dialog_width(self.logical_window_width(), 0.62, 360.0, 520.0),
        }
    }

    fn help_dialog_view(&self, modal: &crate::app::help_menu::HelpModal) -> DialogView {
        let mut blocks = Vec::new();
        let mut keys = DialogKeys::default();
        let line = |key: &str, style| DialogBlock::line(self.t(key), style);
        match modal.page {
            HelpPage::Welcome => {
                blocks.push(line("help.welcome_title", LineStyle::Text));
                blocks.push(line("help.welcome_body", LineStyle::Dim));
                blocks.push(DialogBlock::Buttons(
                    ["help.new_file", "help.open_file", "help.open_folder"]
                        .iter()
                        .enumerate()
                        .map(|(index, key)| button(self.t(key), ButtonStyle::Primary, index + 1))
                        .collect(),
                ));
                blocks.push(line("help.recent_workspaces", LineStyle::Text));
                if self.recent_workspaces.is_empty() {
                    blocks.push(line("help.no_recent_workspaces", LineStyle::Dim));
                }
                for (index, path) in self.recent_workspaces.iter().take(8).enumerate() {
                    blocks.push(DialogBlock::Buttons(vec![button(
                        &path.display().to_string(),
                        ButtonStyle::Secondary,
                        index + 4,
                    )]));
                }
            }
            HelpPage::Playground => {
                blocks.push(line("help.playground_body", LineStyle::Dim));
                blocks.push(DialogBlock::Buttons(vec![
                    button(self.t("help.playground_rust"), ButtonStyle::Primary, 1),
                    button(
                        self.t("help.playground_javascript"),
                        ButtonStyle::Primary,
                        2,
                    ),
                ]));
                blocks.push(line("help.playground_note", LineStyle::Dim));
            }
            HelpPage::Walkthrough => {
                let step = modal.walkthrough_step.min(3);
                blocks.push(line(
                    &format!("help.walkthrough.{step}.title"),
                    LineStyle::Text,
                ));
                blocks.push(line(
                    &format!("help.walkthrough.{step}.body"),
                    LineStyle::Dim,
                ));
                blocks.push(DialogBlock::line(
                    format!("{} / 4", step + 1),
                    LineStyle::Dim,
                ));
                let next = if step == 3 {
                    "help.finish"
                } else {
                    "help.next"
                };
                blocks.push(DialogBlock::Buttons(vec![
                    button(self.t("help.back"), ButtonStyle::Secondary, 1),
                    button(self.t(next), ButtonStyle::Primary, 2),
                ]));
                keys.arrows = true;
            }
            HelpPage::ReleaseNotes => {
                blocks.push(DialogBlock::line(
                    format!(
                        "{} {}",
                        self.t("help.release_version"),
                        env!("CARGO_PKG_VERSION")
                    ),
                    LineStyle::Text,
                ));
                for index in 0..4 {
                    blocks.push(line(&format!("help.release.{index}"), LineStyle::Dim));
                }
            }
            HelpPage::KeyboardShortcuts => {
                blocks.push(line("help.shortcuts_search", LineStyle::Text));
                blocks.push(DialogBlock::Input {
                    value: modal.query.clone(),
                });
                let query = modal.query.to_lowercase();
                let entries = self
                    .shortcut_reference()
                    .into_iter()
                    .filter(|(name, shortcut)| {
                        query.is_empty()
                            || name.to_lowercase().contains(&query)
                            || shortcut.to_lowercase().contains(&query)
                    })
                    .enumerate()
                    .skip(modal.scroll)
                    .take(11);
                for (index, (name, shortcut)) in entries {
                    blocks.push(DialogBlock::Line {
                        text: name,
                        detail: shortcut,
                        style: if index == modal.selected {
                            LineStyle::Selected
                        } else {
                            LineStyle::Text
                        },
                    });
                }
                keys.arrows = true;
            }
            HelpPage::DeveloperTools => {
                let (width, height) = self
                    .viewport_geometry()
                    .map(|(width, height, ..)| (width as u32, height as u32))
                    .unwrap_or((1200, 760));
                for (index, text) in self
                    .developer_diagnostics(width, height)
                    .into_iter()
                    .enumerate()
                {
                    blocks.push(DialogBlock::line(
                        text,
                        if index == 0 {
                            LineStyle::Text
                        } else {
                            LineStyle::Dim
                        },
                    ));
                }
            }
            HelpPage::About => {
                blocks.push(DialogBlock::line("Graphite", LineStyle::Text));
                blocks.push(DialogBlock::line(
                    format!("{} {}", self.t("help.version"), env!("CARGO_PKG_VERSION")),
                    LineStyle::Dim,
                ));
                blocks.push(line("help.license_mit", LineStyle::Dim));
            }
        }
        DialogView {
            source: DialogSource::Help,
            title: self.help_page_title(modal.page),
            blocks,
            header: vec![button(
                self.t("help.close_button"),
                ButtonStyle::Secondary,
                0,
            )],
            keys,
            close_on_outside: true,
            opaque_backdrop: true,
            width: 720.0_f32.min((self.logical_window_width() - 32.0).max(320.0)),
        }
    }

    /// Whether a picker, menu or dialog the native chrome shows is open, holding the keyboard.
    pub(crate) fn native_overlay_open(&self) -> bool {
        self.quick_input_open()
            || self.context_menu_snapshot().is_some()
            || self.workbench_dialog_view().is_some()
    }

    /// Runs the button `action` of the open dialog of `source`.
    pub(crate) fn dialog_activate(&mut self, source: DialogSource, action: usize) {
        match source {
            DialogSource::ExplorerDelete => match action {
                0 => self.confirm_explorer_delete(),
                _ => self.explorer_delete_confirm = None,
            },
            DialogSource::ScmConfirm => match action {
                0 => self.accept_scm_confirm(),
                _ => self.scm.confirm = None,
            },
            DialogSource::ScmPublish => match action {
                0 => self.start_publish_repo(false),
                1 => self.start_publish_repo(true),
                _ => self.scm.publish_modal = None,
            },
            DialogSource::GitHubCode => match action {
                0 => self.copy_github_code(),
                _ => self.close_github_dialog(),
            },
            DialogSource::Unsaved => self.run_ui_command(match action {
                0 => "graphite.window.saveAndClose",
                1 => "graphite.window.discardAndClose",
                _ => "graphite.window.cancelClose",
            }),
            DialogSource::Help => self.activate_help_modal_accessibility_action(action),
            DialogSource::BreakpointPrompt
            | DialogSource::RenamePrompt
            | DialogSource::BranchNamePrompt
            | DialogSource::ExplorerPrompt => {}
        }
    }

    /// Puts `text` in the text field of the open dialog of `source`.
    pub(crate) fn dialog_set_input(&mut self, source: DialogSource, text: &str) {
        match source {
            DialogSource::BreakpointPrompt => {
                if let Some(prompt) = self.run_breakpoint_prompt.as_mut() {
                    prompt.value = text.to_owned();
                }
            }
            DialogSource::RenamePrompt => {
                if let Some(prompt) = self.rename_prompt.as_mut() {
                    prompt.value = text.to_owned();
                }
            }
            DialogSource::BranchNamePrompt => {
                if let Some(prompt) = self.branch_name_prompt.as_mut() {
                    prompt.value = text.to_owned();
                }
            }
            DialogSource::ExplorerPrompt => {
                if let Some(prompt) = self.explorer_prompt.as_mut() {
                    prompt.value = text.to_owned();
                }
            }
            DialogSource::Help => {
                if let Some(modal) = self.help_modal.as_mut() {
                    if modal.query != text {
                        modal.query = text.to_owned();
                        modal.selected = 0;
                        modal.scroll = 0;
                    }
                }
            }
            _ => {}
        }
    }

    /// Closes the open dialog of `source` as its Cancel would, after a press outside it.
    pub(crate) fn dialog_dismiss(&mut self, source: DialogSource) {
        match source {
            DialogSource::ExplorerDelete => self.explorer_delete_confirm = None,
            DialogSource::ScmConfirm => self.scm.confirm = None,
            DialogSource::ScmPublish => self.scm.publish_modal = None,
            DialogSource::Help => self.close_help_modal(),
            _ => {}
        }
    }
}
