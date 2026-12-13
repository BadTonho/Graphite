//! What the native quick-input box shows: the command palette, the file picker and the symbol
//! pickers, laid out and truncated exactly as Graphite's renderer draws them, in logical pixels
//! for the Vitral chrome.

use super::quick_input::split_match;
use super::*;
use crate::app::menus::menu_bar::ChromeRect;
use std::sync::Arc;

/// Which picker the box belongs to. A change rebuilds the native box and moves focus to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum QuickInputKind {
    Commands,
    /// A question an extension asks through the palette.
    Prompt,
    Symbols,
    Files,
    /// The branches to check out, merge, rebase or delete.
    Branches,
}

/// An icon at the start of a row.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum QuickInputIcon {
    /// A glyph of Graphite's icon font.
    Glyph { glyph: char, color: u32 },
    /// Pixels of an icon theme image: straight RGBA, `width * height * 4` bytes.
    Image {
        id: u64,
        width: u32,
        height: u32,
        rgba: Arc<[u8]>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct QuickInputRowView {
    /// The title, already shortened to fit, split around the part that matches the query.
    pub head: String,
    pub matched: String,
    pub tail: String,
    /// Dimmed text on the right, already shortened to fit.
    pub detail: String,
    pub enabled: bool,
    pub icon: Option<QuickInputIcon>,
    pub accessible: String,
}

/// The box, in logical pixels relative to the editor area.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct QuickInputView {
    pub kind: QuickInputKind,
    pub rect: ChromeRect,
    /// Height of the input area above the rows.
    pub header: f32,
    pub row: f32,
    pub pad: f32,
    pub line_height: f32,
    /// Height of the input box inside the header.
    pub input_height: f32,
    pub icon_size: f32,
    pub prefix: String,
    /// The typed text, without input-method composition (the native field composes itself).
    pub query: String,
    pub placeholder: String,
    pub masked: bool,
    pub rows: Vec<QuickInputRowView>,
    pub selected: Option<usize>,
    pub message: Option<String>,
    pub scale: f32,
}

impl App {
    fn quick_input_kind(&self) -> Option<QuickInputKind> {
        if let Some(palette) = &self.command_palette {
            return Some(if palette.extension_prompt.is_some() {
                QuickInputKind::Prompt
            } else {
                QuickInputKind::Commands
            });
        }
        if self.go_picker.is_some() {
            return Some(QuickInputKind::Symbols);
        }
        if self.branch_picker {
            return Some(QuickInputKind::Branches);
        }
        self.quick_open.as_ref().map(|_| QuickInputKind::Files)
    }

    /// The open picker as the native box draws it, from the editor area's current metrics.
    pub(crate) fn quick_input_view(&self) -> Option<QuickInputView> {
        let (width, _) = self.viewport_size()?;
        self.quick_input_view_with(
            width,
            self.viewport_line_height()?,
            self.viewport_char_width()?,
        )
    }

    /// The open picker as the native box draws it, for an editor area `window_width` physical
    /// pixels wide with this line height and character width.
    pub(crate) fn quick_input_view_with(
        &self,
        window_width: f32,
        line_height: f32,
        char_width: f32,
    ) -> Option<QuickInputView> {
        let kind = self.quick_input_kind()?;
        let model = self.quick_input_model()?;
        let scale = self.sidebar_scale_factor.max(0.5);
        let lh = line_height;
        let layout = self.quick_input_layout(window_width, lh, model.layout_rows());
        let (x, width, pad) = (layout.x, layout.width, layout.pad);
        let query = self.quick_input_highlight_query();
        let lowered = query.to_lowercase();
        let icon_size = (lh * 0.85).round();
        let rows = model
            .rows
            .iter()
            .map(|row| {
                let mut left = x + pad * 2.0;
                if row.icon.is_some() {
                    left += icon_size + pad;
                }
                let inner_right = x + width - pad * 2.0;
                let detail_max = ((inner_right - left) * 0.45 / char_width).floor() as usize;
                let detail = if row.detail.chars().count() > detail_max {
                    Self::help_menu_visible_label(
                        &row.detail,
                        char_width,
                        detail_max as f32 * char_width,
                    )
                } else {
                    row.detail.clone()
                };
                let detail_width = detail.chars().count() as f32 * char_width;
                let title_room = (inner_right - left - detail_width - pad * 2.0).max(char_width);
                let title = Self::help_menu_visible_label(&row.title, char_width, title_room);
                let (head, matched, tail) = split_match(&title, &lowered);
                QuickInputRowView {
                    head: head.to_owned(),
                    matched: matched.to_owned(),
                    tail: tail.to_owned(),
                    detail,
                    enabled: row.enabled,
                    icon: row.icon.as_deref().and_then(row_icon),
                    accessible: row.accessible.clone(),
                }
            })
            .collect();
        Some(QuickInputView {
            kind,
            rect: ChromeRect::from_physical((layout.x, layout.y, width, layout.height), scale),
            header: layout.header / scale,
            row: layout.row / scale,
            pad: pad / scale,
            line_height: lh / scale,
            input_height: lh * 1.5 / scale,
            icon_size: icon_size / scale,
            prefix: model.prefix,
            query,
            placeholder: model.placeholder,
            masked: model.masked,
            rows,
            selected: model.selected,
            message: model.rows.is_empty().then_some(model.message).flatten(),
            scale,
        })
    }
}

/// The icon theme's icon for a file, as the native box draws it. A glyph from a theme's own
/// font, which the native chrome cannot load, falls back to Graphite's built-in icon.
fn row_icon(path: &std::path::Path) -> Option<QuickInputIcon> {
    use crate::icon_theme::Icon;
    match crate::icon_theme::for_path(path) {
        Icon::Builtin(icon) => Some(QuickInputIcon::Glyph {
            glyph: icon.glyph,
            color: icon.color,
        }),
        Icon::Image(image) => Some(QuickInputIcon::Image {
            id: image.id,
            width: image.width,
            height: image.height,
            rgba: Arc::clone(&image.rgba),
        }),
        Icon::Glyph { .. } => {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy())
                .unwrap_or_default();
            let icon = crate::explorer::file_icons::for_entry(&name, false, false);
            Some(QuickInputIcon::Glyph {
                glyph: icon.glyph,
                color: icon.color,
            })
        }
        Icon::None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> (crate::test_support::TempDir, App) {
        let dir = crate::test_support::TempDir::new();
        let app = App::new_with_options(dir.path().to_path_buf(), None, true);
        (dir, app)
    }

    #[test]
    fn nothing_is_shown_without_an_open_picker() {
        let (_dir, app) = app();
        assert!(app.quick_input_view_with(1000.0, 20.0, 9.0).is_none());
    }

    #[test]
    fn the_palette_box_is_laid_out_like_the_drawn_one_in_logical_pixels() {
        let (_dir, mut app) = app();
        app.sidebar_scale_factor = 2.0;
        app.open_command_palette();
        let view = app.quick_input_view_with(2000.0, 40.0, 18.0).unwrap();
        let model = app.quick_input_model().unwrap();
        let layout = app.quick_input_layout(2000.0, 40.0, model.layout_rows());
        assert_eq!(view.kind, QuickInputKind::Commands);
        assert_eq!(view.rect.x, layout.x / 2.0);
        assert_eq!(view.rect.y, layout.y / 2.0);
        assert_eq!(view.rect.width, layout.width / 2.0);
        assert_eq!(view.rect.height, layout.height / 2.0);
        assert_eq!(view.header, layout.header / 2.0);
        assert_eq!(view.row, layout.row / 2.0);
        assert_eq!(view.line_height, 20.0);
        assert_eq!(view.input_height, 30.0);
        assert_eq!(view.prefix, ">");
        assert_eq!(view.rows.len(), quick_input::MAX_ROWS);
        assert_eq!(view.selected, Some(0));
        assert!(view.message.is_none());
    }

    #[test]
    fn rows_are_split_around_the_match_and_shortened_to_fit() {
        let (_dir, mut app) = app();
        app.open_command_palette();
        app.quick_input_set_query("quick open");
        let view = app.quick_input_view_with(1000.0, 20.0, 9.0).unwrap();
        let row = view
            .rows
            .iter()
            .find(|row| row.matched.eq_ignore_ascii_case("quick open"))
            .expect("a row matches the query");
        assert_eq!(
            format!("{}{}{}", row.head, row.matched, row.tail).to_lowercase(),
            row.accessible.to_lowercase()
        );
        // A box too narrow for the title shortens it with an ellipsis.
        let narrow = app.quick_input_view_with(160.0, 20.0, 9.0).unwrap();
        let title: String =
            narrow.rows[0].head.clone() + &narrow.rows[0].matched + &narrow.rows[0].tail;
        assert!(title.ends_with('…'), "{title}");
    }

    #[test]
    fn typing_in_the_native_field_filters_and_resets_the_selection() {
        let (_dir, mut app) = app();
        app.open_command_palette();
        app.quick_input_move_selection(3);
        assert_eq!(app.command_palette.as_ref().unwrap().selected, 3);
        app.quick_input_set_query("zzzz-no-such-command");
        assert_eq!(app.command_palette.as_ref().unwrap().selected, 0);
        let view = app.quick_input_view_with(1000.0, 20.0, 9.0).unwrap();
        assert!(view.rows.is_empty());
        assert!(view.message.is_some());
        assert_eq!(view.query, "zzzz-no-such-command");
    }

    #[test]
    fn the_file_picker_has_file_icons_and_its_own_kind() {
        let (dir, mut app) = app();
        std::fs::write(dir.path().join("main.rs"), "fn main() {}\n").unwrap();
        app.start_quick_open();
        app.quick_open.as_mut().unwrap().paths = vec![dir.path().join("main.rs")];
        let view = app.quick_input_view_with(1000.0, 20.0, 9.0).unwrap();
        assert_eq!(view.kind, QuickInputKind::Files);
        assert_eq!(view.rows[0].head, "main.rs");
        assert!(view.rows[0].icon.is_some());
        assert_eq!(view.prefix, "");
    }

    #[test]
    fn the_selection_moves_within_bounds() {
        let (_dir, mut app) = app();
        app.open_command_palette();
        app.quick_input_move_selection(-5);
        assert_eq!(app.command_palette.as_ref().unwrap().selected, 0);
        app.quick_input_move_selection(2);
        assert_eq!(app.command_palette.as_ref().unwrap().selected, 2);
    }

    #[test]
    fn the_branch_picker_is_a_quick_input_with_the_current_branch_selected() {
        let (_dir, mut app) = app();
        app.scm.snapshot.branch = Some("main".into());
        app.scm.snapshot.branches = vec!["feature".into(), "main".into(), "release".into()];
        app.open_branch_picker();
        let view = app
            .quick_input_view_with(1000.0, 20.0, 9.0)
            .expect("the picker");
        assert_eq!(view.kind, QuickInputKind::Branches);
        let titles: Vec<_> = view.rows.iter().map(|row| row.head.clone()).collect();
        assert!(titles.contains(&"release".to_owned()));
        let selected = view.selected.expect("a selected row");
        assert_eq!(view.rows[selected].head, "main");

        app.quick_input_move_selection(1);
        assert_eq!(app.branch_selected, selected + 1);
        app.quick_input_dismiss();
        assert!(!app.branch_picker && !app.quick_input_open());
    }
}
