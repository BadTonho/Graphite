use super::editor_groups::GroupRect;
use super::*;

pub(crate) fn tab_label(tab: &Document, translator: &graphite_i18n::Translator) -> String {
    let name = tab
        .buffer
        .path()
        .and_then(|path| path.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .or_else(|| {
            tab.recovery_label.as_ref().map(|label| {
                translator.format("drafts.recovered_tab", &[("name", &label.as_str())])
            })
        })
        .unwrap_or_else(|| {
            let key = match tab
                .notebook
                .as_deref()
                .and_then(crate::notebook::Session::interactive)
                .map(|state| state.kind)
            {
                Some(crate::notebook::InteractiveKind::Window) => "notebook.interactive.title",
                Some(crate::notebook::InteractiveKind::Repl) => "notebook.repl.title",
                None => "common.untitled",
            };
            translator.text(key).to_owned()
        });
    format!(" {}{} ", name, if tab.is_dirty() { " ●" } else { "" })
}

/// Width of the close (×) area at the right end of a tab, in character cells.
const CLOSE_AREA_CELLS: f32 = 2.2;

pub(crate) fn tab_width(
    tab: &Document,
    char_width: f32,
    translator: &graphite_i18n::Translator,
) -> f32 {
    tab_label(tab, translator).chars().count() as f32 * char_width * 1.8
        + char_width * 2.6
        + char_width * CLOSE_AREA_CELLS
}

/// The close area of a tab that starts at `tab_x` and is `width` wide: `(left, right)`.
pub(crate) fn tab_close_area(tab_x: f32, width: f32, char_width: f32) -> (f32, f32) {
    let right = tab_x + width;
    (right - char_width * CLOSE_AREA_CELLS, right)
}

impl App {
    pub(crate) fn draw_editor_groups(
        &mut self,
        r: &mut Renderer,
        rects: &[GroupRect],
        lh: f32,
        cw: f32,
    ) {
        self.sync_active_folds();
        self.sync_active_preview();
        for rect in rects {
            let (views, active) = self
                .editor_groups
                .views(rect.id)
                .expect("layout group exists");
            let views = views.to_vec();
            let view = &views[active];
            let Some(document) = self.resolve_document(view.document) else {
                continue;
            };
            self.refresh_document_highlights(document);
            self.refresh_notebook(document);
            let sticky_headers = self.sticky_headers_for(document, view.scroll_line);
            let sticky_focus = self.sticky_focus_index(view.id, view.scroll_line);
            let tab = &self.documents[document];
            let buffer = &tab.buffer;
            let gutter = buffer.len_lines().to_string().len().max(3) as f32 * cw + PAD * 2.0;
            let text_left = rect.x + gutter + PAD;
            let minimap_width = if self.view_preferences.minimap_visible {
                72.0_f32.min(rect.width * 0.22)
            } else {
                0.0
            };
            let right = rect.x + rect.width - minimap_width;
            let bottom = rect.y + rect.height;
            // Text scrolls sideways under the line-number column, so it is drawn clipped to the
            // area right of it; the column's own items use the full clip.
            let wrapped = self.view_wraps(view);
            let scrolled_columns = if wrapped { 0 } else { view.scroll_col };
            let text_x = text_left - scrolled_columns as f32 * cw;
            let full_clip = [rect.x, rect.y, right, bottom];
            let text_clip = [text_left, rect.y, right, bottom];
            let sticky_height = sticky_headers.len() as f32 * lh;
            let tab_height = self.editor_tab_strip_height(lh);
            let breadcrumb_height = if self.view_preferences.breadcrumbs_visible && !self.zen_mode {
                lh
            } else {
                0.0
            };
            let body_y = rect.y + tab_height + sticky_height + breadcrumb_height;
            let body_height =
                (rect.height - tab_height - sticky_height - breadcrumb_height).max(0.0);
            r.set_clip(Some([rect.x, rect.y, right, bottom]));
            r.draw_rect(
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                rgb(Theme::color(Theme::BG, 0xffffff)),
            );
            r.draw_rect(
                rect.x,
                rect.y,
                1.0,
                rect.height,
                rgb(Theme::color(Theme::DIM, 0x616161)),
            );
            let mut x = rect.x;
            if tab_height > 0.0 {
                let detail_active_here = self
                    .plugins
                    .active_graphite_detail
                    .as_ref()
                    .is_some_and(|(group, _)| *group == rect.id)
                    || self
                        .plugins
                        .active_installed_detail
                        .as_ref()
                        .is_some_and(|(group, _)| *group == rect.id);
                for (index, view) in views.iter().enumerate() {
                    let tab = &self.documents[self
                        .resolve_document(view.document)
                        .expect("view document exists")];
                    let width = tab_width(tab, cw, &self.translator);
                    let color = if index == active && !detail_active_here {
                        Theme::color(Theme::ACTIVE_ROW, 0xd6ebff)
                    } else {
                        Theme::color(Theme::SIDEBAR, 0xf3f3f3)
                    };
                    r.draw_rect(x, rect.y, width, lh * 1.5, rgb(color));
                    let icon = tab
                        .buffer
                        .path()
                        .map(crate::icon_theme::for_path)
                        .unwrap_or_else(|| crate::icon_theme::for_entry("", false, false, false));
                    let icon_size = (lh * 0.8).round();
                    crate::icon_theme::draw(
                        r,
                        &icon,
                        x + PAD,
                        rect.y + (lh * 1.5 - icon_size) * 0.5,
                        icon_size,
                        |color| color,
                    );
                    let label_color = if view.preview_revision.is_some() {
                        Theme::color(Theme::DIM, 0x858585)
                    } else {
                        Theme::color(Theme::TEXT, 0x1e1e1e)
                    };
                    r.draw_text(
                        &tab_label(tab, &self.translator),
                        x + PAD + lh,
                        rect.y + lh * 0.25,
                        rgb(label_color),
                    );
                    let (close_left, close_right) = tab_close_area(x, width, cw);
                    let hovered = self.mouse.x as f32 >= close_left
                        && (self.mouse.x as f32) < close_right
                        && self.mouse.y as f32 >= rect.y
                        && (self.mouse.y as f32) < rect.y + lh * 1.5;
                    if hovered {
                        r.draw_rect(
                            close_left + cw * 0.2,
                            rect.y + lh * 0.2,
                            cw * (CLOSE_AREA_CELLS - 0.4),
                            lh * 1.1,
                            rgb(Theme::color(Theme::DIM, 0x5a5a5a)),
                        );
                    }
                    r.draw_text(
                        "×",
                        close_left + cw * 0.6,
                        rect.y + lh * 0.25,
                        rgb(Theme::color(Theme::TEXT, 0x1e1e1e)),
                    );
                    if view.pinned {
                        r.draw_rect(x, rect.y, width, 2.0, rgb(0x0078d4));
                    }
                    x += width;
                }
                self.draw_graphite_detail_tabs(r, rect.id, &mut x, rect.y, lh, cw);
                self.draw_installed_detail_tabs(r, rect.id, &mut x, rect.y, lh, cw);
            }
            if self
                .plugins
                .active_graphite_detail
                .as_ref()
                .is_some_and(|(group, _)| *group == rect.id)
            {
                self.draw_graphite_detail_page(r, *rect, lh, cw);
                r.set_clip(None);
                continue;
            }
            if self
                .plugins
                .active_installed_detail
                .as_ref()
                .is_some_and(|(group, _)| *group == rect.id)
            {
                self.draw_installed_detail_page(r, *rect, lh, cw);
                r.set_clip(None);
                continue;
            }
            if let Some(editor) = self.custom_editor_state(document) {
                // The extension's page is a native overlay over the body of the group.
                if !editor.ready {
                    r.draw_text(
                        &self.tf("custom_editor.opening", &[("editor", &editor.display_name)]),
                        rect.x + PAD,
                        rect.y + tab_height + lh,
                        rgb(Theme::color(Theme::DIM, 0x858585)),
                    );
                }
                r.set_clip(None);
                continue;
            }
            if self.documents[document].notebook.is_some() {
                self.draw_notebook(r, *rect, tab_height, lh, cw, document);
                r.set_clip(None);
                continue;
            }
            // The native chrome shows the breadcrumbs itself, on the line left for them.
            if self.view_preferences.breadcrumbs_visible
                && !self.zen_mode
                && !self.vitral_chrome_active
            {
                let mut breadcrumb = buffer
                    .path()
                    .map(|path| {
                        path.strip_prefix(self.tree.root_for(path))
                            .unwrap_or(path)
                            .to_string_lossy()
                            .replace('\\', " / ")
                    })
                    .unwrap_or_else(|| self.t("common.untitled").to_owned());
                if tab.language.is_some() {
                    let cursor = view
                        .selection_state
                        .selections()
                        .first()
                        .map(|selection| selection.head)
                        .unwrap_or_default()
                        .min(buffer.len_chars());
                    let line = buffer.rope().char_to_line(cursor);
                    // The tree the highlighter keeps is current: this frame refreshed it above.
                    let scopes = tab
                        .highlighter
                        .enclosing_scopes(buffer.rope(), line)
                        .unwrap_or_default();
                    if let Some(symbol) = scopes.last() {
                        breadcrumb.push_str("  ›  ");
                        breadcrumb.push_str(&symbol.text);
                    }
                }
                r.draw_text(
                    &breadcrumb,
                    rect.x + PAD,
                    rect.y + tab_height,
                    rgb(Theme::color(Theme::DIM, 0x858585)),
                );
            }
            let primary = view
                .selection_state
                .selections()
                .first()
                .copied()
                .unwrap_or_default();
            let cursor = primary.head.min(buffer.len_chars());
            let cur_line = buffer.rope().char_to_line(cursor);
            // A single caret highlights its line; a selection already marks what it covers.
            let highlight_current_line = primary.anchor == primary.head;
            let chrome = super::drawing_helpers::editor_chrome();
            let visible = ((body_height / lh) as usize).max(1);
            let mut bracket_match_cells = Vec::new();
            if let Some((a, b)) = graphite_text::matching_bracket(buffer.rope(), cursor) {
                for index in [a, b] {
                    let line = buffer.rope().char_to_line(index);
                    bracket_match_cells.push((line, index - buffer.line_start_char(line)));
                }
            }
            for x in super::layout::ruler_positions(&self.rulers, text_x, cw, right) {
                r.draw_rect(
                    x,
                    body_y,
                    1.0,
                    body_height,
                    rgb(Theme::color(0x404040, 0xdddddd)),
                );
            }
            // The line-number column has its own tone and a thin line against the text, and a
            // thin line closes the tab strip, so the file reads as a surface of its own.
            r.draw_rect(rect.x, body_y, gutter, body_height, rgb(chrome.gutter));
            r.draw_rect(
                text_left - 1.0,
                body_y,
                1.0,
                body_height,
                rgb(chrome.gutter_border),
            );
            if tab_height > 0.0 {
                r.draw_rect(
                    rect.x,
                    rect.y + tab_height,
                    rect.width,
                    1.0,
                    rgb(chrome.tab_border),
                );
            }
            if wrapped {
                let mut body_rect = *rect;
                body_rect.y = body_y;
                body_rect.height = body_height;
                self.draw_wrapped_view(r, body_rect, view, text_x, gutter, visible, lh, cw);
                draw_sticky_headers(
                    r,
                    *rect,
                    &sticky_headers,
                    sticky_focus,
                    text_x,
                    tab_height,
                    lh,
                    cw,
                );
                continue;
            }
            let decoration_uri = buffer.path().and_then(|path| self.decoration_uri(path));
            let folds = super::fold_commands::effective_folds(view, buffer.revision());
            let fold_hidden = super::folding::hidden_ranges(
                buffer,
                folds,
                tab.indentation.tab_size,
                super::fold_commands::region_source(view, tab),
            );
            let lines =
                super::folding::visible_lines(buffer, &fold_hidden, view.scroll_line, visible);
            // Bracket colors for the lines shown, which may reach past folded regions, scanned
            // from the nearest remembered depth above them.
            // A view scrolled into a fold starts at the line that owns it, above the scroll line.
            let first_shown = lines.iter().min().copied().unwrap_or(view.scroll_line);
            let after_shown = lines.iter().max().map_or(view.scroll_line, |line| line + 1);
            let levels_end = if after_shown < buffer.len_lines() {
                buffer.line_start_char(after_shown)
            } else {
                buffer.len_chars()
            };
            let bracket_levels =
                tab.bracket_depths
                    .borrow_mut()
                    .levels(buffer, first_shown, levels_end);
            let rows = super::lens_rows::body_rows(&lines, visible, |line| {
                decoration_uri
                    .as_deref()
                    .is_some_and(|uri| self.code_lens_text(uri, line).is_some())
            });
            r.set_clip(Some(text_clip));
            for (row, body_row) in rows.iter().enumerate() {
                let y = body_y + row as f32 * lh;
                let line = match *body_row {
                    super::lens_rows::BodyRow::Lens(line) => {
                        // The lenses of the next row's line, in the line's indentation.
                        let text = buffer.line(line);
                        let indent = text
                            .chars()
                            .take_while(|c| c.is_whitespace() && *c != '\n')
                            .count();
                        if let Some(lens) = decoration_uri
                            .as_deref()
                            .and_then(|uri| self.code_lens_text(uri, line))
                        {
                            r.draw_text(
                                &lens,
                                text_x + indent as f32 * cw,
                                y,
                                rgb(Theme::color(Theme::DIM, 0x858585)),
                            );
                        }
                        continue;
                    }
                    super::lens_rows::BodyRow::Line(line) => line,
                };
                if highlight_current_line && line == cur_line {
                    r.draw_rect(
                        text_left,
                        y,
                        (right - text_left).max(0.0),
                        lh,
                        rgb(chrome.current_line),
                    );
                }
                let text = buffer.line(line);
                let line_start = buffer.line_start_char(line);
                let line_end = line_start + text.trim_end_matches(['\r', '\n']).chars().count();
                let first_bracket =
                    bracket_levels.partition_point(|(index, _)| *index < line_start);
                let bracket_overlays: Vec<(usize, graphite_syntax::Class)> = bracket_levels
                    [first_bracket..]
                    .iter()
                    .take_while(|(index, _)| *index < line_end)
                    .map(|&(index, level)| {
                        (
                            index - line_start,
                            super::drawing_helpers::bracket_class(level),
                        )
                    })
                    .collect();
                if let Some(uri) = &decoration_uri {
                    r.set_clip(Some(full_clip));
                    self.draw_gutter_icons(r, uri, line, rect.x, y, lh);
                    r.set_clip(Some(text_clip));
                    self.draw_line_decorations(
                        r,
                        super::decoration_drawing::DecorationLayer::Under,
                        uri,
                        line,
                        &text,
                        tab.indentation.tab_size,
                        (text_x, y, cw, lh, right),
                    );
                }
                r.set_clip(Some(full_clip));
                self.draw_debug_and_test_gutter(r, buffer.path(), line, rect.x, y, lh);
                r.set_clip(Some(text_clip));
                for selection in &view.selection_state.selections() {
                    let start = selection.anchor.min(selection.head).max(line_start);
                    let end = selection.anchor.max(selection.head).min(line_end);
                    if start < end {
                        let prefix: String = text.chars().take(start - line_start).collect();
                        let selected: String = text
                            .chars()
                            .skip(start - line_start)
                            .take(end - start)
                            .collect();
                        let a = display_line(&prefix, tab.indentation.tab_size)
                            .chars()
                            .count();
                        let b = display_line(&selected, tab.indentation.tab_size)
                            .chars()
                            .count();
                        r.draw_rect(text_x + a as f32 * cw, y, b as f32 * cw, lh, rgb(0x264f78));
                    }
                }
                let color = if line == cur_line {
                    Theme::color(Theme::TEXT, 0x1e1e1e)
                } else {
                    Theme::color(Theme::DIM, 0x616161)
                };
                r.set_clip(Some(full_clip));
                if tab
                    .diagnostics
                    .iter()
                    .chain(&tab.schema_diagnostics)
                    .any(|d| d.range.start.line as usize == line)
                {
                    r.draw_rect(rect.x + 10.0, y + lh * 0.3, 5.0, 5.0, rgb(0xf14c4c));
                }
                if let Some(path) = buffer.path() {
                    let relative = path
                        .strip_prefix(self.tree.root_for(path))
                        .unwrap_or(path)
                        .to_string_lossy()
                        .replace('\\', "/");
                    if let Some(change) = self
                        .scm
                        .snapshot
                        .line_changes
                        .get(Path::new(&relative))
                        .and_then(|lines| {
                            lines.iter().find(|(changed_line, _)| *changed_line == line)
                        })
                        .map(|(_, change)| *change)
                    {
                        let color = match change {
                            crate::scm::LineChange::Added => 0x2da44e,
                            crate::scm::LineChange::Modified => 0x0969da,
                            crate::scm::LineChange::Deleted => 0xcf222e,
                        };
                        r.draw_rect(rect.x + 2.0, y, 4.0, lh, rgb(color));
                    }
                }
                r.draw_text(
                    &format!(
                        "{:>width$}",
                        line + 1,
                        width = ((gutter - PAD * 2.0) / cw) as usize
                    ),
                    rect.x + PAD,
                    y,
                    rgb(color),
                );
                r.set_clip(Some(text_clip));
                for column in
                    super::drawing_helpers::indent_guide_columns(&text, tab.indentation.tab_size)
                {
                    r.draw_rect(
                        text_x + column as f32 * cw,
                        y,
                        1.0,
                        lh,
                        rgb(Theme::color(0x404040, 0xdddddd)),
                    );
                }
                if folds.binary_search(&line).is_ok() {
                    let width = display_line(
                        text.trim_end_matches(['\r', '\n']),
                        tab.indentation.tab_size,
                    )
                    .chars()
                    .count();
                    r.draw_text(
                        " …",
                        text_x + width as f32 * cw,
                        y,
                        rgb(Theme::color(Theme::DIM, 0x858585)),
                    );
                }
                for &(match_line, column) in &bracket_match_cells {
                    if match_line == line {
                        let prefix: String = text.chars().take(column).collect();
                        let x = display_line(&prefix, tab.indentation.tab_size)
                            .chars()
                            .count();
                        r.draw_rect(
                            text_x + x as f32 * cw,
                            y,
                            cw,
                            lh,
                            rgb(Theme::color(0xc8d8f0, 0x3a3d41)),
                        );
                    }
                }
                let semantic = decoration_uri
                    .as_deref()
                    .map(|uri| self.semantic_spans(uri, buffer.revision(), line, &text))
                    .unwrap_or_default();
                let layered;
                let syntax = if semantic.is_empty() {
                    spans_for(&tab.highlights, line)
                } else {
                    layered = super::drawing_helpers::overlay_spans(
                        &text,
                        spans_for(&tab.highlights, line),
                        &semantic,
                    );
                    &layered
                };
                let merged =
                    super::drawing_helpers::overlay_classes(&text, syntax, &bracket_overlays);
                draw_code_line(r, &text, &merged, text_x, y, cw, tab.indentation.tab_size);
                if let Some(uri) = &decoration_uri {
                    self.draw_line_decorations(
                        r,
                        super::decoration_drawing::DecorationLayer::Over,
                        uri,
                        line,
                        &text,
                        tab.indentation.tab_size,
                        (text_x, y, cw, lh, right),
                    );
                }
                if self.view_preferences.whitespace != config::WhitespaceRendering::None {
                    if let Some(uri) = &decoration_uri {
                        self.draw_debug_inline_value(
                            r,
                            uri,
                            buffer.revision(),
                            line,
                            &text,
                            tab.indentation.tab_size,
                            (text_x, y, cw),
                        );
                    }
                    draw_whitespace_markers(
                        r,
                        &text,
                        line_start,
                        &view.selection_state.selections(),
                        text_x,
                        y,
                        cw,
                        tab.indentation.tab_size,
                        self.view_preferences.whitespace,
                    );
                }
                if self.view_preferences.control_characters {
                    draw_control_characters(r, &text, text_x, y, cw, tab.indentation.tab_size);
                }
                super::drawing_helpers::draw_line_diagnostic_squiggles(
                    r,
                    &tab.diagnostics,
                    &tab.schema_diagnostics,
                    &text,
                    line,
                    0,
                    text.trim_end_matches(['\r', '\n']).chars().count(),
                    text_x,
                    y,
                    cw,
                    lh,
                    tab.indentation.tab_size,
                );
                if tab.inlay_revision == Some(buffer.revision()) {
                    for hint in tab
                        .inlay_hints
                        .iter()
                        .filter(|hint| hint.position.line as usize == line)
                    {
                        let column = super::drawing_helpers::utf16_column_to_chars(
                            &text,
                            hint.position.character,
                        );
                        let prefix = text.chars().take(column).collect::<String>();
                        let x = text_x
                            + display_line(&prefix, tab.indentation.tab_size)
                                .chars()
                                .count() as f32
                                * cw;
                        let label = match &hint.label {
                            lsp_types::InlayHintLabel::String(value) => value.clone(),
                            lsp_types::InlayHintLabel::LabelParts(parts) => parts
                                .iter()
                                .map(|part| part.value.as_str())
                                .collect::<String>(),
                        };
                        let padding = if hint.padding_left.unwrap_or(false) {
                            " "
                        } else {
                            ""
                        };
                        let right_padding = if hint.padding_right.unwrap_or(false) {
                            " "
                        } else {
                            ""
                        };
                        r.draw_text(
                            &format!("{padding}{label}{right_padding}"),
                            x,
                            y,
                            rgb(Theme::color(Theme::DIM, 0x858585)),
                        );
                    }
                }
            }
            for selection in &view.selection_state.selections() {
                let head = selection.head.min(buffer.len_chars());
                let line = buffer.rope().char_to_line(head);
                let Some(row) = rows
                    .iter()
                    .position(|shown| *shown == super::lens_rows::BodyRow::Line(line))
                else {
                    continue;
                };
                let prefix: String = buffer
                    .line(line)
                    .chars()
                    .take(head - buffer.line_start_char(line))
                    .collect();
                let column = display_line(&prefix, tab.indentation.tab_size)
                    .chars()
                    .count();
                let x = text_x + column as f32 * cw;
                let y = body_y + row as f32 * lh;
                r.draw_rect(x, y, 2.0, lh, rgb(Theme::color(Theme::CURSOR, 0x202020)));
                if rect.id == self.editor_groups.focused()
                    && *selection == primary
                    && !self.editor_groups.active_view_mut().ime_preedit.is_empty()
                    && self.local_search.is_none()
                    && self.quick_open.is_none()
                    && self.search_query.is_none()
                    && self.snippet_query.is_none()
                    && !self.terminal_focused
                {
                    r.draw_text(
                        &self.editor_groups.active_view_mut().ime_preedit,
                        x,
                        y,
                        rgb(Theme::color(Theme::TEXT, 0x1e1e1e)),
                    );
                    r.draw_rect(
                        x,
                        y + lh - 2.0,
                        self.editor_groups
                            .active_view_mut()
                            .ime_preedit
                            .chars()
                            .count() as f32
                            * cw,
                        1.0,
                        rgb(Theme::color(Theme::CURSOR, 0x202020)),
                    );
                }
            }
            r.set_clip(Some(full_clip));
            draw_sticky_headers(
                r,
                *rect,
                &sticky_headers,
                sticky_focus,
                text_left,
                tab_height,
                lh,
                cw,
            );
            if let Some(uri) = &decoration_uri {
                self.draw_overview_ruler(
                    r,
                    uri,
                    buffer.len_lines(),
                    rect.x + rect.width,
                    rect.y + tab_height,
                    rect.height - tab_height,
                );
            }
            if minimap_width > 0.0 {
                let x = rect.x + rect.width - minimap_width;
                r.draw_rect(
                    x,
                    rect.y + tab_height,
                    minimap_width,
                    (rect.height - tab_height).max(0.0),
                    rgb(Theme::color(Theme::SIDEBAR, 0x252526)),
                );
                r.draw_rect(
                    x,
                    rect.y + tab_height,
                    1.0,
                    (rect.height - tab_height).max(0.0),
                    rgb(Theme::color(Theme::DIM, 0x454545)),
                );
                let lines = buffer.len_lines().max(1);
                let pixels = (rect.height - tab_height).max(1.0);
                for line in 0..lines.min(600) {
                    let source = buffer.line(line);
                    if source.trim().is_empty() {
                        continue;
                    }
                    let y = rect.y + tab_height + line as f32 / lines as f32 * pixels;
                    let length =
                        source.chars().count().min(30) as f32 / 30.0 * (minimap_width - 8.0);
                    r.draw_rect(
                        x + 4.0,
                        y,
                        length.max(1.0),
                        1.5,
                        rgb(Theme::color(Theme::DIM, 0x858585)),
                    );
                }
                let marker_y =
                    rect.y + tab_height + view.scroll_line as f32 / lines as f32 * pixels;
                r.draw_rect(
                    x + 1.0,
                    marker_y,
                    minimap_width - 2.0,
                    (visible as f32 / lines as f32 * pixels).max(4.0),
                    rgb(Theme::color(Theme::STATUS, 0x007acc)),
                );
            }
        }
        r.set_clip(None);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_whitespace_markers(
    renderer: &mut Renderer,
    text: &str,
    line_start: usize,
    selections: &[graphite_text::Selection],
    x: f32,
    y: f32,
    cw: f32,
    tab_size: usize,
    mode: config::WhitespaceRendering,
) {
    let boundary = text.trim_end_matches(['\r', '\n']).chars().count();
    for (index, ch) in text.trim_end_matches(['\r', '\n']).chars().enumerate() {
        let visible = match mode {
            config::WhitespaceRendering::None => false,
            config::WhitespaceRendering::All => ch == ' ' || ch == '\t',
            config::WhitespaceRendering::Boundary => {
                ch == ' ' && (index == 0 || index + 1 == boundary)
            }
            config::WhitespaceRendering::Selection => {
                ch == ' '
                    && selections.iter().any(|selection| {
                        let start = selection.anchor.min(selection.head);
                        let end = selection.anchor.max(selection.head);
                        (line_start + index) >= start && (line_start + index) < end
                    })
            }
        };
        if visible {
            let display_column =
                display_line(&text.chars().take(index).collect::<String>(), tab_size)
                    .chars()
                    .count();
            renderer.draw_text(
                if ch == '\t' { "→" } else { "·" },
                x + display_column as f32 * cw,
                y,
                rgb(Theme::color(Theme::DIM, 0x858585)),
            );
        }
    }
}

fn draw_control_characters(
    renderer: &mut Renderer,
    text: &str,
    x: f32,
    y: f32,
    cw: f32,
    tab_size: usize,
) {
    for (index, ch) in text.trim_end_matches(['\r', '\n']).chars().enumerate() {
        if ch.is_control() && ch != '\t' {
            let symbol = char::from_u32(0x2400 + ch as u32).unwrap_or('�');
            let column = display_line(&text.chars().take(index).collect::<String>(), tab_size)
                .chars()
                .count();
            renderer.draw_text(
                &symbol.to_string(),
                x + column as f32 * cw,
                y,
                rgb(Theme::color(Theme::DIM, 0x858585)),
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_sticky_headers(
    renderer: &mut Renderer,
    rect: GroupRect,
    headers: &[graphite_syntax::ScopeHeader],
    focused: Option<usize>,
    text_x: f32,
    tab_height: f32,
    line_height: f32,
    _cell_width: f32,
) {
    if headers.is_empty() {
        return;
    }
    renderer.draw_rect(
        rect.x,
        rect.y + tab_height,
        rect.width,
        headers.len() as f32 * line_height,
        rgb(Theme::color(Theme::SIDEBAR, 0xf3f3f3)),
    );
    for (index, header) in headers.iter().enumerate() {
        let y = rect.y + tab_height + line_height * index as f32;
        if focused == Some(index) {
            renderer.draw_rect(
                rect.x,
                y,
                rect.width,
                line_height,
                rgb(Theme::color(Theme::ACTIVE_ROW, 0xd6ebff)),
            );
        }
        renderer.draw_text(
            &format!("{:>3}", header.line + 1),
            rect.x + PAD,
            y,
            rgb(Theme::color(Theme::DIM, 0x858585)),
        );
        renderer.draw_text(
            &header.text,
            text_x,
            y,
            rgb(Theme::color(Theme::TEXT, 0x1e1e1e)),
        );
    }
}

impl App {
    /// The editor tabs of every group and their close buttons, for the native chrome.
    pub(crate) fn editor_tab_regions(
        &self,
        sink: &mut crate::app::window::surface_regions::RegionSink,
        width: f32,
        height: f32,
        lh: f32,
        cw: f32,
    ) {
        use crate::app::window::surface_regions::SurfaceRole;
        let strip = self.editor_tab_strip_height(lh);
        if strip <= 0.0 {
            return;
        }
        for rect in self.group_rectangles(width, height, lh) {
            let Some((views, active)) = self.editor_groups.views(rect.id) else {
                continue;
            };
            let detail_here = |active: &Option<(u64, _)>| {
                active.as_ref().is_some_and(|(group, _)| *group == rect.id)
            };
            let detail = detail_here(&self.plugins.active_graphite_detail)
                || detail_here(&self.plugins.active_installed_detail);
            let right = rect.x + rect.width;
            let mut x = rect.x;
            for (index, view) in views.iter().enumerate() {
                let Some(document) = self.resolve_document(view.document) else {
                    continue;
                };
                let tab = &self.documents[document];
                let tab_w = tab_width(tab, cw, &self.translator);
                if x >= right {
                    break;
                }
                let visible = tab_w.min(right - x);
                let name = tab_label(tab, &self.translator)
                    .trim()
                    .trim_end_matches('●')
                    .trim()
                    .to_owned();
                let label = if tab.is_dirty() {
                    format!("{name}, {}", self.t("editor.tab.modified"))
                } else {
                    name.clone()
                };
                let (close_left, close_right) = tab_close_area(x, tab_w, cw);
                let tab_height = lh * 1.5;
                sink.add_at(
                    (x, rect.y, (close_left - x).min(visible), tab_height),
                    SurfaceRole::Tab {
                        selected: index == active && !detail,
                    },
                    label,
                    (x + (close_left - x) * 0.5, rect.y + tab_height * 0.5),
                );
                if close_right <= right {
                    sink.add(
                        (close_left, rect.y, close_right - close_left, tab_height),
                        SurfaceRole::Button,
                        self.tf("editor.tab.close", &[("name", &name)]),
                    );
                }
                x += tab_w;
            }
        }
    }
}

#[cfg(test)]
mod close_button_tests {
    use super::*;

    #[test]
    fn close_area_sits_at_the_right_end_of_each_tab() {
        let (left, right) = tab_close_area(100.0, 200.0, 10.0);
        assert_eq!(right, 300.0);
        assert_eq!(left, 300.0 - 22.0);
        assert!(left > 100.0);
    }

    #[test]
    fn closing_an_inactive_tab_closes_only_that_tab() {
        let dir = crate::test_support::TempDir::new();
        let first = dir.path().join("first.txt");
        let second = dir.path().join("second.txt");
        std::fs::write(&first, "1").unwrap();
        std::fs::write(&second, "2").unwrap();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.open_file(first.clone());
        app.open_file(second.clone());
        let group = app.editor_groups.focused();
        let views = app.editor_groups.views(group).unwrap().0.to_vec();
        assert_eq!(views.len(), 2);
        // Close the first tab while the second one is active.
        let first_view = views[0].id;
        app.close_editor_tab(first_view);
        let remaining = app.editor_groups.views(group).unwrap().0.to_vec();
        assert_eq!(remaining.len(), 1);
        assert_eq!(
            app.documents[app.resolve_document(remaining[0].document).unwrap()]
                .buffer
                .path(),
            Some(second.as_path())
        );
    }
}
