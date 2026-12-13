//! The explorer as the native chrome shows it: the rows in view, laid out as Graphite lays them
//! out, and what pressing, dragging and asking for the menu of a row does.

use super::explorer_files::ExplorerPromptKind;
use super::*;
use crate::app::menus::menu_bar::ChromeRect;

/// How far, in physical pixels, the handle that resizes a side bar reaches into it.
pub(crate) const RESIZE_GRIP: f32 = 4.0;

/// An icon of an explorer row.
#[derive(Clone, Debug)]
pub(crate) enum EntryIconView {
    None,
    /// A glyph of Graphite's icon font.
    Glyph {
        glyph: char,
        color: u32,
    },
    /// Pixels drawn as they are.
    Image(graphite_render::Image),
    /// A white mask drawn in `color`, such as a glyph of an icon theme's font.
    Mask {
        image: graphite_render::Image,
        color: u32,
    },
}

impl PartialEq for EntryIconView {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::None, Self::None) => true,
            (
                Self::Glyph { glyph, color },
                Self::Glyph {
                    glyph: other_glyph,
                    color: other_color,
                },
            ) => glyph == other_glyph && color == other_color,
            (Self::Image(image), Self::Image(other)) => image.id == other.id,
            (
                Self::Mask { image, color },
                Self::Mask {
                    image: other_image,
                    color: other_color,
                },
            ) => image.id == other_image.id && color == other_color,
            _ => false,
        }
    }
}

impl EntryIconView {
    /// The view of `icon` drawn `size` physical pixels tall.
    pub(crate) fn of(icon: &crate::icon_theme::Icon, size: f32) -> Self {
        use crate::icon_theme::Icon;
        match icon {
            Icon::Builtin(builtin) => Self::Glyph {
                glyph: builtin.glyph,
                color: builtin.color,
            },
            Icon::Image(image) => Self::Image((**image).clone()),
            Icon::Glyph {
                font,
                glyph,
                color,
                scale,
            } => {
                let pixels = (size * scale).round().max(1.0) as u32;
                match graphite_render::rasterize_icon_glyph(font, *glyph, pixels) {
                    Some(image) => Self::Mask {
                        image,
                        color: color.unwrap_or_else(|| Theme::color(Theme::TEXT, 0x1e1e1e)),
                    },
                    None => Self::None,
                }
            }
            Icon::None => Self::None,
        }
    }
}

/// What a row of the explorer stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExplorerRowKey {
    /// Row `index` of the workspace tree.
    Entry(usize),
    /// Row `index` of the folders served by extensions, below the tree.
    Virtual(usize),
    /// The name field of a file or folder being created.
    NewEntry,
}

/// One row of the explorer.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ExplorerRowView {
    pub key: ExplorerRowKey,
    pub name: String,
    pub depth: usize,
    pub dir: bool,
    pub expanded: bool,
    pub icon: EntryIconView,
    /// The selected row, or the file open in the editor.
    pub highlighted: bool,
    /// The row shows the name field of a rename or of a new entry instead of its name.
    pub editing: bool,
}

/// The explorer while it is the view of the primary side bar. Sizes are logical pixels.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ExplorerView {
    /// Where the side bar is, relative to the workbench area.
    pub rect: ChromeRect,
    pub title: String,
    /// The rows in view, from the first one scrolled to.
    pub rows: Vec<ExplorerRowView>,
    pub row_height: f32,
    /// Space before the first level of rows.
    pub pad: f32,
    /// Space added before a row for each level of depth.
    pub indent: f32,
    pub chevron_slot: f32,
    pub icon_size: f32,
    pub show_chevrons: bool,
    /// The text of the name field, while one is open.
    pub prompt: Option<String>,
    /// The scroll bar's thumb, as `(top, height)` below the title, when the list is longer
    /// than the side bar.
    pub thumb: Option<(f32, f32)>,
}

impl App {
    /// Whether the explorer is what the primary side bar shows.
    pub(crate) fn explorer_shown(&self) -> bool {
        !self.zen_mode
            && self.view_preferences.primary_sidebar_visible
            && !self.plugins.visible
            && !self.scm.visible
            && self.active_plugin_activity.is_none()
    }

    /// The primary side bar's content, beside the activity bar, in logical pixels relative to
    /// the workbench area. The border the editor is on is left out, so the pointer still finds
    /// the handle that resizes the side bar there.
    pub(crate) fn primary_sidebar_rect(&self) -> Option<ChromeRect> {
        let (width, height, ..) = self.viewport_geometry()?;
        let (mut left, panel_width) = self.primary_sidebar_bounds(width);
        let top = self.activity_bar_vertical_offset();
        if self.activity_bar_preferences.primary_sidebar_right {
            left += RESIZE_GRIP;
        }
        let panel_width = panel_width - RESIZE_GRIP;
        (panel_width > 0.0).then(|| {
            ChromeRect::from_physical(
                (left, top, panel_width, (height - top).max(0.0)),
                self.sidebar_scale_factor,
            )
        })
    }

    /// The explorer for the native chrome, while it is the side bar's view.
    pub(crate) fn explorer_view(&self) -> Option<ExplorerView> {
        if !self.explorer_shown() {
            return None;
        }
        let rect = self.primary_sidebar_rect()?;
        let (_, height, lh, cw) = self.viewport_geometry()?;
        let scale = self.sidebar_scale_factor.max(0.5);
        let icon_size = (lh * 0.85).round();
        let open = self.documents[self.active_document()].buffer.path();
        let inline = self.explorer_inline_prompt_active();
        let insert = inline
            .then(|| self.explorer_inline_insert_index())
            .flatten();

        let mut rows = Vec::with_capacity(self.tree.rows.len() + 1);
        let new_entry = |depth: usize| {
            let prompt = self.explorer_prompt.as_ref();
            let is_folder =
                prompt.is_some_and(|prompt| prompt.kind == ExplorerPromptKind::NewFolder);
            let name = prompt
                .map(|prompt| prompt.value.clone())
                .unwrap_or_default();
            let icon = crate::icon_theme::for_entry(&name, is_folder, false, false);
            ExplorerRowView {
                key: ExplorerRowKey::NewEntry,
                name,
                depth,
                dir: is_folder,
                expanded: false,
                icon: EntryIconView::of(&icon, icon_size),
                highlighted: false,
                editing: true,
            }
        };
        for (index, row) in self.tree.rows.iter().enumerate() {
            if let Some((at, depth)) = insert {
                if at == index {
                    rows.push(new_entry(depth));
                }
            }
            let path = row.entry.path.as_path();
            let selected = self.explorer_focused && self.explorer_selected.as_deref() == Some(path);
            rows.push(ExplorerRowView {
                key: ExplorerRowKey::Entry(index),
                name: row.entry.name.clone(),
                depth: row.depth,
                dir: row.entry.is_dir,
                expanded: row.expanded,
                icon: EntryIconView::of(&row.icon, icon_size),
                highlighted: selected || open == Some(path),
                editing: inline && self.explorer_inline_rename_match(path),
            });
        }
        if let Some((at, depth)) = insert {
            if at >= self.tree.rows.len() {
                rows.push(new_entry(depth));
            }
        }
        for (index, row) in self.virtual_explorer_rows().into_iter().enumerate() {
            let icon =
                crate::icon_theme::for_entry(&row.name, row.dir, row.expanded, row.depth == 0);
            rows.push(ExplorerRowView {
                key: ExplorerRowKey::Virtual(index),
                icon: EntryIconView::of(&icon, icon_size),
                name: row.name,
                depth: row.depth,
                dir: row.dir,
                expanded: row.expanded,
                highlighted: false,
                editing: false,
            });
        }

        let list_top = lh * 1.5;
        let list_height = (height - list_top).max(0.0);
        let visible = ((list_height / lh).floor() as usize).max(1);
        let total = rows.len();
        let thumb = (total > visible && list_height > 0.0).then(|| {
            let thumb_height = ((visible as f32 / total as f32) * list_height)
                .max(18.0)
                .min(list_height);
            let max_scroll = total.saturating_sub(1).max(1) as f32;
            let ratio = (self.explorer_scroll as f32 / max_scroll).clamp(0.0, 1.0);
            (
                ratio * (list_height - thumb_height) / scale,
                thumb_height / scale,
            )
        });
        let rows = rows
            .into_iter()
            .skip(self.explorer_scroll)
            .take(visible + 1)
            .collect();

        Some(ExplorerView {
            rect,
            title: if self.tree.roots().len() > 1 {
                self.t("workspace.multi_root_title").to_uppercase()
            } else {
                self.tree.root_name().to_uppercase()
            },
            rows,
            row_height: lh / scale,
            pad: crate::PAD / scale,
            indent: cw * 2.0 / scale,
            chevron_slot: cw * 1.8 / scale,
            icon_size: icon_size / scale,
            show_chevrons: !crate::icon_theme::hides_explorer_arrows(),
            prompt: inline
                .then(|| {
                    self.explorer_prompt
                        .as_ref()
                        .map(|prompt| prompt.value.clone())
                })
                .flatten(),
            thumb,
        })
    }

    /// A press of the primary button on a row: selects it and opens it, as a click in the
    /// explorer does, and starts dragging it.
    pub(crate) fn explorer_row_pressed(&mut self, key: ExplorerRowKey) {
        self.focus_region(crate::app::focus_regions::FocusRegion::Explorer);
        match key {
            ExplorerRowKey::Entry(index) => {
                if let Some(path) = self.tree.rows.get(index).map(|row| row.entry.path.clone()) {
                    self.explorer_select(path.clone());
                    self.explorer_drag = Some(path);
                }
                if let Some(path) = self.tree.activate(index) {
                    self.open_file_preview(path);
                }
            }
            ExplorerRowKey::Virtual(index) => {
                self.activate_virtual_explorer_row(index);
            }
            ExplorerRowKey::NewEntry => {}
        }
    }

    /// The primary button released over a row: drops what was dragged there.
    pub(crate) fn explorer_row_released(&mut self, key: Option<ExplorerRowKey>) {
        if self.explorer_drag.is_none() {
            return;
        }
        let row = match key {
            Some(ExplorerRowKey::Entry(index)) => Some(index),
            _ => None,
        };
        self.finish_explorer_drag(row);
    }

    /// Opens the explorer's menu for `key`, or for the workspace folder, at `anchor` in the
    /// surface's physical pixels.
    pub(crate) fn explorer_row_context_menu(
        &mut self,
        key: Option<ExplorerRowKey>,
        anchor: (f32, f32),
    ) {
        let Some((width, height, _, cw)) = self.viewport_geometry() else {
            return;
        };
        let target = match key {
            Some(ExplorerRowKey::Entry(index)) => {
                self.tree.rows.get(index).map(|row| row.entry.path.clone())
            }
            _ => None,
        }
        .unwrap_or_else(|| self.tree.root().to_path_buf());
        self.explorer_select(target.clone());
        self.terminal_toolbar_menu = None;
        self.open_explorer_context_menu(target, anchor, (width, height), cw);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    fn app() -> (App, TempDir) {
        let dir = TempDir::new();
        std::fs::create_dir(dir.path().join("src")).unwrap();
        std::fs::write(dir.path().join("src/main.rs"), "fn main() {}\n").unwrap();
        for index in 0..40 {
            std::fs::write(dir.path().join(format!("file_{index:02}.txt")), "").unwrap();
        }
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.tree.refresh();
        app.sidebar_scale_factor = 2.0;
        app.viewport_metrics = Some((2000.0, 800.0, 40.0, 18.0));
        app.view_preferences.primary_sidebar_visible = true;
        (app, dir)
    }

    #[test]
    fn a_workspace_of_several_folders_is_titled_in_the_interface_language() {
        let (mut app, dir) = app();
        let second = TempDir::new();
        assert!(app
            .tree
            .add_workspace_root(second.path().to_path_buf())
            .unwrap());
        let title = app.explorer_view().expect("the explorer is shown").title;
        assert_eq!(title, "UNTITLED (WORKSPACE)");
        app.set_interface_language(graphite_i18n::Language::parse("pt-BR").unwrap());
        let title = app.explorer_view().expect("the explorer is shown").title;
        assert_eq!(title, "SEM TÍTULO (WORKSPACE)");
        drop(dir);
    }

    #[test]
    fn the_view_lists_the_rows_in_view_in_logical_pixels() {
        let (mut app, _dir) = app();
        let view = app.explorer_view().expect("the explorer is shown");
        assert_eq!(view.row_height, 20.0);
        assert_eq!(view.indent, 18.0);
        assert_eq!(view.rows[0].name, "src");
        assert!(view.rows[0].dir && !view.rows[0].expanded);
        assert!(view.thumb.is_some(), "41 rows do not fit");
        let visible = view.rows.len();
        assert!(visible < app.tree.rows.len());

        app.explorer_scroll_by(5);
        let scrolled = app.explorer_view().unwrap();
        assert_eq!(scrolled.rows[0].key, ExplorerRowKey::Entry(5));

        app.scm.visible = true;
        assert!(app.explorer_view().is_none(), "another view covers it");
    }

    #[test]
    fn pressing_a_folder_opens_it_and_a_file_previews_it() {
        let (mut app, _dir) = app();
        app.explorer_row_pressed(ExplorerRowKey::Entry(0));
        assert!(app.explorer_focused);
        let view = app.explorer_view().unwrap();
        assert!(view.rows[0].expanded && view.rows[0].highlighted);
        assert_eq!(view.rows[1].name, "main.rs");
        assert_eq!(view.rows[1].depth, 1);
        app.explorer_row_released(None);

        app.explorer_row_pressed(ExplorerRowKey::Entry(1));
        app.explorer_row_released(Some(ExplorerRowKey::Entry(1)));
        let open = app.documents[app.active_document()].buffer.path().unwrap();
        assert!(open.ends_with(std::path::Path::new("src").join("main.rs")));
    }

    #[test]
    fn dragging_a_file_onto_a_folder_moves_it() {
        let (mut app, dir) = app();
        let index = app
            .tree
            .rows
            .iter()
            .position(|row| row.entry.name == "file_00.txt")
            .unwrap();
        app.explorer_row_pressed(ExplorerRowKey::Entry(index));
        app.explorer_row_released(Some(ExplorerRowKey::Entry(0)));
        assert!(dir.path().join("src/file_00.txt").is_file());
        assert!(!dir.path().join("file_00.txt").exists());
    }

    #[test]
    fn a_new_file_shows_its_name_field_under_its_folder() {
        let (mut app, dir) = app();
        app.explorer_select(dir.path().join("src"));
        app.explorer_new_entry(false);
        let view = app.explorer_view().unwrap();
        let field = view
            .rows
            .iter()
            .position(|row| row.key == ExplorerRowKey::NewEntry)
            .expect("the name field");
        assert!(view.rows[field].editing);
        assert_eq!(view.rows[field].depth, view.rows[field - 1].depth + 1);
        assert_eq!(view.prompt.as_deref(), Some(""));
    }

    #[test]
    fn the_menu_of_a_row_opens_for_its_entry() {
        let (mut app, _dir) = app();
        app.explorer_row_context_menu(Some(ExplorerRowKey::Entry(0)), (100.0, 120.0));
        let menu = app.explorer_context_menu.as_ref().expect("the menu");
        assert_eq!(menu.anchor, (100.0, 120.0));
        assert!(app.explorer_selected.as_deref().unwrap().ends_with("src"));
    }
}
