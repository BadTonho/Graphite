//! Every default key binding, pressed in the whole window: the keys travel from the window
//! through the chrome to Graphite's key map and run the command the map gives for them. A
//! part of the chrome that takes keys it should leave to the editor shows up here.

use super::commands::{ready, LEAVES_THE_TEST};
use crate::app::command_system::command_execution::take_executed;
use crate::app::command_system::command_registry::CommandTarget;
use crate::keybindings::{default_bindings, Resolution};

/// What the key map runs for `keys`, a stroke or a chord, in the window as it is now.
fn expected(
    workbench: &mut crate::app::workbench_harness::Workbench,
    keys: &str,
) -> Option<String> {
    let mut app = workbench.app.borrow_mut();
    app.refresh_command_context();
    let target = CommandTarget::View(app.editor_groups.active_view().id.0);
    let context = app.context_keys.resolve_target(target);
    let mut resolution = Resolution::Unmatched;
    for stroke in keys.split(' ') {
        resolution = app.keymap.resolve(stroke, &context);
    }
    match resolution {
        Resolution::Command { id, .. } => Some(id),
        _ => None,
    }
}

#[test]
fn every_default_key_binding_reaches_its_command_through_the_window() {
    let mut keys: Vec<&str> = default_bindings()
        .iter()
        .map(|(keys, _, _)| *keys)
        .collect();
    keys.sort_unstable();
    keys.dedup();
    let mut checked = 0;
    let mut failures = Vec::new();
    for keys in keys {
        let mut workbench = ready();
        let Some(id) = expected(&mut workbench, keys) else {
            // Nothing is bound to these keys while the editor has the focus.
            continue;
        };
        if LEAVES_THE_TEST.iter().any(|part| id.contains(part)) {
            continue;
        }
        take_executed();
        workbench.press(keys);
        let ran = take_executed();
        checked += 1;
        if !ran.contains(&id) {
            failures.push(format!("{keys} should run {id}, ran {ran:?}"));
        }
    }
    assert!(
        checked >= 100,
        "only {checked} bindings apply in the editor"
    );
    assert!(
        failures.is_empty(),
        "{} of {checked} key bindings did not reach their command:\n  {}",
        failures.len(),
        failures.join("\n  ")
    );
}

#[test]
fn the_file_chords_open_a_folder_the_shortcuts_and_their_reference() {
    use crate::app::file_dialog::{take_requests, DialogKind};
    let mut workbench = ready();
    take_requests();
    workbench.press("ctrl+k ctrl+o");
    assert!(
        take_requests()
            .iter()
            .any(|request| request.kind == DialogKind::OpenFolder),
        "Ctrl+K Ctrl+O did not ask for a folder"
    );

    let mut workbench = ready();
    workbench.press("ctrl+k ctrl+s");
    assert!(
        workbench
            .active_path()
            .is_some_and(|path| path.ends_with("keybindings.json")),
        "Ctrl+K Ctrl+S did not open the keyboard shortcuts"
    );

    let mut workbench = ready();
    take_executed();
    workbench.press("ctrl+k s");
    assert!(take_executed().contains(&"workbench.action.files.saveAll".to_owned()));

    let mut workbench = ready();
    workbench.press("ctrl+k ctrl+r");
    assert!(
        workbench.chrome_shows("Keyboard Shortcuts Reference"),
        "Ctrl+K Ctrl+R did not open the shortcuts reference"
    );
}

#[test]
fn ctrl_shift_p_opens_the_command_palette_from_the_editor() {
    let mut workbench = ready();
    take_executed();
    workbench.press("ctrl+shift+p");
    assert!(take_executed().contains(&"workbench.action.showCommands".to_owned()));
}
