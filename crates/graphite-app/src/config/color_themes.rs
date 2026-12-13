//! Color themes the user can pick from the Themes menu: the themes bundled with Graphite plus
//! every theme imported into the profile (imported settings, extensions and native plugins).
//! Visual themes, such as Graphite Simple, are listed apart (see `crate::visual_themes`).

use super::*;
use std::collections::{BTreeMap, HashSet};

/// Source of the bundled Graphite Classic Dark theme (preserves the classic dark palette).
const GRAPHITE_CLASSIC_DARK: &str = include_str!(
    "../../../../assets/themes/graphite-classic/themes/graphite-classic-dark-color-theme.json"
);

/// Source of the bundled Graphite Classic Light theme (preserves the classic light palette).
const GRAPHITE_CLASSIC_LIGHT: &str = include_str!(
    "../../../../assets/themes/graphite-classic/themes/graphite-classic-light-color-theme.json"
);

const BUNDLED_THEMES: &[(&str, &str)] = &[
    ("graphite-classic-dark.json", GRAPHITE_CLASSIC_DARK),
    ("graphite-classic-light.json", GRAPHITE_CLASSIC_LIGHT),
];

/// Folder inside `imported/themes` that holds the themes bundled with the application.
const BUNDLED_DIR: &str = "imported/themes/bundled";

/// Bundled files of earlier versions that are no longer color themes. Graphite Simple became a
/// visual theme built into the application.
const RETIRED_BUNDLED_THEMES: &[&str] = &["graphite-simple.json"];

/// A color theme that `workbench.colorTheme` can select by name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ColorTheme {
    pub name: String,
    pub dark: bool,
}

/// Writes the bundled themes into the profile so they are selectable like imported ones.
/// Files are rewritten only when their content differs, and retired ones are removed.
pub(crate) fn install_bundled_themes(config_root: &Path) {
    let dir = config_root.join(BUNDLED_DIR);
    for filename in RETIRED_BUNDLED_THEMES {
        let _ = fs::remove_file(dir.join(filename));
    }
    for (filename, content) in BUNDLED_THEMES {
        let file = dir.join(filename);
        if fs::read_to_string(&file).is_ok_and(|current| current == *content) {
            continue;
        }
        let _ = fs::create_dir_all(&dir).and_then(|_| fs::write(file, content));
    }
}

fn is_dark(theme: &Value) -> bool {
    !matches!(
        theme.get("type").and_then(Value::as_str),
        Some("light" | "hc-light")
    )
}

fn normalized(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Lists the selectable color themes of the profile, sorted by name without duplicates. A color
/// theme with the name of a visual theme is left out: that name selects the visual theme.
pub(crate) fn list_color_themes(config_root: &Path) -> Vec<ColorTheme> {
    let visual = crate::visual_themes::Registry::load(config_root);
    list_all_color_themes(config_root)
        .into_iter()
        .filter(|theme| visual.find(&theme.name).is_none())
        .collect()
}

fn list_all_color_themes(config_root: &Path) -> Vec<ColorTheme> {
    let themes_dir = config_root.join("imported/themes");
    let mut files = Vec::new();
    themes::collect_theme_files(&themes_dir, &mut files);
    files.sort();
    let mut claimed = HashSet::new();
    let mut named: Vec<(PathBuf, ColorTheme)> = Vec::new();
    let mut found: BTreeMap<String, ColorTheme> = BTreeMap::new();
    for file in files {
        let Some(theme) = fs::read_to_string(&file)
            .ok()
            .and_then(|text| parse_jsonc(&text).ok())
        else {
            continue;
        };
        if let Some(catalog) = theme.get("graphiteThemes").and_then(Value::as_object) {
            let labels: Vec<&str> = match theme.get("graphiteThemeLabels") {
                Some(Value::Array(labels)) => labels.iter().filter_map(Value::as_str).collect(),
                _ => catalog.keys().map(String::as_str).collect(),
            };
            for label in labels {
                let Some(relative) = catalog.get(label).and_then(Value::as_str) else {
                    continue;
                };
                let path = normalized(&file.parent().unwrap_or(&themes_dir).join(relative));
                let dark = fs::read_to_string(&path)
                    .ok()
                    .and_then(|text| parse_jsonc(&text).ok())
                    .is_none_or(|theme| is_dark(&theme));
                claimed.insert(path);
                found.insert(
                    label.to_lowercase(),
                    ColorTheme {
                        name: label.to_owned(),
                        dark,
                    },
                );
            }
        } else if ["colors", "tokenColors", "include"]
            .iter()
            .any(|key| theme.get(key).is_some())
        {
            if let Some(name) = theme.get("name").and_then(Value::as_str) {
                named.push((
                    normalized(&file),
                    ColorTheme {
                        name: name.to_owned(),
                        dark: is_dark(&theme),
                    },
                ));
            }
        }
    }
    for (path, theme) in named {
        if !claimed.contains(&path) {
            found.entry(theme.name.to_lowercase()).or_insert(theme);
        }
    }
    found.into_values().collect()
}

/// The effective `workbench.colorTheme` for the workspace, if any layer sets one.
pub(crate) fn selected_color_theme(
    config_root: &Path,
    workspace: &Path,
    translator: &Translator,
) -> Option<String> {
    let settings = settings::merge_settings(
        &settings::settings_paths_in(config_root, workspace),
        translator,
    )
    .ok()?;
    settings
        .get("workbench.colorTheme")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

/// Stores (or clears, with `None`) the user-level `workbench.colorTheme`.
pub(crate) fn set_color_theme(config_root: &Path, name: Option<&str>) -> Result<(), String> {
    let value = name.map(|name| Value::String(name.to_owned()));
    settings_edit::set_user_setting(config_root, "workbench.colorTheme", value.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn bundled_themes_are_installed_listed_and_selectable() {
        let temp = crate::test_support::TempDir::new();
        assert!(list_color_themes(temp.path()).is_empty());
        install_bundled_themes(temp.path());
        install_bundled_themes(temp.path());
        assert_eq!(
            list_color_themes(temp.path()),
            [
                ColorTheme {
                    name: "Graphite Classic Dark".into(),
                    dark: true
                },
                ColorTheme {
                    name: "Graphite Classic Light".into(),
                    dark: false
                },
            ]
        );
        let translator = Translator::english();
        set_color_theme(temp.path(), Some("Graphite Classic Light")).unwrap();
        assert_eq!(
            selected_color_theme(temp.path(), temp.path(), &translator).as_deref(),
            Some("Graphite Classic Light")
        );
        let light = imported_theme_colors_in(temp.path(), temp.path(), &translator).unwrap();
        assert_eq!(
            light.get("editor.background").map(String::as_str),
            Some("#ffffff")
        );
        assert_eq!(
            light.get("statusBar.background").map(String::as_str),
            Some("#005a9e")
        );
        set_color_theme(temp.path(), Some("Graphite Classic Dark")).unwrap();
        let dark = imported_theme_colors_in(temp.path(), temp.path(), &translator).unwrap();
        assert_eq!(
            dark.get("editor.background").map(String::as_str),
            Some("#1e1e1e")
        );
        assert_eq!(
            dark.get("editor.lineHighlightBackground")
                .map(String::as_str),
            Some("#37373d")
        );
        set_color_theme(temp.path(), None).unwrap();
        assert_eq!(
            selected_color_theme(temp.path(), temp.path(), &translator),
            None
        );
    }

    #[test]
    fn the_retired_graphite_simple_color_theme_is_removed_and_never_listed() {
        let temp = crate::test_support::TempDir::new();
        let old = temp.path().join(BUNDLED_DIR).join("graphite-simple.json");
        write(
            &old,
            r##"{"name":"Graphite Simple","colors":{"editor.background":"#1e1e1e"}}"##,
        );
        // An extension theme with the same name is hidden too: the name means the visual theme.
        write(
            &temp.path().join("imported/themes/vsix/x/theme.json"),
            r##"{"name":"graphite simple","colors":{"editor.background":"#ff0000"}}"##,
        );
        install_bundled_themes(temp.path());
        assert!(!old.exists());
        assert!(list_color_themes(temp.path())
            .iter()
            .all(|theme| !theme.name.eq_ignore_ascii_case("Graphite Simple")));
    }

    #[test]
    fn graphite_simple_is_the_default_and_fixes_its_colors() {
        let temp = crate::test_support::TempDir::new();
        let translator = Translator::english();
        write(
            &temp.path().join("settings.json"),
            r##"{"workbench.colorCustomizations":{"editor.background":"#ff0000"}}"##,
        );
        // Unset with the dark palette: Graphite Simple, which ignores color customizations.
        let active = resolve_active_theme(temp.path(), temp.path(), &translator).unwrap();
        assert!(active.fixed);
        assert_eq!(active.visual.name, "Graphite Simple");
        assert_eq!(
            active.colors.get("editor.background").map(String::as_str),
            Some("#1e1e1e")
        );
        // Selected by name, in any case, even with the light palette saved.
        save_dark_theme_in(temp.path(), false);
        write(
            &temp.path().join("settings.json"),
            r##"{"workbench.colorTheme":"graphite simple","workbench.colorCustomizations":{"editor.background":"#ff0000"}}"##,
        );
        let active = resolve_active_theme(temp.path(), temp.path(), &translator).unwrap();
        assert!(active.fixed && active.visual.is_dark());
        assert_eq!(
            active.colors.get("editor.background").map(String::as_str),
            Some("#1e1e1e")
        );
        // The built-in Light palette is not Graphite Simple; customizations apply to it.
        write(
            &temp.path().join("settings.json"),
            r##"{"workbench.colorCustomizations":{"editor.background":"#ff0000"}}"##,
        );
        let active = resolve_active_theme(temp.path(), temp.path(), &translator).unwrap();
        assert!(!active.fixed);
        assert_eq!(
            active.colors.get("editor.background").map(String::as_str),
            Some("#ff0000")
        );
    }

    #[test]
    fn an_external_visual_theme_is_selected_by_name() {
        let temp = crate::test_support::TempDir::new();
        let translator = Translator::english();
        write(
            &temp.path().join("visual-themes/ocean.json"),
            r##"{"name":"Ocean","appearance":"light","colors":{"editor.background":"#eef6ff"}}"##,
        );
        set_color_theme(temp.path(), Some("Ocean")).unwrap();
        let active = resolve_active_theme(temp.path(), temp.path(), &translator).unwrap();
        assert!(active.fixed && !active.visual.is_dark());
        assert_eq!(active.visual.name, "Ocean");
        assert_eq!(
            active.colors.get("editor.background").map(String::as_str),
            Some("#eef6ff")
        );
    }

    #[test]
    fn extension_themes_are_listed_once_by_label_with_their_brightness() {
        let temp = crate::test_support::TempDir::new();
        let dir = temp.path().join("imported/themes/vsix/pub.ext");
        write(
            &dir.join("themes/day.json"),
            r##"{"name":"Day File Name","type":"light","colors":{"editor.background":"#ffffff"}}"##,
        );
        write(
            &dir.join("themes/night.json"),
            r##"{"colors":{"editor.background":"#000000"}}"##,
        );
        write(
            &dir.join(".graphite-theme-catalog.json"),
            r#"{"graphiteThemes":{"day":"themes/day.json","Day":"themes/day.json","Night":"themes/night.json"},"graphiteThemeLabels":["Day","Night"]}"#,
        );
        write(&dir.join("package.json"), r#"{"name":"not-a-theme"}"#);
        write(
            &dir.join("base.json"),
            r##"{"colors":{"editor.foreground":"#eeeeee"}}"##,
        );
        assert_eq!(
            list_color_themes(temp.path()),
            [
                ColorTheme {
                    name: "Day".into(),
                    dark: false
                },
                ColorTheme {
                    name: "Night".into(),
                    dark: true
                },
            ]
        );
    }

    #[test]
    fn invalid_theme_files_are_ignored_and_names_are_not_duplicated() {
        let temp = crate::test_support::TempDir::new();
        let dir = temp.path().join("imported/themes");
        write(&dir.join("broken.json"), "{");
        write(&dir.join("a/one.json"), r##"{"name":"Same","colors":{}}"##);
        write(&dir.join("b/two.json"), r##"{"name":"same","colors":{}}"##);
        assert_eq!(list_color_themes(temp.path()).len(), 1);
    }
}
