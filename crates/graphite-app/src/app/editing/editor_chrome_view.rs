//! What the native chrome composes around Graphite's text editors: the breadcrumbs of each
//! group, a vertical scroll bar beside its text, and the suggestion and quick fix lists. The
//! text, gutters and minimap stay drawn by Graphite's renderer.

use super::editor_groups::{GroupRect, View, ViewId};
use super::*;
use crate::app::menus::menu_bar::ChromeRect;

/// Width of the editor's scroll bar, in physical pixels.
pub(crate) const SCROLLBAR_WIDTH: f32 = 12.0;
/// Suggestions shown at once.
const COMPLETION_ROWS: usize = 7;
/// Quick fixes shown at once.
const QUICK_FIX_ROWS: usize = 6;
const COMPLETION_WIDTH: f32 = 300.0;
const QUICK_FIX_WIDTH: f32 = 360.0;

/// What a breadcrumb leads to.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum CrumbTarget {
    /// A folder of the file's path, relative to its workspace folder.
    Folder(String),
    /// The file itself.
    File(String),
    /// The symbol around the cursor.
    Symbol,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Crumb {
    pub label: String,
    pub target: CrumbTarget,
}

/// The breadcrumbs of a group, over the line Graphite leaves for them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BreadcrumbView {
    pub rect: ChromeRect,
    pub crumbs: Vec<Crumb>,
    pub label: String,
}

/// The vertical scroll bar of a group. Lines count the rows the text scrolls by.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ScrollbarView {
    pub view: ViewId,
    /// The track, in logical pixels of the workbench.
    pub rect: ChromeRect,
    pub first_line: usize,
    pub visible_lines: usize,
    /// The largest first line.
    pub max_line: usize,
}

impl ScrollbarView {
    /// The thumb's offset from the top of the track and its height, in logical pixels.
    pub(crate) fn thumb(&self, minimum: f32) -> (f32, f32) {
        let track = self.rect.height.max(0.0);
        let total = (self.max_line + self.visible_lines).max(1) as f32;
        // Never shorter than `minimum`, unless the track itself is.
        let height = (track * self.visible_lines as f32 / total).clamp(minimum.min(track), track);
        let top = if self.max_line == 0 {
            0.0
        } else {
            (track - height) * self.first_line.min(self.max_line) as f32 / self.max_line as f32
        };
        (top, height)
    }

    /// The first line for a thumb whose top is `top` logical pixels down the track.
    pub(crate) fn line_at(&self, top: f32, minimum: f32) -> usize {
        let (_, height) = self.thumb(minimum);
        let room = (self.rect.height - height).max(0.0);
        if room <= 0.0 {
            return 0;
        }
        ((top / room).clamp(0.0, 1.0) * self.max_line as f32).round() as usize
    }
}

/// The chrome of one editor group.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct GroupChromeView {
    pub group: u64,
    pub breadcrumb: Option<BreadcrumbView>,
    pub scrollbar: Option<ScrollbarView>,
}

/// What a suggestion list is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SuggestKind {
    Completion,
    QuickFix,
}

/// A list of suggestions over the editor.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SuggestListView {
    pub kind: SuggestKind,
    pub rect: ChromeRect,
    pub row_height: f32,
    pub title: Option<String>,
    pub items: Vec<String>,
    /// Shown when there are no items.
    pub empty: Option<String>,
    pub selected: usize,
}

/// Everything the native chrome composes around the editors.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct EditorChromeView {
    pub groups: Vec<GroupChromeView>,
    pub completion: Option<SuggestListView>,
    pub quick_fix: Option<SuggestListView>,
}

impl App {
    /// Whether a group shows a text editor, rather than a page, notebook or custom editor.
    fn group_shows_text(&self, group: u64, document: DocumentId) -> bool {
        let detail = |active: &Option<(u64, _)>| active.as_ref().is_some_and(|(g, _)| *g == group);
        !detail(&self.plugins.active_graphite_detail)
            && !detail(&self.plugins.active_installed_detail)
            && self.custom_editor_state(document).is_none()
            && self.documents[document].notebook.is_none()
    }

    /// The breadcrumbs of `document`: its path from its workspace folder, then the symbol
    /// around the cursor of `view`.
    pub(crate) fn breadcrumb_crumbs(&self, document: DocumentId, view: &View) -> Vec<Crumb> {
        let tab = &self.documents[document];
        let buffer = &tab.buffer;
        let mut crumbs = Vec::new();
        match buffer.path() {
            Some(path) => {
                let relative = path.strip_prefix(self.tree.root_for(path)).unwrap_or(path);
                let parts: Vec<String> = relative
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy().into_owned())
                    .collect();
                for (index, part) in parts.iter().enumerate() {
                    let joined = parts[..=index].join("/");
                    let target = if index + 1 == parts.len() {
                        CrumbTarget::File(joined)
                    } else {
                        CrumbTarget::Folder(joined)
                    };
                    crumbs.push(Crumb {
                        label: part.clone(),
                        target,
                    });
                }
            }
            None => crumbs.push(Crumb {
                label: self.t("common.untitled").to_owned(),
                target: CrumbTarget::File(String::new()),
            }),
        }
        if tab.language.is_some() {
            let cursor = view
                .selection_state
                .selections()
                .first()
                .map(|selection| selection.head)
                .unwrap_or_default()
                .min(buffer.len_chars());
            let line = buffer.rope().char_to_line(cursor);
            let scopes = tab
                .highlighter
                .enclosing_scopes(buffer.rope(), line)
                .unwrap_or_default();
            if let Some(symbol) = scopes.last() {
                crumbs.push(Crumb {
                    label: symbol.text.clone(),
                    target: CrumbTarget::Symbol,
                });
            }
        }
        crumbs
    }

    /// The largest first line `document` scrolls to in a text area `width` pixels wide.
    pub(crate) fn editor_max_scroll(
        &self,
        document: DocumentId,
        view: &View,
        width: f32,
        cw: f32,
    ) -> usize {
        let tab = &self.documents[document];
        if self.view_wraps(view) {
            let columns = (((width - self.gutter_width(cw)).max(cw)) / cw) as usize;
            super::visual_lines::document_position(
                &tab.buffer,
                tab.buffer.len_chars(),
                columns,
                tab.indentation.tab_size,
                self.wrapping_indent,
            )
            .0
        } else {
            tab.buffer.len_lines().saturating_sub(1)
        }
    }

    fn group_chrome(
        &self,
        rect: &GroupRect,
        lh: f32,
        cw: f32,
        scale: f32,
    ) -> Option<GroupChromeView> {
        let (views, active) = self.editor_groups.views(rect.id)?;
        let view = views.get(active)?;
        let document = self.resolve_document(view.document)?;
        if !self.group_shows_text(rect.id, document) {
            return None;
        }
        let minimap = if self.view_preferences.minimap_visible {
            72.0_f32.min(rect.width * 0.22)
        } else {
            0.0
        };
        let right = rect.x + rect.width - minimap;
        let tab_height = self.editor_tab_strip_height(lh);
        let crumbs_shown = self.view_preferences.breadcrumbs_visible && !self.zen_mode;
        let breadcrumb_height = if crumbs_shown { lh } else { 0.0 };
        let breadcrumb = crumbs_shown.then(|| {
            let crumbs = self.breadcrumb_crumbs(document, view);
            let label = crumbs
                .iter()
                .map(|crumb| crumb.label.as_str())
                .collect::<Vec<_>>()
                .join(" › ");
            BreadcrumbView {
                rect: ChromeRect::from_physical(
                    (
                        rect.x + 1.0,
                        rect.y + tab_height,
                        (right - rect.x - 1.0).max(0.0),
                        lh,
                    ),
                    scale,
                ),
                crumbs,
                label,
            }
        });
        let top = rect.y + tab_height + breadcrumb_height;
        let height = (rect.y + rect.height - top).max(0.0);
        let visible_lines = (height / lh).floor().max(1.0) as usize;
        let max_line = self.editor_max_scroll(document, view, rect.width, cw);
        let scrollbar = (max_line > 0 && height > lh).then(|| ScrollbarView {
            view: view.id,
            rect: ChromeRect::from_physical(
                (right - SCROLLBAR_WIDTH, top, SCROLLBAR_WIDTH, height),
                scale,
            ),
            first_line: view.scroll_line.min(max_line),
            visible_lines,
            max_line,
        });
        Some(GroupChromeView {
            group: rect.id,
            breadcrumb,
            scrollbar,
        })
    }

    /// Where the suggestion list is drawn: under the cursor, inside the focused group.
    pub(crate) fn completion_box(&self, w: f32, h: f32, lh: f32, cw: f32) -> Option<[f32; 4]> {
        if self.completion_items.is_empty() {
            return None;
        }
        let rect = self.focused_group_rect(w, h, lh);
        let text_x = self.text_origin_x(rect, cw);
        let (cur_line, cur_col) = self.editor().cursor_line_col();
        let rows = self.completion_items.len().min(COMPLETION_ROWS);
        let height = lh * rows as f32;
        let y = (rect.y
            + lh * ((cur_line.saturating_sub(self.editor_groups.active_view().scroll_line)
                + self.lens_rows_before(cur_line)) as f32
                + 1.5)
            + 2.0)
            .min(rect.y + rect.height - height);
        let x = (text_x + cur_col as f32 * cw).min(rect.x + rect.width - COMPLETION_WIDTH);
        Some([x, y, COMPLETION_WIDTH, height])
    }

    /// Where the quick fix list is drawn, title row included.
    pub(crate) fn quick_fix_box(&self, w: f32, h: f32, lh: f32, cw: f32) -> Option<[f32; 4]> {
        if !self.quick_fix_visible {
            return None;
        }
        let rect = self.focused_group_rect(w, h, lh);
        let text_x = self.text_origin_x(rect, cw);
        let lines = self.quick_fix_actions.len().clamp(1, QUICK_FIX_ROWS);
        let height = lh * (lines as f32 + 1.0);
        let y = (rect.y + lh * 1.6).min(rect.y + rect.height - height);
        let x = (text_x + PAD).min(rect.x + rect.width - QUICK_FIX_WIDTH);
        Some([x, y, QUICK_FIX_WIDTH, height])
    }

    /// The chrome around the editors, for the native chrome.
    pub(crate) fn editor_chrome_view(&self) -> EditorChromeView {
        let Some((w, h, lh, cw)) = self.viewport_geometry() else {
            return EditorChromeView::default();
        };
        if self.ai_mode.is_some() {
            return EditorChromeView::default();
        }
        let scale = self.sidebar_scale_factor.max(0.5);
        let groups = self
            .group_rectangles(w, h, lh)
            .iter()
            .filter_map(|rect| self.group_chrome(rect, lh, cw, scale))
            .collect();
        let completion = self
            .completion_box(w, h, lh, cw)
            .map(|[x, y, width, height]| SuggestListView {
                kind: SuggestKind::Completion,
                rect: ChromeRect::from_physical((x, y, width, height), scale),
                row_height: lh / scale,
                title: None,
                items: self
                    .completion_items
                    .iter()
                    .take(COMPLETION_ROWS)
                    .map(|item| item.label.clone())
                    .collect(),
                empty: None,
                selected: self.completion_index,
            });
        let quick_fix = self
            .quick_fix_box(w, h, lh, cw)
            .map(|[x, y, width, height]| SuggestListView {
                kind: SuggestKind::QuickFix,
                rect: ChromeRect::from_physical((x, y, width, height), scale),
                row_height: lh / scale,
                title: Some(self.t("overlay.quick_fix.title").to_owned()),
                items: self
                    .quick_fix_actions
                    .iter()
                    .take(QUICK_FIX_ROWS)
                    .map(|action| match action {
                        lsp_types::CodeActionOrCommand::CodeAction(action) => action.title.clone(),
                        lsp_types::CodeActionOrCommand::Command(command) => command.title.clone(),
                    })
                    .collect(),
                empty: Some(self.t("overlay.quick_fix.empty").to_owned()),
                selected: self.quick_fix_index,
            });
        EditorChromeView {
            groups,
            completion,
            quick_fix,
        }
    }

    /// Scrolls the text of `view` so `line` is its first line.
    pub(crate) fn editor_scroll_view_to(&mut self, view: ViewId, line: usize) {
        if let Some(view) = self.editor_groups.view_mut(view) {
            view.scroll_line = line;
        }
    }

    /// Opens what a breadcrumb of `group` leads to: the files of a folder, or the symbols of
    /// the file.
    pub(crate) fn open_breadcrumb(&mut self, group: u64, target: &CrumbTarget) {
        self.editor_groups.focus(group);
        match target {
            CrumbTarget::Folder(path) | CrumbTarget::File(path) => {
                let query = match target {
                    CrumbTarget::Folder(_) => format!("{path}/"),
                    _ => path.clone(),
                };
                self.run_ui_command("workbench.action.quickOpen");
                self.quick_input_set_query(&query);
            }
            CrumbTarget::Symbol => self.run_ui_command("workbench.action.gotoSymbol"),
        }
    }

    /// Accepts the suggestion at `index` of a suggestion list.
    pub(crate) fn accept_suggestion(&mut self, kind: SuggestKind, index: usize) {
        match kind {
            SuggestKind::Completion if index < self.completion_items.len() => {
                self.completion_index = index;
                self.accept_completion();
            }
            SuggestKind::QuickFix if index < self.quick_fix_actions.len() => {
                self.quick_fix_index = index;
                self.apply_quick_fix();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app_with_lines(lines: usize) -> (crate::test_support::TempDir, App) {
        let dir = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 1.0;
        app.viewport_metrics = Some((1000.0, 700.0, 20.0, 9.0));
        app.view_preferences.breadcrumbs_visible = true;
        let text: String = (0..lines).map(|i| format!("line {i}\n")).collect();
        app.editor_mut().insert(&text);
        (dir, app)
    }

    #[test]
    fn the_thumb_follows_the_first_line_and_maps_back_to_it() {
        let bar = ScrollbarView {
            view: ViewId(1),
            rect: ChromeRect::from_physical((0.0, 0.0, 12.0, 400.0), 1.0),
            first_line: 0,
            visible_lines: 20,
            max_line: 180,
        };
        assert_eq!(bar.thumb(18.0), (0.0, 40.0));
        let bottom = ScrollbarView {
            first_line: 180,
            ..bar.clone()
        };
        assert_eq!(bottom.thumb(18.0), (360.0, 40.0));
        assert_eq!(bar.line_at(180.0, 18.0), 90);
        assert_eq!(bar.line_at(-5.0, 18.0), 0);
        assert_eq!(bar.line_at(1000.0, 18.0), 180);
    }

    #[test]
    fn a_long_file_gets_a_scroll_bar_and_breadcrumbs_and_a_short_one_no_bar() {
        let (_dir, app) = app_with_lines(200);
        let view = app.editor_chrome_view();
        let group = &view.groups[0];
        let bar = group.scrollbar.as_ref().expect("a long file scrolls");
        assert_eq!(bar.max_line, 200);
        assert!(group.breadcrumb.is_some());
        let (_dir, app) = app_with_lines(3);
        let view = app.editor_chrome_view();
        assert!(
            view.groups[0].scrollbar.is_some(),
            "the last line can still scroll up"
        );
        let (_dir, mut app) = app_with_lines(0);
        app.view_preferences.breadcrumbs_visible = false;
        let view = app.editor_chrome_view();
        assert!(view.groups[0].scrollbar.is_none());
        assert!(view.groups[0].breadcrumb.is_none());
    }

    #[test]
    fn suggestions_are_listed_and_a_pick_accepts_that_one() {
        let (_dir, mut app) = app_with_lines(0);
        for label in ["first", "second"] {
            app.completion_items.push(lsp_types::CompletionItem {
                label: label.into(),
                ..Default::default()
            });
        }
        let list = app.editor_chrome_view().completion.expect("a list");
        assert_eq!(list.items, ["first", "second"]);
        app.accept_suggestion(SuggestKind::Completion, 1);
        assert_eq!(app.editor().text(), "second");
        assert!(app.editor_chrome_view().completion.is_none());
    }

    #[test]
    fn the_wheel_scrolls_wrapped_text_without_the_legacy_renderer() {
        let (_dir, mut app) = app_with_lines(200);
        app.word_wrap_setting = Some(true);
        app.scroll_workbench_editor(winit::event::MouseScrollDelta::LineDelta(0.0, -3.0), 9.0);
        assert_eq!(app.editor_groups.active_view().scroll_line, 9);
    }
}
