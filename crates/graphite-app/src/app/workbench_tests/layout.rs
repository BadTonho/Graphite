//! The workbench's layout holds at every window size, display scale and layout choice: the
//! surface fills the space the chrome leaves, the parts drawn on the surface do not overlap,
//! and nothing the chrome opens leaves the window.

use crate::app::workbench_harness::Workbench;
use crate::config::{ActivityBarPosition, PanelPosition};
use vitral::core::Rect;
use vitral::view::Role;

/// Window sizes from the smallest Graphite allows to a large monitor.
const SIZES: [(f32, f32); 4] = [
    (600.0, 420.0),
    (1200.0, 760.0),
    (1920.0, 1080.0),
    (2560.0, 1440.0),
];
const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];

/// Half a logical pixel, for edges rounded to physical pixels.
const SLACK: f32 = 0.5;

fn inside(rect: Rect, width: f32, height: f32) -> bool {
    rect.origin.x >= -SLACK
        && rect.origin.y >= -SLACK
        && rect.origin.x + rect.size.width <= width + SLACK
        && rect.origin.y + rect.size.height <= height + SLACK
}

/// `(x, y, width, height)` rectangles that share more than a pixel of area.
fn overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    let left = a.0.max(b.0);
    let right = (a.0 + a.2).min(b.0 + b.2);
    let top = a.1.max(b.1);
    let bottom = (a.1 + a.3).min(b.1 + b.3);
    right - left > 1.0 && bottom - top > 1.0
}

#[test]
fn the_surface_fills_the_space_between_the_title_bar_and_the_status_bar() {
    for (width, height) in SIZES {
        for scale in SCALES {
            let mut workbench = Workbench::options()
                .size(width, height)
                .scale(scale)
                .build();
            let surface = workbench.surface_rect();
            let at = format!("{width}x{height} at {scale}");
            assert_eq!(surface.origin.x, 0.0, "{at}");
            assert_eq!(
                surface.size.width, width,
                "{at}: the surface spans the window"
            );
            // The status bar is one line of chrome text tall, at the bottom of the window.
            let status_height = workbench.chrome.line_height.get_untracked();
            assert!(
                (surface.origin.y + surface.size.height + status_height - height).abs() <= 1.0,
                "{at}: the surface ends where the status bar starts ({surface:?})"
            );
            let (physical_width, physical_height, ..) = workbench.metrics();
            assert_eq!(physical_width, (surface.size.width * scale).round(), "{at}");
            assert_eq!(
                physical_height,
                (surface.size.height * scale).round(),
                "{at}"
            );
        }
    }
}

#[test]
fn hiding_the_status_bar_gives_its_space_to_the_surface() {
    let mut workbench = Workbench::new();
    let before = workbench.surface_rect();
    workbench
        .app
        .borrow_mut()
        .view_preferences
        .status_bar_visible = false;
    workbench.frame();
    let after = workbench.surface_rect();
    assert!(
        after.size.height > before.size.height + 10.0,
        "{before:?} -> {after:?}"
    );
    assert_eq!(after.origin.y + after.size.height, workbench.size().1);
}

/// Every layout choice the View menu and Customize Layout offer, on a small and a large
/// window: the side bar, the editor groups and the panel stay inside the surface and apart.
#[test]
fn the_parts_of_the_surface_never_overlap() {
    type Setup = fn(&mut crate::App);
    let setups: [(&str, Setup); 9] = [
        ("default", |_| {}),
        ("panel at the bottom", |app| {
            app.run_ui_command("workbench.actions.view.problems");
        }),
        ("panel on the right", |app| {
            app.run_ui_command("workbench.actions.view.problems");
            app.view_preferences.panel_position = PanelPosition::Right;
        }),
        ("side bar on the right", |app| {
            app.activity_bar_preferences.primary_sidebar_right = true;
            app.run_ui_command("workbench.actions.view.problems");
        }),
        ("no side bar", |app| {
            app.view_preferences.primary_sidebar_visible = false;
        }),
        ("activity bar at the top", |app| {
            app.activity_bar_preferences.position = ActivityBarPosition::Top;
        }),
        ("activity bar at the bottom", |app| {
            app.activity_bar_preferences.position = ActivityBarPosition::Bottom;
        }),
        ("hidden activity bar", |app| {
            app.activity_bar_preferences.position = ActivityBarPosition::Hidden;
        }),
        ("three editor groups", |app| {
            app.run_ui_command("workbench.action.splitEditorRight");
            app.run_ui_command("workbench.action.splitEditorDown");
        }),
    ];
    for (name, setup) in setups {
        for (width, height) in [(600.0, 420.0), (1920.0, 1080.0)] {
            let mut workbench = Workbench::options().size(width, height).build();
            workbench.open("notes.txt");
            setup(&mut workbench.app.borrow_mut());
            workbench.frame();
            let (surface_width, surface_height, line_height, _) = workbench.metrics();
            let app = workbench.app.borrow();
            let at = format!("{name} at {width}x{height}");
            let mut parts: Vec<(String, (f32, f32, f32, f32))> = Vec::new();
            if app.view_preferences.primary_sidebar_visible {
                let (left, sidebar_width) = app.primary_sidebar_bounds(surface_width);
                parts.push((
                    "side bar".into(),
                    (left, 0.0, sidebar_width, surface_height),
                ));
            }
            for (index, group) in app
                .group_rectangles(surface_width, surface_height, line_height)
                .iter()
                .enumerate()
            {
                assert!(
                    group.width > 0.0 && group.height > 0.0,
                    "{at}: group {index} has room"
                );
                parts.push((
                    format!("group {index}"),
                    (group.x, group.y, group.width, group.height),
                ));
            }
            if app.has_panel() {
                let panel = app.panel_bounds(surface_width, surface_height, line_height);
                parts.push((
                    "panel".into(),
                    (panel.x, panel.y, panel.width, panel.height),
                ));
            }
            for (name, rect) in &parts {
                assert!(
                    rect.0 >= -SLACK
                        && rect.1 >= -SLACK
                        && rect.0 + rect.2 <= surface_width + SLACK
                        && rect.1 + rect.3 <= surface_height + SLACK,
                    "{at}: {name} {rect:?} leaves the {surface_width}x{surface_height} surface"
                );
            }
            for (index, (first, a)) in parts.iter().enumerate() {
                for (second, b) in &parts[index + 1..] {
                    assert!(
                        !overlap(*a, *b),
                        "{at}: {first} {a:?} overlaps {second} {b:?}"
                    );
                }
            }
        }
    }
}

/// What the surface draws starts inside it: text placed off the surface means a part was laid
/// out for another size.
#[test]
fn the_surface_draws_its_text_inside_itself() {
    for (width, height) in SIZES {
        for scale in [1.0, 2.0] {
            let mut workbench = Workbench::options()
                .size(width, height)
                .scale(scale)
                .build();
            workbench.open("src/main.rs");
            workbench.run("workbench.actions.view.problems");
            let (surface_width, surface_height, ..) = workbench.metrics();
            for drawn in &workbench.drawn {
                if let graphite_render::Drawn::Text { text, x, y, .. } = drawn {
                    assert!(
                        *x >= -1.0 && *y >= -1.0 && *x < surface_width && *y < surface_height,
                        "{width}x{height} at {scale}: {text:?} drawn at ({x}, {y}) off the \
                         {surface_width}x{surface_height} surface"
                    );
                }
            }
        }
    }
}

/// The roles of what the chrome opens over the workbench. Their rows may scroll inside them,
/// so the containers are checked, not each row.
const OVERLAY_ROLES: [Role; 3] = [Role::Menu, Role::Dialog, Role::ListBox];

/// Checks that every menu, dialog and list the chrome shows lies inside the window.
fn assert_overlays_inside(workbench: &mut Workbench, what: &str) {
    let (width, height) = workbench.size();
    let mut seen = 0;
    for node in workbench.ui.semantics().nodes {
        if OVERLAY_ROLES.contains(&node.role) && node.bounds.size.width > 0.0 {
            seen += 1;
            assert!(
                inside(node.bounds, width, height),
                "{what} at {width}x{height}: {:?} {:?} at {:?} leaves the window",
                node.role,
                node.name,
                node.bounds
            );
        }
    }
    assert!(seen > 0, "{what} at {width}x{height}: something opened");
}

#[test]
fn pickers_menus_and_dialogs_stay_inside_the_window() {
    type Open = fn(&mut Workbench);
    let overlays: [(&str, Open); 6] = [
        ("the command palette", |w| {
            w.focus_editor();
            w.press("F1");
        }),
        ("Quick Open", |w| {
            w.focus_editor();
            w.press("Ctrl+P");
            // The rows come from the file index, built on a background thread.
            w.frame_until(std::time::Duration::from_secs(5), |w| {
                w.app
                    .borrow()
                    .quick_input_view()
                    .is_some_and(|view| !view.rows.is_empty())
            });
        }),
        ("the layout menu", |w| {
            w.run("workbench.action.customizeLayout")
        }),
        ("the Explorer's menu", |w| {
            let row = w.ui.find_text("notes.txt").expect("an explorer row").origin;
            w.right_click(vitral::core::Point::new(row.x + 2.0, row.y + 2.0));
        }),
        ("the first title bar menu", |w| {
            // Narrow windows fold every menu into "More".
            let first = if w.chrome_shows("File") {
                "File"
            } else {
                "More"
            };
            w.click_text(first)
        }),
        ("the keyboard shortcuts", |w| {
            w.run("graphite.help.keyboardShortcuts")
        }),
    ];
    for (name, open) in overlays {
        for (width, height) in SIZES {
            for scale in [1.0, 2.0] {
                let mut workbench = Workbench::options()
                    .size(width, height)
                    .scale(scale)
                    .build();
                workbench.open("notes.txt");
                open(&mut workbench);
                assert_overlays_inside(&mut workbench, &format!("{name} at scale {scale}"));
            }
        }
    }
}

/// The smallest window at the largest scale still leaves the editor room to show text.
#[test]
fn the_smallest_window_at_the_largest_scale_still_shows_the_editor() {
    let mut workbench = Workbench::options().size(600.0, 420.0).scale(2.0).build();
    workbench.open("notes.txt");
    assert!(workbench.surface_shows("first line"));
    let (width, height, line_height, _) = workbench.metrics();
    let groups = workbench
        .app
        .borrow()
        .group_rectangles(width, height, line_height);
    assert!(groups.iter().all(|group| group.width > line_height * 4.0));
}

/// The title bar's controls each keep their own place, however narrow the window.
#[test]
fn the_title_bar_controls_never_overlap() {
    for (width, height) in SIZES {
        let mut workbench = Workbench::options().size(width, height).build();
        let surface_top = workbench.surface_rect().origin.y;
        let controls: Vec<_> = workbench
            .ui
            .semantics()
            .nodes
            .into_iter()
            .filter(|node| {
                node.clickable
                    && node.bounds.origin.y + node.bounds.size.height <= surface_top + SLACK
                    && node.bounds.size.width > 0.0
            })
            .collect();
        assert!(
            controls.len() > 5,
            "{width}x{height}: the title bar has its controls"
        );
        for (index, a) in controls.iter().enumerate() {
            assert!(
                inside(a.bounds, width, height),
                "{width}x{height}: {:?} {:?} leaves the window at {:?}",
                a.role,
                a.name,
                a.bounds
            );
            for b in &controls[index + 1..] {
                let rect = |node: &vitral::view::SemanticNode| {
                    (
                        node.bounds.origin.x,
                        node.bounds.origin.y,
                        node.bounds.size.width,
                        node.bounds.size.height,
                    )
                };
                assert!(
                    !overlap(rect(a), rect(b)),
                    "{width}x{height}: {:?} {:?} at {:?} overlaps {:?} {:?} at {:?}",
                    a.role,
                    a.name,
                    a.bounds,
                    b.role,
                    b.name,
                    b.bounds
                );
            }
        }
    }
}
