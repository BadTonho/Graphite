//! The controls and content Graphite's engines draw on the workbench surface, described for
//! the native chrome: the editor tabs, the buttons of the diff view, the conflicts of the merge
//! editor, the files of the multi-file diff, and the text of the terminals.
//!
//! The engines keep drawing them and keep taking the pointer there. The native chrome only
//! places elements over them that take the keyboard focus, press the control at its point when
//! Enter or Space is pressed, and are announced by screen readers.

use super::*;
use crate::app::menus::menu_bar::ChromeRect;

/// What a marked area of the surface is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum SurfaceRole {
    Button,
    Tab {
        selected: bool,
    },
    /// A row of a list; `selected` says whether it is the current one.
    Row {
        selected: bool,
    },
    /// A heading that folds what follows it.
    Heading {
        expanded: bool,
    },
    /// Text shown as a whole, such as a terminal: read, not pressed.
    Content {
        text: String,
    },
}

/// One marked area of the surface.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SurfaceRegion {
    /// In logical pixels of the workbench.
    pub rect: ChromeRect,
    pub role: SurfaceRole,
    pub label: String,
    /// Where a press of the control lands, in physical pixels of the workbench.
    pub point: (f32, f32),
}

/// Collects regions in physical pixels and turns them into [`SurfaceRegion`]s.
pub(crate) struct RegionSink {
    scale: f32,
    pub regions: Vec<SurfaceRegion>,
}

impl RegionSink {
    pub(crate) fn new(scale: f32) -> Self {
        Self {
            scale: scale.max(0.5),
            regions: Vec::new(),
        }
    }

    /// Marks `(x, y, width, height)`, pressed at its middle.
    pub(crate) fn add(&mut self, rect: (f32, f32, f32, f32), role: SurfaceRole, label: String) {
        let point = (rect.0 + rect.2 * 0.5, rect.1 + rect.3 * 0.5);
        self.add_at(rect, role, label, point);
    }

    /// Marks `(x, y, width, height)`, pressed at `point`.
    pub(crate) fn add_at(
        &mut self,
        rect: (f32, f32, f32, f32),
        role: SurfaceRole,
        label: String,
        point: (f32, f32),
    ) {
        if rect.2 <= 0.0 || rect.3 <= 0.0 || label.trim().is_empty() {
            return;
        }
        self.regions.push(SurfaceRegion {
            rect: ChromeRect::from_physical(rect, self.scale),
            role,
            label,
            point,
        });
    }
}

/// Text of a terminal's rows, trailing blanks and empty lines at the end left out.
pub(crate) fn terminal_text(rows: &[Vec<crate::terminal::TerminalCell>]) -> String {
    let mut lines: Vec<String> = rows
        .iter()
        .map(|row| {
            row.iter()
                .filter(|cell| !cell.wide_spacer)
                .map(|cell| if cell.hidden { ' ' } else { cell.character })
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect();
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines.join("\n")
}

impl App {
    /// The marked areas of the surface, for the native chrome. Only what is on top is marked:
    /// the editor tabs are covered while a comparison or the merge editor is open.
    pub(crate) fn surface_regions(&self) -> Vec<SurfaceRegion> {
        let Some((width, height, lh, cw)) = self.viewport_geometry() else {
            return Vec::new();
        };
        let mut sink = RegionSink::new(self.sidebar_scale_factor);
        if self.diff_view.is_some() {
            self.diff_regions(&mut sink, width, height, lh, cw);
        } else if self.multi_diff.is_some() {
            self.multi_diff_regions(&mut sink, width, height, lh);
        } else if self.merge_editor.is_some() {
            self.merge_regions(&mut sink, width, height, lh);
        } else if self.ai_mode.is_none() {
            self.editor_tab_regions(&mut sink, width, height, lh, cw);
        }
        self.terminal_regions(&mut sink, width, height, lh);
        sink.regions
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terminal::TerminalCell;

    fn app_with_files(names: &[&str]) -> (crate::test_support::TempDir, App) {
        let dir = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 1.0;
        app.viewport_metrics = Some((1000.0, 700.0, 20.0, 9.0));
        for name in names {
            let path = dir.path().join(name);
            std::fs::write(&path, "text\n").unwrap();
            app.open_file(path);
        }
        (dir, app)
    }

    fn cell(character: char) -> TerminalCell {
        TerminalCell {
            character,
            foreground: [0; 3],
            background: [0; 3],
            hidden: false,
            wide_spacer: false,
        }
    }

    #[test]
    fn terminal_text_drops_trailing_blanks_and_empty_lines() {
        let rows = vec![
            "ls  ".chars().map(cell).collect(),
            "a b".chars().map(cell).collect(),
            "   ".chars().map(cell).collect(),
        ];
        assert_eq!(terminal_text(&rows), "ls\na b");
    }

    #[test]
    fn editor_tabs_are_marked_with_the_active_one_selected_and_their_close_buttons() {
        let (_dir, app) = app_with_files(&["a.rs", "b.rs"]);
        let regions = app.surface_regions();
        let tabs: Vec<_> = regions
            .iter()
            .filter_map(|region| match region.role {
                SurfaceRole::Tab { selected } => Some((region.label.as_str(), selected)),
                _ => None,
            })
            .collect();
        assert!(tabs.contains(&("a.rs", false)));
        assert!(tabs.contains(&("b.rs", true)));
        let close = app.tf("editor.tab.close", &[("name", &"a.rs")]);
        assert!(regions
            .iter()
            .any(|region| region.role == SurfaceRole::Button && region.label == close));
    }

    #[test]
    fn an_open_comparison_covers_the_tabs_and_marks_its_buttons_and_text() {
        let (_dir, mut app) = app_with_files(&["a.rs"]);
        app.diff_view = Some(crate::app::scm_ui::DiffView {
            review: None,
            title: "a.rs".into(),
            left_name: "HEAD".into(),
            right_name: "Working Tree".into(),
            left: "one\n".into(),
            right: "one\ntwo\n".into(),
            inline: false,
            collapse_unchanged: false,
            selected_change: 0,
        });
        let regions = app.surface_regions();
        assert!(!regions
            .iter()
            .any(|region| matches!(region.role, SurfaceRole::Tab { .. })));
        let close = app.t("scm.diff.close").to_owned();
        assert!(regions.iter().any(|region| region.label == close));
        let text = app.tf("scm.diff.summary", &[("added", &1), ("removed", &0)]);
        assert!(regions
            .iter()
            .any(|region| region.role == SurfaceRole::Content { text: text.clone() }));
    }
}
