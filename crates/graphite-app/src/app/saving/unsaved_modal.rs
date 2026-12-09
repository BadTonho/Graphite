//! Centered modal that lists unsaved documents while a destructive decision is pending
//! (switching workspace, closing the window or reverting a file).
use super::*;

impl App {
    /// Whether the unsaved-changes modal must be shown.
    pub(crate) fn unsaved_modal_visible(&self) -> bool {
        self.close_window_confirm
    }

    /// Documents inside the repository that differ from what is on disk.
    fn commit_unsaved_documents(&self) -> Vec<DocumentId> {
        let root = self.scm_workspace_root();
        let root = root.canonicalize().unwrap_or(root);
        self.documents
            .iter()
            .filter(|d| d.is_dirty() || self.saving.document_pending(d.id))
            .filter(|d| {
                d.buffer.path().is_some_and(|path| {
                    path.canonicalize()
                        .unwrap_or_else(|_| path.to_path_buf())
                        .starts_with(&root)
                })
            })
            .map(|d| d.id)
            .collect()
    }

    /// Asks what to do about unsaved documents before a commit. Returns true when the commit
    /// is held back until the user answers.
    pub(crate) fn defer_commit_for_unsaved(
        &mut self,
        options: crate::scm_commit::CommitOptions,
    ) -> bool {
        if std::mem::take(&mut self.scm.commit_save_checked) {
            return false;
        }
        if self.commit_unsaved_documents().is_empty() {
            return false;
        }
        if self.close_window_confirm || self.pending_commit_save.is_some() {
            self.status = self.t("workspace.decision_pending").into();
            return true;
        }
        self.pending_commit_save = Some(options);
        self.close_window_confirm = true;
        self.status = self.t("unsaved_modal.commit_prompt").into();
        true
    }

    /// Answers the modal: save and commit, commit what is on disk, or cancel.
    pub(crate) fn resolve_commit_save(&mut self, save: bool, cancel: bool) {
        let Some(options) = self.pending_commit_save.take() else {
            return;
        };
        self.close_window_confirm = false;
        if cancel {
            self.status = self.t("unsaved_modal.commit_cancelled").into();
        } else if save {
            let documents = self.commit_unsaved_documents();
            self.save_batch(documents, AfterSave::Commit(options));
        } else {
            self.scm.commit_save_checked = true;
            self.perform_scm_action(crate::app::scm_ui::ScmAction::Commit(options));
        }
    }

    /// Display names of the documents with unsaved changes (or a save in flight).
    pub(crate) fn unsaved_document_names(&self) -> Vec<String> {
        let commit_ids = self
            .pending_commit_save
            .is_some()
            .then(|| self.commit_unsaved_documents());
        self.documents
            .iter()
            .filter(|d| match &commit_ids {
                Some(ids) => ids.contains(&d.id),
                None => d.is_dirty() || self.saving.document_pending(d.id),
            })
            .map(|d| match d.buffer.path() {
                Some(path) => path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string()),
                None => self.t("unsaved_modal.untitled").to_owned(),
            })
            .collect()
    }

    pub(crate) fn unsaved_modal_title_key(&self) -> &'static str {
        if self.pending_commit_save.is_some() {
            "unsaved_modal.title_commit"
        } else if self.pending_revert_confirmation.is_some() {
            "unsaved_modal.title_revert"
        } else if self.workspace_decision_pending() {
            "unsaved_modal.title_workspace"
        } else {
            "unsaved_modal.title_close"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    #[test]
    fn modal_is_hidden_without_a_pending_decision() {
        let dir = TempDir::new();
        let app = App::new_with_options(dir.path().to_path_buf(), None, true);
        assert!(!app.unsaved_modal_visible());
    }

    #[test]
    fn workspace_switch_with_dirty_document_shows_modal_with_its_name() {
        let dir = TempDir::new();
        let other = TempDir::new();
        let file = dir.path().join("notes.txt");
        std::fs::write(&file, "a").unwrap();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.open_file(file);
        app.editor_mut().insert("edit");
        assert!(app.documents.iter().any(|d| d.is_dirty()));

        app.replace_workspace_roots(vec![other.path().to_path_buf()], None);

        assert!(app.unsaved_modal_visible());
        assert!(app.workspace_decision_pending());
        assert!(app
            .unsaved_document_names()
            .iter()
            .any(|n| n == "notes.txt"));
        assert_eq!(
            app.unsaved_modal_title_key(),
            "unsaved_modal.title_workspace"
        );
    }

    #[test]
    fn window_close_buttons_save_discard_or_keep_edits() {
        use super::super::tests::fixture;

        use crate::app::menus::workbench_dialog_view::DialogSource;
        for (button, exits, saved) in [
            ("save", true, "edited\n"),
            ("discard", true, "before\n"),
            ("cancel", false, "before\n"),
        ] {
            let (_dir, mut app, path) = fixture();
            app.set_save_test_text("edited\n");
            app.run_ui_command("workbench.action.quit");
            assert!(app.unsaved_modal_visible(), "{button}");
            assert_eq!(app.unsaved_document_names(), ["save.txt"]);

            let action = match button {
                "save" => 0,
                "discard" => 1,
                _ => 2,
            };
            app.dialog_activate(DialogSource::Unsaved, action);
            app.wait_for_saves();

            assert!(!app.unsaved_modal_visible(), "{button}");
            assert_eq!(app.exit_requested, exits, "{button}");
            assert_eq!(std::fs::read_to_string(path).unwrap(), saved, "{button}");
            if !exits {
                assert!(app.editor().is_dirty());
                assert_eq!(app.editor().text(), "edited\n");
            }
        }
    }

    fn dirty_file_app(dir: &TempDir) -> App {
        let file = dir.path().join("teste3.cpp");
        std::fs::write(&file, "").unwrap();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.scm.commit_message = "msg".into();
        app.open_file(file);
        app.editor_mut().insert("int main() {}");
        app
    }

    #[test]
    fn commit_with_unsaved_file_asks_first_and_lists_it() {
        let dir = TempDir::new();
        let mut app = dirty_file_app(&dir);
        app.perform_scm_action(crate::app::scm_ui::ScmAction::Commit(
            crate::scm_commit::CommitOptions::PLAIN,
        ));
        assert!(app.pending_commit_save.is_some());
        assert!(app.unsaved_modal_visible());
        assert_eq!(app.unsaved_modal_title_key(), "unsaved_modal.title_commit");
        assert_eq!(app.unsaved_document_names(), vec!["teste3.cpp".to_string()]);
    }

    #[test]
    fn commit_without_unsaved_files_does_not_ask() {
        let dir = TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        assert!(!app.defer_commit_for_unsaved(crate::scm_commit::CommitOptions::PLAIN));
        assert!(app.pending_commit_save.is_none());
    }

    #[test]
    fn cancelling_the_commit_prompt_keeps_the_file_unsaved_and_the_message() {
        let dir = TempDir::new();
        let mut app = dirty_file_app(&dir);
        app.perform_scm_action(crate::app::scm_ui::ScmAction::Commit(
            crate::scm_commit::CommitOptions::PLAIN,
        ));
        app.run_ui_command("graphite.window.cancelClose");
        assert!(app.pending_commit_save.is_none());
        assert!(!app.unsaved_modal_visible());
        assert_eq!(app.scm.commit_message, "msg");
        assert!(app.documents.iter().any(|d| d.is_dirty()));
        assert_eq!(
            std::fs::read_to_string(dir.path().join("teste3.cpp")).unwrap(),
            ""
        );
    }

    #[test]
    fn save_and_commit_writes_the_file_before_the_commit_runs() {
        let dir = TempDir::new();
        let mut app = dirty_file_app(&dir);
        app.perform_scm_action(crate::app::scm_ui::ScmAction::Commit(
            crate::scm_commit::CommitOptions::PLAIN,
        ));
        app.run_ui_command("graphite.window.saveAndClose");
        for _ in 0..200 {
            app.poll_saves(std::time::Instant::now());
            if !app.documents.iter().any(|d| d.is_dirty()) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(
            std::fs::read_to_string(dir.path().join("teste3.cpp")).unwrap(),
            "int main() {}"
        );
        assert!(app.pending_commit_save.is_none());
    }
}
