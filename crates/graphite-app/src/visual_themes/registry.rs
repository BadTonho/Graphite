//! The visual themes Graphite can use: the built-in ones, then those installed as JSON files
//! in the profile's `visual-themes` folder.

use super::graphite_simple;
use super::model::{ThemeOrigin, VisualTheme};
use std::fs;
use std::path::{Path, PathBuf};

/// Folder of the profile that holds visual themes from outside Graphite, one JSON file each.
pub(crate) const EXTERNAL_DIR: &str = "visual-themes";

/// The themes built into Graphite, the default first. They cannot be edited or replaced.
pub(crate) fn built_in() -> Vec<VisualTheme> {
    vec![graphite_simple::theme()]
}

/// A theme file that could not be used, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RejectedTheme {
    pub path: PathBuf,
    pub reason: RejectReason,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RejectReason {
    Unreadable,
    Invalid(String),
    /// Its name is empty or blank.
    NoName,
    /// Its name is a built-in theme's, which a file cannot replace.
    BuiltInName,
    /// An earlier file already has its name.
    Duplicate,
    /// A menu size is out of range.
    BadMetrics,
}

/// Every theme available in the profile at `config_root`, and the files that were refused.
#[derive(Clone, Debug, Default)]
pub(crate) struct Registry {
    pub themes: Vec<VisualTheme>,
    pub rejected: Vec<RejectedTheme>,
}

impl Registry {
    /// Built-in themes only.
    pub(crate) fn built_in_only() -> Self {
        Self {
            themes: built_in(),
            rejected: Vec::new(),
        }
    }

    /// Built-in themes, then the valid theme files of `config_root/visual-themes`, sorted by
    /// file name. Names are compared without case; a file never replaces a theme listed before
    /// it, built-in or not.
    pub(crate) fn load(config_root: &Path) -> Self {
        let mut registry = Self::built_in_only();
        let Ok(entries) = fs::read_dir(config_root.join(EXTERNAL_DIR)) else {
            return registry;
        };
        let mut files: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.is_file()
                    && path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
            })
            .collect();
        files.sort();
        for path in files {
            match registry.check(&path) {
                Ok(theme) => registry.themes.push(theme),
                Err(reason) => registry.rejected.push(RejectedTheme { path, reason }),
            }
        }
        registry
    }

    fn check(&self, path: &Path) -> Result<VisualTheme, RejectReason> {
        let text = fs::read_to_string(path).map_err(|_| RejectReason::Unreadable)?;
        let mut theme: VisualTheme = serde_json::from_str(&text)
            .map_err(|error| RejectReason::Invalid(error.to_string()))?;
        theme.name = theme.name.trim().to_owned();
        if theme.name.is_empty() {
            return Err(RejectReason::NoName);
        }
        if let Some(existing) = self.find(&theme.name) {
            return Err(if existing.is_built_in() {
                RejectReason::BuiltInName
            } else {
                RejectReason::Duplicate
            });
        }
        if !theme.menus.is_valid()
            || !theme.motion.is_valid()
            || !theme.typography.line_height.is_finite()
            || !(0.5..=4.0).contains(&theme.typography.line_height)
            || !theme.shape.corner_radius.is_finite()
            || !(0.0..=64.0).contains(&theme.shape.corner_radius)
        {
            return Err(RejectReason::BadMetrics);
        }
        theme.typography.weight = theme.typography.weight.clamp(100, 900);
        theme.origin = ThemeOrigin::External(path.to_path_buf());
        Ok(theme)
    }

    /// The theme named `name`, ignoring case.
    pub(crate) fn find(&self, name: &str) -> Option<&VisualTheme> {
        let name = name.trim();
        self.themes
            .iter()
            .find(|theme| theme.name.eq_ignore_ascii_case(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, file: &str, text: &str) {
        let dir = root.join(EXTERNAL_DIR);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(file), text).unwrap();
    }

    #[test]
    fn graphite_simple_is_the_first_built_in_theme() {
        let themes = built_in();
        assert_eq!(themes[0].name, "Graphite Simple");
        assert!(themes[0].is_built_in());
        assert!(themes[0].is_dark());
    }

    #[test]
    fn external_themes_load_with_defaults_and_never_replace_built_in_ones() {
        let temp = crate::test_support::TempDir::new();
        write(
            temp.path(),
            "a-ocean.json",
            r##"{"name":"Ocean","appearance":"light","colors":{"editor.background":"#eef6ff"},"shape":{"cornerRadius":6}}"##,
        );
        write(
            temp.path(),
            "b-fake.json",
            r##"{"name":"graphite simple","colors":{"editor.background":"#ff0000"}}"##,
        );
        write(temp.path(), "c-dup.json", r#"{"name":"OCEAN"}"#);
        write(temp.path(), "d-broken.json", "{");
        write(temp.path(), "e-blank.json", r#"{"name":"  "}"#);
        write(
            temp.path(),
            "f-huge.json",
            r#"{"name":"Huge","menus":{"rowHeight":5000}}"#,
        );
        write(temp.path(), "g-unknown.json", r#"{"name":"X","oops":1}"#);
        write(
            temp.path(),
            "h-slow.json",
            r#"{"name":"Slow","motion":{"overlayDurationMs":5000}}"#,
        );
        write(
            temp.path(),
            "i-gentle.json",
            r#"{"name":"Gentle","motion":{"overlayDurationMs":150,"overlaySlide":4}}"#,
        );
        write(temp.path(), "notes.txt", "not a theme");

        let registry = Registry::load(temp.path());
        let names: Vec<_> = registry.themes.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Graphite Simple", "Ocean", "Gentle"]);

        let ocean = registry.find("ocean").unwrap();
        assert!(!ocean.is_built_in());
        assert!(!ocean.is_dark());
        assert_eq!(ocean.shape.corner_radius, 6.0);
        assert!(!ocean.shape.shadows);
        assert_eq!(ocean.menus, graphite_simple::MENUS);
        assert_eq!(ocean.typography, graphite_simple::TYPOGRAPHY);
        assert_eq!(
            ocean.motion,
            graphite_simple::MOTION,
            "no motion unless asked for"
        );
        let gentle = registry.find("gentle").unwrap();
        assert_eq!(gentle.motion.overlay_duration_ms, 150);
        assert_eq!(gentle.motion.overlay_slide, 4.0);

        // The built-in theme is untouched by the file that tried to take its name.
        assert_eq!(
            registry.find("Graphite Simple").unwrap(),
            &graphite_simple::theme()
        );

        let reasons: Vec<_> = registry
            .rejected
            .iter()
            .map(|r| {
                (
                    r.path.file_name().unwrap().to_string_lossy().into_owned(),
                    std::mem::discriminant(&r.reason),
                )
            })
            .collect();
        let expect =
            |file: &str, reason: RejectReason| (file.to_owned(), std::mem::discriminant(&reason));
        assert_eq!(
            reasons,
            [
                expect("b-fake.json", RejectReason::BuiltInName),
                expect("c-dup.json", RejectReason::Duplicate),
                expect("d-broken.json", RejectReason::Invalid(String::new())),
                expect("e-blank.json", RejectReason::NoName),
                expect("f-huge.json", RejectReason::BadMetrics),
                expect("g-unknown.json", RejectReason::Invalid(String::new())),
                expect("h-slow.json", RejectReason::BadMetrics),
            ]
        );
    }

    #[test]
    fn a_profile_without_the_folder_has_only_built_in_themes() {
        let temp = crate::test_support::TempDir::new();
        let registry = Registry::load(temp.path());
        assert_eq!(registry.themes, built_in());
        assert!(registry.rejected.is_empty());
    }
}
