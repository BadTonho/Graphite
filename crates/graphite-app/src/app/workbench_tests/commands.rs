//! Every registered command, run through the whole window: none panics, and the window still
//! draws after each.

use crate::app::command_system::command_registry::registry;
use crate::app::workbench_harness::Workbench;
use std::panic::{catch_unwind, AssertUnwindSafe};

/// Parts of command ids that reach outside the test: they quit or open windows and processes,
/// open pages in the browser or folders in the system's file manager, use the network, run
/// shells, tasks, debuggers or kernels, or read another editor's settings from the user's
/// home folder. Their effects are covered by their own tests with fakes.
pub(super) const LEAVES_THE_TEST: &[&str] = &[
    // The process and its windows.
    "workbench.action.quit",
    "newWindow",
    "InNewWindow",
    "reloadWindow",
    "closeWindow",
    "restart",
    "Restart",
    "relaunch",
    "troubleshootIssue",
    // Pages and folders outside the window.
    "openExternal",
    "IssueReporter",
    "reportIssue",
    "openExtensionsFolder",
    "openSyncBackupsFolder",
    "revealFileInOS",
    "revealInOS",
    "openContainingFolder",
    "ports.open",
    "showLogs",
    "help.open",
    "website",
    "Website",
    "documentation",
    "Documentation",
    // Settings of another editor, read from the home folder.
    "import",
    "Import",
    // The network.
    "update.",
    "checkForUpdate",
    "syncData",
    "userData",
    "scm.fetch",
    "scm.pull",
    "scm.push",
    "scm.sync",
    "scm.clone",
    "scm.publish",
    "PullRequest",
    "extensions.install",
    "extensions.update",
    "extensions.action.checkForUpdates",
    "extensions.action.updateAll",
    "recentlyPublished",
    "showPopular",
    "showRecommended",
    "Marketplace",
    "remote.",
    "Ssh",
    "signin",
    "chat.retry",
    "chat.sendTo",
    "continueTask",
    "askSelection",
    "fixDiagnostics",
    "rephrase",
    // Shells, tasks, debuggers, kernels and test runs.
    "terminal.new",
    "terminal.split",
    "toggleTerminal",
    "runActiveFile",
    "runSelectedText",
    "InTerminal",
    "InIntegratedTerminal",
    "tasks.",
    "debug.start",
    "debug.run",
    "startFromConfig",
    "installAdditionalDebuggers",
    "notebook.execute",
    "runCells",
    "runSingleCell",
    "Kernel",
    "codeLens.run",
    "tests.run",
    // Commands that exist only for the command system's own tests.
    "graphite.test.",
];

/// The ids of every registered command the sweep runs, sorted.
pub(super) fn commands() -> Vec<&'static str> {
    let mut ids: Vec<&'static str> = registry()
        .iter()
        .map(|command| command.id)
        .filter(|id| !LEAVES_THE_TEST.iter().any(|part| id.contains(part)))
        .collect();
    ids.sort_unstable();
    ids
}

pub(super) fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|text| (*text).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic without a message".to_owned())
}

/// A window with a file open, as most commands expect.
pub(super) fn ready() -> Workbench {
    let mut workbench = Workbench::new();
    workbench.open("src/main.rs");
    workbench.focus_editor();
    workbench
}

/// Runs `ids` one after another in the same window, each followed by a frame. Returns the
/// commands that panicked or left the window unable to draw, with what went wrong; the window
/// starts again after each of those.
fn sweep(ids: &[&str]) -> Vec<String> {
    let mut failures = Vec::new();
    let mut workbench = ready();
    for id in ids {
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            workbench.run(id);
            workbench.frame();
            // The window still shows Graphite's surface and lays it out.
            workbench.surface_rect();
            assert!(
                workbench.app.try_borrow_mut().is_ok(),
                "the command left the workbench borrowed"
            );
        }));
        if let Err(payload) = outcome {
            failures.push(format!("{id}: {}", panic_text(payload.as_ref())));
            workbench = ready();
        }
    }
    failures
}

#[test]
fn the_sweep_runs_most_commands() {
    let ran = commands().len();
    let all = registry().iter().count();
    assert!(
        ran * 10 >= all * 8,
        "only {ran} of {all} commands run in the sweep; the list of commands it skips grew too far"
    );
}

#[test]
fn every_command_runs_in_a_fresh_window_without_breaking_it() {
    let ids = commands();
    let mut failures = Vec::new();
    for id in &ids {
        failures.extend(sweep(&[id]));
    }
    assert!(
        failures.is_empty(),
        "{} of {} commands failed:\n  {}",
        failures.len(),
        ids.len(),
        failures.join("\n  ")
    );
}

#[test]
fn every_command_runs_after_all_the_ones_before_it() {
    let ids = commands();
    let failures = sweep(&ids);
    assert!(
        failures.is_empty(),
        "{} of {} commands failed one after another:\n  {}",
        failures.len(),
        ids.len(),
        failures.join("\n  ")
    );
}
