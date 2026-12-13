//! What screen readers and keyboard users get from the whole window, in many states: every
//! element a user can act on has a name and a role that says what it does, and can be reached
//! from the keyboard.

use crate::app::workbench_harness::Workbench;
use std::time::Duration;
use vitral::view::{Role, SemanticNode};

/// Roles of the items of a list, tree, menu, grid or tab list. The keyboard moves between
/// them inside their container, which takes the focus, so they need not each take it.
fn is_item(role: Role) -> bool {
    matches!(
        role,
        Role::ListBoxOption
            | Role::TreeItem
            | Role::MenuItem
            | Role::MenuItemCheckBox
            | Role::MenuItemRadio
            | Role::Tab
            | Role::GridCell
            | Role::Row
            | Role::RadioButton
    )
}

/// What is wrong with `node` for assistive technologies, if anything.
fn problems(node: &SemanticNode) -> Vec<&'static str> {
    let mut found = Vec::new();
    let acts = node.role.is_interactive() || node.clickable;
    if (acts || node.role == Role::Image) && node.name.trim().is_empty() {
        found.push("has no name");
    }
    if node.clickable && !node.role.is_interactive() {
        found.push("reacts to clicks but its role does not say so");
    }
    // The keyboard scrolls what a scroll bar belongs to, so the bar need not take focus.
    let scroll_bar = node.role == Role::Slider && node.name.ends_with("scroll bar");
    if acts && !node.disabled && !node.focusable && !is_item(node.role) && !scroll_bar {
        found.push("cannot be reached from the keyboard");
    }
    found
}

fn describe(node: &SemanticNode) -> String {
    format!(
        "{:?} {:?} at ({:.0}, {:.0}) {:.0}x{:.0}",
        node.role,
        node.name,
        node.bounds.origin.x,
        node.bounds.origin.y,
        node.bounds.size.width,
        node.bounds.size.height
    )
}

/// Every problem in the window as it is now, described.
fn audit(workbench: &mut Workbench) -> Vec<String> {
    let mut found: Vec<String> = workbench
        .ui
        .semantics()
        .nodes
        .iter()
        .flat_map(|node| {
            problems(node)
                .into_iter()
                .map(move |problem| format!("{} {problem}", describe(node)))
        })
        .collect();
    found.sort();
    found.dedup();
    found
}

fn assert_accessible(workbench: &mut Workbench, state: &str) {
    let found = audit(workbench);
    assert!(
        found.is_empty(),
        "{state}: {} problem(s):\n  {}",
        found.len(),
        found.join("\n  ")
    );
}

/// A state of the window, by name, and how a fresh window reaches it.
type State = (&'static str, fn(&mut Workbench));

/// The states the window is checked in, each reached from a fresh window.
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
        ("the File menu", |w| w.click_text("File")),
        ("the Explorer's context menu", |w| {
            let rect =
                w.ui.find_text("README.md")
                    .expect("the Explorer shows README.md");
            w.right_click(vitral::core::Point::new(
                rect.origin.x + 4.0,
                rect.origin.y + 4.0,
            ));
        }),
        ("the Search view", |w| {
            w.ui.click_role(Role::Tab, "Search");
            w.frame();
        }),
        ("Find in Files", |w| w.run("workbench.action.findInFiles")),
        ("the Source Control view", |w| w.run("workbench.view.scm")),
        ("the Plugins view", |w| {
            w.ui.click_role(Role::Tab, "Plugins");
            w.frame();
        }),
        ("the panel", |w| w.run("workbench.actions.view.problems")),
        ("the Settings editor", |w| {
            w.run("workbench.action.openSettings2")
        }),
        ("the keyboard shortcuts", |w| {
            w.run("graphite.help.keyboardShortcuts")
        }),
        ("the layout menu", |w| {
            w.run("workbench.action.customizeLayout")
        }),
    ]
}

#[test]
fn every_state_names_and_reaches_what_a_user_can_act_on() {
    let mut failures = Vec::new();
    for (state, reach) in states() {
        let mut workbench = Workbench::new();
        reach(&mut workbench);
        workbench.frame();
        let found = audit(&mut workbench);
        if !found.is_empty() {
            failures.push(format!("{state}:\n  {}", found.join("\n  ")));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_window_as_it_opens_is_accessible() {
    let mut workbench = Workbench::new();
    assert_accessible(&mut workbench, "the window as it opens");
}

#[test]
fn the_title_bar_and_the_status_bar_name_their_buttons() {
    let mut workbench = Workbench::new();
    workbench.open("src/main.rs");
    let buttons = workbench.names(Role::Button);
    for name in [
        "Go back",
        "Go forward",
        "Quick access search",
        "Customize Layout...",
        "Toggle Primary Side Bar (Ctrl+B)",
        "Toggle Panel (Ctrl+J)",
        "Toggle Secondary Side Bar (Ctrl+Alt+B)",
        "Minimize",
        "Maximize",
        "Close",
        "UTF-8",
        "LF",
    ] {
        assert!(
            buttons.iter().any(|button| button == name),
            "no button {name:?} in {buttons:?}"
        );
    }
}

#[test]
fn enter_and_space_press_the_title_bar_and_status_bar_buttons() {
    let mut workbench = Workbench::new();
    workbench.open("src/main.rs");
    let panel = workbench.chrome.panel_visible.get_untracked();
    workbench
        .ui
        .focus_role(Role::Button, "Toggle Panel (Ctrl+J)");
    workbench.press("Enter");
    assert_ne!(workbench.chrome.panel_visible.get_untracked(), panel);
    workbench.press("Space");
    assert_eq!(workbench.chrome.panel_visible.get_untracked(), panel);

    workbench.ui.focus_role(Role::Button, "LF");
    workbench.press("Enter");
    assert!(
        workbench
            .names(Role::Button)
            .iter()
            .any(|name| name == "CRLF"),
        "Enter on the line ending item did not switch it to CRLF"
    );
}

/// The names Tab goes through from the focused element until `stop` holds for a name, at
/// most `limit` presses.
fn tab_through(
    workbench: &mut Workbench,
    limit: usize,
    stop: impl Fn(&str) -> bool,
) -> (Vec<String>, bool) {
    let mut visited = Vec::new();
    for _ in 0..limit {
        workbench.ui.tab();
        workbench.frame();
        let focused = workbench.ui.focused();
        let name = workbench
            .ui
            .semantics()
            .nodes
            .into_iter()
            .find(|node| Some(node.id) == focused)
            .map(|node| node.name)
            .unwrap_or_default();
        let done = stop(&name);
        visited.push(name);
        if done {
            return (visited, true);
        }
    }
    (visited, false)
}

#[test]
fn tab_goes_from_the_status_bar_around_to_the_title_bar_and_on_to_the_editor() {
    let mut workbench = Workbench::new();
    workbench.open("src/main.rs");
    workbench.ui.focus_role(Role::Button, "UTF-8");
    let (visited, wrapped) = tab_through(&mut workbench, 100, |name| name == "Go back");
    assert!(
        wrapped,
        "Tab from the status bar never reached Go back: {visited:?}"
    );
    assert!(
        visited.iter().any(|name| name == "LF"),
        "Tab skips the status bar: {visited:?}"
    );

    let (visited, reached) = tab_through(&mut workbench, 100, |name| name.starts_with("Editor"));
    assert!(
        reached,
        "Tab from the title bar never reached the editor: {visited:?}"
    );
    for name in [
        "Go forward",
        "Quick access search",
        "Toggle Panel (Ctrl+J)",
        "Minimize",
        "Close",
    ] {
        assert!(
            visited.iter().any(|visited| visited == name),
            "Tab skips {name:?}: {visited:?}"
        );
    }
}

#[test]
fn clicking_a_title_bar_button_leaves_typing_with_the_editor() {
    let mut workbench = Workbench::new();
    workbench.open("src/main.rs");
    workbench.focus_editor();
    let button = workbench.ui.get_by_role(Role::Button, "Go forward").bounds;
    workbench.click(vitral::core::Point::new(
        button.origin.x + button.size.width * 0.5,
        button.origin.y + button.size.height * 0.5,
    ));
    let before = workbench.active_text();
    workbench.type_text("x");
    assert_eq!(
        workbench.active_text().len(),
        before.len() + 1,
        "typing after the click did not reach the editor"
    );
}
