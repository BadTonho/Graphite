//! The whole workbench in a test, without a window or a GPU.
//!
//! [`Workbench`] builds the window's content exactly as the running editor does
//! ([`build_window_content`]): Graphite's surface with every pointer, wheel, key, text and file
//! drop handler, inside the native chrome. Each frame runs the loop's own steps
//! ([`idle_step`], [`deliver_user_event`]) and the frame code of the window's painter
//! ([`WorkbenchPainter::draw_frame`]) against a recording renderer, so what the surface draws
//! can be read back as text, rectangles and icons. Input goes through Vitral's test harness:
//! a click lands on whatever element is at that point of the window, chrome or surface, as it
//! would under a real pointer.
//!
//! Coordinates are logical pixels of the window unless a name says physical. The surface's
//! physical pixels are its logical pixels times [`Workbench::scale`].

use crate::app::event_proxy::{EventProxy, VitralEvents};
use crate::app::user_event::UserEvent;
use crate::app::vitral_bridge::VitralBridge;
use crate::app::vitral_chrome::ChromeState;
use crate::app::vitral_host::{
    build_window_content, deliver_user_event, idle_step, SharedPainter, WorkbenchPainter,
};
use crate::app::vitral_theme_adapter::GraphiteVitralThemeMode;
use crate::test_support::TempDir;
use graphite_render::{Drawn, Renderer};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use vitral::core::{Point, Rect};
use vitral::prelude::{use_theme_choice, GpuSurfaceHandle, ScrollDelta};
use vitral::render::Primitive;
use vitral::view::Role;
use vitral_testing::TestHarness;

/// The window size Graphite opens with.
pub(crate) const DEFAULT_SIZE: (f32, f32) = (1200.0, 760.0);

/// How a [`Workbench`] starts.
pub(crate) struct WorkbenchOptions {
    /// Logical size of the window.
    pub size: (f32, f32),
    /// Physical pixels per logical pixel.
    pub scale: f32,
    /// Files of the workspace, by path relative to its root.
    pub files: Vec<(String, String)>,
    /// The interface language, as chosen at startup; the machine's own when `None`.
    pub language: Option<graphite_i18n::Language>,
}

impl Default for WorkbenchOptions {
    fn default() -> Self {
        Self {
            size: DEFAULT_SIZE,
            scale: 1.0,
            files: vec![
                (
                    "src/main.rs".into(),
                    "fn main() {\n    println!(\"hello\");\n}\n".into(),
                ),
                (
                    "src/lib.rs".into(),
                    "pub fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n".into(),
                ),
                (
                    "README.md".into(),
                    "# Sample\n\nA workspace for tests.\n".into(),
                ),
                (
                    "notes.txt".into(),
                    "first line\nsecond line\nthird line\n".into(),
                ),
            ],
            language: None,
        }
    }
}

impl WorkbenchOptions {
    pub(crate) fn size(mut self, width: f32, height: f32) -> Self {
        self.size = (width, height);
        self
    }

    pub(crate) fn scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    pub(crate) fn file(mut self, path: &str, contents: &str) -> Self {
        self.files.push((path.to_owned(), contents.to_owned()));
        self
    }

    /// Starts the window in `language`, as the editor does when the language is chosen in the
    /// settings or the environment.
    pub(crate) fn language(mut self, language: graphite_i18n::Language) -> Self {
        self.language = Some(language);
        self
    }

    pub(crate) fn build(self) -> Workbench {
        Workbench::with_options(self)
    }
}

/// Graphite's whole window, running in a test.
pub(crate) struct Workbench {
    /// The workspace folder; removed when the workbench is dropped.
    pub dir: TempDir,
    pub app: Rc<RefCell<crate::App>>,
    pub chrome: ChromeState,
    pub ui: TestHarness,
    pub bridge: VitralBridge,
    painter: Rc<RefCell<WorkbenchPainter>>,
    events: mpsc::Receiver<UserEvent>,
    size: (f32, f32),
    scale: f32,
    /// What the surface drew in the last frame.
    pub drawn: Vec<Drawn>,
}

impl Workbench {
    /// The default window, at scale 1, over a small Rust workspace.
    pub(crate) fn new() -> Self {
        Self::with_options(WorkbenchOptions::default())
    }

    pub(crate) fn options() -> WorkbenchOptions {
        WorkbenchOptions::default()
    }

    fn with_options(options: WorkbenchOptions) -> Self {
        let dir = TempDir::new();
        for (path, contents) in &options.files {
            let path = dir.path().join(path);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).expect("create the workspace folders");
            }
            std::fs::write(path, contents).expect("write a workspace file");
        }

        // Background threads reach the loop through the same proxy as in the editor; the test
        // delivers what they send at each frame.
        let events = VitralEvents::default();
        let (sender, receiver) = mpsc::channel();
        events.connect_sink(Box::new(move |event| sender.send(event).is_ok()));
        let mut app = crate::App::new_with_options(
            dir.path().to_path_buf(),
            Some(EventProxy::new(events)),
            true,
        );
        app.tree.refresh();
        if let Some(language) = options.language {
            app.set_interface_language(language);
        }
        let language = app.translator.language();
        let app = Rc::new(RefCell::new(app));
        let chrome = ChromeState::new();
        chrome.sync_from_app(&app.borrow());
        let bridge = VitralBridge::new(language, "Graphite", "Default");
        let surface = GpuSurfaceHandle::new();

        let painter_slot: Rc<RefCell<Option<Rc<RefCell<WorkbenchPainter>>>>> =
            Rc::new(RefCell::new(None));
        let (view_app, view_chrome, view_bridge, view_slot) = (
            Rc::clone(&app),
            chrome.clone(),
            bridge.clone(),
            Rc::clone(&painter_slot),
        );
        let (width, height) = options.size;
        let ui = TestHarness::new(width, height, move || {
            vitral::prelude::provide_look(crate::app::vitral_chrome::look::graphite_look());
            let painter = Rc::new(RefCell::new(WorkbenchPainter::new(
                Rc::clone(&view_app),
                surface,
                use_theme_choice(),
                GraphiteVitralThemeMode::Graphite,
            )));
            *view_slot.borrow_mut() = Some(Rc::clone(&painter));
            build_window_content(
                view_app,
                view_chrome,
                view_bridge,
                surface,
                SharedPainter(painter),
            )
        });
        let painter = painter_slot
            .borrow_mut()
            .take()
            .expect("the window content made its painter");

        let mut workbench = Self {
            dir,
            app,
            chrome,
            ui,
            bridge,
            painter,
            events: receiver,
            size: options.size,
            scale: options.scale,
            drawn: Vec::new(),
        };
        workbench.frame();
        workbench
    }

    /// The workspace root.
    pub(crate) fn root(&self) -> PathBuf {
        self.dir.path().to_path_buf()
    }

    pub(crate) fn scale(&self) -> f32 {
        self.scale
    }

    pub(crate) fn size(&self) -> (f32, f32) {
        self.size
    }

    /// One turn of the loop: events from background threads, the idle step, a frame of the
    /// surface, and the idle step again so the chrome sees what drawing changed.
    pub(crate) fn frame(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            deliver_user_event(&mut self.app.borrow_mut(), &self.chrome, event);
        }
        self.idle();
        // A frame can change the chrome, such as the status bar's height at a new scale, and
        // with it the surface's size; the window then draws again at the new size.
        let mut drawn_for = None;
        for _ in 0..3 {
            let rect = self.surface_rect();
            let physical = [
                (rect.size.width * self.scale).round() as u32,
                (rect.size.height * self.scale).round() as u32,
            ];
            if drawn_for == Some(physical) {
                break;
            }
            self.draw(physical);
            drawn_for = Some(physical);
            self.idle();
        }
    }

    fn draw(&mut self, physical: [u32; 2]) {
        let mut painter = self.painter.borrow_mut();
        if let Some(renderer) =
            painter.draw_frame(physical, self.scale, |_| false, Renderer::recording)
        {
            self.drawn = renderer.take_recording();
        }
    }

    fn idle(&mut self) {
        let mut app = self.app.borrow_mut();
        idle_step(&mut app, &self.bridge, &self.chrome, Instant::now());
    }

    /// Runs frames until `done` holds or `timeout` passes, for work finished on background
    /// threads such as the file index or syntax highlighting. Returns whether it held.
    pub(crate) fn frame_until(
        &mut self,
        timeout: Duration,
        mut done: impl FnMut(&mut Self) -> bool,
    ) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            self.frame();
            if done(self) {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Resizes the window and draws a frame at the new size.
    pub(crate) fn resize(&mut self, width: f32, height: f32) {
        self.size = (width, height);
        self.ui.resize(width, height);
        self.frame();
    }

    /// Changes the display scale, as moving the window to another monitor does.
    pub(crate) fn set_scale(&mut self, scale: f32) {
        self.scale = scale;
        self.frame();
    }

    /// Where Graphite's surface lies in the window.
    pub(crate) fn surface_rect(&mut self) -> Rect {
        self.ui
            .scene()
            .items()
            .iter()
            .find_map(|item| match &item.primitive {
                Primitive::Surface { rect, .. } => Some(*rect),
                _ => None,
            })
            .expect("the window shows Graphite's surface")
    }

    /// The window point over physical pixel (`x`, `y`) of the surface.
    pub(crate) fn surface_point(&mut self, x: f32, y: f32) -> Point {
        let rect = self.surface_rect();
        Point::new(
            rect.origin.x + x / self.scale,
            rect.origin.y + y / self.scale,
        )
    }

    /// The physical surface size the app was last laid out for: width, height, line height
    /// and character width.
    pub(crate) fn metrics(&self) -> (f32, f32, f32, f32) {
        self.app
            .borrow()
            .viewport_metrics
            .expect("a frame was drawn")
    }

    // Input. Every action ends with a frame, as the loop draws after each event.

    pub(crate) fn click(&mut self, point: Point) {
        self.ui.click(point);
        self.frame();
    }

    pub(crate) fn right_click(&mut self, point: Point) {
        self.ui
            .pointer_down(point, vitral::view::MouseButton::Right);
        self.ui.pointer_up(point, vitral::view::MouseButton::Right);
        self.frame();
    }

    pub(crate) fn move_pointer(&mut self, point: Point) {
        self.ui.move_pointer(point);
        self.frame();
    }

    pub(crate) fn drag(&mut self, from: Point, to: Point) {
        self.ui.drag(from, to);
        self.frame();
    }

    /// Turns the wheel by `lines` notches over `point`; positive scrolls down.
    pub(crate) fn wheel(&mut self, point: Point, lines: f32) -> bool {
        let handled = self
            .ui
            .scroll(point, ScrollDelta::Lines { x: 0.0, y: lines });
        self.frame();
        handled
    }

    /// Presses a shortcut such as `"Ctrl+P"`, `"Escape"` or `"F10"`.
    pub(crate) fn press(&mut self, shortcut: &str) -> bool {
        let handled = self.ui.press(shortcut);
        self.frame();
        handled
    }

    pub(crate) fn type_text(&mut self, text: &str) {
        self.ui.type_text(text);
        self.frame();
    }

    pub(crate) fn click_text(&mut self, text: &str) {
        self.ui.click_text(text);
        self.frame();
    }

    /// Runs a command by id, as the command palette does.
    pub(crate) fn run(&mut self, command: &str) {
        self.app.borrow_mut().run_ui_command(command);
        self.frame();
    }

    /// Opens a file of the workspace in the active editor.
    pub(crate) fn open(&mut self, relative: &str) {
        let path = self.dir.path().join(relative);
        self.app.borrow_mut().open_file(path);
        self.frame();
    }

    /// Focuses the editor surface by clicking the middle of its text.
    pub(crate) fn focus_editor(&mut self) {
        let point = self.editor_point();
        self.click(point);
    }

    /// A window point inside the active editor's text area.
    pub(crate) fn editor_point(&mut self) -> Point {
        let (left, right) = {
            let app = self.app.borrow();
            let (width, ..) = app.viewport_metrics.expect("a frame was drawn");
            app.editor_column(width)
        };
        let (_, height, line_height, _) = self.metrics();
        self.surface_point((left + right) * 0.5, (height * 0.4).max(line_height * 3.0))
    }

    // What is on screen.

    /// The lines of text the surface drew in the last frame, in drawing order.
    pub(crate) fn drawn_texts(&self) -> Vec<&str> {
        self.drawn.iter().filter_map(Drawn::text).collect()
    }

    /// Where the surface drew the first line containing `needle`: the physical top-left of
    /// that line's text.
    pub(crate) fn drawn_text_at(&self, needle: &str) -> Option<(f32, f32)> {
        self.drawn.iter().find_map(|drawn| match drawn {
            Drawn::Text { text, x, y, .. } if text.contains(needle) => Some((*x, *y)),
            _ => None,
        })
    }

    /// The window point before character `column` of the drawn line containing `needle`,
    /// halfway down the line, as a person aiming at that spot of the text would click.
    pub(crate) fn point_in_drawn_text(&mut self, needle: &str, column: usize) -> Point {
        let (x, y) = self
            .drawn_text_at(needle)
            .unwrap_or_else(|| panic!("the surface drew no line with {needle:?}"));
        let (.., line_height, char_width) = self.metrics();
        let text = self
            .drawn_texts()
            .into_iter()
            .find(|text| text.contains(needle))
            .unwrap_or_default();
        let start = text.find(needle).map_or(0, |at| text[..at].chars().count());
        self.surface_point(
            x + (start + column) as f32 * char_width + 1.0,
            y + line_height * 0.5,
        )
    }

    /// Clicks before character `column` of the drawn line containing `needle`.
    pub(crate) fn click_drawn_text(&mut self, needle: &str, column: usize) {
        let point = self.point_in_drawn_text(needle, column);
        self.click(point);
    }

    /// Whether the surface drew a line containing `needle`.
    pub(crate) fn surface_shows(&self, needle: &str) -> bool {
        self.drawn_texts().iter().any(|text| text.contains(needle))
    }

    /// Whether the chrome shows a text containing `needle`.
    pub(crate) fn chrome_shows(&mut self, needle: &str) -> bool {
        self.ui
            .texts()
            .iter()
            .any(|text| text.text.contains(needle))
    }

    /// The names of the elements with `role` that screen readers see.
    pub(crate) fn names(&mut self, role: Role) -> Vec<String> {
        self.ui
            .all_by_role(role)
            .into_iter()
            .map(|node| node.name)
            .collect()
    }

    /// The path of the active document, if it has one.
    pub(crate) fn active_path(&self) -> Option<PathBuf> {
        let app = self.app.borrow();
        app.documents[app.active_document()]
            .buffer
            .path()
            .map(Path::to_path_buf)
    }

    /// The active document's text.
    pub(crate) fn active_text(&self) -> String {
        let app = self.app.borrow();
        app.documents[app.active_document()].buffer.text()
    }

    /// The caret of the active editor, as a character offset.
    pub(crate) fn caret(&self) -> usize {
        self.app
            .borrow()
            .editor_groups
            .active_view()
            .selection_state
            .cursor()
            .char_idx
    }

    /// The first line the active editor shows.
    pub(crate) fn scroll_line(&self) -> usize {
        self.app.borrow().editor_groups.active_view().scroll_line
    }

    /// What the window was asked to do since the last call, such as going full screen.
    pub(crate) fn window_commands(&self) -> Vec<String> {
        self.ui
            .take_window_commands()
            .iter()
            .map(|command| format!("{command:?}"))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_workbench_draws_the_window_without_a_gpu() {
        let mut workbench = Workbench::new();
        let rect = workbench.surface_rect();
        assert!(rect.size.width > 0.0 && rect.size.height > 0.0);
        let (width, height, line_height, char_width) = workbench.metrics();
        assert_eq!(width, rect.size.width.round());
        assert_eq!(height, rect.size.height.round());
        assert_eq!(line_height, 21.0, "15 px text, as an isolated profile uses");
        assert_eq!(char_width, 9.0);
        assert!(!workbench.drawn.is_empty(), "the surface drew a frame");
        assert_eq!(
            workbench.names(Role::Tree).len(),
            1,
            "the explorer is a tree"
        );
    }

    #[test]
    fn opening_a_file_shows_its_text_on_the_surface() {
        let mut workbench = Workbench::new();
        workbench.open("src/main.rs");
        assert!(workbench.active_path().unwrap().ends_with("main.rs"));
        assert!(
            workbench.surface_shows("println!"),
            "{:?}",
            workbench.drawn_texts()
        );
    }

    #[test]
    fn typing_in_the_focused_editor_reaches_the_document() {
        let mut workbench = Workbench::new();
        workbench.open("notes.txt");
        workbench.click_drawn_text("first line", 0);
        workbench.type_text("zz");
        assert!(
            workbench.active_text().starts_with("zzfirst line"),
            "{}",
            workbench.active_text()
        );
        assert!(workbench.surface_shows("zzfirst line"));
    }

    #[test]
    fn scale_doubles_the_physical_surface() {
        let mut workbench = Workbench::options().scale(2.0).build();
        let rect = workbench.surface_rect();
        let (width, height, line_height, _) = workbench.metrics();
        assert_eq!(width, (rect.size.width * 2.0).round());
        assert_eq!(height, (rect.size.height * 2.0).round());
        assert_eq!(line_height, 42.0);
    }

    #[test]
    fn resizing_and_rescaling_lay_the_surface_out_again() {
        let mut workbench = Workbench::new();
        let (before, ..) = workbench.metrics();
        workbench.resize(900.0, 600.0);
        assert_eq!(workbench.size(), (900.0, 600.0));
        let (after, ..) = workbench.metrics();
        assert_eq!(
            before - after,
            300.0,
            "the surface follows the window's width"
        );
        workbench.set_scale(1.5);
        assert_eq!(workbench.scale(), 1.5);
        let (scaled, ..) = workbench.metrics();
        assert_eq!(scaled, (after * 1.5).round());
    }

    #[test]
    fn extra_files_join_the_workspace() {
        let mut workbench = Workbench::options()
            .size(1000.0, 700.0)
            .file("docs/guide.md", "# Guide\n")
            .build();
        assert!(workbench.root().join("docs/guide.md").is_file());
        workbench.click_text("docs");
        assert!(workbench
            .names(Role::TreeItem)
            .contains(&"guide.md".to_owned()));
    }

    #[test]
    fn the_chrome_and_the_surface_take_their_own_input() {
        let mut workbench = Workbench::new();
        // A row of the native explorer opens its file.
        workbench.click_text("README.md");
        assert!(workbench.active_path().unwrap().ends_with("README.md"));
        // The keyboard reaches the editor once it is focused.
        workbench.focus_editor();
        assert!(workbench.press("Ctrl+P"));
        assert!(
            workbench.app.borrow().quick_input_open(),
            "Ctrl+P opens Quick Open"
        );
        assert!(workbench.chrome_shows("main.rs") || workbench.chrome_shows("README.md"));
        workbench.press("Escape");
        assert!(!workbench.app.borrow().quick_input_open());
        workbench.run("graphite.layout.togglePrimarySidebar");
        assert!(
            !workbench
                .app
                .borrow()
                .view_preferences
                .primary_sidebar_visible
        );
    }

    #[test]
    fn the_wheel_and_the_pointer_reach_the_surface() {
        let long: String = (0..400).map(|line| format!("line {line}\n")).collect();
        let mut workbench = Workbench::options().file("long.txt", &long).build();
        workbench.open("long.txt");
        let point = workbench.editor_point();
        workbench.move_pointer(point);
        assert!(workbench.surface_shows("line 0"));
        workbench.wheel(point, 5.0);
        assert!(
            !workbench.surface_shows("line 0"),
            "five notches scroll past the top"
        );
        assert!(workbench.frame_until(Duration::from_secs(5), |w| w.surface_shows("line 20")));
    }

    #[test]
    fn a_right_click_and_a_drag_reach_the_explorer() {
        let mut workbench = Workbench::new();
        let point = workbench
            .ui
            .find_text("notes.txt")
            .expect("the explorer row")
            .origin;
        workbench.right_click(Point::new(point.x + 2.0, point.y + 2.0));
        assert!(
            workbench.app.borrow().context_menu_view().is_some(),
            "the row's menu opens"
        );
        workbench.press("Escape");
        // Dragging the side bar's edge makes it wider.
        let before = workbench.app.borrow().sidebar_width_px();
        let edge = workbench.surface_point(before, 200.0);
        workbench.drag(edge, Point::new(edge.x + 60.0, edge.y));
        let after = workbench.app.borrow().sidebar_width_px();
        assert!(after > before + 30.0, "{before} -> {after}");
    }
}
