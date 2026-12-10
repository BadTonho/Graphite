//! Snapshots of what the window shows in a few states: every text the surface draws, with its
//! place and color, every text of the chrome, with its box, and the role and name of every
//! node screen readers get. Each state is compared with a file kept in `snapshots/`, so any
//! change to what a user sees, intended or not, shows up as a readable difference.
//!
//! When a change is intended, write the files again and review them in the diff:
//!
//! ```sh
//! GRAPHITE_UPDATE_SNAPSHOTS=1 cargo test -p graphite-app --bin graphite workbench_tests::snapshots
//! ```
//!
//! Text is measured with the fonts Graphite ships, never the system's, and the workspace's
//! name and path separators are normalized, so the files are the same on Windows and Linux.

use crate::app::workbench_harness::Workbench;
use graphite_render::Drawn;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::Duration;
use vitral::view::Role;

/// Where the snapshot files are kept, next to this file.
fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/app/workbench_tests/snapshots")
}

fn updating() -> bool {
    std::env::var_os("GRAPHITE_UPDATE_SNAPSHOTS").is_some_and(|value| value != "0")
}

/// The window's text as kept in a snapshot. The status message is cleared first: after a file
/// opens it names the file's full path, which differs between machines.
fn describe(workbench: &mut Workbench) -> String {
    workbench.app.borrow_mut().status.clear();
    workbench.frame();
    let root = workbench
        .root()
        .file_name()
        .expect("the workspace has a name")
        .to_string_lossy()
        .into_owned();
    let normalize = |text: &str| {
        text.replace(&root, "<workspace>")
            .replace(&root.to_uppercase(), "<WORKSPACE>")
            .replace('\\', "/")
    };
    let mut out = String::new();
    out.push_str("# surface\n");
    for item in &workbench.drawn {
        if let Drawn::Text {
            text, x, y, color, ..
        } = item
        {
            let _ = writeln!(
                out,
                "{:>5} {:>5} {} {:?}",
                x.round(),
                y.round(),
                hex(color),
                normalize(text)
            );
        }
    }
    out.push_str("# chrome\n");
    for info in workbench.ui.texts() {
        let rect = info.rect;
        let _ = writeln!(
            out,
            "{:>5} {:>5} {:>5} {:>5} {:?}",
            rect.origin.x.round(),
            rect.origin.y.round(),
            rect.size.width.round(),
            rect.size.height.round(),
            normalize(&info.text)
        );
    }
    out.push_str("# accessibility\n");
    for node in &workbench.ui.semantics().nodes {
        if node.name.is_empty() && node.role == Role::Group {
            continue;
        }
        let _ = writeln!(
            out,
            "{:?} {:?}{}{}",
            node.role,
            normalize(&node.name),
            if node.focusable { " focusable" } else { "" },
            if node.disabled { " disabled" } else { "" },
        );
    }
    out
}

fn hex(color: &[f32; 4]) -> String {
    color.iter().fold(String::from("#"), |mut out, channel| {
        let _ = write!(
            out,
            "{:02x}",
            (channel.clamp(0.0, 1.0) * 255.0).round() as u8
        );
        out
    })
}

/// Compares the window with the snapshot `name`, or writes it when updating.
fn check(name: &str, workbench: &mut Workbench) {
    let actual = describe(workbench);
    let path = folder().join(format!("{name}.txt"));
    if updating() {
        std::fs::create_dir_all(folder()).expect("create the snapshot folder");
        std::fs::write(&path, &actual).expect("write the snapshot");
        return;
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| {
            panic!(
                "no snapshot {}; write it with GRAPHITE_UPDATE_SNAPSHOTS=1",
                path.display()
            )
        })
        .replace("\r\n", "\n");
    if expected == actual {
        return;
    }
    let expected_lines: Vec<&str> = expected.lines().collect();
    let actual_lines: Vec<&str> = actual.lines().collect();
    let mut differences = Vec::new();
    for index in 0..expected_lines.len().max(actual_lines.len()) {
        let (before, after) = (expected_lines.get(index), actual_lines.get(index));
        if before != after {
            differences.push(format!(
                "line {}:\n    - {}\n    + {}",
                index + 1,
                before.unwrap_or(&"(none)"),
                after.unwrap_or(&"(none)")
            ));
        }
        if differences.len() == 12 {
            break;
        }
    }
    panic!(
        "the window no longer matches the snapshot {name} ({}). If the change is intended, \
         run with GRAPHITE_UPDATE_SNAPSHOTS=1 and review the diff.\n  {}",
        path.display(),
        differences.join("\n  ")
    );
}

fn ready() -> Workbench {
    let mut workbench = Workbench::new();
    workbench.open("src/main.rs");
    workbench.focus_editor();
    workbench
}

#[test]
fn snapshot_of_the_window_as_it_opens() {
    check("window", &mut Workbench::new());
}

#[test]
fn snapshot_of_a_file_open_in_the_editor() {
    check("editor", &mut ready());
}

#[test]
fn snapshot_of_the_command_palette() {
    let mut workbench = ready();
    workbench.press("F1");
    workbench.frame_until(Duration::from_secs(5), |w| {
        !w.ui.all_by_role(Role::ListBoxOption).is_empty()
    });
    workbench.type_text("primary side");
    workbench.frame();
    check("command-palette", &mut workbench);
}

#[test]
fn snapshot_of_the_file_menu() {
    let mut workbench = ready();
    workbench.click_text("File");
    check("file-menu", &mut workbench);
}

#[test]
fn snapshot_of_the_explorer_context_menu() {
    let mut workbench = ready();
    let rect = workbench
        .ui
        .find_text("README.md")
        .expect("the Explorer shows README.md");
    workbench.right_click(vitral::core::Point::new(
        rect.origin.x + 4.0,
        rect.origin.y + 4.0,
    ));
    check("explorer-context-menu", &mut workbench);
}

#[test]
fn snapshot_of_find_in_the_editor() {
    let mut workbench = ready();
    workbench.press("ctrl+f");
    workbench.type_text("hello");
    workbench.frame();
    check("find", &mut workbench);
}

#[test]
fn snapshot_of_the_problems_panel_and_two_editor_groups() {
    let mut workbench = ready();
    workbench.run("workbench.action.splitEditor");
    workbench.open("src/lib.rs");
    workbench.run("workbench.actions.view.problems");
    check("panel-and-groups", &mut workbench);
}

#[test]
fn snapshot_of_the_settings_editor() {
    let mut workbench = ready();
    workbench.run("workbench.action.openSettings2");
    check("settings", &mut workbench);
}

#[test]
fn snapshot_of_the_light_theme() {
    let mut workbench = ready();
    workbench.run("graphite.action.toggleTheme");
    check("light-theme", &mut workbench);
}

#[test]
fn snapshot_of_the_window_in_portuguese() {
    let mut workbench = Workbench::options()
        .language(graphite_i18n::Language::parse("pt-BR").unwrap())
        .build();
    workbench.open("src/main.rs");
    check("portuguese", &mut workbench);
}

/// The same window gives the same snapshot every time, so a difference always means a change.
#[test]
fn the_same_window_gives_the_same_snapshot() {
    let first = describe(&mut ready());
    let second = describe(&mut ready());
    assert_eq!(first, second);
}
