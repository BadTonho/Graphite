//! Every default key binding, pressed in the whole window: the keys travel from the window
//! through the chrome to Graphite's key map and run the command the map gives for them. A
//! part of the chrome that takes keys it should leave to the editor shows up here.

use super::commands::{ready, LEAVES_THE_TEST};
use crate::app::command_system::command_execution::take_executed;
use crate::app::command_system::command_registry::CommandTarget;
use crate::keybindings::{default_bindings, Resolution};

/// Chords the window answers itself before the key map, as the File menu shows them, though
/// the key map binds them to other commands. Which one should win is still to be decided;
/// until then the window's own answer stays.
const ANSWERED_BY_THE_WINDOW: &[&str] = &["ctrl+k ctrl+o", "ctrl+k ctrl+r", "ctrl+k ctrl+s"];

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
        if LEAVES_THE_TEST.iter().any(|part| id.contains(part))
            || ANSWERED_BY_THE_WINDOW.contains(&keys)
        {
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
