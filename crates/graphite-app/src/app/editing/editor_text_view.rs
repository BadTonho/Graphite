//! The text of the focused editor as screen readers see it: the lines on screen, with the
//! caret, the selection and where each character is drawn.
//!
//! The editor's text engine draws its text itself on the workbench surface, so the surface
//! describes it with [`TextContent`]. Only the lines on screen are described: the caret moves
//! the view, so the lines a reader reaches are always among them. Requests from assistive
//! technologies, such as moving the selection or dictating text, come back as byte offsets
//! in that text and are turned into offsets in the document here.

use super::lens_rows::BodyRow;
use crate::app::App;
use vitral::core::Rect;
use vitral::view::{TextCharacter, TextContent, TextLine};

/// The focused editor, described for screen readers.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct EditorTextView {
    /// The editor and the file it shows.
    pub label: String,
    pub read_only: bool,
    pub content: TextContent,
    /// Where the caret is drawn, in logical pixels from the surface's top-left corner, for
    /// input methods to place their candidates next to it.
    pub caret: Option<Rect>,
    /// For each line of `content`, the character of the document it starts at.
    line_chars: Vec<usize>,
}

impl EditorTextView {
    /// The caret's rectangle in logical window coordinates: one pixel wide, a line high.
    fn caret_in_window(&self) -> Option<Rect> {
        let focus = self.content.focus;
        let line = self
            .content
            .lines
            .iter()
            .rfind(|line| line.range.start <= focus)?;
        let mut offset = line.range.start;
        let mut x = 0.0;
        for character in &line.characters {
            if offset >= focus {
                break;
            }
            offset += character.length;
            x = character.x + character.width;
        }
        Some(Rect::new(
            line.bounds.origin.x + x,
            line.bounds.origin.y,
            1.0,
            line.bounds.size.height,
        ))
    }

    /// The character of the document at byte `offset` of the described text.
    pub(crate) fn document_offset(&self, offset: usize) -> Option<usize> {
        let offset = offset.min(self.content.text.len());
        let index = self
            .content
            .lines
            .iter()
            .rposition(|line| line.range.start <= offset)?;
        let line = &self.content.lines[index];
        let text = self.content.text.get(line.range.clone())?;
        let within = offset.min(line.range.end) - line.range.start;
        let characters = text
            .char_indices()
            .take_while(|(byte, _)| *byte < within)
            .count();
        // A position inside the line break is the end of the line's text.
        let content = line_content(text).chars().count();
        Some(self.line_chars[index] + characters.min(content))
    }

    /// The byte of the described text at character `offset` of the document, kept inside the
    /// lines on screen.
    fn text_offset(&self, offset: usize) -> usize {
        let Some(index) = self.line_chars.iter().rposition(|&start| start <= offset) else {
            return 0;
        };
        let line = &self.content.lines[index];
        let text = &self.content.text[line.range.clone()];
        let content = line_content(text);
        let characters = offset - self.line_chars[index];
        let within = content
            .char_indices()
            .nth(characters)
            .map_or(content.len(), |(byte, _)| byte);
        line.range.start + within
    }
}

/// `text` without its line break.
pub(crate) fn line_content(text: &str) -> &str {
    text.strip_suffix("\r\n")
        .or_else(|| text.strip_suffix('\n'))
        .unwrap_or(text)
}

/// How wide each character of `line` is drawn, in columns, with tabs reaching the next stop.
fn character_columns(line: &str, tab_size: usize) -> Vec<(usize, usize)> {
    let tab_size = tab_size.max(1);
    let mut column = 0;
    line.chars()
        .map(|character| {
            let width = if character == '\t' {
                tab_size - column % tab_size
            } else {
                1
            };
            let start = column;
            column += width;
            (start, width)
        })
        .collect()
}

/// The indices of the characters of `line` that start a word.
fn word_starts(line: &str) -> Vec<usize> {
    let mut previous_word = false;
    line.chars()
        .enumerate()
        .filter_map(|(index, character)| {
            let word = character.is_alphanumeric() || character == '_';
            let start = word && !previous_word;
            previous_word = word;
            start.then_some(index)
        })
        .collect()
}

impl App {
    /// The focused editor, described for screen readers, while it shows a file's text.
    pub(crate) fn editor_text_view(&self) -> Option<EditorTextView> {
        if self.diff_view.is_some()
            || self.multi_diff.is_some()
            || self.merge_editor.is_some()
            || self.active_notebook().is_some()
            || self.focused_detail_tab()
        {
            return None;
        }
        let (width, height, lh, cw) = self.viewport_geometry()?;
        if lh <= 0.0 || cw <= 0.0 {
            return None;
        }
        let rect = self.focused_group_rect(width, height, lh);
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return None;
        }
        let document = self.resolve_document(self.editor_groups.active_view().document)?;
        let view = self.editor_groups.active_view();
        let tab = &self.documents[document];
        let buffer = &tab.buffer;
        let sticky = tab
            .sticky_headers_cache
            .as_ref()
            .filter(|(revision, line, _)| {
                self.view_preferences.sticky_scroll
                    && *revision == buffer.revision()
                    && *line == view.scroll_line
            })
            .map_or(0, |(_, line, headers)| {
                headers
                    .iter()
                    .filter(|header| header.line < *line)
                    .count()
                    .min(super::sticky_scroll::MAX_STICKY_HEADERS)
            });
        let breadcrumbs = if self.view_preferences.breadcrumbs_visible && !self.zen_mode {
            lh
        } else {
            0.0
        };
        let body_y = rect.y + self.editor_tab_strip_height(lh) + sticky as f32 * lh + breadcrumbs;
        let rows = ((rect.y + rect.height - body_y) / lh).ceil().max(0.0) as usize;
        let hidden = super::folding::hidden_ranges(
            buffer,
            super::fold_commands::effective_folds(view, buffer.revision()),
            tab.indentation.tab_size,
            super::fold_commands::region_source(view, tab),
        );
        let lines = super::folding::visible_lines(buffer, &hidden, view.scroll_line, rows);
        let body = self.body_rows_for_active(&lines, rows);

        let scale = self.sidebar_scale_factor.max(0.5);
        let (left, top) = self.vitral_surface_origin;
        let text_x = self.text_origin_x(rect, cw);
        let mut text = String::new();
        let mut content_lines = Vec::new();
        let mut line_chars = Vec::new();
        for (row, entry) in body.iter().enumerate() {
            let BodyRow::Line(line) = *entry else {
                continue;
            };
            if line >= buffer.len_lines() {
                break;
            }
            let source = buffer.line(line);
            let visible = line_content(&source);
            let start = text.len();
            text.push_str(&source);
            let columns = character_columns(visible, tab.indentation.tab_size);
            let mut characters: Vec<TextCharacter> = visible
                .chars()
                .zip(&columns)
                .map(|(character, &(column, span))| TextCharacter {
                    length: character.len_utf8(),
                    x: column as f32 * cw / scale,
                    width: span as f32 * cw / scale,
                })
                .collect();
            let end_column = columns.last().map_or(0, |(column, span)| column + span);
            let line_break = source.len() - visible.len();
            if line_break > 0 {
                characters.push(TextCharacter {
                    length: line_break,
                    x: end_column as f32 * cw / scale,
                    width: 0.0,
                });
            }
            let y = body_y + row as f32 * lh;
            content_lines.push(TextLine {
                range: start..text.len(),
                bounds: Rect::new(
                    left + text_x / scale,
                    top + y / scale,
                    (end_column as f32 * cw).max(cw) / scale,
                    lh / scale,
                ),
                characters,
                word_starts: word_starts(visible),
            });
            line_chars.push(buffer.line_start_char(line));
        }
        if content_lines.is_empty() {
            return None;
        }
        let name = super::group_drawing::tab_label(tab, &self.translator);
        let mut described = EditorTextView {
            label: self.tf("accessibility.editor_file", &[("name", &name.trim())]),
            read_only: buffer.is_read_only(),
            content: TextContent {
                text,
                anchor: 0,
                focus: 0,
                lines: content_lines,
            },
            caret: None,
            line_chars,
        };
        let selection = view
            .selection_state
            .selections()
            .first()
            .copied()
            .unwrap_or_default();
        described.content.anchor = described.text_offset(selection.anchor);
        described.content.focus = described.text_offset(selection.head);
        described.caret = described.caret_in_window().map(|caret| {
            Rect::new(
                caret.origin.x - left,
                caret.origin.y - top,
                caret.size.width,
                caret.size.height,
            )
        });
        Some(described)
    }

    /// Whether the focused group shows the details of an extension instead of a file.
    fn focused_detail_tab(&self) -> bool {
        let group = self.editor_groups.focused();
        self.plugins
            .active_graphite_detail
            .as_ref()
            .is_some_and(|(detail_group, _)| *detail_group == group)
            || self
                .plugins
                .active_installed_detail
                .as_ref()
                .is_some_and(|(detail_group, _)| *detail_group == group)
    }

    /// Moves the focused editor's selection to bytes `anchor`..`focus` of the text `view`
    /// describes.
    pub(crate) fn set_described_selection(
        &mut self,
        view: &EditorTextView,
        anchor: usize,
        focus: usize,
    ) {
        let (Some(anchor), Some(head)) =
            (view.document_offset(anchor), view.document_offset(focus))
        else {
            return;
        };
        self.assistive_edit(|app, target| {
            app.run_view_command_args(
                "graphite.editor.setSelection",
                target,
                serde_json::json!({"anchor":anchor,"head":head}),
            );
        });
    }

    /// Runs `edit` on the focused view, then shows the caret and tells the language server,
    /// as typing does.
    fn assistive_edit(&mut self, edit: impl FnOnce(&mut Self, graphite_text::ViewId)) {
        let before = self.editor_state();
        let target = self.editor_groups.active_view().id;
        edit(self, target);
        if before != self.editor_state() {
            self.reveal_cursor = true;
            self.invalidate_lsp_requests();
        }
        self.sync_lsp_active();
    }

    /// Types `text` over the focused editor's selection, as dictation does.
    pub(crate) fn replace_described_selection(&mut self, text: &str) {
        self.assistive_edit(|app, target| {
            app.run_view_command_args("type", target, serde_json::json!({"text":text}));
        });
    }

    /// Replaces the whole text of the focused editor.
    pub(crate) fn set_described_value(&mut self, text: &str) {
        self.assistive_edit(|app, target| {
            app.run_view_command_args(
                "graphite.editor.setValue",
                target,
                serde_json::json!({"text":text}),
            );
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app_with(text: &str) -> (crate::test_support::TempDir, App) {
        let dir = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 2.0;
        app.viewport_metrics = Some((2000.0, 1400.0, 40.0, 18.0));
        let path = dir.path().join("notes.txt");
        std::fs::write(&path, text).unwrap();
        app.open_file(path);
        (dir, app)
    }

    #[test]
    fn tabs_reach_the_next_stop_and_words_start_after_separators() {
        assert_eq!(
            character_columns("\tab\tc", 4),
            [(0, 4), (4, 1), (5, 1), (6, 2), (8, 1)]
        );
        assert_eq!(word_starts("let x_1 = foo(bar);"), [0, 4, 10, 14]);
    }

    #[test]
    fn the_lines_on_screen_are_described_with_the_caret_and_logical_bounds() {
        let (_dir, mut app) = app_with("héllo\nworld\n");
        app.run_ui_command_args(
            "graphite.editor.setSelection",
            serde_json::json!({"anchor":1,"head":8}),
        );
        let view = app.editor_text_view().expect("the editor is described");
        assert_eq!(view.content.text, "héllo\nworld\n");
        assert!(view.label.contains("notes.txt"));
        assert!(!view.read_only);
        // "h" is one byte and "é" two; character 8 is "r" of the second line.
        assert_eq!((view.content.anchor, view.content.focus), (1, 9));
        let first = &view.content.lines[0];
        assert_eq!(first.range, 0..7);
        assert_eq!(
            first.characters.len(),
            6,
            "five characters and the line break"
        );
        assert_eq!(first.characters[1].length, 2);
        assert_eq!(first.characters[1].x, 9.0, "18 physical pixels at scale 2");
        let second = &view.content.lines[1];
        assert_eq!(second.bounds.origin.y - first.bounds.origin.y, 20.0);
        // The caret is after "wo" of the second line, two cells of 9 logical pixels in.
        let caret = view.caret.expect("the caret is on screen");
        assert_eq!(caret.origin.x, second.bounds.origin.x + 18.0);
        assert_eq!(caret.origin.y, second.bounds.origin.y);
    }

    #[test]
    fn requests_in_bytes_of_the_described_text_select_the_document() {
        let (_dir, mut app) = app_with("héllo\nworld\n");
        let view = app.editor_text_view().unwrap();
        assert_eq!(view.document_offset(3), Some(2), "after \"hé\"");
        assert_eq!(
            view.document_offset(6),
            Some(5),
            "the line break is the line's end"
        );
        app.set_described_selection(&view, 7, 12);
        let selection = app.editor_groups.active_view().selection_state.selections()[0];
        assert_eq!((selection.anchor, selection.head), (6, 11));
        app.replace_described_selection("there");
        let document = app.active_document();
        assert_eq!(app.documents[document].buffer.text(), "héllo\nthere\n");
    }

    #[test]
    fn a_long_file_is_described_from_its_first_line_on_screen() {
        let text: String = (0..500).map(|line| format!("line {line}\n")).collect();
        let (_dir, mut app) = app_with(&text);
        app.editor_groups.active_view_mut().scroll_line = 100;
        let view = app.editor_text_view().unwrap();
        assert!(view.content.text.starts_with("line 100\n"));
        assert!(view.content.lines.len() < 60, "only the lines on screen");
        // The caret at the start of the file is kept at the first line described.
        assert_eq!(view.content.focus, 0);
    }
}
