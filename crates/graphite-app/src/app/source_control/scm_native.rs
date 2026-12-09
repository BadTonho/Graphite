//! The Source Control view as the native chrome shows it: Graphite's own drawing of the view,
//! recorded into a draw list, with its controls marked for the keyboard and assistive
//! technology, and the commit message as a real text field.

use super::scm_graph_ui::graph_header_buttons;
use super::scm_ui::{
    changes_header_buttons, commit_arrow, discard_button, folder_path, ScmListRowKind,
    ScmPanelLayout, ScmPrimaryAction, ScmRect,
};
use super::*;
use crate::app::menus::menu_bar::ChromeRect;
use crate::app::navigation::explorer_view::RESIZE_GRIP;
use crate::app::window::paint::{DrawList, Paint, PaintRegion, PaintedView, RegionRole};

/// The commit message field. Sizes are logical pixels from the view's corner.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CommitFieldView {
    pub rect: ChromeRect,
    pub message: String,
    pub placeholder: String,
    /// Graphite sends typing to the message: the field has the keyboard.
    pub focused: bool,
}

/// The Source Control view, while it is the primary side bar's view.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ScmPanelView {
    pub painted: PaintedView,
    /// Absent on the welcome page, which has no commit message.
    pub commit_field: Option<CommitFieldView>,
}

fn region(rect: ScmRect, role: RegionRole, label: impl Into<String>) -> PaintRegion {
    PaintRegion {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
        role,
        label: label.into(),
    }
}

impl App {
    /// Whether Source Control is what the primary side bar shows.
    pub(crate) fn scm_shown(&self) -> bool {
        !self.zen_mode
            && self.view_preferences.primary_sidebar_visible
            && self.scm.visible
            && !self.plugins.visible
            && self.active_plugin_activity.is_none()
    }

    /// Marks the controls of the laid out view.
    fn scm_regions(&self, paint: &mut impl Paint, layout: &ScmPanelLayout, cell_width: f32) {
        let button = |key: &str| self.t(key).to_owned();
        let mut add = |rect: ScmRect, role: RegionRole, label: String| {
            paint.region(region(rect, role, label));
        };
        add(
            layout.repository_header,
            RegionRole::Heading {
                expanded: !self.scm.repositories_collapsed,
            },
            button("scm.sidebar.repositories"),
        );
        if !self.scm.repositories_collapsed {
            for (rect, key) in [
                (layout.repo_sync, "scm.tip.sync"),
                (layout.repo_pull_request, "scm.tip.pull_request"),
                (layout.repo_more, "scm.tip.more"),
                (layout.branch_picker, "scm.tip.branch_picker"),
                (layout.refresh, "scm.tip.refresh"),
            ] {
                add(rect, RegionRole::Button, button(key));
            }
        }
        let primary = self.scm_primary_action();
        let mut commit = layout.commit_button;
        if primary == ScmPrimaryAction::Commit {
            let arrow = commit_arrow(layout.commit_button);
            commit.width -= arrow.width;
            add(arrow, RegionRole::Button, button("scm.tip.commit_options"));
        }
        add(commit, RegionRole::Button, self.scm_primary_label());

        for row in &layout.list_rows {
            match row.kind {
                ScmListRowKind::Section {
                    staged,
                    count,
                    collapsed,
                } => {
                    let name = button(if staged {
                        "scm.sidebar.staged"
                    } else {
                        "scm.sidebar.changes"
                    });
                    add(
                        row.bounds,
                        RegionRole::Heading {
                            expanded: !collapsed,
                        },
                        format!("{name} ({count})"),
                    );
                    if !staged {
                        let (history, stash) = changes_header_buttons(row.action, cell_width);
                        add(history, RegionRole::Button, button("scm.tip.history"));
                        add(stash, RegionRole::Button, button("scm.tip.stash"));
                    }
                    add(
                        row.action,
                        RegionRole::Button,
                        button(if staged {
                            "scm.tip.unstage_all"
                        } else {
                            "scm.tip.stage_all"
                        }),
                    );
                }
                ScmListRowKind::Folder {
                    staged,
                    first,
                    depth,
                    collapsed,
                    ..
                } => {
                    let name = self
                        .scm
                        .snapshot
                        .files
                        .get(first)
                        .map(|file| folder_path(&file.path, depth).display().to_string())
                        .unwrap_or_default();
                    add(
                        row.bounds,
                        RegionRole::Heading {
                            expanded: !collapsed,
                        },
                        name,
                    );
                    add(
                        row.action,
                        RegionRole::Button,
                        button(if staged {
                            "scm.tip.unstage_folder"
                        } else {
                            "scm.tip.stage_folder"
                        }),
                    );
                }
                ScmListRowKind::File { index, staged } => {
                    let Some(file) = self.scm.snapshot.files.get(index) else {
                        continue;
                    };
                    let kind = file.kind(staged);
                    add(
                        row.bounds,
                        RegionRole::Row {
                            selected: index == self.scm.selected,
                        },
                        format!("{} {}", file.path.display(), kind.letter()),
                    );
                    if !staged && !file.conflicted {
                        add(
                            discard_button(row.action, cell_width),
                            RegionRole::Button,
                            button("scm.tip.discard"),
                        );
                    }
                    add(
                        row.action,
                        RegionRole::Button,
                        button(if staged {
                            "scm.tip.unstage"
                        } else {
                            "scm.tip.stage"
                        }),
                    );
                }
                ScmListRowKind::GraphHeader { collapsed, .. } => {
                    add(
                        row.bounds,
                        RegionRole::Heading {
                            expanded: !collapsed,
                        },
                        button("scm.graph.title"),
                    );
                    let [fetch, pull, push, refresh] = graph_header_buttons(row.action, cell_width);
                    for (rect, key) in [
                        (fetch, "scm.tip.fetch"),
                        (pull, "scm.tip.pull"),
                        (push, "scm.tip.push"),
                        (refresh, "scm.tip.refresh"),
                    ] {
                        add(rect, RegionRole::Button, button(key));
                    }
                }
                ScmListRowKind::GraphCommit { index } => {
                    if let Some(graph_row) = self.scm.graph_rows.get(index) {
                        let selected = self
                            .scm
                            .graph_selected_hash
                            .as_deref()
                            .is_some_and(|hash| hash == graph_row.commit.hash);
                        add(
                            row.bounds,
                            RegionRole::Row { selected },
                            format!(
                                "{} {}",
                                graph_row.commit.short_hash, graph_row.commit.subject
                            ),
                        );
                    }
                }
                ScmListRowKind::GraphCommitFile {
                    commit_index,
                    file_index,
                } => {
                    if let Some(file) = self
                        .scm
                        .graph_rows
                        .get(commit_index)
                        .and_then(|row| self.scm.graph_commit_files.get(&row.commit.hash))
                        .and_then(|files| files.get(file_index))
                    {
                        add(
                            row.bounds,
                            RegionRole::Row { selected: false },
                            file.path.clone(),
                        );
                    }
                }
                ScmListRowKind::Extension(_) => {}
            }
        }
    }

    /// The Source Control view for the native chrome, while it is the side bar's view.
    pub(crate) fn scm_panel_view(&self) -> Option<ScmPanelView> {
        if !self.scm_shown() {
            return None;
        }
        let (width, height, lh, cw) = self.viewport_geometry()?;
        let scale = self.sidebar_scale_factor.max(0.5);
        let top = self.activity_bar_vertical_offset();
        let sidebar_width = self.sidebar_layout_width_px();
        let right = self.activity_bar_preferences.primary_sidebar_right;
        // The view draws from the activity bar's edge; the native view leaves the border the
        // side bar is resized by to the workbench.
        let origin_x = ACTIVITY_BAR_WIDTH + if right { RESIZE_GRIP } else { 0.0 };
        let view_width = (sidebar_width - ACTIVITY_BAR_WIDTH - RESIZE_GRIP).max(0.0);
        if view_width <= 0.0 {
            return None;
        }
        let mut list = DrawList::new((origin_x, 0.0), (width, height), lh, cw);
        self.draw_scm_sidebar(&mut list, height, lh, cw);
        let welcome = self.shows_scm_welcome_view();
        let mut commit_field = None;
        if !welcome {
            let layout = self.scm_sidebar_layout_for(height, lh, cw);
            self.scm_regions(&mut list, &layout, cw);
            let field = layout.commit_field;
            commit_field = Some(CommitFieldView {
                rect: ChromeRect::from_physical(
                    (
                        field.x - origin_x + 1.0,
                        field.y + 1.0,
                        (field.width - 2.0).max(0.0),
                        (field.height - 2.0).max(0.0),
                    ),
                    scale,
                ),
                message: self.scm.commit_message.clone(),
                placeholder: match &self.scm.snapshot.branch {
                    Some(branch) => self.tf(
                        "scm.sidebar.commit_placeholder_branch",
                        &[("branch", branch)],
                    ),
                    None => self.t("scm.sidebar.commit_placeholder").to_owned(),
                },
                focused: self.scm.commit_prompt,
            });
        }
        Some(ScmPanelView {
            painted: PaintedView {
                rect: ChromeRect::from_physical(
                    (
                        self.sidebar_translation(width) + origin_x,
                        top,
                        view_width,
                        (height - top).max(0.0),
                    ),
                    scale,
                ),
                scale,
                list,
            },
            commit_field,
        })
    }

    /// Puts `message` in the commit message, as typing in its field does.
    pub(crate) fn scm_set_commit_message(&mut self, message: &str) {
        self.scm.commit_message = message.to_owned();
        self.scm.commit_prompt = true;
        self.scm.extension_input = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    fn app() -> (App, TempDir) {
        let dir = TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 2.0;
        app.viewport_metrics = Some((2000.0, 1200.0, 40.0, 18.0));
        app.view_preferences.primary_sidebar_visible = true;
        app.scm.visible = true;
        app.scm.snapshot = crate::scm::Snapshot {
            branch: Some("main".into()),
            files: vec![crate::scm::FileStatus {
                path: "src/main.rs".into(),
                unstaged: true,
                ..Default::default()
            }],
            ..Default::default()
        };
        (app, dir)
    }

    #[test]
    fn the_view_records_the_drawing_and_marks_its_controls() {
        let (mut app, _dir) = app();
        let view = app.scm_panel_view().expect("Source Control is shown");
        let texts = view.painted.list.texts();
        assert!(texts.contains(&app.t("scm.sidebar.changes")));
        assert!(texts.iter().any(|text| text.contains("main.rs")));
        let regions = &view.painted.list.regions;
        let labels: Vec<_> = regions.iter().map(|region| region.label.as_str()).collect();
        assert!(labels.contains(&app.t("scm.tip.refresh")));
        assert!(labels.contains(&app.t("scm.tip.stage")));
        assert!(labels.contains(&app.t("scm.sidebar.commit")));
        assert!(labels.iter().any(|label| label.contains("src")));
        assert!(
            regions.iter().all(|region| region.x >= 0.0),
            "regions are measured from the view's corner"
        );

        let field = view.commit_field.expect("the commit message field");
        assert!(field.placeholder.contains("main"));
        assert!(!field.focused);

        app.scm_set_commit_message("fix: typo");
        let field = app.scm_panel_view().unwrap().commit_field.unwrap();
        assert_eq!(field.message, "fix: typo");
        assert!(field.focused);

        app.scm.visible = false;
        assert!(app.scm_panel_view().is_none());
    }

    #[test]
    fn workbench_points_are_physical_pixels_of_the_side_bar() {
        let (app, _dir) = app();
        let view = app.scm_panel_view().unwrap().painted;
        let (x, y) = view.workbench_point(10.0, 5.0);
        assert_eq!(x, (view.rect.x + 10.0) * 2.0);
        assert_eq!(y, (view.rect.y + 5.0) * 2.0);
    }
}
