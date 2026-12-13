//! One test for each regression the move to Vitral brought and 0.2.0 fixed, run through the
//! whole window. Each test names the changelog entry it guards.

use crate::app::workbench_harness::Workbench;
use std::time::Duration;
use vitral::core::Point;
use vitral::prelude::CursorIcon;

/// A file of `lines` numbered lines, `line 0` to `line {lines - 1}`.
fn numbered(lines: usize) -> String {
    (0..lines).map(|line| format!("line {line}\n")).collect()
}

/// "With word wrap on, the mouse wheel scrolls the editor in the native window again."
#[test]
fn with_word_wrap_on_the_wheel_scrolls_the_editor() {
    let mut workbench = Workbench::options()
        .file("long.txt", &numbered(300))
        .build();
    workbench.app.borrow_mut().word_wrap_setting = Some(true);
    workbench.open("long.txt");
    assert!(workbench.app.borrow().word_wrap());
    let point = workbench.editor_point();
    workbench.move_pointer(point);
    workbench.wheel(point, 3.0);
    assert!(
        workbench.scroll_line() > 0,
        "the wheel scrolled the wrapped text"
    );
    assert!(!workbench.surface_shows("line 0"));
}

/// "View > Full Screen works again."
#[test]
fn full_screen_asks_the_window_to_cover_the_screen() {
    let mut workbench = Workbench::new();
    workbench.window_commands();
    workbench.run("workbench.action.toggleFullScreen");
    let commands = workbench.window_commands();
    assert!(
        commands
            .iter()
            .any(|command| command.starts_with("SetFullscreen(") && command.ends_with("true)")),
        "{commands:?}"
    );
}

/// "With the command palette or a symbol picker open, the arrow keys move the list selection
/// instead of moving the editor cursor behind it."
#[test]
fn arrow_keys_move_the_palette_selection_not_the_editor_caret() {
    let mut workbench = Workbench::new();
    workbench.open("notes.txt");
    workbench.click_drawn_text("second line", 3);
    let caret = workbench.caret();
    workbench.press("F1");
    let first = workbench
        .app
        .borrow()
        .quick_input_view()
        .expect("the command palette is open")
        .selected;
    workbench.press("ArrowDown");
    workbench.press("ArrowDown");
    let view = workbench.app.borrow().quick_input_view().unwrap();
    assert_ne!(view.selected, first, "the list selection moved");
    assert_eq!(workbench.caret(), caret, "the editor caret stayed");
}

/// "The Workspace Trust banner buttons work again."
#[test]
fn the_trust_banner_buttons_trust_or_restrict_the_folder() {
    for (button, trusted) in [("trust", true), ("restrict", false)] {
        let mut workbench = Workbench::new();
        let trust_file = workbench.root().join("trust.json");
        workbench.app.borrow_mut().workspace_trust =
            Some(crate::app::phase5::WorkspaceTrust::open(trust_file).unwrap());
        workbench.frame();
        let banner = workbench
            .app
            .borrow()
            .trust_banner_view()
            .expect("an untrusted folder shows the banner");
        let label = if trusted {
            banner.trust_label
        } else {
            banner.restrict_label
        };
        workbench.click_text(&label);
        let app = workbench.app.borrow();
        assert!(
            app.trust_banner_view().is_none(),
            "the {button} button hides the banner"
        );
        assert_eq!(app.vsix_workspace_trusted(), trusted, "after {button}");
    }
}

#[test]
fn the_primary_sidebar_can_shrink_when_dragging_into_the_explorer() {
    let mut workbench = Workbench::new();
    let original = workbench.app.borrow().sidebar_width_px();
    let edge = workbench.surface_point(original, 100.0);
    let narrower = workbench.surface_point(original - 56.0, 100.0);
    let wider = workbench.surface_point(original + 60.0, 100.0);

    workbench
        .ui
        .pointer_down(edge, vitral::view::MouseButton::Left);
    workbench.frame();
    workbench.move_pointer(wider);
    assert_eq!(workbench.app.borrow().sidebar_width_px(), original + 60.0);
    workbench.move_pointer(narrower);
    assert_eq!(workbench.app.borrow().sidebar_width_px(), original - 56.0);
    let minimum = {
        let app = workbench.app.borrow();
        app.activity_bar_width_px() + crate::config::MIN_SIDEBAR_WIDTH
    };
    let inside_explorer = workbench.surface_point(minimum - 32.0, 100.0);
    workbench
        .ui
        .pointer_up(inside_explorer, vitral::view::MouseButton::Left);
    workbench.frame();

    assert!(!workbench.app.borrow().sidebar_resize_dragging);
    assert_eq!(workbench.app.borrow().sidebar_width_px(), minimum);
    workbench.move_pointer(wider);
    assert_eq!(workbench.app.borrow().sidebar_width_px(), minimum);
}

#[test]
fn cancelling_the_primary_sidebar_drag_releases_the_pointer() {
    let mut workbench = Workbench::options().scale(2.0).build();
    let original = workbench.app.borrow().sidebar_width_px();
    let edge = workbench.surface_point(original, 160.0);
    let narrower = workbench.surface_point(original - 80.0, 160.0);

    workbench
        .ui
        .pointer_down(edge, vitral::view::MouseButton::Left);
    workbench.frame();
    workbench.move_pointer(narrower);
    assert_eq!(workbench.app.borrow().sidebar_width_px(), original - 80.0);

    workbench.ui.tree().pointer_cancel();
    workbench.frame();
    assert!(!workbench.app.borrow().sidebar_resize_dragging);
    workbench.move_pointer(edge);
    assert_eq!(workbench.app.borrow().sidebar_width_px(), original - 80.0);
}

#[test]
fn the_source_control_branch_selector_preserves_local_changes() {
    let mut workbench = Workbench::new();
    let root = workbench.root();
    crate::test_support::init_git_repo(&root);
    let git = |args: &[&str]| {
        let output = std::process::Command::new("git")
            .current_dir(&root)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{:?}: {}",
            args,
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    };
    git(&["symbolic-ref", "HEAD", "refs/heads/workbench-base"]);
    git(&["add", "."]);
    git(&["-c", "commit.gpgsign=false", "commit", "-m", "initial"]);
    git(&["switch", "-c", "workbench-topic"]);
    std::fs::write(root.join("topic.txt"), "committed on the topic branch\n").unwrap();
    git(&["add", "topic.txt"]);
    git(&["-c", "commit.gpgsign=false", "commit", "-m", "topic"]);
    git(&["switch", "workbench-base"]);
    std::fs::write(root.join("README.md"), "staged edit\n").unwrap();
    git(&["add", "README.md"]);
    std::fs::write(root.join("README.md"), "unstaged edit\n").unwrap();
    std::fs::write(root.join("draft.txt"), "untracked draft\n").unwrap();
    workbench
        .app
        .borrow_mut()
        .accept_scm_snapshot(crate::scm::snapshot(&root));
    workbench.run("workbench.view.scm");

    let (x, y) = {
        let app = workbench.app.borrow();
        let (width, height, line_height, cell_width) = workbench.metrics();
        let arrow = app
            .scm_sidebar_layout_for(height, line_height, cell_width)
            .branch_picker;
        (
            app.sidebar_translation(width) + arrow.x + arrow.width * 0.5,
            app.activity_bar_vertical_offset() + arrow.y + arrow.height * 0.5,
        )
    };
    let arrow = workbench.surface_point(x, y);
    workbench.click(arrow);
    assert!(workbench.app.borrow().branch_picker);
    workbench.click_text("workbench-topic");
    assert!(
        workbench.frame_until(Duration::from_secs(5), |workbench| {
            workbench.app.borrow().scm.snapshot.branch.as_deref() == Some("workbench-topic")
        }),
        "{}",
        workbench.app.borrow().status
    );
    assert_eq!(git(&["branch", "--show-current"]), "workbench-topic");
    assert_eq!(git(&["show", ":README.md"]), "staged edit");
    assert_eq!(
        std::fs::read_to_string(root.join("README.md")).unwrap(),
        "unstaged edit\n"
    );
    assert_eq!(
        std::fs::read_to_string(root.join("draft.txt")).unwrap(),
        "untracked draft\n"
    );
    assert!(root.join("topic.txt").is_file());

    std::fs::write(root.join("topic.txt"), "local edit on the topic branch\n").unwrap();
    workbench.click(arrow);
    workbench.click_text("workbench-base");
    assert!(
        workbench.frame_until(Duration::from_secs(5), |workbench| {
            let app = workbench.app.borrow();
            app.status
                .starts_with(app.t("scm.checkout.would_overwrite"))
        }),
        "{}",
        workbench.app.borrow().status
    );
    assert!(workbench.app.borrow().status.contains("topic.txt"));
    assert_eq!(git(&["branch", "--show-current"]), "workbench-topic");
    assert_eq!(
        std::fs::read_to_string(root.join("topic.txt")).unwrap(),
        "local edit on the topic branch\n"
    );
}

/// "The pointer turns into a resize arrow over the borders of the side bars, the panel and the
/// Source Control Graph, and keeps it while dragging."
#[test]
fn the_side_bar_border_shows_a_resize_arrow_and_keeps_it_while_dragging() {
    let mut workbench = Workbench::new();
    let edge_x = workbench.app.borrow().sidebar_width_px();
    let edge = workbench.surface_point(edge_x, 300.0);
    workbench.move_pointer(edge);
    let over_edge = workbench.ui.tree().cursor_icon();
    assert_ne!(
        over_edge,
        CursorIcon::Default,
        "a resize arrow over the border"
    );

    workbench
        .ui
        .pointer_down(edge, vitral::view::MouseButton::Left);
    workbench.frame();
    let away = Point::new(edge.x + 40.0, edge.y + 30.0);
    workbench.move_pointer(away);
    assert_eq!(
        workbench.ui.tree().cursor_icon(),
        over_edge,
        "the arrow stays while dragging"
    );
    workbench
        .ui
        .pointer_up(away, vitral::view::MouseButton::Left);
    workbench.frame();
    let editor = workbench.editor_point();
    workbench.move_pointer(editor);
    assert_ne!(
        workbench.ui.tree().cursor_icon(),
        over_edge,
        "and leaves after"
    );
}

/// "Text being composed with an input method is shown in the editor again before it is
/// committed."
#[test]
fn text_being_composed_shows_in_the_editor_before_it_is_committed() {
    let mut workbench = Workbench::new();
    workbench.open("notes.txt");
    workbench.click_drawn_text("first line", 0);
    workbench.ui.ime_preedit("かな");
    workbench.frame();
    assert!(
        workbench.surface_shows("かな"),
        "{:?}",
        workbench.drawn_texts()
    );
    assert!(
        !workbench.active_text().contains("かな"),
        "not in the document yet"
    );
    workbench.ui.ime_commit("かな");
    workbench.frame();
    assert!(workbench.active_text().starts_with("かなfirst line"));
}

/// "Dragging the border of the panel or of the Source Control Graph resizes them again, and
/// the terminal follows the size of its panel."
#[test]
fn dragging_the_panel_border_resizes_the_panel() {
    let mut workbench = Workbench::new();
    workbench.run("workbench.actions.view.problems");
    let (width, height, line_height, _) = workbench.metrics();
    let before = workbench
        .app
        .borrow()
        .panel_bounds(width, height, line_height);
    assert!(before.height > 0.0, "the panel is open");
    let edge = workbench.surface_point(before.x + before.width * 0.5, before.y);
    workbench.drag(edge, Point::new(edge.x, edge.y - 80.0));
    let after = workbench
        .app
        .borrow()
        .panel_bounds(width, height, line_height);
    assert!(
        after.height > before.height + 40.0,
        "{} -> {}",
        before.height,
        after.height
    );
}

/// "Page Up and Page Down in the Explorer move by the rows that actually fit in the side bar."
#[test]
fn page_down_in_the_explorer_moves_by_the_rows_that_fit() {
    let moved = |height: f32| {
        let mut options = Workbench::options().size(1200.0, height);
        for index in 0..150 {
            options = options.file(&format!("files/file{index:03}.txt"), "");
        }
        let mut workbench = options.build();
        workbench.click_text("files");
        workbench.click_text("file000.txt");
        workbench.press("PageDown");
        let selected = workbench.app.borrow().explorer_selected.clone().unwrap();
        let name = selected.file_name().unwrap().to_string_lossy().into_owned();
        name.trim_start_matches("file")
            .trim_end_matches(".txt")
            .parse::<usize>()
            .unwrap_or_else(|_| panic!("a file row is selected, not {name}"))
    };
    let short = moved(500.0);
    let tall = moved(1000.0);
    assert!(short > 5, "a page moves several rows: {short}");
    assert!(
        tall > short + 15,
        "a taller side bar moves further: {short} then {tall}"
    );
}

/// "The mouse wheel scrolls what is under the pointer again (terminal, Source Control,
/// Extensions, the debug panel, the Process Explorer and open pickers) instead of always
/// scrolling the editor."
#[test]
fn the_wheel_scrolls_the_explorer_under_the_pointer_not_the_editor() {
    let mut options = Workbench::options().file("long.txt", &numbered(300));
    for index in 0..80 {
        options = options.file(&format!("a{index:02}.txt"), "");
    }
    let mut workbench = options.build();
    workbench.open("long.txt");
    let row = workbench
        .ui
        .find_text("a10.txt")
        .expect("an explorer row")
        .origin;
    let over_explorer = Point::new(row.x + 4.0, row.y + 4.0);
    workbench.move_pointer(over_explorer);
    workbench.wheel(over_explorer, 2.0);
    assert!(
        workbench.app.borrow().explorer_scroll > 0,
        "the explorer scrolled"
    );
    assert_eq!(workbench.scroll_line(), 0, "the editor did not");
}

#[test]
fn the_wheel_scrolls_an_open_picker_not_the_editor() {
    let mut options = Workbench::options().file("long.txt", &numbered(300));
    for index in 0..80 {
        options = options.file(&format!("pick{index:02}.txt"), "");
    }
    let mut workbench = options.build();
    workbench.open("long.txt");
    workbench.focus_editor();
    workbench.press("Ctrl+P");
    // The file index fills the list from another thread; wait until it stops changing, so
    // only the wheel moves it.
    let (mut last, mut steady) = (None, 0);
    assert!(workbench.frame_until(Duration::from_secs(20), |w| {
        let rows = w.app.borrow().quick_input_view().map(|view| {
            let first = view.rows.first().map(|row| row.accessible.clone());
            (view.rows.len(), first)
        });
        if rows.as_ref().is_some_and(|(count, _)| *count >= 8) && rows == last {
            steady += 1;
        } else {
            steady = 0;
            last = rows;
        }
        steady >= 5
    }));
    let view = workbench.app.borrow().quick_input_view().unwrap();
    let first_row = view.rows[0].accessible.clone();
    let over_list = Point::new(
        view.rect.x + view.rect.width * 0.5,
        view.rect.y + view.header + view.row * 3.5,
    );
    workbench.move_pointer(over_list);
    workbench.wheel(over_list, 3.0);
    let view = workbench.app.borrow().quick_input_view().unwrap();
    assert_ne!(view.rows[0].accessible, first_row, "the list scrolled");
    assert_eq!(workbench.scroll_line(), 0, "the editor did not");
}

/// "F10 runs Step Over again; before, it opened a hidden menu and took the arrow keys away
/// from the editor."
#[test]
fn f10_leaves_the_arrow_keys_with_the_editor() {
    let mut workbench = Workbench::new();
    workbench.open("notes.txt");
    workbench.click_drawn_text("first line", 2);
    workbench.press("F10");
    let caret = workbench.caret();
    workbench.press("ArrowDown");
    assert!(
        workbench.caret() > caret,
        "the caret moved down a line after F10"
    );
}

/// "A click in the editor closes an open picker, such as the command palette, again."
#[test]
fn a_click_in_the_editor_closes_an_open_picker() {
    let mut workbench = Workbench::new();
    workbench.open("notes.txt");
    workbench.focus_editor();
    workbench.press("F1");
    assert!(workbench.app.borrow().quick_input_open());
    // Below the palette, inside the editor.
    let (_, height, ..) = workbench.metrics();
    let point = workbench.surface_point(workbench.metrics().0 * 0.6, height * 0.85);
    workbench.click(point);
    assert!(!workbench.app.borrow().quick_input_open());
}

/// "A click near the bottom of the editor is no longer taken for a click on the status bar."
#[test]
fn a_click_on_the_editor_s_last_row_places_the_caret_there() {
    let mut workbench = Workbench::options()
        .file("long.txt", &numbered(300))
        .build();
    workbench.open("long.txt");
    let (_, height, line_height, _) = workbench.metrics();
    // The lowest line the surface drew whole.
    let last = workbench
        .drawn
        .iter()
        .filter_map(|drawn| match drawn {
            graphite_render::Drawn::Text { text, y, .. }
                if text.starts_with("line ") && y + line_height <= height =>
            {
                Some((text.clone(), *y))
            }
            _ => None,
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .expect("text lines were drawn");
    let number: usize = last.0.trim_start_matches("line ").trim().parse().unwrap();
    workbench.click_drawn_text(&last.0, 0);
    let text = workbench.active_text();
    let line_start: usize = text
        .lines()
        .take(number)
        .map(|line| line.chars().count() + 1)
        .sum();
    assert_eq!(workbench.caret(), line_start, "the caret is on {}", last.0);
}

/// "Customize Layout, from the command palette, opens the layout menu under its title bar
/// button again."
#[test]
fn customize_layout_opens_the_layout_menu_under_its_title_bar_button() {
    let mut workbench = Workbench::new();
    assert!(workbench
        .ui
        .all_by_role(vitral::view::Role::Menu)
        .is_empty());
    workbench.run("workbench.action.customizeLayout");
    let menus = workbench.ui.all_by_role(vitral::view::Role::Menu);
    let menu = menus.first().expect("the layout menu opened");
    let surface = workbench.surface_rect();
    let (width, height) = workbench.size();
    assert!(
        menu.bounds.origin.y >= surface.origin.y - 1.0,
        "it opens under the title bar: {:?}",
        menu.bounds
    );
    assert!(menu.bounds.origin.x + menu.bounds.size.width <= width + 0.5);
    assert!(menu.bounds.origin.y + menu.bounds.size.height <= height + 0.5);
    workbench.press("Escape");
    assert!(workbench
        .ui
        .all_by_role(vitral::view::Role::Menu)
        .is_empty());
}

/// "Moving between editor groups, adding cursors above or below, the help dialog, the merge
/// editor, notebooks and the layout menu now use the window's real size instead of a fixed
/// one."
#[test]
fn moving_between_editor_groups_works_at_any_window_size() {
    for (width, height) in [(900.0, 600.0), (1900.0, 1100.0)] {
        let mut workbench = Workbench::options().size(width, height).build();
        workbench.open("notes.txt");
        workbench.run("workbench.action.splitEditorRight");
        let right = workbench.app.borrow().editor_groups.active_view().id;
        workbench.run("workbench.action.focusLeftGroup");
        let left = workbench.app.borrow().editor_groups.active_view().id;
        assert_ne!(
            left, right,
            "at {width}x{height} the left group took the focus"
        );
        workbench.run("workbench.action.focusRightGroup");
        assert_eq!(
            workbench.app.borrow().editor_groups.active_view().id,
            right,
            "at {width}x{height} the right group took it back"
        );
    }
}

#[test]
fn adding_a_cursor_below_works_at_any_window_size() {
    for (width, height) in [(700.0, 450.0), (2200.0, 1300.0)] {
        let mut workbench = Workbench::options().size(width, height).build();
        workbench.open("notes.txt");
        workbench.click_drawn_text("first line", 1);
        workbench.run("editor.action.insertCursorBelow");
        let selections = workbench
            .app
            .borrow()
            .editor_groups
            .active_view()
            .selection_state
            .selections()
            .len();
        assert_eq!(selections, 2, "at {width}x{height}");
    }
}

/// The bottom of the editor's text area, in physical pixels: where its background ends.
fn editor_background_bottom(workbench: &Workbench) -> f32 {
    let editor = graphite_render::rgb(crate::app::Theme::color(crate::app::Theme::BG, 0xffffff));
    workbench
        .drawn
        .iter()
        .filter_map(|drawn| match drawn {
            graphite_render::Drawn::Rect { rect, color } if *color == editor => Some(rect[3]),
            _ => None,
        })
        .fold(0.0, f32::max)
}

/// The status bar became native chrome below the surface while the surface still kept a
/// line for it: the editor, the panel and the side bar lists stopped one line short of the
/// status bar, and zen mode painted over the editor's last line.
#[test]
fn the_editor_and_the_panel_reach_the_status_bar() {
    for scale in [1.0, 1.5, 2.0] {
        let mut workbench = Workbench::options()
            .file("long.txt", &numbered(300))
            .scale(scale)
            .build();
        workbench.open("long.txt");
        let (_, height, line_height, _) = workbench.metrics();
        assert_eq!(
            editor_background_bottom(&workbench),
            height,
            "at scale {scale} the editor reaches the status bar"
        );
        let lowest = workbench
            .drawn
            .iter()
            .filter_map(|drawn| match drawn {
                graphite_render::Drawn::Text { text, y, .. } if text.starts_with("line ") => {
                    Some(*y)
                }
                _ => None,
            })
            .fold(0.0, f32::max);
        assert!(
            height - (lowest + line_height) < line_height,
            "at scale {scale} no room for another line is left: text ends at {} of {height}",
            lowest + line_height
        );

        workbench.run("workbench.actions.view.problems");
        let (width, height, line_height, _) = workbench.metrics();
        let panel = workbench
            .app
            .borrow()
            .panel_bounds(width, height, line_height);
        assert_eq!(
            panel.y + panel.height,
            height,
            "at scale {scale} the panel too"
        );
    }
}

#[test]
fn zen_mode_shows_the_editor_s_last_line() {
    let mut workbench = Workbench::options()
        .file("long.txt", &numbered(300))
        .build();
    workbench.open("long.txt");
    workbench.app.borrow_mut().toggle_zen_mode();
    workbench.frame();
    let (_, height, line_height, _) = workbench.metrics();
    let background =
        graphite_render::rgb(crate::app::Theme::color(crate::app::Theme::BG, 0xffffff));
    let covers_last_line = workbench.drawn.iter().any(|drawn| {
        matches!(drawn, graphite_render::Drawn::Rect { rect, color }
            if *color == background && rect[1] == height - line_height && rect[3] == height
                && rect[0] == 0.0)
    });
    assert!(!covers_last_line, "nothing paints over the last line");
}
