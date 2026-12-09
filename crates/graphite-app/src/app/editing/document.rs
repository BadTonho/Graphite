use super::*;
use crate::documents::syntax_worker::MovedRows;
use std::time::Duration;

/// How long a frame waits for the syntax thread before it is drawn with the previous colors:
/// long enough for a small file, short beside a frame. Tests wait for every highlight.
const HIGHLIGHT_WAIT: Duration = if cfg!(test) {
    Duration::from_secs(10)
} else {
    Duration::from_millis(8)
};

/// How the rows of the text at `revision` moved with the changes made since, oldest first.
fn moved_since(buffer: &Buffer, revision: u64) -> Vec<MovedRows> {
    buffer
        .changes_since(revision)
        .unwrap_or_default()
        .into_iter()
        .map(|c| MovedRows {
            start: c.start_row,
            old_end: c.old_end_row,
            new_end: c.new_end_row,
        })
        .collect()
}

impl App {
    /// Brings the active document's syntax tree up to date and highlights the rows on screen.
    pub(crate) fn refresh_highlights(&mut self) {
        self.refresh_document_highlights(self.active_document());
    }

    pub(crate) fn refresh_document_highlights(&mut self, document: DocumentId) {
        self.refresh_document_highlights_within(document, HIGHLIGHT_WAIT);
    }

    /// Brings the document's highlights and syntax tree up to the current text, waiting as long
    /// as it takes. For commands that read the syntax tree of the text as it is now.
    pub(crate) fn finish_document_highlights(&mut self, document: DocumentId) {
        self.refresh_document_highlights_within(document, Duration::from_secs(10));
    }

    /// Sends the document's changes to the syntax thread and shows the newest highlight it
    /// finished within `budget`; the rows on screen are highlighted, the others when shown.
    fn refresh_document_highlights_within(&mut self, document: DocumentId, budget: Duration) {
        let tab = &mut self.documents[document];
        let Some(lang) = tab.language else {
            // Not a language tree-sitter knows: an extension may contribute a grammar for it.
            self.refresh_textmate_highlights(document);
            return;
        };
        let revision = tab.buffer.revision();
        // Every change since the text last sent, replayed on the syntax tree; `None` (nothing
        // sent yet, or changes no longer known) parses from scratch.
        let edits = match tab.syntax.sent_revision() {
            Some(sent) if sent != revision => tab.buffer.changes_since(sent).map(|changes| {
                changes
                    .into_iter()
                    .map(|c| TextEdit {
                        start_byte: c.start_byte,
                        old_end_byte: c.old_end_byte,
                        new_end_byte: c.new_end_byte,
                        start_position: (c.start_row, c.start_column),
                        old_end_position: (c.old_end_row, c.old_end_column),
                        new_end_position: (c.new_end_row, c.new_end_column),
                    })
                    .collect()
            }),
            _ => None,
        };
        let wanted = self.shown_rows(document);
        let tab = &mut self.documents[document];
        // Holding no copy of the rows lets the highlighter update them in place.
        let shown = tab.highlights.take();
        let finished =
            tab.syntax
                .highlight(revision, tab.buffer.rope(), lang, edits, wanted, budget);
        tab.highlights = match finished {
            Some(done) => {
                // An older highlight is shown with its rows moved to where they are now.
                Some(HighlightCache {
                    revision: done.revision,
                    lines: done.lines,
                    moved: moved_since(&tab.buffer, done.revision),
                })
            }
            None => shown.map(|mut cache| {
                // Rows of the text shown move with the changes made since.
                cache.moved = moved_since(&tab.buffer, cache.revision);
                cache
            }),
        };
    }

    /// Whether a document's highlight finished on the syntax thread and waits to be shown.
    pub(crate) fn syntax_results_pending(&self) -> bool {
        self.documents
            .iter()
            .any(|document| document.syntax.has_result())
    }

    /// The rows of `document` that its views can show: a window's height of lines from each
    /// view's top line, past its folded regions. Without a window to size them, every row.
    fn shown_rows(&self, document: DocumentId) -> Vec<std::ops::Range<usize>> {
        let tab = &self.documents[document];
        let buffer = &tab.buffer;
        let total = buffer.len_lines();
        let Some((_, height, line_height, _)) = self.viewport_geometry() else {
            return vec![0..total];
        };
        let screen = (height / line_height.max(1.0)).ceil() as usize + 2;
        let mut rows = Vec::new();
        for view in self.editor_groups.all_views() {
            if self.resolve_document(view.document) != Some(document) {
                continue;
            }
            let folds = super::fold_commands::effective_folds(view, buffer.revision());
            let hidden = super::folding::hidden_ranges(
                buffer,
                folds,
                tab.indentation.tab_size,
                super::fold_commands::region_source(view, tab),
            );
            let lines = super::folding::visible_lines(buffer, &hidden, view.scroll_line, screen);
            rows.extend(lines.into_iter().map(|line| line..line + 1));
            // Wrapped rows start at the top line and never reach past a screen of lines.
            let top = view.scroll_line.min(total);
            rows.push(top..(top + screen).min(total));
        }
        rows
    }

    /// Opens `path`, with the custom editor an extension offers for it by default, if any.
    pub(crate) fn open_file(&mut self, path: PathBuf) {
        if self.ai_mode.is_some() {
            self.open_file_in_ai(path);
            return;
        }
        if self.documents.id_for_path(&path).is_none() {
            if let Some(view_type) = self.default_notebook_type(&path) {
                // The notebook serializer reads the file; the notebook opens when it answers.
                if self.open_serialized_notebook(&path, &view_type) {
                    return;
                }
            }
        }
        let editor = self.default_custom_editor(&path);
        self.open_file_as_text(path.clone());
        if let Some(editor) = editor {
            if self.documents.id_for_path(&path).is_some() && !self.custom_editor_is_bound(&path) {
                self.bind_custom_editor(&path, &editor.view_type);
            }
        }
    }

    /// Opens `path` in the text editor.
    pub(crate) fn open_file_as_text(&mut self, path: PathBuf) {
        if self.ai_mode.is_some() {
            self.open_file_in_ai(path);
        } else {
            self.open_text_document(path);
        }
    }

    pub(crate) fn open_text_document(&mut self, path: PathBuf) {
        if self.ai_mode.is_none() {
            self.editor_groups
                .active_view_mut()
                .smart_selection_history
                .clear();
            self.editor_groups.active_view_mut().smart_selection_guard = None;
        }
        if let Some(index) = self.documents.id_for_path(&path) {
            if index != self.active_document() {
                self.push_navigation_location();
            }
            self.activate_editor_document(index);
            self.push_navigation_location();
            self.status = path.display().to_string();
            return;
        }
        match crate::file_format::read(&path, &self.translator) {
            Ok(decoded) => {
                let mut buffer = Buffer::from_text(&path, &decoded.text);
                if std::fs::metadata(&path).is_ok_and(|metadata| metadata.permissions().readonly())
                {
                    buffer.set_read_only(true);
                }
                #[cfg(unix)]
                if std::fs::OpenOptions::new().write(true).open(&path).is_err() {
                    buffer.set_read_only(true);
                }
                #[cfg(windows)]
                if std::fs::OpenOptions::new().write(true).open(&path).is_err() {
                    buffer.set_read_only(true);
                }
                self.push_navigation_location();
                let canonical = path.canonicalize().unwrap_or_else(|_| path.clone());
                let relative = canonical
                    .strip_prefix(self.tree.root_for(&canonical))
                    .unwrap_or(&canonical)
                    .to_string_lossy()
                    .replace('\\', "/");
                let matches_pattern = self.read_only_patterns.iter().any(|pattern| {
                    globset::Glob::new(pattern)
                        .is_ok_and(|glob| glob.compile_matcher().is_match(&relative))
                });
                if matches_pattern {
                    buffer.set_read_only(true);
                }
                let indentation = if self.detect_indentation {
                    buffer.detect_indentation()
                } else {
                    None
                }
                .unwrap_or(graphite_text::Indentation {
                    insert_spaces: self.insert_spaces,
                    tab_size: self.tab_size,
                });
                let tab = Document {
                    buffer,

                    language: Language::from_path(&path),
                    highlights: None,
                    sticky_headers_cache: None,
                    syntax: DocumentSyntax::new(),
                    bracket_depths: Default::default(),
                    diagnostics: Vec::new(),
                    inlay_hints: Vec::new(),
                    inlay_revision: None,
                    provided_folds: None,
                    schema_diagnostics: Vec::new(),
                    schema_revision: None,
                    lsp_revision: None,
                    indentation,
                    saved_format: (decoded.encoding, decoded.line_ending),
                    saved_fingerprint: decoded.fingerprint,
                    recovery_label: None,
                    recovery_pending_save: false,
                    encoding: decoded.encoding,
                    line_ending: decoded.line_ending,
                    notebook: None,
                    custom_dirty: false,
                };
                let mut tab = tab;
                super::notebook_ui::attach_notebook(&mut tab);
                if self.ai_mode.is_none()
                    && self.documents.len() == 1
                    && self.editor_groups.group_count() == 1
                    && self.documents[self.active_document()]
                        .buffer
                        .path()
                        .is_none()
                    && !self.documents[self.active_document()].is_dirty()
                {
                    let (id, _) = self.documents.replace(self.active_document(), tab);
                    self.editor_groups = super::editor_groups::EditorGroups::new(id);
                } else {
                    let id = self.documents.push(tab);
                    self.activate_editor_document(id);
                }
                self.register_lsp_active();
                self.push_navigation_location();
                self.status = path.display().to_string();
            }
            Err(e) => {
                // Not text (binary, or not UTF-8): show the bytes in a read-only hex view.
                match std::fs::read(&path) {
                    Ok(bytes) => {
                        let text = super::custom_editors::hex_view(&bytes);
                        self.open_read_only_view(path, &text);
                    }
                    Err(error) => {
                        crate::app::error_log::record(
                            crate::app::error_log::ErrorSeverity::High,
                            "editor.open_file",
                            error.to_string(),
                        );
                        self.status = self.tf(
                            "document.open_failed",
                            &[("path", &path.display()), ("error", &e)],
                        );
                    }
                }
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn save(&mut self) {
        self.save_document(self.active_document());
        self.wait_for_saves();
    }

    pub(crate) fn reload_after_branch_checkout(
        &mut self,
        documents: Vec<(PathBuf, Result<crate::file_format::DecodedFile, String>)>,
    ) {
        for (path, decoded) in documents {
            let Some(index) = self
                .documents
                .iter()
                .find(|tab| {
                    tab.buffer
                        .path()
                        .is_some_and(|open_path| same_file_path(open_path, &path))
                })
                .map(|document| document.id)
            else {
                continue;
            };
            let decoded = match decoded {
                Ok(decoded) => decoded,
                Err(error) => {
                    self.status = self.tf(
                        "document.reload_failed",
                        &[("path", &path.display()), ("error", &error)],
                    );
                    continue;
                }
            };
            let was_read_only = self.documents[index].buffer.is_read_only();
            self.lsp_manager.close(&path);
            if was_read_only
                || std::fs::metadata(&path).is_ok_and(|metadata| metadata.permissions().readonly())
            {
                self.documents[index].buffer.set_read_only(true);
            }
            let tab = &mut self.documents[index];
            let outcome = tab.buffer.reload_text(&decoded.text);
            let line_count = tab.buffer.len_lines();
            tab.saved_format = (decoded.encoding, decoded.line_ending);
            tab.saved_fingerprint = decoded.fingerprint;
            tab.recovery_pending_save = false;
            tab.encoding = decoded.encoding;
            tab.line_ending = decoded.line_ending;
            tab.indentation = if self.detect_indentation {
                tab.buffer.detect_indentation().unwrap_or(tab.indentation)
            } else {
                tab.indentation
            };
            tab.highlights = None;
            tab.sticky_headers_cache = None;
            tab.syntax = DocumentSyntax::new();
            tab.diagnostics.clear();
            tab.inlay_hints.clear();
            tab.inlay_revision = None;
            tab.schema_diagnostics.clear();
            tab.schema_revision = None;
            tab.lsp_revision = None;
            self.editor_groups.for_each_view_mut(|_, view| {
                if view.document == index {
                    view.selection_state
                        .remap(&outcome.positions, outcome.len_chars);
                    view.scroll_line = view.scroll_line.min(line_count.saturating_sub(1));
                }
            });
        }
        self.register_lsp_active();
        self.refresh_scm_async();
    }
}

#[cfg(test)]
mod highlight_tests {
    use super::*;

    fn spans(app: &App, line: usize) -> Vec<graphite_syntax::Span> {
        let document = app.active_document();
        super::super::drawing_helpers::spans_for(&app.documents[document].highlights, line).to_vec()
    }

    #[test]
    fn only_the_rows_on_screen_are_highlighted_until_they_are_shown() {
        let dir = crate::test_support::TempDir::new();
        let body = "    let value = compute(1, \"text\"); // note\n".repeat(3_000);
        let path = dir.path().join("long.rs");
        std::fs::write(&path, format!("fn main() {{\n{body}}}\n")).unwrap();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.open_file(path);
        let reference = {
            let tab = &app.documents[app.active_document()];
            graphite_syntax::IncrementalHighlighter::new().highlight_rope(
                Language::Rust,
                tab.buffer.rope(),
                None,
            )
        };
        // A window 40 lines tall.
        app.viewport_metrics = Some((1000.0, 800.0, 20.0, 9.0));
        app.refresh_highlights();
        assert_eq!(spans(&app, 10), reference[10], "a row on screen");
        assert!(spans(&app, 2_900).is_empty(), "a row far below waits");

        app.editor_groups.active_view_mut().scroll_line = 2_890;
        app.refresh_highlights();
        assert_eq!(
            spans(&app, 2_900),
            reference[2_900],
            "shown once scrolled to"
        );

        // An edit on screen highlights again without the rest of the function.
        app.editor_mut().set_cursor_line_col(2_900, 8);
        app.editor_mut().insert("x");
        app.refresh_highlights();
        let edited = {
            let tab = &app.documents[app.active_document()];
            graphite_syntax::IncrementalHighlighter::new().highlight_rope(
                Language::Rust,
                tab.buffer.rope(),
                None,
            )
        };
        assert_eq!(spans(&app, 2_900), edited[2_900]);
        assert!(
            spans(&app, 1_000).is_empty(),
            "rows never shown stay waiting"
        );
    }
}
