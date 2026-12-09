//! The find bar of the editor and the project search panel as the native chrome shows them:
//! real text fields for what is typed, option toggles and the results.

use super::*;
use crate::app::menus::menu_bar::ChromeRect;
use crate::app::navigation::project_search_filters::SearchFocus;

/// An option that turns on and off, and the command that toggles it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SearchToggleView {
    pub label: String,
    pub on: bool,
    pub command: &'static str,
}

/// The translated names of the search fields.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct SearchLabels {
    pub find: String,
    pub replace: String,
    pub search: String,
    pub include: String,
    pub exclude: String,
    /// The match count, with `{count}` in place of the number.
    pub matches: String,
    pub results: String,
}

/// The find bar of the editor. Sizes are logical pixels.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FindBarView {
    /// Where the bar is, relative to the workbench area.
    pub rect: ChromeRect,
    pub row_height: f32,
    pub query: String,
    /// The replacement, while the bar also replaces.
    pub replacement: Option<String>,
    /// Typing goes to the replacement.
    pub editing_replacement: bool,
    /// The match count or what went wrong.
    pub message: String,
    pub toggles: Vec<SearchToggleView>,
    pub labels: SearchLabels,
}

/// One result of the project search.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SearchResultView {
    /// The result's index among all results.
    pub index: usize,
    pub location: String,
    pub text: String,
    pub selected: bool,
}

/// Which field of the project search panel has the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SearchField {
    Query,
    Replacement,
    Include,
    Exclude,
}

/// The project search panel. Sizes are logical pixels.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ProjectSearchView {
    pub rect: ChromeRect,
    pub row_height: f32,
    pub query: String,
    pub replacement: Option<String>,
    /// The include and exclude filters, while they are shown.
    pub filters: Option<(String, String)>,
    pub focus: SearchField,
    pub count: usize,
    pub toggles: Vec<SearchToggleView>,
    /// The results in view, at most six around the selected one.
    pub results: Vec<SearchResultView>,
    pub labels: SearchLabels,
}

impl App {
    fn search_labels(&self) -> SearchLabels {
        let label = |key: &str| self.t(key).to_owned();
        SearchLabels {
            find: label("search.native.find"),
            replace: label("search.native.replace"),
            search: label("search.native.search"),
            include: label("search.native.include"),
            exclude: label("search.native.exclude"),
            matches: label("search.native.matches"),
            results: label("search.native.results"),
        }
    }

    fn toggle(&self, key: &str, on: bool, command: &'static str) -> SearchToggleView {
        SearchToggleView {
            label: self.t(key).to_owned(),
            on,
            command,
        }
    }

    /// The editor area's left edge and width, the surface's height and the line height, in
    /// physical pixels.
    fn bottom_overlay_metrics(&self) -> Option<(f32, f32, f32, f32)> {
        let (width, height, lh, _) = self.viewport_geometry()?;
        let (left, right) = self.editor_column(width);
        Some((left, (right - left).max(0.0), height, lh))
    }

    /// The find bar, while it is open.
    pub(crate) fn find_bar_view(&self) -> Option<FindBarView> {
        let search = self.local_search.as_ref()?;
        let (left, width, height, lh) = self.bottom_overlay_metrics()?;
        let scale = self.sidebar_scale_factor.max(0.5);
        let bar_height = if search.replace { lh * 3.5 } else { lh * 2.5 };
        let options = search.options;
        let mut toggles = vec![
            self.toggle("search.option.regex", options.regex, "find.toggleRegex"),
            self.toggle(
                "search.option.case",
                options.case_sensitive,
                "find.toggleCase",
            ),
            self.toggle(
                "search.option.word",
                options.whole_word,
                "find.toggleWholeWord",
            ),
        ];
        if search.replace {
            toggles.push(self.toggle(
                "search.option.preserve",
                options.preserve_case,
                "find.togglePreserveCase",
            ));
        }
        toggles.push(self.toggle(
            "search.option.selection",
            search.scope.is_some(),
            "find.toggleSelection",
        ));
        Some(FindBarView {
            rect: ChromeRect::from_physical(
                (left, height - lh - bar_height, width, bar_height),
                scale,
            ),
            row_height: lh / scale,
            query: search.query.clone(),
            replacement: search.replace.then(|| search.replacement.clone()),
            editing_replacement: search.replace && search.edit_replacement,
            message: search.message.clone(),
            toggles,
            labels: self.search_labels(),
        })
    }

    /// Puts `text` in the find bar's query, or its replacement, as typing there does.
    pub(crate) fn find_bar_set_text(&mut self, replacement: bool, text: &str) {
        if let Some(search) = self.local_search.as_mut() {
            search.edit_replacement = replacement && search.replace;
            if search.edit_replacement {
                search.replacement = text.to_owned();
            } else {
                search.query = text.to_owned();
            }
        }
    }

    /// The project search panel, while it is open.
    pub(crate) fn project_search_view(&self) -> Option<ProjectSearchView> {
        let query = self.search_query.as_ref()?;
        let (left, width, height, lh) = self.bottom_overlay_metrics()?;
        let scale = self.sidebar_scale_factor.max(0.5);
        let replacement_row = self.search_replacement.is_some();
        let details_rows = if self.search_filters.details {
            2.0
        } else {
            0.0
        };
        let rows_above = replacement_row as u8 as f32 + details_rows;
        let panel_height = lh * (self.search_results.len().min(6) as f32 + 1.2 + rows_above);
        let start = self
            .search_index
            .saturating_sub(5)
            .min(self.search_results.len().saturating_sub(6));
        let results = self
            .search_results
            .iter()
            .enumerate()
            .skip(start)
            .take(6)
            .map(|(index, hit)| SearchResultView {
                index,
                location: format!(
                    "{}:{}",
                    self.tree.relative_path(&hit.path).display(),
                    hit.line + 1
                ),
                text: hit.text.trim().to_owned(),
                selected: index == self.search_index,
            })
            .collect();
        let filters = &self.search_filters;
        Some(ProjectSearchView {
            rect: ChromeRect::from_physical(
                (left, height - lh - panel_height, width, panel_height),
                scale,
            ),
            row_height: lh / scale,
            query: query.clone(),
            replacement: self.search_replacement.clone(),
            filters: filters
                .details
                .then(|| (filters.include.clone(), filters.exclude.clone())),
            focus: match filters.focus {
                SearchFocus::Include => SearchField::Include,
                SearchFocus::Exclude => SearchField::Exclude,
                SearchFocus::Query if self.search_editing_replacement => SearchField::Replacement,
                SearchFocus::Query => SearchField::Query,
            },
            count: self.search_results.len(),
            toggles: vec![
                self.toggle(
                    "search.option.regex",
                    filters.regex,
                    "projectSearch.toggleRegex",
                ),
                self.toggle(
                    "search.option.case",
                    filters.case_sensitive,
                    "projectSearch.toggleCase",
                ),
                self.toggle(
                    "search.option.word",
                    filters.whole_word,
                    "projectSearch.toggleWholeWord",
                ),
            ],
            results,
            labels: self.search_labels(),
        })
    }

    /// Gives `field` of the project search panel the keyboard, as Tab does.
    pub(crate) fn project_search_focus(&mut self, field: SearchField) {
        let (focus, replacement) = match field {
            SearchField::Query => (SearchFocus::Query, false),
            SearchField::Replacement => (SearchFocus::Query, self.search_replacement.is_some()),
            SearchField::Include => (SearchFocus::Include, false),
            SearchField::Exclude => (SearchFocus::Exclude, false),
        };
        self.search_filters.focus = focus;
        self.search_editing_replacement = replacement;
    }

    /// Puts `text` in `field` of the project search panel, as typing there does, and searches
    /// again when the query or a filter changed.
    pub(crate) fn project_search_set_text(&mut self, field: SearchField, text: &str) {
        if self.search_query.is_none() {
            return;
        }
        self.project_search_focus(field);
        let changed = match field {
            SearchField::Query => {
                self.search_query.replace(text.to_owned()).as_deref() != Some(text)
            }
            SearchField::Replacement => {
                if let Some(replacement) = self.search_replacement.as_mut() {
                    *replacement = text.to_owned();
                }
                false
            }
            SearchField::Include => {
                std::mem::replace(&mut self.search_filters.include, text.to_owned()) != text
            }
            SearchField::Exclude => {
                std::mem::replace(&mut self.search_filters.exclude, text.to_owned()) != text
            }
        };
        if changed {
            self.start_project_search();
        }
    }

    /// Opens result `index` of the project search, as Enter on it does.
    pub(crate) fn project_search_open_result(&mut self, index: usize) {
        if index < self.search_results.len() {
            self.search_index = index;
            self.execute_project_search_command("projectSearch.accept");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    fn app() -> (App, TempDir) {
        let dir = TempDir::new();
        let file = dir.path().join("main.rs");
        std::fs::write(&file, "fn main() {\n    let answer = 42;\n}\n").unwrap();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.open_file(file);
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 2.0;
        app.viewport_metrics = Some((2000.0, 1200.0, 40.0, 18.0));
        (app, dir)
    }

    #[test]
    fn the_find_bar_mirrors_the_search_and_takes_typed_text() {
        let (mut app, _dir) = app();
        assert!(app.find_bar_view().is_none());
        app.open_local_search(true);
        let view = app.find_bar_view().expect("the find bar");
        assert_eq!(view.row_height, 20.0);
        assert_eq!(view.replacement.as_deref(), Some(""));
        assert_eq!(view.toggles.len(), 5);
        assert!(view.toggles.iter().all(|toggle| !toggle.on));

        app.find_bar_set_text(false, "answer");
        app.find_bar_set_text(true, "value");
        let search = app.local_search.as_ref().unwrap();
        assert_eq!(
            (search.query.as_str(), search.replacement.as_str()),
            ("answer", "value")
        );
        assert!(search.edit_replacement);

        app.execute_find_command("find.toggleRegex");
        assert!(app.find_bar_view().unwrap().toggles[0].on);
    }

    #[test]
    fn the_project_search_panel_follows_its_fields_and_results() {
        let (mut app, _dir) = app();
        app.open_project_search_mode(true);
        app.toggle_project_search_details();
        let view = app.project_search_view().expect("the panel");
        assert_eq!(view.replacement.as_deref(), Some(""));
        assert_eq!(view.filters, Some((String::new(), String::new())));
        assert_eq!(view.focus, SearchField::Query);

        app.project_search_set_text(SearchField::Include, "*.rs");
        assert_eq!(app.search_filters.include, "*.rs");
        assert_eq!(
            app.project_search_view().unwrap().focus,
            SearchField::Include
        );
        app.project_search_set_text(SearchField::Replacement, "x");
        assert_eq!(app.search_replacement.as_deref(), Some("x"));
        assert_eq!(
            app.project_search_view().unwrap().focus,
            SearchField::Replacement
        );
        app.project_search_set_text(SearchField::Query, "answer");
        assert_eq!(app.search_query.as_deref(), Some("answer"));
    }
}
