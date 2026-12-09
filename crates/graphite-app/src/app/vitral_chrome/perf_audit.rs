//! Performance audit of the work Graphite does around each event under the Vitral runtime:
//! typing and scrolling in a large file, bringing the chrome up to date, and opening a large
//! workspace. These are measurements, not checks; they print the median of several runs.
//!
//! Run with `cargo test -p graphite-app --release -- --ignored perf_audit --nocapture`.

use super::ChromeState;
use crate::app::window::input::AppKeyEvent;
use std::time::{Duration, Instant};
use vitral::view::{Code, Key, ScrollDelta};

/// Runs `case` `runs` times (after one warm-up) and prints the median and the slowest run.
fn measure(name: &str, runs: usize, mut case: impl FnMut()) -> Duration {
    case();
    let mut times: Vec<Duration> = (0..runs)
        .map(|_| {
            let start = Instant::now();
            case();
            start.elapsed()
        })
        .collect();
    times.sort();
    let median = times[runs / 2];
    println!(
        "{name:<58} median {:>9.3} ms   max {:>9.3} ms",
        median.as_secs_f64() * 1000.0,
        times[runs - 1].as_secs_f64() * 1000.0
    );
    median
}

/// Runs `case` once, for work that changes the state it measures, and prints the time.
fn measure_once(name: &str, case: impl FnOnce()) -> Duration {
    let start = Instant::now();
    case();
    let elapsed = start.elapsed();
    println!(
        "{name:<58} once   {:>9.3} ms",
        elapsed.as_secs_f64() * 1000.0
    );
    elapsed
}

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

/// An app showing `lines` lines of Rust in a window of 1400 by 900 pixels.
fn app_with_large_file(dir: &std::path::Path, lines: usize) -> crate::App {
    let mut app = crate::App::new_with_options(dir.to_path_buf(), None, true);
    app.sidebar_scale_factor = 1.0;
    app.sidebar_window_width_px = 1400.0;
    app.viewport_metrics = Some((1400.0, 900.0, 20.0, 9.0));
    let path = dir.join("large.rs");
    std::fs::write(&path, rust_source(lines)).unwrap();
    app.open_file(path);
    app
}

fn character(text: &str) -> AppKeyEvent {
    AppKeyEvent {
        logical_key: Key::Character(text.into()),
        physical_key: Code::Letter('x'),
        text: Some(text.into()),
    }
}

#[test]
#[ignore = "performance audit; run in release with --ignored --nocapture"]
fn perf_audit_typing_scrolling_and_chrome_sync() {
    let dir = crate::test_support::TempDir::new();
    let mut app = app_with_large_file(dir.path(), 100_000);
    let chrome = ChromeState::new();
    chrome.sync_from_app(&app);
    app.editor_mut().set_cursor_line_col(50_000, 8);
    println!("-- 100 000-line Rust file of 10 000 functions, 1400x900 window --");

    measure("chrome sync, nothing changed", 200, || {
        chrome.sync_from_app(&app);
    });
    measure("typing one character (key handler only)", 200, || {
        app.handle_app_key_press(&character("a"));
    });
    measure("editing the text only (insert one character)", 200, || {
        app.editor_mut().insert("a");
    });
    measure(
        "language services after a key, nothing to send",
        200,
        || {
            app.sync_lsp_active();
        },
    );
    measure("typing one character + chrome sync", 200, || {
        app.handle_app_key_press(&character("a"));
        chrome.sync_from_app(&app);
    });
    app.refresh_highlights();
    measure("typing + highlighting the change", 200, || {
        app.handle_app_key_press(&character("a"));
        app.refresh_highlights();
    });
    app.mouse = vitral::core::Point::new(700.0, 450.0);
    measure("wheel, three lines down + chrome sync", 200, || {
        app.handle_mouse_wheel(ScrollDelta::Lines { x: 0.0, y: 1.0 });
        chrome.sync_from_app(&app);
    });
    measure("editor text view (screen reader model)", 200, || {
        std::hint::black_box(app.editor_text_view());
    });
    measure("editor chrome view (breadcrumbs, scroll bar)", 200, || {
        std::hint::black_box(app.editor_chrome_view());
    });
    measure("surface regions (tabs, diff/merge controls)", 200, || {
        std::hint::black_box(app.surface_regions());
    });
    measure("status bar segments", 200, || {
        std::hint::black_box(app.status_bar_segments());
    });
    measure("explorer view", 200, || {
        std::hint::black_box(app.explorer_view());
    });
}

#[test]
#[ignore = "performance audit; run in release with --ignored --nocapture"]
fn perf_audit_opening_a_large_file() {
    let dir = crate::test_support::TempDir::new();
    let path = dir.path().join("large.rs");
    std::fs::write(&path, rust_source(100_000)).unwrap();
    println!("-- opening a 100 000-line Rust file of 10 000 functions --");
    let mut app = crate::App::new_with_options(dir.path().to_path_buf(), None, true);
    app.sidebar_scale_factor = 1.0;
    app.sidebar_window_width_px = 1400.0;
    app.viewport_metrics = Some((1400.0, 900.0, 20.0, 9.0));
    measure_once("open_file (read, decode, buffer, language)", || {
        app.open_file(path.clone());
    });
    measure_once(
        "first syntax parse + highlighting the rows on screen",
        || {
            app.refresh_highlights();
        },
    );
    measure_once("first chrome sync with the file open", || {
        ChromeState::new().sync_from_app(&app);
    });
}

#[test]
#[ignore = "performance audit; run in release with --ignored --nocapture"]
fn perf_audit_opening_a_large_workspace() {
    let dir = crate::test_support::TempDir::new();
    let body = "fn handler() -> u32 {\n    42\n}\n".repeat(20);
    for folder in 0..40 {
        let nested = dir.path().join(format!("src/module_{folder:02}/nested"));
        std::fs::create_dir_all(&nested).unwrap();
        for file in 0..50 {
            std::fs::write(nested.join(format!("file_{file:02}.rs")), &body).unwrap();
        }
    }
    println!("-- workspace of 2 000 files in 80 folders --");
    measure("opening the workspace (App::new)", 10, || {
        let app = crate::App::new_with_options(dir.path().to_path_buf(), None, true);
        std::hint::black_box(&app);
    });
    let app = crate::App::new_with_options(dir.path().to_path_buf(), None, true);
    measure("first chrome sync of the opened workspace", 10, || {
        ChromeState::new().sync_from_app(&app);
    });
}
