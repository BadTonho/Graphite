//! SCM view actions that talk to the remote or show history. The git work runs on a worker
//! thread; results come back to the event loop as `UserEvent`s.

use super::*;
use crate::scm_remote;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RemoteOp {
    Init,
    Pull,
    PullRebase,
    /// Pull this remote branch (`origin/main`) into the current branch.
    PullFrom(String),
    /// Push the current branch to this remote and track it there.
    PushTo(String),
    Push,
    Fetch,
    Sync,
    Stash,
    StashWith(crate::scm_stash::StashMode),
    StashApplyLatest,
    StashPopLatest,
    /// Remove the last commit and keep its changes staged.
    UndoLastCommit,
    RenameBranch(String),
    DeleteTag(String),
    /// Delete a branch on its remote (`origin/feature`).
    DeleteRemoteBranch(String),
    StashApply(String),
    StashPop(String),
    StashDrop(String),
    StashDropAll,
    AddRemote(String, String),
    RemoveRemote(String),
    /// Create a branch (name) at a branch, remote branch or tag (start) and switch to it.
    CreateBranchFrom(String, String),
    /// Throw away the working tree changes of these files.
    Discard(Vec<crate::scm_discard::DiscardTarget>),
    /// Amend the last commit, with a new message when one is given.
    Amend(Option<String>),
    CreateBranch(String),
    /// Create a branch at a commit (name, commit id) and switch to it.
    CreateBranchAt(String, String),
    /// Tag a commit (name, commit id).
    CreateTag(String, String),
    CheckoutCommit(String),
    CherryPick(String),
    RevertCommit(String),
    Merge(String),
    Rebase(String),
    /// Delete a local branch; `true` deletes it even if it is not fully merged.
    DeleteBranch(String, bool),
    /// Rebase onto the branch, replaying the commits as this (validated) todo text says.
    RebaseInteractive(String, String),
    /// Abandon the merge or rebase that stopped on conflicts.
    AbortOperation,
    /// Continue a rebase (or finish a merge) after the conflicts were resolved.
    ContinueOperation,
}

impl RemoteOp {
    fn run(&self, root: &std::path::Path) -> Result<String, String> {
        use crate::scm_branches as branches;
        match self {
            RemoteOp::Init => scm_remote::init_repository(root),
            RemoteOp::Pull => scm_remote::pull(root),
            RemoteOp::PullRebase => scm_remote::pull_rebase(root),
            RemoteOp::PullFrom(remote_branch) => scm_remote::pull_from(root, remote_branch),
            RemoteOp::PushTo(remote) => scm_remote::push_to(root, remote),
            RemoteOp::StashWith(mode) => crate::scm_stash::push(root, *mode),
            RemoteOp::StashApplyLatest => crate::scm_stash::apply_latest(root),
            RemoteOp::StashPopLatest => crate::scm_stash::pop_latest(root),
            RemoteOp::UndoLastCommit => branches::undo_last_commit(root),
            RemoteOp::DeleteTag(name) => crate::scm_refs::delete_tag(root, name),
            RemoteOp::DeleteRemoteBranch(name) => crate::scm_refs::delete_remote_branch(root, name),
            RemoteOp::StashApply(entry) => crate::scm_refs::stash_apply(root, entry),
            RemoteOp::StashPop(entry) => crate::scm_refs::stash_pop(root, entry),
            RemoteOp::StashDrop(entry) => crate::scm_refs::stash_drop(root, entry),
            RemoteOp::StashDropAll => crate::scm_refs::stash_drop_all(root),
            RemoteOp::AddRemote(name, url) => crate::scm_refs::add_remote(root, name, url),
            RemoteOp::RemoveRemote(name) => crate::scm_refs::remove_remote(root, name),
            RemoteOp::CreateBranchFrom(name, start) => {
                branches::create_branch_from(root, name, start)
            }
            RemoteOp::Discard(targets) => crate::scm_discard::discard(root, targets),
            RemoteOp::RenameBranch(name) => branches::rename_branch(root, name),
            RemoteOp::Push => scm_remote::push(root),
            RemoteOp::Fetch => scm_remote::fetch(root),
            RemoteOp::Sync => scm_remote::sync(root),
            RemoteOp::Stash => scm_remote::stash(root),
            RemoteOp::Amend(message) => branches::amend(root, message.as_deref()),
            RemoteOp::CreateBranch(name) => branches::create_branch(root, name),
            RemoteOp::CreateBranchAt(name, hash) => branches::create_branch_at(root, name, hash),
            RemoteOp::CreateTag(name, hash) => branches::create_tag(root, name, hash),
            RemoteOp::CheckoutCommit(hash) => branches::checkout_commit(root, hash),
            RemoteOp::CherryPick(hash) => branches::cherry_pick(root, hash),
            RemoteOp::RevertCommit(hash) => branches::revert_commit(root, hash),
            RemoteOp::Merge(branch) => branches::merge(root, branch),
            RemoteOp::Rebase(onto) => branches::rebase(root, onto),
            RemoteOp::RebaseInteractive(onto, todo) => {
                branches::rebase_interactive(root, onto, todo)
            }
            RemoteOp::DeleteBranch(name, force) => branches::delete_branch(root, name, *force),
            RemoteOp::AbortOperation => branches::abort(root),
            RemoteOp::ContinueOperation => branches::continue_operation(root),
        }
    }

    /// Operations that rewrite files under the open documents, which would clash with unsaved
    /// edits.
    pub(crate) fn needs_saved_documents(&self) -> bool {
        matches!(
            self,
            RemoteOp::Merge(_)
                | RemoteOp::Rebase(_)
                | RemoteOp::ContinueOperation
                | RemoteOp::PullRebase
                | RemoteOp::PullFrom(_)
                | RemoteOp::Discard(_)
                | RemoteOp::StashApply(_)
                | RemoteOp::StashPop(_)
                | RemoteOp::StashApplyLatest
                | RemoteOp::StashPopLatest
                | RemoteOp::CheckoutCommit(_)
                | RemoteOp::CherryPick(_)
                | RemoteOp::RevertCommit(_)
        )
    }
}

impl App {
    /// Runs a pull, push, fetch, sync or stash on a worker thread and refreshes the SCM view
    /// with the result.
    pub(crate) fn run_scm_remote(&mut self, op: RemoteOp) {
        if op.needs_saved_documents() && self.documents.iter().any(|tab| tab.is_dirty()) {
            self.status = self.t("scm.error.unsaved_for_git_operation").into();
            return;
        }
        let Some(proxy) = self.event_proxy.clone() else {
            self.status = self.t("scm.error.actions_need_loop").into();
            return;
        };
        let root = self.scm_workspace_root();
        self.status = self.t("scm.status.running").into();
        self.begin_scm_busy(if matches!(op, RemoteOp::Sync) {
            super::scm_progress::ScmBusyKind::Sync
        } else {
            super::scm_progress::ScmBusyKind::Other
        });
        std::thread::spawn(move || {
            let message = match op.run(&root) {
                Ok(output) if output.is_empty() => "Done".to_owned(),
                Ok(output) => output.lines().last().unwrap_or_default().to_owned(),
                Err(error) => error,
            };
            let snapshot = crate::scm::snapshot(&root);
            let _ = proxy.send_event(UserEvent::ScmOperationCompleted {
                message,
                snapshot: Some(snapshot),
            });
        });
    }

    /// Loads the recent history in the background; the result opens as a read-only view.
    pub(crate) fn open_scm_history(&mut self) {
        let Some(proxy) = self.event_proxy.clone() else {
            self.status = self.t("scm.error.actions_need_loop").into();
            return;
        };
        let root = self.scm_workspace_root();
        std::thread::spawn(move || {
            let _ = proxy.send_event(UserEvent::ScmHistory(scm_remote::history(&root)));
        });
    }

    /// Shows the history text in a read-only view, refreshing it if it is already open.
    pub(crate) fn show_scm_history(&mut self, result: Result<String, String>) {
        let text = match result {
            Ok(text) if !text.is_empty() => text,
            Ok(_) => self.t("scm.history.none").to_owned(),
            Err(error) => {
                self.status = self.tf("scm.remote.failed", &[("error", &error)]);
                return;
            }
        };
        let path = self.profile_root.join("git-history.txt");
        match self.documents.id_for_path(&path) {
            Some(id) => {
                let _ = self.documents[id].buffer.reload_text(&text);
                self.activate_editor_document(id);
            }
            None => self.open_read_only_view(path, &text),
        }
    }

    /// Asks where to put the clone, then clones on a worker thread.
    pub(crate) fn choose_clone_folder_and_start(&mut self, url: String) {
        let Some(parent) = crate::app::file_dialog::FileDialog::new()
            .set_title(self.t("scm.clone.choose_folder"))
            .set_directory(self.tree.root())
            .pick_folder()
        else {
            return;
        };
        self.start_clone(url, parent);
    }

    pub(crate) fn start_clone(&mut self, url: String, parent: PathBuf) {
        let Some(proxy) = self.event_proxy.clone() else {
            self.status = self.t("scm.error.actions_need_loop").into();
            return;
        };
        self.status = self.t("scm.clone.running").into();
        std::thread::spawn(move || {
            let _ = proxy.send_event(UserEvent::CloneCompleted(scm_remote::clone(&parent, &url)));
        });
    }

    /// The clone is ready: open it as the workspace, or say why it failed.
    pub(crate) fn finish_clone(&mut self, result: Result<PathBuf, String>) {
        match result {
            Ok(folder) => {
                let done = self.tf("scm.clone.done", &[("folder", &folder.display())]);
                self.remember_recent_workspace(folder.clone());
                self.replace_workspace_roots(vec![folder], None);
                // Opening the workspace writes its own status; the result of the clone comes last.
                self.status = done;
            }
            Err(error) => self.status = self.tf("scm.remote.failed", &[("error", &error)]),
        }
    }

    /// **Git: Show Git Output**: the commands that changed something, in a read-only view that is
    /// refreshed when it is already open.
    pub(crate) fn open_scm_output(&mut self) {
        let log = crate::scm_log::text();
        let text = if log.is_empty() {
            self.t("scm.output.none").to_owned()
        } else {
            log
        };
        let path = self.profile_root.join("git-output.txt");
        match self.documents.id_for_path(&path) {
            Some(id) => {
                let _ = self.documents[id].buffer.reload_text(&text);
                self.activate_editor_document(id);
            }
            None => self.open_read_only_view(path, &text),
        }
    }

    /// Opens the GitHub page that creates a pull request for the current branch.
    pub(crate) fn open_pull_request(&mut self) {
        let root = self.scm_workspace_root();
        match scm_remote::pull_request_url(&root) {
            Ok(url) => {
                crate::app::plugins::drawing::open_external_https(&url);
                self.status = self.t("scm.pr.opened").into();
            }
            Err(error) => self.status = self.tf("scm.remote.failed", &[("error", &error)]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_history_load_is_reported_in_the_status_bar() {
        let dir = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.show_scm_history(Err("not a repository".into()));
        assert!(app.status.contains("not a repository"));
        assert!(app
            .documents
            .id_for_path(&app.profile_root.join("git-history.txt"))
            .is_none());
    }

    #[test]
    fn a_failed_clone_is_reported_and_a_good_one_opens_the_folder() {
        let dir = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.finish_clone(Err("could not resolve host".into()));
        assert!(app.status.contains("could not resolve host"));

        let cloned = dir.path().join("cloned");
        std::fs::create_dir_all(&cloned).unwrap();
        app.finish_clone(Ok(cloned.clone()));
        assert_eq!(
            std::fs::canonicalize(app.tree.root()).unwrap(),
            std::fs::canonicalize(&cloned).unwrap()
        );
        assert!(app.status.contains("cloned"));

        // Without an event loop starting a clone stops with this message.
        app.status.clear();
        app.start_clone(
            "https://example.invalid/r.git".into(),
            dir.path().to_path_buf(),
        );
        assert_eq!(app.status, app.t("scm.error.actions_need_loop"));
    }

    #[test]
    fn the_git_output_opens_as_a_read_only_view_and_refreshes_in_place() {
        let dir = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.profile_root = dir.path().join("profile");
        crate::scm_log::record(&["add", "output-view-test"], Ok("done"));
        app.open_scm_output();
        let id = app
            .documents
            .id_for_path(&app.profile_root.join("git-output.txt"))
            .unwrap();
        assert!(app.documents[id].buffer.is_read_only());
        assert!(app.editor().text().contains("> git add output-view-test"));
        let tabs = app.documents.len();
        crate::scm_log::record(&["add", "output-view-test-2"], Ok(""));
        app.open_scm_output();
        assert!(app.editor().text().contains("output-view-test-2"));
        assert_eq!(app.documents.len(), tabs, "the same tab is reused");
    }

    #[test]
    fn history_text_opens_as_a_read_only_view() {
        let dir = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.profile_root = dir.path().join("profile");
        app.show_scm_history(Ok("* abc first".into()));
        let id = app
            .documents
            .id_for_path(&app.profile_root.join("git-history.txt"))
            .unwrap();
        assert!(app.documents[id].buffer.is_read_only());
        assert!(app.editor().text().contains("abc first"));
        // A second load refreshes the same view instead of opening another tab.
        app.show_scm_history(Ok("* def second".into()));
        assert!(app.editor().text().contains("def second"));
        assert_eq!(app.documents.len(), 2);
    }
}

#[cfg(test)]
mod button_layout_tests {
    use super::super::scm_ui::{changes_header_buttons, scm_panel_layout};

    #[test]
    fn repository_buttons_fit_beside_the_name_and_changes_buttons_sit_left_of_stage_all() {
        let width = 300.0;
        let layout = scm_panel_layout(
            &crate::scm::Snapshot::default(),
            width,
            600.0,
            20.0,
            9.0,
            0,
            false,
            false,
            false,
            &[],
        );
        let more = layout.repo_more;
        assert!(more.x + more.width <= width);
        assert!(layout.repository_label.x + layout.repository_label.width <= layout.repo_sync.x);
        assert!(layout.repo_sync.x + layout.repo_sync.width <= layout.repo_pull_request.x);
        assert!(layout.repo_pull_request.x + layout.repo_pull_request.width <= more.x);

        let section = layout.list_rows.iter().find(|row| {
            matches!(
                row.kind,
                crate::app::scm_ui::ScmListRowKind::Section { staged: false, .. }
            )
        });
        if let Some(row) = section {
            let (history, stash) = changes_header_buttons(row.action, 9.0);
            assert!(history.x + history.width <= stash.x);
            assert!(stash.x + stash.width <= row.action.x);
        }
    }
}
