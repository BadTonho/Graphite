//! The window in Portuguese: in many states, no text it draws or gives screen readers is the
//! English of a key that Portuguese translates differently. Such a text means a part of the
//! window took English where it should translate, or kept the language it started with.

use crate::app::workbench_harness::Workbench;
use graphite_i18n::{Language, Translator};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;
use vitral::view::Role;

fn portuguese() -> Language {
    Language::parse("pt-BR").expect("Portuguese is compiled in")
}

/// English texts that Portuguese translates differently, with one key each, for the report.
/// Texts with placeholders cannot be matched whole and are left out, and so are texts that
/// are also the Portuguese of some key ("Editor", "Terminal") and the names of keys.
fn english_only() -> BTreeMap<&'static str, &'static str> {
    let english = Translator::english();
    let portuguese = Translator::new(portuguese());
    let portuguese_texts: BTreeSet<&str> =
        portuguese.keys().map(|key| portuguese.text(key)).collect();
    english
        .keys()
        .filter_map(|key| {
            let text = english.text(key);
            let translated = portuguese.text(key);
            (translated != text
                && !KEY_NAMES.contains(&text)
                && !text.contains('{')
                && text.chars().any(char::is_alphabetic)
                && !portuguese_texts.contains(text))
            .then_some((text, key))
        })
        .collect()
}

/// Names of keys, shown beside menu items and in the keyboard shortcuts. They are written the
/// same in every language.
const KEY_NAMES: &[&str] = &[
    "Tab",
    "Delete",
    "Enter",
    "Escape",
    "Home",
    "End",
    "Insert",
    "Backspace",
    "Space",
    "PageUp",
    "PageDown",
    "Up",
    "Down",
    "Left",
    "Right",
];

/// A window started in Portuguese.
fn window() -> Workbench {
    Workbench::options().language(portuguese()).build()
}

/// Every text the window shows: drawn by the surface and the chrome, and the names screen
/// readers read.
fn shown(workbench: &mut Workbench) -> BTreeSet<String> {
    let mut texts: BTreeSet<String> = workbench
        .drawn_texts()
        .into_iter()
        .map(str::to_owned)
        .collect();
    texts.extend(workbench.ui.texts().into_iter().map(|info| info.text));
    texts.extend(
        workbench
            .ui
            .semantics()
            .nodes
            .iter()
            .map(|node| node.name.clone()),
    );
    texts
        .into_iter()
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
        .collect()
}

fn pt(key: &str) -> String {
    Translator::new(portuguese()).text(key).to_owned()
}

type State = (&'static str, fn(&mut Workbench));

/// The states the window is checked in, each reached from a fresh window in Portuguese.
fn states() -> Vec<State> {
    vec![
        ("the window as it opens", |_| {}),
        ("a file open in the editor", |w| w.open("src/main.rs")),
        ("the command palette", |w| {
            w.press("F1");
            w.frame_until(Duration::from_secs(5), |w| {
                !w.ui.all_by_role(Role::ListBox).is_empty()
            });
        }),
        ("Quick Open", |w| {
            w.run("workbench.action.quickOpen");
            w.frame_until(Duration::from_secs(5), |w| {
                !w.ui.all_by_role(Role::ListBoxOption).is_empty()
            });
        }),
        ("the File menu", |w| w.click_text(&pt("menubar.file"))),
        ("the Edit menu", |w| w.click_text(&pt("menubar.edit"))),
        ("the Selection menu", |w| {
            w.click_text(&pt("menubar.selection"))
        }),
        ("the More menu", |w| w.click_text(&pt("menubar.more"))),
        ("the Explorer's context menu", |w| {
            let rect =
                w.ui.find_text("README.md")
                    .expect("the Explorer shows README.md");
            w.right_click(vitral::core::Point::new(
                rect.origin.x + 4.0,
                rect.origin.y + 4.0,
            ));
        }),
        ("the editor's context menu", |w| {
            w.open("src/main.rs");
            let point = w.editor_point();
            w.right_click(point);
        }),
        ("the Search view", |w| {
            w.ui.click_role(Role::Tab, &pt("activity.search"));
            w.frame();
        }),
        ("Find in Files", |w| w.run("workbench.action.findInFiles")),
        ("Find in the editor", |w| {
            w.open("src/main.rs");
            w.focus_editor();
            w.press("ctrl+f");
        }),
        ("the Source Control view", |w| w.run("workbench.view.scm")),
        ("the Plugins view", |w| {
            w.ui.click_role(Role::Tab, &pt("activity.plugins"));
            w.frame();
        }),
        ("the problems panel", |w| {
            w.run("workbench.actions.view.problems")
        }),
        ("the output panel", |w| {
            w.run("workbench.action.output.toggleOutput")
        }),
        ("the Settings editor", |w| {
            w.run("workbench.action.openSettings2")
        }),
        ("the keyboard shortcuts", |w| {
            w.run("graphite.help.keyboardShortcuts")
        }),
        ("the layout menu", |w| {
            w.run("workbench.action.customizeLayout")
        }),
        ("the Outline", |w| {
            w.open("src/main.rs");
            w.run("workbench.action.toggleOutline");
        }),
        ("the file icon theme picker", |w| {
            w.run("workbench.action.selectIconTheme")
        }),
        ("the output channel picker", |w| {
            w.run("workbench.action.showOutputChannels")
        }),
    ]
}

#[test]
fn the_window_in_portuguese_shows_no_english_that_portuguese_translates() {
    let english = english_only();
    assert!(
        english.len() > 1000,
        "only {} English texts to look for",
        english.len()
    );
    let mut failures = Vec::new();
    for (state, reach) in states() {
        let mut workbench = window();
        reach(&mut workbench);
        workbench.frame();
        let found: Vec<String> = shown(&mut workbench)
            .into_iter()
            .filter_map(|text| {
                english
                    .get(text.as_str())
                    .map(|key| format!("{text:?} ({key})"))
            })
            .collect();
        if !found.is_empty() {
            failures.push(format!("{state}:\n    {}", found.join("\n    ")));
        }
    }
    assert!(
        failures.is_empty(),
        "English in the Portuguese window:\n  {}",
        failures.join("\n  ")
    );
}

#[test]
fn the_window_in_portuguese_shows_portuguese() {
    // The check above passes trivially if nothing translates; a few texts every window shows
    // must be in Portuguese.
    let mut workbench = window();
    workbench.open("src/main.rs");
    let texts = shown(&mut workbench);
    for key in ["menubar.file", "menubar.edit", "menubar.selection"] {
        let expected = pt(key);
        assert!(
            texts.contains(&expected),
            "the Portuguese window does not show {expected:?} ({key})"
        );
    }
}
