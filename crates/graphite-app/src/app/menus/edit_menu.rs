use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EditMenuCommand {
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Find,
    Replace,
    FindInFiles,
    ReplaceInFiles,
    ToggleLineComment,
    ToggleBlockComment,
    EmmetExpand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EditMenuRow {
    Separator,
    Item {
        command: EditMenuCommand,
        label: &'static str,
        shortcut: &'static str,
        enabled: bool,
    },
}

impl App {
    pub(crate) fn edit_menu_rows(&self) -> Vec<EditMenuRow> {
        use EditMenuCommand as C;
        let row = |command, label, shortcut, enabled| EditMenuRow::Item {
            command,
            label,
            shortcut,
            enabled,
        };
        let editor = self.editor();
        let has_selection = editor.selections().iter().any(|s| s.anchor != s.head);
        let writable = !editor.is_read_only();
        let comments = self.active_comment_tokens();
        vec![
            row(C::Undo, "edit.undo", "Ctrl+Z", editor.can_undo()),
            row(C::Redo, "edit.redo", "Ctrl+Y", editor.can_redo()),
            EditMenuRow::Separator,
            row(C::Cut, "edit.cut", "Ctrl+X", writable && has_selection),
            row(C::Copy, "edit.copy", "Ctrl+C", has_selection),
            row(C::Paste, "edit.paste", "Ctrl+V", writable),
            EditMenuRow::Separator,
            row(C::Find, "edit.find", "Ctrl+F", true),
            row(C::Replace, "edit.replace", "Ctrl+H", writable),
            EditMenuRow::Separator,
            row(C::FindInFiles, "edit.find_in_files", "Ctrl+Shift+F", true),
            row(
                C::ReplaceInFiles,
                "edit.replace_in_files",
                "Ctrl+Shift+H",
                true,
            ),
            EditMenuRow::Separator,
            row(
                C::ToggleLineComment,
                "edit.toggle_line_comment",
                "Ctrl+;",
                writable && comments.as_ref().is_some_and(|c| c.line.is_some()),
            ),
            row(
                C::ToggleBlockComment,
                "edit.toggle_block_comment",
                "Shift+Alt+A",
                writable && comments.as_ref().is_some_and(|c| c.block.is_some()),
            ),
            EditMenuRow::Separator,
            row(
                C::EmmetExpand,
                "edit.emmet_expand",
                "Tab",
                writable && self.can_expand_emmet_at_cursor(),
            ),
        ]
    }

    pub(crate) fn execute_edit_menu_command(&mut self, command: EditMenuCommand) {
        use EditMenuCommand as C;
        match command {
            C::Undo => self.run_ui_command("undo"),
            C::Redo => self.run_ui_command("redo"),
            C::Cut => self.run_ui_command("editor.action.clipboardCutAction"),
            C::Copy => self.run_ui_command("editor.action.clipboardCopyAction"),
            C::Paste => self.run_ui_command("editor.action.clipboardPasteAction"),
            C::Find => self.run_ui_command("actions.find"),
            C::Replace => self.run_ui_command("editor.action.startFindReplaceAction"),
            C::FindInFiles => self.open_project_search_mode(false),
            C::ReplaceInFiles => self.open_project_search_mode(true),
            C::ToggleLineComment => self.toggle_line_comment(),
            C::ToggleBlockComment => self.toggle_block_comment(),
            C::EmmetExpand => self.run_ui_command("editor.emmet.action.expandAbbreviation"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_menu_has_reference_groups_and_disables_unavailable_editor_actions() {
        let temp = crate::test_support::TempDir::new();
        let app = App::new_with_options(temp.path().to_path_buf(), None, true);
        let rows = app.edit_menu_rows();
        let commands = rows
            .iter()
            .filter_map(|row| match row {
                EditMenuRow::Item { command, .. } => Some(*command),
                EditMenuRow::Separator => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(
            commands,
            [
                EditMenuCommand::Undo,
                EditMenuCommand::Redo,
                EditMenuCommand::Cut,
                EditMenuCommand::Copy,
                EditMenuCommand::Paste,
                EditMenuCommand::Find,
                EditMenuCommand::Replace,
                EditMenuCommand::FindInFiles,
                EditMenuCommand::ReplaceInFiles,
                EditMenuCommand::ToggleLineComment,
                EditMenuCommand::ToggleBlockComment,
                EditMenuCommand::EmmetExpand,
            ]
        );
        assert!(matches!(rows[0], EditMenuRow::Item { enabled: false, .. }));
        assert!(matches!(rows[3], EditMenuRow::Item { enabled: false, .. }));
        assert!(matches!(rows[4], EditMenuRow::Item { enabled: false, .. }));
        assert!(matches!(rows[5], EditMenuRow::Item { enabled: true, .. }));
        assert!(
            rows.iter()
                .filter(|row| matches!(row, EditMenuRow::Separator))
                .count()
                >= 4
        );
    }
}
