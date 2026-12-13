//! Phase 1 hybrid Vitral host: runs Graphite inside a [`vitral::App`] window while hosting
//! [`graphite_render::Renderer`] inside a Vitral `gpu_surface` during the incremental migration.

use crate::app::error_log::ErrorNotificationItem;
use crate::app::vitral_bridge::{configure_app_error_hook, VitralBridge};
use crate::app::vitral_chrome::{build_workbench_shell, ChromeState};
use crate::app::vitral_theme_adapter::{
    vitral_theme_choice, GraphiteThemePalette, GraphiteVitralThemeMode, ThemeSyncKey,
};
use crate::app::AppKeyEvent;
use graphite_render::Renderer;
use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;
use vitral::core::Bitmap;
use vitral::layout::Length;
use vitral::platform::{ExtensionCx, PlatformExtension, WindowAccess};
use vitral::prelude::{
    gpu_surface, provide_look, signal, system_look, use_theme_choice, use_window, FocusHandle,
    GpuFrameContext, GpuPainter, GpuSurfaceHandle, ScrollDelta, Signal, ThemeChoice, View,
};
use vitral::view::{
    Control, ControlCx, ControlEvent, CursorIcon, MouseButton, PointerEvent, Propagation,
    WheelEvent,
};
use vitral::WindowOptions;

/// Messages delivered from background threads into [`VitralHostExtension::message`].
pub(crate) enum VitralHostMessage {
    Wake,
    ErrorRecorded(ErrorNotificationItem),
    /// An event from a background thread, sent through [`crate::app::event_proxy`].
    User(Box<crate::app::user_event::UserEvent>),
}

const DEFAULT_WIDTH: f32 = 1200.0;
const DEFAULT_HEIGHT: f32 = 760.0;
const MIN_WIDTH: f32 = 600.0;
const MIN_HEIGHT: f32 = 420.0;

/// Builds the initial Vitral [`WindowOptions`] matching Graphite's default window geometry,
/// borderless chrome, embedded icon and Linux `app_id`.
pub(crate) fn vitral_window_options(title: &str) -> WindowOptions {
    let icon = Bitmap::from_rgba8(
        crate::branding::ICON_SIZE,
        crate::branding::ICON_SIZE,
        crate::branding::icon_rgba_bytes().to_vec(),
    )
    .expect("build-generated icon must contain 256x256 RGBA pixels");
    WindowOptions::new(title)
        .size(DEFAULT_WIDTH, DEFAULT_HEIGHT)
        .min_size(MIN_WIDTH, MIN_HEIGHT)
        .resizable(true)
        .decorations(false)
        .icon(icon)
        .app_id("graphite")
}

/// The rows a list moves for one turn of the wheel: three per line, one per 20 pixels.
pub(crate) fn wheel_lines(delta: ScrollDelta) -> f32 {
    match delta {
        ScrollDelta::Lines { y, .. } => y * 3.0,
        ScrollDelta::Pixels { y, .. } => y / 20.0,
    }
}

/// Converts a Vitral [`vitral::view::KeyEvent`] into Graphite's backend-agnostic [`AppKeyEvent`].
pub(crate) fn vitral_key_event_to_app(event: &vitral::view::KeyEvent) -> AppKeyEvent {
    AppKeyEvent {
        logical_key: event.key.clone(),
        physical_key: event.code,
        text: event.text.clone(),
    }
}

/// Lays out and draws Graphite's workbench into its renderer each frame. Production wraps it
/// in [`SharedPainter`] for the window's `gpu_surface`; tests drive [`Self::draw_frame`] with a
/// recording renderer, so both run the same frame code.
pub(crate) struct WorkbenchPainter {
    app: Rc<RefCell<crate::App>>,
    pub(crate) renderer: Option<Renderer>,
    surface_handle: GpuSurfaceHandle,
    theme_choice: Signal<ThemeChoice>,
    theme_mode: GraphiteVitralThemeMode,
    last_theme_key: Option<ThemeSyncKey>,
    last_font_px: f32,
}

impl WorkbenchPainter {
    pub(crate) fn new(
        app: Rc<RefCell<crate::App>>,
        surface_handle: GpuSurfaceHandle,
        theme_choice: Signal<ThemeChoice>,
        theme_mode: GraphiteVitralThemeMode,
    ) -> Self {
        crate::app::vitral_chrome::look::palette::follow(theme_choice);
        Self {
            app,
            renderer: None,
            surface_handle,
            theme_choice,
            theme_mode,
            last_theme_key: None,
            last_font_px: 0.0,
        }
    }

    /// Brings the workbench up to date for a frame of `width` by `height` physical pixels at
    /// `scale` and draws it into the renderer. The renderer is made with `create` (width,
    /// height, font size in pixels) when there is none or `stale` says it no longer fits.
    /// Returns the renderer to show, or `None` when there is nothing to draw.
    pub(crate) fn draw_frame(
        &mut self,
        [width, height]: [u32; 2],
        scale: f32,
        stale: impl FnOnce(&Renderer) -> bool,
        create: impl FnOnce(u32, u32, f32) -> Renderer,
    ) -> Option<&mut Renderer> {
        if width == 0 || height == 0 {
            return None;
        }
        let mut app = self.app.try_borrow_mut().ok()?;
        let scale = scale.max(0.5);
        app.sidebar_scale_factor = scale;
        app.sidebar_window_width_px = width as f32;
        let font_px = app.font_size * scale * f32::from(app.view_preferences.zoom_percent) / 100.0;

        let theme_key = ThemeSyncKey::capture(
            self.theme_mode,
            app.font_size,
            app.view_preferences.zoom_percent,
        );
        if self.last_theme_key != Some(theme_key) {
            self.last_theme_key = Some(theme_key);
            if self.theme_mode == GraphiteVitralThemeMode::Graphite {
                self.theme_choice.set(vitral_theme_choice(
                    self.theme_mode,
                    &theme_key.palette,
                    &crate::visual_themes::active(),
                    app.font_size,
                    app.view_preferences.zoom_percent,
                ));
            }
        }

        if self.renderer.as_ref().is_none_or(stale) {
            self.renderer = Some(create(width, height, font_px));
            self.last_font_px = font_px;
        }
        let renderer = self.renderer.as_mut()?;
        if (renderer.size().0 as u32, renderer.size().1 as u32) != (width, height) {
            renderer.resize(width, height);
            app.reveal_cursor = true;
        }
        if (self.last_font_px - font_px).abs() > 0.05 {
            renderer.set_font_size(font_px);
            self.last_font_px = font_px;
        }
        app.viewport_metrics = Some((
            width as f32,
            height as f32,
            renderer.line_height(),
            renderer.char_width(),
        ));

        app.draw_into_renderer(renderer);
        Some(renderer)
    }
}

/// The window's painter: [`WorkbenchPainter`] on the GPU the surface gives it.
pub(crate) struct SharedPainter(pub(crate) Rc<RefCell<WorkbenchPainter>>);

impl GpuPainter for SharedPainter {
    fn paint(&mut self, cx: &mut GpuFrameContext<'_>) {
        let Ok(mut painter) = self.0.try_borrow_mut() else {
            return;
        };
        let surface = painter.surface_handle;
        let format = cx.format;
        let (device, queue) = (cx.device.clone(), cx.queue.clone());
        let Some(renderer) = painter.draw_frame(
            cx.physical_size,
            cx.scale,
            |renderer| renderer.format() != format,
            |width, height, font_px| Renderer::new(device, queue, format, width, height, font_px),
        ) else {
            return;
        };
        renderer.render_into(cx.encoder, cx.target);
        if renderer.take_redraw_request() {
            surface.request_redraw();
        }
    }
}

struct VitralHostExtension {
    app: Rc<RefCell<crate::App>>,
    bridge: VitralBridge,
    surface_handle: GpuSurfaceHandle,
    chrome: ChromeState,
    /// Where background threads send events; connected when the loop starts.
    events: crate::app::event_proxy::VitralEvents,
}

impl PlatformExtension for VitralHostExtension {
    fn started(&mut self, cx: &mut ExtensionCx) {
        let proxy = cx.proxy();
        self.events.connect(proxy.clone());
        crate::app::wake::install_vitral(proxy.clone());
        crate::app::error_log::set_vitral_proxy(proxy);
    }

    fn message(&mut self, message: Box<dyn Any + Send>, _cx: &mut ExtensionCx) {
        let Ok(message) = message.downcast::<VitralHostMessage>() else {
            return;
        };
        match *message {
            VitralHostMessage::Wake => {
                crate::app::wake::handled();
                self.surface_handle.request_redraw();
            }
            VitralHostMessage::ErrorRecorded(item) => {
                if let Ok(mut app) = self.app.try_borrow_mut() {
                    app.push_error_notification(item);
                }
                self.surface_handle.request_redraw();
            }
            VitralHostMessage::User(event) => {
                if let Ok(mut app) = self.app.try_borrow_mut() {
                    deliver_user_event(&mut app, &self.chrome, *event);
                }
                self.surface_handle.request_redraw();
            }
        }
    }

    fn window_opened(&mut self, _window: &WindowAccess, _cx: &mut ExtensionCx) {
        if let Ok(mut app) = self.app.try_borrow_mut() {
            app.start_background_update_poller();
            app.open_pending_update_changelog();
            app.refresh_scm_async();
            if let Some(request) = app.initial_cli_request.take() {
                app.apply_cli_request(request, None);
            }
            if let Some(path) = std::env::var_os("GRAPHITE_STARTUP_FILE") {
                app.open_file(std::path::PathBuf::from(path));
            }
            self.surface_handle.request_redraw();
        }
    }

    fn about_to_wait(&mut self, cx: &mut ExtensionCx) {
        let Ok(mut app) = self.app.try_borrow_mut() else {
            return;
        };
        let (needs_redraw, wake_at) =
            idle_step(&mut app, &self.bridge, &self.chrome, Instant::now());
        if app.exit_requested && !app.drafts_busy() {
            app.stop_background_work();
            app.window_close();
        }
        if needs_redraw {
            self.surface_handle.request_redraw();
        }
        if let Some(wake_at) = wake_at {
            cx.wake_at(wake_at);
        }
    }
}

/// Handles an event a background thread sent and brings the chrome up to date.
pub(crate) fn deliver_user_event(
    app: &mut crate::App,
    chrome: &ChromeState,
    event: crate::app::user_event::UserEvent,
) {
    app.handle_user_event(event);
    app.refresh_command_context();
    app.reap_commands();
    chrome.sync_from_app(app);
}

/// What the loop does whenever it runs out of events: the commands the chrome queued, the
/// background work due at `now`, then the chrome brought up to date. Returns whether the
/// workbench must be drawn again and when the loop must wake up next.
pub(crate) fn idle_step(
    app: &mut crate::App,
    bridge: &VitralBridge,
    chrome: &ChromeState,
    now: Instant,
) -> (bool, Option<Instant>) {
    let queued = bridge.drain_commands();
    let mut needs_redraw = !queued.is_empty();
    for command_id in queued {
        app.run_ui_command(&command_id);
    }
    let tick = app.background_tick(now);
    needs_redraw |= tick.redraw;
    chrome.sync_from_app(app);
    (needs_redraw, tick.wake_at)
}

/// The pointer moved to `(px, py)`, physical pixels of the workbench: hovers, open menus and
/// drags follow it. Returns the pointer shape Graphite asks for there.
pub(crate) fn pointer_moved(
    app: &mut crate::App,
    (px, py): (f32, f32),
    surface: GpuSurfaceHandle,
) -> CursorIcon {
    app.mouse = vitral::core::Point::new(px, py);
    let shape = app.workbench_cursor(px, py);
    if app.bar_drag_pointer_moved(px, py) {
        surface.request_redraw();
    }
    if app.secondary_resize_dragging {
        app.resize_secondary_sidebar_from_pointer(px);
        surface.request_redraw();
    } else if app.sidebar_resize_dragging {
        app.resize_sidebar_from_pointer(px);
        surface.request_redraw();
    } else if app.panel_resize_dragging {
        app.resize_terminal_panel_from_pointer(py);
        surface.request_redraw();
    } else if app.scm.graph_resize_dragging {
        app.resize_scm_graph_from_pointer(py);
        surface.request_redraw();
    } else if app.selecting {
        app.drag_select();
        surface.request_redraw();
    } else if app.quick_input_open() {
        surface.request_redraw();
    }
    shape
}

/// A button pressed at `(px, py)`, physical pixels of the workbench.
pub(crate) fn pointer_pressed(
    app: &mut crate::App,
    (px, py): (f32, f32),
    button: Option<MouseButton>,
) {
    app.mouse = vitral::core::Point::new(px, py);
    match button {
        Some(MouseButton::Left) => app.handle_mouse_left_pressed(),
        Some(MouseButton::Right) => app.handle_mouse_right_pressed(),
        _ => {}
    }
}

/// A button released at `(px, py)`, physical pixels of the workbench. Returns the pointer
/// shape Graphite asks for there.
pub(crate) fn pointer_released(
    app: &mut crate::App,
    (px, py): (f32, f32),
    button: Option<MouseButton>,
) -> CursorIcon {
    app.mouse = vitral::core::Point::new(px, py);
    if button == Some(MouseButton::Left) {
        app.handle_mouse_left_released();
    }
    app.workbench_cursor(px, py)
}

/// The wheel turned over `(px, py)`, physical pixels of the workbench.
pub(crate) fn wheel_scrolled(app: &mut crate::App, (px, py): (f32, f32), event: &WheelEvent) {
    app.modifiers = event.modifiers;
    app.mouse = vitral::core::Point::new(px, py);
    // Graphite scrolls what is under the pointer, as the wheel over its own window does.
    app.handle_mouse_wheel(event.delta);
}

/// Shows `shape`, Graphite's pointer shape, over the viewport.
pub(crate) fn update_cursor(cursor: Signal<CursorIcon>, shape: CursorIcon) {
    if cursor.get_untracked() != shape {
        cursor.set(shape);
    }
}

/// Where the element that received `event` starts in the window, in logical pixels.
fn surface_origin(event: &PointerEvent) -> (f32, f32) {
    (
        event.position.x - event.local.x,
        event.position.y - event.local.y,
    )
}

pub(crate) struct WorkbenchPointer {
    pub(crate) app: Rc<RefCell<crate::App>>,
    pub(crate) surface: GpuSurfaceHandle,
    pub(crate) focus: FocusHandle,
    pub(crate) cursor: Signal<CursorIcon>,
}

impl Control for WorkbenchPointer {
    fn event(&self, cx: &mut ControlCx<'_>, event: &ControlEvent<'_>) -> Propagation {
        if matches!(event, ControlEvent::PointerDown(_)) {
            self.focus.focus();
        }
        let Ok(mut app) = self.app.try_borrow_mut() else {
            return Propagation::Continue;
        };
        let scale = app.sidebar_scale_factor.max(0.5);
        let point = |pointer: &PointerEvent| (pointer.local.x * scale, pointer.local.y * scale);
        match event {
            ControlEvent::PointerDown(pointer) => {
                app.vitral_surface_origin = surface_origin(pointer);
                pointer_pressed(&mut app, point(pointer), pointer.button);
                if app.sidebar_resize_dragging {
                    // Keep receiving the drag over native views layered above the surface.
                    cx.capture_pointer();
                    update_cursor(self.cursor, CursorIcon::ResizeHorizontal);
                }
                self.surface.request_redraw();
            }
            ControlEvent::PointerDrag(pointer) => {
                update_cursor(
                    self.cursor,
                    pointer_moved(&mut app, point(pointer), self.surface),
                );
            }
            ControlEvent::PointerUp { event: pointer, .. } => {
                let (x, y) = point(pointer);
                app.mouse = vitral::core::Point::new(x, y);
                app.finish_primary_sidebar_resize();
                update_cursor(self.cursor, app.workbench_cursor(x, y));
                self.surface.request_redraw();
            }
            ControlEvent::PointerCancel => {
                app.finish_primary_sidebar_resize();
                update_cursor(self.cursor, CursorIcon::Default);
                self.surface.request_redraw();
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
}

/// The window's content: Graphite's workbench surface, with every pointer, wheel, key, text
/// and file drop handler Graphite reacts to, inside the native chrome. The window and tests
/// build it the same way; only the painter differs.
pub(crate) fn build_window_content(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    bridge: VitralBridge,
    surface: GpuSurfaceHandle,
    painter: impl GpuPainter + 'static,
) -> vitral::prelude::Element {
    let focus_handle = FocusHandle::new();
    focus_handle.focus();
    let window = use_window();
    if let Ok(mut app) = app.try_borrow_mut() {
        app.vitral_window = Some(window.clone());
    }
    let close_app = Rc::clone(&app);
    window.on_close_requested(move || {
        if let Ok(mut app) = close_app.try_borrow_mut() {
            app.run_ui_command("workbench.action.quit");
            let closing = app.exit_requested && !app.drafts_busy();
            if closing {
                app.stop_background_work();
            }
            return closing;
        }
        true
    });

    let move_app = Rc::clone(&app);
    let down_app = Rc::clone(&app);
    let up_app = Rc::clone(&app);
    let wheel_app = Rc::clone(&app);
    let key_app = Rc::clone(&app);
    let text_app = Rc::clone(&app);
    let drop_app = Rc::clone(&app);
    let blur_app = Rc::clone(&app);
    // The pointer shape Graphite asks for where the pointer is, such as a resize arrow
    // on the border of a side bar.
    let cursor = signal(CursorIcon::Default);

    let surface_el = gpu_surface(painter)
        .surface_handle(surface)
        .focus(focus_handle)
        .width(Length::Percent(1.0))
        .height(Length::Percent(1.0))
        .cursor(move || cursor.get())
        .on_pointer_move(move |event| {
            if let Ok(mut app) = move_app.try_borrow_mut() {
                app.vitral_surface_origin = surface_origin(event);
                let scale = app.sidebar_scale_factor.max(0.5);
                let point = (event.local.x * scale, event.local.y * scale);
                update_cursor(cursor, pointer_moved(&mut app, point, surface));
            }
        })
        .on_pointer_down(move |event| {
            if event.button == Some(MouseButton::Left) {
                return; // WorkbenchPointer handles left presses and can capture their drags.
            }
            focus_handle.focus();
            if let Ok(mut app) = down_app.try_borrow_mut() {
                app.vitral_surface_origin = surface_origin(event);
                let scale = app.sidebar_scale_factor.max(0.5);
                let point = (event.local.x * scale, event.local.y * scale);
                pointer_pressed(&mut app, point, event.button);
                surface.request_redraw();
            }
        })
        .on_pointer_up(move |event| {
            if let Ok(mut app) = up_app.try_borrow_mut() {
                let scale = app.sidebar_scale_factor.max(0.5);
                let point = (event.local.x * scale, event.local.y * scale);
                update_cursor(cursor, pointer_released(&mut app, point, event.button));
                surface.request_redraw();
            }
        })
        .on_wheel(move |event| {
            if let Ok(mut app) = wheel_app.try_borrow_mut() {
                let scale = app.sidebar_scale_factor.max(0.5);
                let point = (event.local.x * scale, event.local.y * scale);
                wheel_scrolled(&mut app, point, event);
                surface.request_redraw();
                return Propagation::Stop;
            }
            Propagation::Continue
        })
        .on_key_down(move |event| {
            if let Ok(mut app) = key_app.try_borrow_mut() {
                app.modifiers = event.modifiers;
                let key_event = vitral_key_event_to_app(event);
                app.handle_app_key_press(&key_event);
                surface.request_redraw();
                return Propagation::Stop;
            }
            Propagation::Continue
        })
        .on_text_input(move |text| {
            if let Ok(mut app) = text_app.try_borrow_mut() {
                app.ime_commit(text);
                app.reveal_cursor = true;
                surface.request_redraw();
            }
        })
        .on_file_hover(|event| !event.paths.is_empty())
        .on_file_drop(move |event| {
            if let Ok(mut app) = drop_app.try_borrow_mut() {
                for path in &event.paths {
                    app.open_file(path.clone());
                }
                surface.request_redraw();
            }
        })
        .on_blur(move || {
            if let Ok(mut app) = blur_app.try_borrow_mut() {
                // The native chrome's pickers, menus and dialogs taking the focus is
                // not the window losing it.
                if app.native_overlay_open() {
                    return;
                }
                app.autosave_window_lost_focus();
            }
        });

    let surface_el = crate::app::vitral_chrome::editor_text::describe_editor_text(
        surface_el,
        chrome.clone(),
        WorkbenchPointer {
            app: Rc::clone(&app),
            surface,
            focus: focus_handle,
            cursor,
        },
    );
    build_workbench_shell(
        Rc::clone(&app),
        chrome.clone(),
        bridge.clone(),
        window,
        surface,
        focus_handle,
        surface_el,
    )
    .into_element()
}

/// Runs Graphite inside the Vitral platform runtime with the existing renderer embedded in a
/// `gpu_surface`.
pub(crate) fn run_vitral_host(
    app: crate::App,
    events: crate::app::event_proxy::VitralEvents,
) -> vitral::Result {
    let language = app.translator.language();
    let theme_mode = GraphiteVitralThemeMode::from_env();
    let initial_palette = GraphiteThemePalette::current();
    let initial_theme = vitral_theme_choice(
        theme_mode,
        &initial_palette,
        &crate::visual_themes::active(),
        app.font_size,
        app.view_preferences.zoom_percent,
    );
    let bridge = VitralBridge::new(language, "Graphite", "Default");
    let app = Rc::new(RefCell::new(app));
    let surface_handle = GpuSurfaceHandle::new();
    let chrome_state = ChromeState::new();
    if let Ok(app_ref) = app.try_borrow() {
        chrome_state.sync_from_app(&app_ref);
    }

    let extension = VitralHostExtension {
        app: Rc::clone(&app),
        bridge: bridge.clone(),
        surface_handle,
        chrome: chrome_state.clone(),
        events,
    };

    let view_app = Rc::clone(&app);
    let view_surface = surface_handle;
    let view_bridge = bridge.clone();
    let view_chrome = chrome_state.clone();
    let vitral_app = configure_app_error_hook(vitral::App::new())
        .font(graphite_render::icons::font_data().to_vec())
        .theme(initial_theme)
        .extension(extension)
        // Pages keep their storage with the rest of Graphite's data, not next to the executable.
        .extension(
            vitral::webview::WebViewExtension::new()
                .data_dir(crate::config::app_config_dir().join("webview")),
        )
        .window(vitral_window_options("Graphite"), move || {
            if theme_mode == GraphiteVitralThemeMode::System {
                provide_look(system_look());
            } else {
                provide_look(crate::app::vitral_chrome::look::graphite_look());
            }
            let theme_choice = use_theme_choice();
            let painter = Rc::new(RefCell::new(WorkbenchPainter::new(
                Rc::clone(&view_app),
                view_surface,
                theme_choice,
                theme_mode,
            )));
            build_window_content(
                Rc::clone(&view_app),
                view_chrome.clone(),
                view_bridge.clone(),
                view_surface,
                SharedPainter(painter),
            )
            .into_element()
        });

    vitral_app.run()
}

#[cfg(test)]
mod tests {
    use super::*;
    use vitral::view::{Code, Key, Modifiers};

    #[test]
    fn window_options_match_graphite_defaults() {
        let options = vitral_window_options("Graphite");
        assert_eq!(options.title, "Graphite");
        assert_eq!(options.size.width, DEFAULT_WIDTH);
        assert_eq!(options.size.height, DEFAULT_HEIGHT);
        let min = options.min_size.expect("min_size should be set");
        assert_eq!(min.width, MIN_WIDTH);
        assert_eq!(min.height, MIN_HEIGHT);
        assert!(options.resizable);
        assert!(!options.decorations);
        assert!(options.icon.is_some());
        assert_eq!(options.app_id.as_deref(), Some("graphite"));
    }

    #[test]
    fn maps_vitral_key_event_including_physical_codes() {
        let vitral_event = vitral::view::KeyEvent {
            key: Key::character("`"),
            code: Code::Backquote,
            modifiers: Modifiers {
                control: true,
                ..Modifiers::NONE
            },
            repeat: false,
            text: Some("`".into()),
        };
        let mapped = vitral_key_event_to_app(&vitral_event);
        assert_eq!(mapped.logical_key, vitral::view::Key::Character("`".into()));
        assert_eq!(mapped.physical_key, Code::Backquote);
        assert_eq!(mapped.text.as_deref(), Some("`"));
    }
}
