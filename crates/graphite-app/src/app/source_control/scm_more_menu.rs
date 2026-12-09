//! The "…" menu of the source control view: Git commands grouped in nested submenus.
//!
//! The menu is a tree of [`MoreNode`]s. [`MoreMenu`] holds which submenus are open and which row
//! is highlighted at each level, and lays the open panels out side by side; it knows nothing
//! about git. [`App`] runs the chosen [`MoreCommand`].

use super::scm_branch_ui::{BranchPickerAction, NameTarget};
use super::scm_remote_ui::RemoteOp;
use super::scm_ui::ScmAction;
use super::*;
use crate::scm_commit::{CommitOptions, CommitScope, PostCommit};
use crate::scm_stash::StashMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MoreCommand {
    /// Commit with these options.
    Commit(CommitOptions),
    Pull,
    PullRebase,
    PullFrom,
    PushTo,
    Push,
    Fetch,
    Sync,
    CheckoutTo,
    UndoLastCommit,
    AbortOperation,
    StageAll,
    UnstageAll,
    DiscardAll,
    /// Show the changes lists as a folder tree (`true`) or as a flat list.
    ViewAsTree(bool),
    ShowOutput,
    Clone,
    Merge,
    Rebase,
    CreateBranch,
    RenameBranch,
    DeleteBranch,
    DeleteBranchForce,
    CreateBranchFrom,
    DeleteRemoteBranch,
    StashApplyPick,
    StashPopPick,
    StashDropPick,
    StashDropAll,
    DeleteTag,
    AddRemote,
    RemoveRemote,
    Stash,
    StashUntracked,
    StashStaged,
    StashApplyLatest,
    StashPopLatest,
    CreateTag,
    FileOpen,
    FileStage,
    FileUnstage,
    FileDiscard,
    FileAddToGitignore,
    FileCopyPath,
    FileCopyRelativePath,
}

/// Which menu is open: the "…" menu, or the menu of a file of the changes list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum MoreMenuKind {
    #[default]
    Actions,
    /// The file at this index of the snapshot, in the staged or the unstaged list.
    File { index: usize, staged: bool },
    /// The arrow of the commit button.
    CommitOptions,
}

#[derive(Clone, Debug)]
pub(crate) enum MoreNode {
    Separator,
    Item {
        label: &'static str,
        /// What the row runs; `None` for a row that opens `children`.
        command: Option<MoreCommand>,
        children: Vec<MoreNode>,
    },
}

impl MoreNode {
    fn leaf(label: &'static str, command: MoreCommand) -> Self {
        Self::Item {
            label,
            command: Some(command),
            children: Vec::new(),
        }
    }

    fn submenu(label: &'static str, children: Vec<MoreNode>) -> Self {
        Self::Item {
            label,
            command: None,
            children,
        }
    }

    fn is_selectable(&self) -> bool {
        matches!(self, Self::Item { .. })
    }
}

/// The tree of the menu of `kind`.
pub(crate) fn menu_tree(kind: MoreMenuKind, as_tree: bool) -> Vec<MoreNode> {
    match kind {
        MoreMenuKind::Actions => more_menu_tree(as_tree),
        MoreMenuKind::File { staged, .. } => file_menu_tree(staged),
        MoreMenuKind::CommitOptions => commit_button_tree(),
    }
}

fn commit_options(scope: CommitScope, amend: bool, signoff: bool) -> MoreCommand {
    MoreCommand::Commit(CommitOptions {
        scope,
        amend,
        signoff,
        post: PostCommit::Nothing,
    })
}

/// The menu of the arrow of the commit button.
fn commit_button_tree() -> Vec<MoreNode> {
    use MoreNode as N;
    let then = |post| {
        MoreCommand::Commit(CommitOptions {
            post,
            ..CommitOptions::PLAIN
        })
    };
    vec![
        N::Item {
            label: "scm.more.commit",
            command: Some(MoreCommand::Commit(CommitOptions::PLAIN)),
            children: Vec::new(),
        },
        N::Item {
            label: "scm.more.commit_push",
            command: Some(then(PostCommit::Push)),
            children: Vec::new(),
        },
        N::Item {
            label: "scm.more.commit_sync",
            command: Some(then(PostCommit::Sync)),
            children: Vec::new(),
        },
    ]
}

fn file_menu_tree(staged: bool) -> Vec<MoreNode> {
    use MoreCommand as C;
    use MoreNode as N;
    let mut rows = vec![N::leaf("scm.file.open", C::FileOpen), N::Separator];
    if staged {
        rows.push(N::leaf("scm.file.unstage", C::FileUnstage));
    } else {
        rows.push(N::leaf("scm.file.stage", C::FileStage));
        rows.push(N::leaf("scm.file.discard", C::FileDiscard));
    }
    rows.extend([
        N::Separator,
        N::leaf("scm.file.add_to_gitignore", C::FileAddToGitignore),
        N::Separator,
        N::leaf("scm.file.copy_path", C::FileCopyPath),
        N::leaf("scm.file.copy_relative_path", C::FileCopyRelativePath),
    ]);
    rows
}

/// The whole "…" menu.
pub(crate) fn more_menu_tree(as_tree: bool) -> Vec<MoreNode> {
    use MoreCommand as C;
    use MoreNode as N;
    vec![
        N::leaf("scm.more.pull", C::Pull),
        N::leaf("scm.more.push", C::Push),
        N::leaf("scm.more.clone", C::Clone),
        N::leaf("scm.more.checkout_to", C::CheckoutTo),
        N::leaf("scm.more.fetch", C::Fetch),
        N::Separator,
        if as_tree {
            N::leaf("scm.more.view_as_list", C::ViewAsTree(false))
        } else {
            N::leaf("scm.more.view_as_tree", C::ViewAsTree(true))
        },
        N::Separator,
        N::submenu(
            "scm.more.commit",
            vec![
                N::leaf("scm.more.commit", C::Commit(CommitOptions::PLAIN)),
                N::leaf(
                    "scm.more.commit_staged",
                    commit_options(CommitScope::Staged, false, false),
                ),
                N::leaf(
                    "scm.more.commit_all",
                    commit_options(CommitScope::All, false, false),
                ),
                N::leaf("scm.more.undo_last_commit", C::UndoLastCommit),
                N::leaf("scm.more.abort_operation", C::AbortOperation),
                N::Separator,
                N::leaf(
                    "scm.more.commit_amend",
                    commit_options(CommitScope::Smart, true, false),
                ),
                N::leaf(
                    "scm.more.commit_staged_amend",
                    commit_options(CommitScope::Staged, true, false),
                ),
                N::leaf(
                    "scm.more.commit_all_amend",
                    commit_options(CommitScope::All, true, false),
                ),
                N::Separator,
                N::leaf(
                    "scm.more.commit_signed",
                    commit_options(CommitScope::Smart, false, true),
                ),
                N::leaf(
                    "scm.more.commit_staged_signed",
                    commit_options(CommitScope::Staged, false, true),
                ),
                N::leaf(
                    "scm.more.commit_all_signed",
                    commit_options(CommitScope::All, false, true),
                ),
            ],
        ),
        N::submenu(
            "scm.more.changes",
            vec![
                N::leaf("scm.more.stage_all", C::StageAll),
                N::leaf("scm.more.unstage_all", C::UnstageAll),
                N::Separator,
                N::leaf("scm.more.discard_all", C::DiscardAll),
            ],
        ),
        N::submenu(
            "scm.more.pull_push",
            vec![
                N::leaf("scm.more.sync", C::Sync),
                N::Separator,
                N::leaf("scm.more.pull", C::Pull),
                N::leaf("scm.more.pull_rebase", C::PullRebase),
                N::leaf("scm.more.pull_from", C::PullFrom),
                N::Separator,
                N::leaf("scm.more.push", C::Push),
                N::leaf("scm.more.push_to", C::PushTo),
                N::Separator,
                N::leaf("scm.more.fetch", C::Fetch),
            ],
        ),
        N::submenu(
            "scm.more.branch",
            vec![
                N::leaf("scm.more.merge", C::Merge),
                N::leaf("scm.more.rebase", C::Rebase),
                N::Separator,
                N::leaf("scm.more.create_branch", C::CreateBranch),
                N::leaf("scm.more.create_branch_from", C::CreateBranchFrom),
                N::leaf("scm.more.rename_branch", C::RenameBranch),
                N::leaf("scm.more.delete_branch", C::DeleteBranch),
                N::leaf("scm.more.delete_branch_force", C::DeleteBranchForce),
                N::leaf("scm.more.delete_remote_branch", C::DeleteRemoteBranch),
            ],
        ),
        N::submenu(
            "scm.more.stash",
            vec![
                N::leaf("scm.more.stash", C::Stash),
                N::leaf("scm.more.stash_untracked", C::StashUntracked),
                N::leaf("scm.more.stash_staged", C::StashStaged),
                N::Separator,
                N::leaf("scm.more.stash_apply_latest", C::StashApplyLatest),
                N::leaf("scm.more.stash_pop_latest", C::StashPopLatest),
                N::Separator,
                N::leaf("scm.more.stash_apply", C::StashApplyPick),
                N::leaf("scm.more.stash_pop", C::StashPopPick),
                N::Separator,
                N::leaf("scm.more.stash_drop", C::StashDropPick),
                N::leaf("scm.more.stash_drop_all", C::StashDropAll),
            ],
        ),
        N::submenu(
            "scm.more.tags",
            vec![
                N::leaf("scm.more.create_tag", C::CreateTag),
                N::leaf("scm.more.delete_tag", C::DeleteTag),
            ],
        ),
        N::submenu(
            "scm.more.remote",
            vec![
                N::leaf("scm.more.add_remote", C::AddRemote),
                N::leaf("scm.more.remove_remote", C::RemoveRemote),
            ],
        ),
        N::Separator,
        N::leaf("scm.more.show_output", C::ShowOutput),
    ]
}

/// The rows shown by the panel opened through the first `levels` entries of `open`.
fn rows_at<'a>(tree: &'a [MoreNode], open: &[usize]) -> &'a [MoreNode] {
    let mut rows = tree;
    for &index in open {
        match rows.get(index) {
            Some(MoreNode::Item { children, .. }) => rows = children,
            _ => break,
        }
    }
    rows
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MoreMenu {
    anchor: (f32, f32),
    window: (f32, f32),
    bottom_inset: f32,
    /// The row that is open as a submenu at each level except the last.
    pub open: Vec<usize>,
    /// The highlighted row at each open level.
    pub selected: Vec<usize>,
    /// Label width per locale key, so layout does not need the translator.
    widths: Vec<(&'static str, f32)>,
    pub kind: MoreMenuKind,
}

impl MoreMenu {
    pub(crate) fn new(
        tree: &[MoreNode],
        anchor: (f32, f32),
        window: (f32, f32),
        bottom_inset: f32,
        label_width: impl Fn(&'static str) -> f32,
    ) -> Self {
        let mut widths = Vec::new();
        collect_widths(tree, &label_width, &mut widths);
        let first = tree.iter().position(MoreNode::is_selectable).unwrap_or(0);
        Self {
            anchor,
            window,
            bottom_inset,
            open: Vec::new(),
            selected: vec![first],
            widths,
            kind: MoreMenuKind::Actions,
        }
    }
}

fn collect_widths(
    rows: &[MoreNode],
    label_width: &impl Fn(&'static str) -> f32,
    out: &mut Vec<(&'static str, f32)>,
) {
    for row in rows {
        if let MoreNode::Item {
            label, children, ..
        } = row
        {
            if !out.iter().any(|(key, _)| key == label) {
                out.push((label, label_width(label)));
            }
            collect_widths(children, label_width, out);
        }
    }
}

impl App {
    /// Right click on a file of the changes list.
    pub(crate) fn scm_file_right_click(&mut self, x: f32, y: f32) -> bool {
        use super::scm_ui::ScmListRowKind;
        let (window_width, window_height, lh, cw) = self
            .viewport_geometry()
            .unwrap_or((1200.0, 760.0, 18.0, 8.0));
        if self.zen_mode
            || !self.view_preferences.primary_sidebar_visible
            || !self.scm.visible
            || self.active_plugin_activity.is_some()
            || self.shows_scm_welcome_view()
            || !self.primary_sidebar_contains(x, y, window_width, window_height, lh)
        {
            return false;
        }
        let local_x = self.sidebar_local_x(x, window_width);
        let local_y = self.sidebar_local_y(y);
        let layout = self.scm_sidebar_layout_for(window_height, lh, cw);
        let hit = layout.list_rows.iter().find_map(|row| match row.kind {
            ScmListRowKind::File { index, staged } if row.bounds.contains(local_x, local_y) => {
                Some((index, staged))
            }
            _ => None,
        });
        let Some((index, staged)) = hit else {
            return false;
        };
        self.scm.selected = index;
        self.terminal_toolbar_menu = None;
        self.explorer_context_menu = None;
        self.scm.graph_menu = None;
        let kind = MoreMenuKind::File { index, staged };
        self.open_more_menu(kind, (x, y), (window_width, window_height), lh, cw);
        true
    }

    fn open_more_menu(
        &mut self,
        kind: MoreMenuKind,
        anchor: (f32, f32),
        window: (f32, f32),
        lh: f32,
        cw: f32,
    ) {
        let bottom_inset = if self.view_preferences.status_bar_visible {
            lh
        } else {
            0.0
        };
        let tree = menu_tree(kind, self.scm.view_as_tree);
        let char_width = cw.max(6.0);
        let mut menu = MoreMenu::new(&tree, anchor, window, bottom_inset, |label| {
            self.t(label).chars().count() as f32 * char_width
        });
        menu.kind = kind;
        self.scm.more_menu = Some(menu);
    }

    /// The arrow of the commit button: opens its menu under the button, `anchor` being the
    /// bottom left corner of the button.
    pub(crate) fn open_scm_commit_menu(&mut self, anchor: (f32, f32)) {
        let (window_width, window_height, lh, cw) = self
            .viewport_geometry()
            .unwrap_or((1200.0, 760.0, 18.0, 8.0));
        self.open_more_menu(
            MoreMenuKind::CommitOptions,
            anchor,
            (window_width, window_height),
            lh,
            cw,
        );
    }

    /// The "…" button: opens the menu below the pointer.
    pub(crate) fn open_scm_more_menu(&mut self) {
        let (window_width, window_height, lh, cw) = self
            .viewport_geometry()
            .unwrap_or((1200.0, 760.0, 18.0, 8.0));
        let bottom_inset = if self.view_preferences.status_bar_visible {
            lh
        } else {
            0.0
        };
        let _ = bottom_inset;
        let anchor = (self.mouse.x as f32, self.mouse.y as f32 + lh * 0.6);
        self.open_more_menu(
            MoreMenuKind::Actions,
            anchor,
            (window_width, window_height),
            lh,
            cw,
        );
    }

    /// The tree of the open menu.
    fn open_more_tree(&self) -> Vec<MoreNode> {
        menu_tree(
            self.scm
                .more_menu
                .as_ref()
                .map(|menu| menu.kind)
                .unwrap_or_default(),
            self.scm.view_as_tree,
        )
    }

    #[cfg(test)]
    /// The old "…" behavior: the Git commands in the command palette.
    pub(crate) fn open_scm_git_commands(&mut self) {
        self.open_command_palette();
        if let Some(palette) = self.command_palette.as_mut() {
            palette.query = "Git: ".into();
        }
    }

    /// Closes the menu and runs the leaf row at `path`, its index at each level.
    pub(crate) fn scm_more_menu_activate(&mut self, path: &[usize]) {
        let tree = self.open_more_tree();
        let Some(menu) = self.scm.more_menu.take() else {
            return;
        };
        let Some((&index, parents)) = path.split_last() else {
            return;
        };
        if let Some(MoreNode::Item {
            command: Some(command),
            ..
        }) = rows_at(&tree, parents).get(index)
        {
            self.run_more_command_for(*command, menu.kind);
        }
    }

    /// The point `menu` was asked for and its rows, for the native menu.
    pub(crate) fn scm_more_menu_entries(
        &self,
        menu: &MoreMenu,
    ) -> (
        (f32, f32),
        Vec<crate::app::menus::context_menu_view::ContextEntry>,
    ) {
        use crate::app::menus::context_menu_view::ContextEntry;
        fn entries(app: &App, rows: &[MoreNode]) -> Vec<ContextEntry> {
            rows.iter()
                .map(|row| match row {
                    MoreNode::Separator => ContextEntry::Separator,
                    MoreNode::Item {
                        label, children, ..
                    } => ContextEntry::Item {
                        label: app.t(label).to_owned(),
                        shortcut: String::new(),
                        enabled: true,
                        checked: false,
                        children: entries(app, children),
                    },
                })
                .collect()
        }
        let tree = menu_tree(menu.kind, self.scm.view_as_tree);
        (menu.anchor, entries(self, &tree))
    }

    #[cfg(test)]
    pub(crate) fn run_more_command(&mut self, command: MoreCommand) {
        self.run_more_command_for(command, MoreMenuKind::Actions);
    }

    /// The file a file menu command is about.
    fn menu_file(&self, kind: MoreMenuKind) -> Option<crate::scm::FileStatus> {
        match kind {
            MoreMenuKind::File { index, .. } => self.scm.snapshot.files.get(index).cloned(),
            MoreMenuKind::Actions | MoreMenuKind::CommitOptions => None,
        }
    }

    fn run_file_command(&mut self, command: MoreCommand, kind: MoreMenuKind) {
        use crate::app::clipboard::{ClipboardAccess, SystemClipboard};
        use MoreCommand as C;
        let (Some(file), MoreMenuKind::File { index, .. }) = (self.menu_file(kind), kind) else {
            return;
        };
        self.scm.selected = index;
        match command {
            C::FileOpen => {
                let path = self.tree.root().join(&file.path);
                self.open_file(path);
            }
            C::FileStage => self.perform_scm_action(ScmAction::Stage),
            C::FileUnstage => self.perform_scm_action(ScmAction::Unstage),
            C::FileDiscard => {
                if let Some(target) = self.discard_target_at(index) {
                    self.confirm_discard(vec![target]);
                }
            }
            C::FileAddToGitignore => {
                let root = self.scm_workspace_root();
                self.status = match crate::scm_ignore::add_to_gitignore(&root, &file.path) {
                    Ok(true) => self.t("scm.file.ignored").into(),
                    Ok(false) => self.t("scm.file.already_ignored").into(),
                    Err(error) => error,
                };
                self.refresh_scm_async();
            }
            C::FileCopyPath | C::FileCopyRelativePath => {
                let text = if command == C::FileCopyPath {
                    self.tree
                        .root()
                        .join(&file.path)
                        .to_string_lossy()
                        .into_owned()
                } else {
                    file.path.to_string_lossy().replace('\\', "/")
                };
                self.status = if SystemClipboard.set_text(&text).is_ok() {
                    self.t("misc.path_copied").into()
                } else {
                    self.t("misc.clipboard_failed").into()
                };
            }
            _ => {}
        }
    }

    pub(crate) fn run_more_command_for(&mut self, command: MoreCommand, kind: MoreMenuKind) {
        use MoreCommand as C;
        match command {
            C::FileOpen
            | C::FileStage
            | C::FileUnstage
            | C::FileDiscard
            | C::FileAddToGitignore
            | C::FileCopyPath
            | C::FileCopyRelativePath => return self.run_file_command(command, kind),
            _ => {}
        }
        match command {
            C::Commit(options) => self.perform_scm_action(ScmAction::Commit(options)),
            C::Pull => self.run_scm_remote(RemoteOp::Pull),
            C::PullRebase => self.run_scm_remote(RemoteOp::PullRebase),
            C::PullFrom => self.open_branch_picker_for(BranchPickerAction::PullFrom),
            C::PushTo => self.open_branch_picker_for(BranchPickerAction::PushTo),
            C::Push => self.run_scm_remote(RemoteOp::Push),
            C::Fetch => self.run_scm_remote(RemoteOp::Fetch),
            C::Sync => self.run_scm_remote(RemoteOp::Sync),
            C::CheckoutTo => self.open_branch_picker(),
            C::UndoLastCommit => self.run_scm_remote(RemoteOp::UndoLastCommit),
            C::AbortOperation => self.abort_git_operation(),
            C::StageAll => self.perform_scm_action(ScmAction::StageAll),
            C::UnstageAll => self.perform_scm_action(ScmAction::UnstageAll),
            C::DiscardAll => self.confirm_discard(self.discard_all_targets()),
            C::ViewAsTree(tree) => self.scm.view_as_tree = tree,
            C::ShowOutput => self.open_scm_output(),
            C::Clone => self.open_name_prompt(NameTarget::CloneUrl),
            C::Merge => self.open_branch_picker_for(BranchPickerAction::Merge),
            C::Rebase => self.open_branch_picker_for(BranchPickerAction::Rebase),
            C::CreateBranch => self.open_create_branch_prompt(),
            C::RenameBranch => self.open_name_prompt(NameTarget::RenameBranch),
            C::DeleteBranch => self.open_branch_picker_for(BranchPickerAction::Delete),
            C::DeleteBranchForce => self.open_branch_picker_for(BranchPickerAction::DeleteForce),
            C::CreateBranchFrom => {
                self.open_branch_picker_for(BranchPickerAction::CreateBranchFrom)
            }
            C::DeleteRemoteBranch => {
                self.open_branch_picker_for(BranchPickerAction::DeleteRemoteBranch)
            }
            C::StashApplyPick => self.open_branch_picker_for(BranchPickerAction::StashApply),
            C::StashPopPick => self.open_branch_picker_for(BranchPickerAction::StashPop),
            C::StashDropPick => self.open_branch_picker_for(BranchPickerAction::StashDrop),
            C::StashDropAll => self.confirm_drop_all_stashes(),
            C::DeleteTag => self.open_branch_picker_for(BranchPickerAction::DeleteTag),
            C::AddRemote => self.open_name_prompt(NameTarget::RemoteUrl),
            C::RemoveRemote => self.open_branch_picker_for(BranchPickerAction::RemoveRemote),
            C::Stash => self.run_scm_remote(RemoteOp::StashWith(StashMode::Tracked)),
            C::StashUntracked => self.run_scm_remote(RemoteOp::StashWith(StashMode::WithUntracked)),
            C::StashStaged => self.run_scm_remote(RemoteOp::StashWith(StashMode::Staged)),
            C::StashApplyLatest => self.run_scm_remote(RemoteOp::StashApplyLatest),
            C::StashPopLatest => self.run_scm_remote(RemoteOp::StashPopLatest),
            C::CreateTag => self.open_name_prompt(NameTarget::TagHead),
            C::FileOpen
            | C::FileStage
            | C::FileUnstage
            | C::FileDiscard
            | C::FileAddToGitignore
            | C::FileCopyPath
            | C::FileCopyRelativePath => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    fn index_of(rows: &[MoreNode], label: &str) -> usize {
        rows.iter()
            .position(|row| matches!(row, MoreNode::Item { label: l, .. } if *l == label))
            .unwrap_or_else(|| panic!("no row {label}"))
    }

    #[test]
    fn every_label_of_the_menu_is_translated_in_both_languages() {
        fn walk(rows: &[MoreNode], keys: &mut Vec<&'static str>) {
            for row in rows {
                if let MoreNode::Item {
                    label, children, ..
                } = row
                {
                    keys.push(label);
                    walk(children, keys);
                }
            }
        }
        let mut keys = Vec::new();
        walk(&more_menu_tree(false), &mut keys);
        walk(&more_menu_tree(true), &mut keys);
        walk(&file_menu_tree(true), &mut keys);
        walk(&file_menu_tree(false), &mut keys);
        walk(&commit_button_tree(), &mut keys);
        let english = graphite_i18n::Translator::english();
        for key in keys {
            assert!(english.has(key), "{key} is missing in English");
        }
        let pt: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../locales/pt-BR/scm.json"
            ))
            .unwrap(),
        )
        .unwrap();
        let mut keys = Vec::new();
        walk(&more_menu_tree(false), &mut keys);
        walk(&more_menu_tree(true), &mut keys);
        walk(&file_menu_tree(true), &mut keys);
        walk(&file_menu_tree(false), &mut keys);
        walk(&commit_button_tree(), &mut keys);
        for key in keys {
            assert!(pt.get(key).is_some(), "{key} is missing in pt-BR");
        }
    }

    #[test]
    fn commands_open_pickers_and_prompts_or_start_the_operation() {
        let dir = TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        // The pickers need something to list.
        app.scm.snapshot.branch = Some("main".into());
        app.scm.snapshot.branches = vec!["main".into(), "topic".into()];
        app.run_more_command(MoreCommand::Merge);
        assert_eq!(app.branch_picker_action, BranchPickerAction::Merge);
        app.close_branch_picker();
        app.run_more_command(MoreCommand::DeleteBranchForce);
        assert_eq!(app.branch_picker_action, BranchPickerAction::DeleteForce);
        app.close_branch_picker();
        app.run_more_command(MoreCommand::CheckoutTo);
        assert!(app.branch_picker);
        app.close_branch_picker();

        app.run_more_command(MoreCommand::RenameBranch);
        assert_eq!(
            app.branch_name_prompt.as_ref().unwrap().target,
            NameTarget::RenameBranch
        );
        app.run_more_command(MoreCommand::CreateTag);
        assert_eq!(
            app.branch_name_prompt.as_ref().unwrap().target,
            NameTarget::TagHead
        );

        // Without an event loop an operation stops at this message, which shows it was started.
        for command in [
            MoreCommand::Pull,
            MoreCommand::PullRebase,
            MoreCommand::UndoLastCommit,
            MoreCommand::StashUntracked,
            MoreCommand::StashPopLatest,
        ] {
            app.status.clear();
            app.run_more_command(command);
            assert_eq!(
                app.status,
                app.t("scm.error.actions_need_loop"),
                "{command:?}"
            );
        }
    }

    fn labels(rows: &[MoreNode]) -> Vec<&'static str> {
        rows.iter()
            .filter_map(|row| match row {
                MoreNode::Item { label, .. } => Some(*label),
                MoreNode::Separator => None,
            })
            .collect()
    }

    #[test]
    fn the_file_menu_offers_stage_and_discard_for_changes_and_only_unstage_for_staged_files() {
        let unstaged = labels(&file_menu_tree(false));
        assert!(unstaged.contains(&"scm.file.stage"));
        assert!(unstaged.contains(&"scm.file.discard"));
        assert!(!unstaged.contains(&"scm.file.unstage"));
        let staged = labels(&file_menu_tree(true));
        assert!(staged.contains(&"scm.file.unstage"));
        assert!(
            !staged.contains(&"scm.file.discard"),
            "staged changes are unstaged first"
        );
        assert!(!staged.contains(&"scm.file.stage"));
    }

    fn app_with_file(dir: &TempDir, staged: bool) -> App {
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.scm.snapshot.files = vec![crate::scm::FileStatus {
            path: "src/a.txt".into(),
            staged,
            unstaged: !staged,
            ..Default::default()
        }];
        app
    }

    #[test]
    fn choosing_discard_in_the_file_menu_asks_before_throwing_changes_away() {
        let dir = TempDir::new();
        let mut app = app_with_file(&dir, false);
        app.open_more_menu(
            MoreMenuKind::File {
                index: 0,
                staged: false,
            },
            (50.0, 50.0),
            (1200.0, 800.0),
            18.0,
            8.0,
        );
        let tree = app.open_more_tree();
        app.scm_more_menu_activate(&[index_of(&tree, "scm.file.discard")]);
        assert!(app.scm.more_menu.is_none());
        let confirm = app
            .scm
            .confirm
            .as_ref()
            .expect("a confirmation is shown first");
        assert!(confirm.message.contains("a.txt"));
    }

    #[test]
    fn adding_to_gitignore_writes_the_workspace_file_and_copy_path_uses_the_workspace() {
        let dir = TempDir::new();
        let mut app = app_with_file(&dir, false);
        let kind = MoreMenuKind::File {
            index: 0,
            staged: false,
        };
        app.run_more_command_for(MoreCommand::FileAddToGitignore, kind);
        assert_eq!(
            std::fs::read_to_string(dir.path().join(".gitignore")).unwrap(),
            "/src/a.txt
"
        );
        assert_eq!(app.status, app.t("scm.file.ignored"));
        // Without an event loop the refresh replaces the snapshot, so list the file again.
        let mut app = app_with_file(&dir, false);
        app.run_more_command_for(MoreCommand::FileAddToGitignore, kind);
        assert_eq!(app.status, app.t("scm.file.already_ignored"));
        // A command for a file that is no longer listed does nothing.
        let mut app = app_with_file(&dir, false);
        app.scm.snapshot.files.clear();
        app.status.clear();
        app.run_more_command_for(MoreCommand::FileAddToGitignore, kind);
        assert!(app.status.is_empty());
    }

    #[test]
    fn staging_from_the_file_menu_selects_that_file_and_starts_the_operation() {
        let dir = TempDir::new();
        let mut app = app_with_file(&dir, false);
        app.scm.selected = 7;
        app.status.clear();
        app.run_more_command_for(
            MoreCommand::FileStage,
            MoreMenuKind::File {
                index: 0,
                staged: false,
            },
        );
        assert_eq!(app.scm.selected, 0);
        // Without an event loop the operation stops at this message, which shows it was started.
        assert_eq!(app.status, app.t("scm.error.actions_need_loop"));
    }

    fn commit_commands(rows: &[MoreNode]) -> Vec<CommitOptions> {
        fn walk(rows: &[MoreNode], out: &mut Vec<CommitOptions>) {
            for row in rows {
                if let MoreNode::Item {
                    command, children, ..
                } = row
                {
                    if let Some(MoreCommand::Commit(options)) = command {
                        out.push(*options);
                    }
                    walk(children, out);
                }
            }
        }
        let mut out = Vec::new();
        walk(rows, &mut out);
        out
    }

    #[test]
    fn the_commit_submenu_offers_every_scope_with_amend_and_sign_off() {
        let options = commit_commands(&more_menu_tree(false));
        assert_eq!(options.len(), 9, "{options:?}");
        for scope in [CommitScope::Smart, CommitScope::Staged, CommitScope::All] {
            for (amend, signoff) in [(false, false), (true, false), (false, true)] {
                assert_eq!(
                    options
                        .iter()
                        .filter(|o| o.scope == scope && o.amend == amend && o.signoff == signoff)
                        .count(),
                    1,
                    "{scope:?} amend={amend} signoff={signoff}"
                );
            }
        }
        assert!(options.iter().all(|o| o.post == PostCommit::Nothing));
    }

    #[test]
    fn the_commit_button_menu_commits_and_then_pushes_or_syncs() {
        let options = commit_commands(&commit_button_tree());
        assert_eq!(
            options.iter().map(|o| o.post).collect::<Vec<_>>(),
            [PostCommit::Nothing, PostCommit::Push, PostCommit::Sync]
        );
        assert!(options.iter().all(|o| !o.amend && !o.signoff));
    }

    #[test]
    fn the_commit_arrow_sits_at_the_right_end_of_the_button() {
        use super::super::scm_ui::{commit_arrow, ScmRect};
        let button = ScmRect {
            x: 40.0,
            y: 100.0,
            width: 240.0,
            height: 22.0,
        };
        let arrow = commit_arrow(button);
        assert_eq!(arrow.x + arrow.width, button.x + button.width);
        assert_eq!((arrow.y, arrow.height), (button.y, button.height));
        assert!(arrow.contains(button.x + button.width - 3.0, button.y + 5.0));
        assert!(!arrow.contains(button.x + 10.0, button.y + 5.0));
    }

    #[test]
    fn picking_a_commit_in_the_menu_commits_with_those_options() {
        let dir = TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.open_scm_commit_menu((40.0, 40.0));
        assert_eq!(
            app.scm.more_menu.as_ref().unwrap().kind,
            MoreMenuKind::CommitOptions
        );
        let tree = app.open_more_tree();
        app.status.clear();
        app.scm.commit_message.clear();
        app.scm_more_menu_activate(&[index_of(&tree, "scm.more.commit_push")]);
        assert!(app.scm.more_menu.is_none());
        // The choice reached the commit action; without an event loop it stops at this message.
        assert_eq!(app.status, app.t("scm.error.actions_need_loop"));
    }

    #[test]
    fn the_view_toggle_offers_the_other_view_and_switches_it() {
        let dir = TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        let offered = |tree: bool| {
            more_menu_tree(tree)
                .iter()
                .filter_map(|row| match row {
                    MoreNode::Item {
                        label,
                        command: Some(MoreCommand::ViewAsTree(to)),
                        ..
                    } => Some((*label, *to)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(offered(false), [("scm.more.view_as_tree", true)]);
        assert_eq!(offered(true), [("scm.more.view_as_list", false)]);
        assert!(!app.scm.view_as_tree);
        app.run_more_command(MoreCommand::ViewAsTree(true));
        assert!(app.scm.view_as_tree);
        app.run_more_command(MoreCommand::ViewAsTree(false));
        assert!(!app.scm.view_as_tree);
    }

    #[test]
    fn the_git_commands_are_still_listed_in_the_palette() {
        let dir = TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.open_scm_git_commands();
        assert_eq!(app.command_palette.as_ref().unwrap().query, "Git: ");
    }
}
