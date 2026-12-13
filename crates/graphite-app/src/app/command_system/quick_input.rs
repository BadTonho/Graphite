//! The centered quick-input box shared by the command palette, the file picker and the symbol
//! pickers: one layout, one renderer and one mouse handler, so every picker looks and behaves
//! the same (clickable rows, hover highlight, wheel scrolling).

use super::go_menu::GoPickerKind;
use super::*;

/// Most rows the box shows at once.
pub(crate) const MAX_ROWS: usize = 8;

/// Where the box and its parts sit, in window pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct QuickInputLayout {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// Height of the input area above the rows.
    pub header: f32,
    pub row: f32,
    pub pad: f32,
}

impl QuickInputLayout {
    pub(crate) fn new(
        window_width: f32,
        top: f32,
        line_height: f32,
        scale: f32,
        rows: usize,
    ) -> Self {
        let scale = scale.max(0.5);
        let pad = 5.0 * scale;
        let width = (600.0 * scale).min((window_width - 16.0).max(0.0));
        let header = line_height * 1.5 + pad * 2.0;
        let row = line_height * 1.35;
        let rows = rows.min(MAX_ROWS);
        let list = if rows == 0 {
            0.0
        } else {
            rows as f32 * row + pad
        };
        Self {
            x: ((window_width - width) * 0.5).max(0.0),
            y: top + 2.0 * scale,
            width,
            height: header + list,
            header,
            row,
            pad,
        }
    }

    pub(crate) fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

/// First visible item so that `selected` stays on screen.
pub(crate) fn window_start(selected: usize, count: usize) -> usize {
    selected
        .saturating_sub(MAX_ROWS - 1)
        .min(count.saturating_sub(MAX_ROWS))
}

pub(crate) struct QuickInputRow {
    pub title: String,
    /// Dimmed text aligned to the right: a shortcut, a source or a location.
    pub detail: String,
    pub enabled: bool,
    pub icon: Option<std::path::PathBuf>,
    /// The text screen readers announce for the row.
    pub accessible: String,
}

pub(crate) struct QuickInputModel {
    pub prefix: String,
    pub placeholder: String,
    pub masked: bool,
    pub rows: Vec<QuickInputRow>,
    /// Selected row among `rows`.
    pub selected: Option<usize>,
    /// Shown instead of the rows when there are none.
    pub message: Option<String>,
}

impl QuickInputModel {
    /// Rows the box must make room for.
    pub(crate) fn layout_rows(&self) -> usize {
        if self.rows.is_empty() {
            usize::from(self.message.is_some())
        } else {
            self.rows.len()
        }
    }
}

impl App {
    pub(crate) fn quick_input_open(&self) -> bool {
        self.command_palette.is_some()
            || self.go_picker.is_some()
            || self.quick_open.is_some()
            || self.branch_picker
    }

    /// The selected item and the number of items of the open picker.
    fn quick_input_state(&self) -> Option<(usize, usize)> {
        if let Some(palette) = &self.command_palette {
            let count = palette
                .items
                .iter()
                .filter(|item| command_palette::matches(item, &palette.query))
                .count();
            return Some((palette.selected, count));
        }
        if let Some(picker) = &self.go_picker {
            return Some((picker.selected, self.go_picker_rows().len()));
        }
        if self.branch_picker {
            return Some((self.branch_selected, self.branch_picker_entries().len()));
        }
        let quick = self.quick_open.as_ref()?;
        Some((quick.index, quick.paths.len()))
    }

    fn quick_input_set_selected(&mut self, index: usize) {
        if let Some(palette) = self.command_palette.as_mut() {
            palette.selected = index;
        } else if let Some(picker) = self.go_picker.as_mut() {
            picker.selected = index;
        } else if self.branch_picker {
            self.branch_selected = index;
        } else if let Some(quick) = self.quick_open.as_mut() {
            quick.index = index;
        }
    }

    pub(crate) fn quick_input_model(&self) -> Option<QuickInputModel> {
        if let Some(palette) = &self.command_palette {
            let matching: Vec<_> = palette
                .items
                .iter()
                .filter(|item| command_palette::matches(item, &palette.query))
                .collect();
            let start = window_start(palette.selected, matching.len());
            let rows: Vec<_> = matching
                .iter()
                .skip(start)
                .take(MAX_ROWS)
                .map(|item| QuickInputRow {
                    title: item.title.clone(),
                    detail: self
                        .keymap
                        .configured_shortcut(&item.id)
                        .or_else(|| (item.source != "Graphite").then(|| item.source.clone()))
                        .unwrap_or_default(),
                    enabled: item.enabled || item.id.starts_with("graphite.vsix:"),
                    icon: None,
                    accessible: item.title.clone(),
                })
                .collect();
            let (prefix, placeholder, masked) = match &palette.extension_prompt {
                Some((title, masked)) => (String::new(), title.clone(), *masked),
                None => (
                    ">".to_owned(),
                    self.t("quick_input.placeholder.commands").to_owned(),
                    false,
                ),
            };
            return Some(QuickInputModel {
                prefix,
                placeholder,
                masked,
                selected: palette
                    .selected
                    .checked_sub(start)
                    .filter(|i| *i < rows.len()),
                message: rows
                    .is_empty()
                    .then(|| self.t("quick_input.no_results").to_owned()),
                rows,
            });
        }
        if let Some(picker) = &self.go_picker {
            let items = self.go_picker_rows();
            let start = window_start(picker.selected, items.len());
            let rows: Vec<_> = items
                .iter()
                .skip(start)
                .take(MAX_ROWS)
                .map(|item| {
                    let location = format!(
                        "{}:{}",
                        self.tree.relative_path(&item.path).display(),
                        item.line + 1
                    );
                    QuickInputRow {
                        title: item.name.clone(),
                        accessible: format!("{}  {}", item.name, location),
                        detail: location,
                        enabled: true,
                        icon: None,
                    }
                })
                .collect();
            let prefix = match picker.kind {
                GoPickerKind::WorkspaceSymbols => "#",
                GoPickerKind::EditorSymbols => "@",
                GoPickerKind::LineColumn => ":",
                _ => "",
            };
            let prompt_key = match picker.kind {
                GoPickerKind::IconTheme => "icon_theme.prompt",
                _ => "go.symbol_prompt",
            };
            let message = if picker.kind == GoPickerKind::LineColumn {
                Some(self.t("go.line_column_hint").to_owned())
            } else if picker.loading {
                Some(self.t("go.loading_symbols").to_owned())
            } else if rows.is_empty() {
                Some(
                    picker
                        .message
                        .clone()
                        .unwrap_or_else(|| self.t("go.no_symbols").to_owned()),
                )
            } else {
                None
            };
            return Some(QuickInputModel {
                prefix: prefix.to_owned(),
                placeholder: self.t(prompt_key).trim_end_matches(':').to_owned(),
                masked: false,
                selected: picker
                    .selected
                    .checked_sub(start)
                    .filter(|i| *i < rows.len()),
                message,
                rows,
            });
        }
        if self.branch_picker {
            let entries = self.branch_picker_entries();
            let start = window_start(self.branch_selected, entries.len());
            let rows: Vec<_> = entries
                .iter()
                .skip(start)
                .take(MAX_ROWS)
                .map(|branch| QuickInputRow {
                    title: branch.clone(),
                    detail: String::new(),
                    enabled: true,
                    icon: None,
                    accessible: branch.clone(),
                })
                .collect();
            return Some(QuickInputModel {
                prefix: String::new(),
                placeholder: self
                    .t(self.branch_picker_action.prompt_key())
                    .trim_end_matches(':')
                    .to_owned(),
                masked: false,
                selected: self
                    .branch_selected
                    .checked_sub(start)
                    .filter(|i| *i < rows.len()),
                message: rows
                    .is_empty()
                    .then(|| self.t("quick_input.no_results").to_owned()),
                rows,
            });
        }
        let quick = self.quick_open.as_ref()?;
        let start = window_start(quick.index, quick.paths.len());
        let rows: Vec<_> = quick
            .paths
            .iter()
            .skip(start)
            .take(MAX_ROWS)
            .map(|path| {
                let relative = self.tree.relative_path(path);
                QuickInputRow {
                    title: path
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_else(|| relative.display().to_string()),
                    detail: relative
                        .parent()
                        .filter(|parent| !parent.as_os_str().is_empty())
                        .map(|parent| parent.display().to_string())
                        .unwrap_or_default(),
                    enabled: true,
                    icon: Some(path.clone()),
                    accessible: relative.display().to_string(),
                }
            })
            .collect();
        Some(QuickInputModel {
            prefix: String::new(),
            placeholder: self.t("quick_input.placeholder.files").to_owned(),
            masked: false,
            selected: quick.index.checked_sub(start).filter(|i| *i < rows.len()),
            message: (rows.is_empty() && !quick.query.is_empty())
                .then(|| self.t("quick_input.no_results").to_owned()),
            rows,
        })
    }

    pub(crate) fn quick_input_layout(
        &self,
        window_width: f32,
        line_height: f32,
        rows: usize,
    ) -> QuickInputLayout {
        QuickInputLayout::new(
            window_width,
            self.top_menu_height(),
            line_height,
            self.sidebar_scale_factor,
            rows,
        )
    }

    fn quick_input_layout_now(
        &self,
        window_width: f32,
        line_height: f32,
    ) -> Option<QuickInputLayout> {
        let model = self.quick_input_model()?;
        Some(self.quick_input_layout(window_width, line_height, model.layout_rows()))
    }

    /// Runs the open picker's accept action on the selected item.
    pub(crate) fn quick_input_accept(&mut self) {
        if self.command_center.is_some() {
            self.command_center_accept();
        } else if self.command_palette.is_some() {
            self.execute_command_palette_selection();
        } else if self.go_picker.is_some() {
            self.accept_go_picker();
        } else if self.branch_picker {
            self.run_ui_command("graphite.scm.checkout");
        } else if self.quick_open.is_some() {
            self.execute_quick_open_command("quickOpen.accept");
        }
    }

    /// Selects and accepts the visible row `visible`; false when no item sits there.
    pub(crate) fn quick_input_accept_row(&mut self, visible: usize) -> bool {
        let Some((selected, count)) = self.quick_input_state() else {
            return false;
        };
        let index = window_start(selected, count) + visible;
        if index >= count {
            return false;
        }
        self.quick_input_set_selected(index);
        self.quick_input_accept();
        true
    }

    /// Mouse wheel over the box moves the selection. Returns true when it consumed the event.
    pub(crate) fn quick_input_scroll(
        &mut self,
        lines: f32,
        pointer: (f32, f32),
        window_width: f32,
        line_height: f32,
    ) -> bool {
        let Some(layout) = self.quick_input_layout_now(window_width, line_height) else {
            return false;
        };
        if !layout.contains(pointer.0, pointer.1) {
            return false;
        }
        self.quick_input_move_selection(lines.round() as isize);
        true
    }

    /// Moves the selection of the open picker by `delta` items, staying within the list.
    pub(crate) fn quick_input_move_selection(&mut self, delta: isize) {
        if let Some((selected, count)) = self.quick_input_state() {
            if count > 0 {
                let target = (selected as isize + delta).clamp(0, count as isize - 1) as usize;
                self.quick_input_set_selected(target);
            }
        }
    }

    /// Replaces the typed text of the open picker, as the native input field reports it after
    /// each edit, and refreshes its items as typing does.
    /// Closes the open picker without running anything.
    pub(crate) fn quick_input_dismiss(&mut self) {
        if self.command_center.is_some() {
            self.close_command_center();
        } else if self.command_palette.is_some() {
            self.command_palette = None;
            self.cancel_extension_prompt();
        } else if self.go_picker.is_some() {
            self.go_picker = None;
        } else if self.branch_picker {
            self.close_branch_picker();
        } else if self.quick_open.is_some() {
            self.execute_quick_open_command("quickOpen.close");
        }
    }

    pub(crate) fn quick_input_set_query(&mut self, text: &str) {
        if let Some(palette) = self.command_palette.as_mut() {
            if palette.query != text {
                palette.query = text.to_owned();
                palette.selected = 0;
            }
        } else if let Some(picker) = self.go_picker.as_mut() {
            if picker.query != text {
                picker.query = text.to_owned();
                picker.selected = 0;
            }
        } else if let Some(quick) = self.quick_open.as_mut() {
            if quick.query != text {
                quick.query = text.to_owned();
                self.request_quick_open();
            }
        }
    }

    /// The typed text of the open picker, which is also what matches against item titles.
    pub(crate) fn quick_input_highlight_query(&self) -> String {
        if let Some(palette) = &self.command_palette {
            palette.query.clone()
        } else if let Some(picker) = &self.go_picker {
            picker.query.clone()
        } else {
            self.quick_open
                .as_ref()
                .map(|quick| quick.query.clone())
                .unwrap_or_default()
        }
    }
}

/// Splits `title` around the first case-insensitive occurrence of `query`.
pub(crate) fn split_match<'a>(title: &'a str, query: &str) -> (&'a str, &'a str, &'a str) {
    if query.is_empty() {
        return (title, "", "");
    }
    let lower = title.to_lowercase();
    // Lowercasing can change byte lengths for a few scripts; only highlight when it did not.
    if lower.len() != title.len() {
        return (title, "", "");
    }
    match lower.find(query) {
        Some(start)
            if title.is_char_boundary(start) && title.is_char_boundary(start + query.len()) =>
        {
            (
                &title[..start],
                &title[start..start + query.len()],
                &title[start + query.len()..],
            )
        }
        _ => (title, "", ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_shrinks_to_narrow_windows_and_caps_rows() {
        let layout = QuickInputLayout::new(300.0, 0.0, 20.0, 1.0, 99);
        assert_eq!(layout.width, 284.0);
        let capped = QuickInputLayout::new(300.0, 0.0, 20.0, 1.0, MAX_ROWS);
        assert_eq!(layout.height, capped.height);
    }

    #[test]
    fn window_keeps_the_selection_visible() {
        assert_eq!(window_start(0, 3), 0);
        assert_eq!(window_start(5, 30), 0);
        assert_eq!(window_start(10, 30), 3);
        assert_eq!(window_start(29, 30), 22);
    }

    #[test]
    fn match_is_split_case_insensitively() {
        assert_eq!(split_match("Quick open", "open"), ("Quick ", "open", ""));
        assert_eq!(
            split_match("Quick open", "QUICK".to_lowercase().as_str()),
            ("", "Quick", " open")
        );
        assert_eq!(split_match("Quick open", "zzz"), ("Quick open", "", ""));
        assert_eq!(split_match("Quick open", ""), ("Quick open", "", ""));
    }

    fn app() -> (crate::test_support::TempDir, App) {
        let dir = crate::test_support::TempDir::new();
        let app = App::new_with_options(dir.path().to_path_buf(), None, true);
        (dir, app)
    }

    #[test]
    fn a_press_in_the_workbench_closes_the_picker() {
        let (_dir, mut app) = app();
        app.viewport_metrics = Some((1000.0, 700.0, 20.0, 9.0));
        app.open_command_palette();
        app.mouse = vitral::core::Point::new(500.0, 400.0);
        app.click();
        assert!(app.command_palette.is_none());
    }

    #[test]
    fn empty_results_show_a_message_instead_of_rows() {
        let (_dir, mut app) = app();
        app.open_command_palette();
        app.command_palette.as_mut().unwrap().query = "zzzz-no-such-command".into();
        let model = app.quick_input_model().unwrap();
        assert!(model.rows.is_empty());
        assert!(model.message.is_some());
        assert_eq!(model.layout_rows(), 1);
    }

    #[test]
    fn wheel_moves_the_selection_within_bounds() {
        let (_dir, mut app) = app();
        app.open_command_palette();
        let layout = app.quick_input_layout(1000.0, 20.0, MAX_ROWS);
        let pointer = (500.0, layout.y + layout.header + 5.0);
        assert!(app.quick_input_scroll(3.0, pointer, 1000.0, 20.0));
        assert_eq!(app.command_palette.as_ref().unwrap().selected, 3);
        assert!(app.quick_input_scroll(-10.0, pointer, 1000.0, 20.0));
        assert_eq!(app.command_palette.as_ref().unwrap().selected, 0);
        assert!(!app.quick_input_scroll(3.0, (5.0, 900.0), 1000.0, 20.0));
    }
}
