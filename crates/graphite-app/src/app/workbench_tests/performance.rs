//! Performance budgets of the whole window. Two kinds of checks:
//!
//! - Counts that must not grow with the document or the workspace: what a frame draws, the
//!   texts of the chrome and the nodes screen readers get. They need no clock, so they hold
//!   on any machine and under any load.
//! - Times, with wide margins, for regressions of an order of magnitude: work that turns
//!   quadratic, or a step that starts touching the whole document on every key. A key in a
//!   large file is compared with the same key in a small one, so the machine's speed cancels
//!   out.
//!
//! Tests run in debug builds and wait for every highlight, so the times are far above what
//! the released editor takes; `perf_audit` measures those (see `docs/en/contributing/testing.md`).

use crate::app::workbench_harness::Workbench;
use std::time::{Duration, Instant};
use vitral::view::Role;

/// About `lines` lines of Rust: functions of ten lines, as a long source file has.
fn rust_source(lines: usize) -> String {
    (0..lines / 10)
        .map(|n| {
            format!(
                "fn item_{n}(x: u32) -> u32 {{\n    let value = compute(x, \"text\");\n    if value > {n} {{\n        return value; // note\n    }}\n    other(value)\n        .len()\n        + 1\n}}\n\n"
            )
        })
        .collect()
}

/// A window with `big.rs`, of `lines` lines, open and the editor focused.
fn editing(lines: usize) -> Workbench {
    let mut workbench = Workbench::options()
        .file("big.rs", &rust_source(lines))
        .build();
    workbench.open("big.rs");
    workbench.focus_editor();
    workbench
}

/// The median time of `runs` runs of `case`, after one run to warm up.
fn median(runs: usize, mut case: impl FnMut()) -> Duration {
    case();
    let mut times: Vec<Duration> = (0..runs)
        .map(|_| {
            let start = Instant::now();
            case();
            start.elapsed()
        })
        .collect();
    times.sort();
    times[runs / 2]
}

/// What a frame puts on screen: items drawn by the surface, texts of the chrome and nodes of
/// the accessibility tree.
fn counts(workbench: &mut Workbench) -> [usize; 3] {
    [
        workbench.drawn.len(),
        workbench.ui.texts().len(),
        workbench.ui.semantics().nodes.len(),
    ]
}

#[test]
fn what_a_frame_shows_does_not_grow_with_the_document() {
    let mut small = editing(1_000);
    let mut large = editing(100_000);
    assert_eq!(
        counts(&mut small),
        counts(&mut large),
        "drawn items, chrome texts and accessibility nodes"
    );
    // In the middle of the file too, after scrolling there.
    for workbench in [&mut small, &mut large] {
        for _ in 0..20 {
            workbench.press("pagedown");
        }
    }
    let [drawn_small, ..] = counts(&mut small);
    let [drawn_large, texts, nodes] = counts(&mut large);
    assert!(
        drawn_large <= drawn_small + drawn_small / 10,
        "{drawn_large} items drawn in the middle of a large file, {drawn_small} in a small one"
    );
    assert!(
        texts < 100 && nodes < 150,
        "{texts} texts and {nodes} nodes"
    );
}

#[test]
fn the_explorer_builds_only_the_rows_in_view() {
    let mut options = Workbench::options();
    for file in 0..3_000 {
        options = options.file(&format!("file_{file:04}.txt"), "");
    }
    let mut workbench = options.build();
    let [_, texts, nodes] = counts(&mut workbench);
    assert!(
        workbench.chrome_shows("file_0000.txt"),
        "the Explorer lists the workspace"
    );
    assert!(
        texts < 150 && nodes < 200,
        "a workspace of 3 000 files gives {texts} texts and {nodes} accessibility nodes"
    );
}

/// How many times slower a key may be in a file a hundred times larger. Work proportional
/// to the document stays well under it in debug builds; work that grows faster does not.
const LARGE_FILE_SLOWDOWN: u32 = 40;

#[test]
fn keys_in_a_large_file_cost_about_what_they_cost_in_a_small_one() {
    let mut failures = Vec::new();
    for (name, keys) in [
        ("typing a character", "a"),
        ("Enter", "enter"),
        ("Backspace", "backspace"),
        ("Page Down", "pagedown"),
        ("Undo", "ctrl+z"),
        ("Down", "down"),
    ] {
        let mut times = [Duration::ZERO; 2];
        for (index, lines) in [1_000, 100_000].into_iter().enumerate() {
            let mut workbench = editing(lines);
            workbench.type_text("abc");
            times[index] = median(9, || {
                if keys == "a" {
                    workbench.type_text("a");
                } else {
                    workbench.press(keys);
                }
            });
        }
        let [small, large] = times;
        // Below a millisecond the comparison is noise.
        let floor = small.max(Duration::from_millis(1));
        if large > floor * LARGE_FILE_SLOWDOWN || large > Duration::from_secs(2) {
            failures.push(format!(
                "{name}: {large:?} in 100 000 lines, {small:?} in 1 000"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_wheel_in_a_large_file_costs_about_what_it_costs_in_a_small_one() {
    let mut times = [Duration::ZERO; 2];
    for (index, lines) in [1_000, 100_000].into_iter().enumerate() {
        let mut workbench = editing(lines);
        let point = workbench.editor_point();
        let mut down = true;
        times[index] = median(9, || {
            workbench.wheel(point, if down { 3.0 } else { -3.0 });
            down = !down;
        });
    }
    let [small, large] = times;
    assert!(
        large <= small.max(Duration::from_millis(1)) * LARGE_FILE_SLOWDOWN,
        "the wheel takes {large:?} in 100 000 lines, {small:?} in 1 000"
    );
}

#[test]
fn opening_windows_files_and_quick_open_stay_within_their_budget() {
    let start = Instant::now();
    let mut workbench = Workbench::options()
        .file("big.rs", &rust_source(100_000))
        .build();
    let window = start.elapsed();
    let start = Instant::now();
    workbench.open("big.rs");
    let open = start.elapsed();
    assert!(
        window < Duration::from_secs(10),
        "a new window took {window:?}"
    );
    assert!(
        open < Duration::from_secs(20),
        "opening and highlighting 100 000 lines took {open:?}"
    );

    let mut options = Workbench::options();
    for file in 0..3_000 {
        options = options.file(&format!("src/m{:02}/f{file:04}.rs", file / 100), "");
    }
    let mut workbench = options.build();
    let start = Instant::now();
    workbench.run("workbench.action.quickOpen");
    workbench.type_text("f2999");
    let found = workbench.frame_until(Duration::from_secs(20), |workbench| {
        // The match is drawn apart from the rest of the name, so read the option's name.
        workbench
            .names(Role::ListBoxOption)
            .iter()
            .any(|name| name.ends_with("f2999.rs"))
    });
    let quick_open = start.elapsed();
    assert!(found, "Quick Open did not find f2999.rs among 3 000 files");
    assert!(
        quick_open < Duration::from_secs(10),
        "Quick Open took {quick_open:?} to find one of 3 000 files"
    );
}
