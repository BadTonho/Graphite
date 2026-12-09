//! Phase 1 hybrid Vitral host: runs Graphite inside a [`vitral::App`] window while hosting
//! [`graphite_render::Renderer`] inside a Vitral `gpu_surface` during the incremental migration.

use crate::app::error_log::ErrorNotificationItem;
use crate::app::vitral_bridge::{configure_app_error_hook, VitralBridge};
use crate::app::vitral_chrome::{build_workbench_shell, vitral_chrome_enabled, ChromeState};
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
    Code, CursorIcon, Key, Modifiers, MouseButton, NamedKey, PointerEvent, Propagation, WheelEvent,
};
use vitral::WindowOptions;

/// Messages delivered from background threads into [`VitralHostExtension::message`].
pub(crate) enum VitralHostMessage {
    Wake,
    ErrorRecorded(ErrorNotificationItem),
    /// An event from a background thread, sent through [`crate::app::event_proxy`].
    User(Box<crate::app::accessibility::UserEvent>),
}

const DEFAULT_WIDTH: f32 = 1200.0;
const DEFAULT_HEIGHT: f32 = 760.0;
const MIN_WIDTH: f32 = 600.0;
const MIN_HEIGHT: f32 = 420.0;

/// Returns `true` unless `GRAPHITE_UI_BACKEND=legacy` selects Graphite's own window instead of
/// the Vitral runtime host.
pub(crate) fn vitral_backend_enabled() -> bool {
    parse_ui_backend_flag(std::env::var("GRAPHITE_UI_BACKEND").ok().as_deref())
}

pub(crate) fn parse_ui_backend_flag(value: Option<&str>) -> bool {
    !value.is_some_and(|raw| raw.trim().eq_ignore_ascii_case("legacy"))
}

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

/// Converts a Vitral [`ScrollDelta`] into a `winit::event::MouseScrollDelta` (in physical pixels
/// when pixel-based) and vertical line delta for Graphite's scroll handlers.
pub(crate) fn vitral_scroll_to_winit(
    delta: ScrollDelta,
    scale: f32,
) -> (winit::event::MouseScrollDelta, f32) {
    match delta {
        ScrollDelta::Lines { x, y } => (winit::event::MouseScrollDelta::LineDelta(-x, -y), y * 3.0),
        ScrollDelta::Pixels { x, y } => {
            let scale = f64::from(scale.max(0.5));
            let px_x = -f64::from(x) * scale;
            let px_y = -f64::from(y) * scale;
            let lines = y / 20.0;
            (
                winit::event::MouseScrollDelta::PixelDelta(winit::dpi::PhysicalPosition::new(
                    px_x, px_y,
                )),
                lines,
            )
        }
    }
}

/// Converts Vitral keyboard modifiers to `winit::keyboard::ModifiersState` for Graphite's
/// existing keybinding and editing logic.
pub(crate) fn vitral_modifiers_to_winit(modifiers: Modifiers) -> winit::keyboard::ModifiersState {
    let mut state = winit::keyboard::ModifiersState::empty();
    if modifiers.shift {
        state |= winit::keyboard::ModifiersState::SHIFT;
    }
    if modifiers.control {
        state |= winit::keyboard::ModifiersState::CONTROL;
    }
    if modifiers.alt {
        state |= winit::keyboard::ModifiersState::ALT;
    }
    if modifiers.meta {
        state |= winit::keyboard::ModifiersState::SUPER;
    }
    state
}

/// Converts a Vitral [`MouseButton`] to `winit::event::MouseButton`.
#[allow(dead_code)]
pub(crate) fn vitral_mouse_button_to_winit(button: MouseButton) -> winit::event::MouseButton {
    match button {
        MouseButton::Left => winit::event::MouseButton::Left,
        MouseButton::Right => winit::event::MouseButton::Right,
        MouseButton::Middle => winit::event::MouseButton::Middle,
        MouseButton::Back => winit::event::MouseButton::Back,
        MouseButton::Forward => winit::event::MouseButton::Forward,
        MouseButton::Other(code) => winit::event::MouseButton::Other(code),
    }
}

/// Converts a Vitral [`Key`] to `winit::keyboard::Key` so Graphite's keybinding matcher and
/// editor handlers can process keyboard input from Vitral.
pub(crate) fn vitral_key_to_winit(key: &Key) -> winit::keyboard::Key {
    use winit::keyboard::{Key as WKey, NamedKey as WNamed};
    match key {
        Key::Character(text) => WKey::Character(text.as_str().into()),
        Key::Named(named) => match named {
            NamedKey::Enter => WKey::Named(WNamed::Enter),
            NamedKey::Tab => WKey::Named(WNamed::Tab),
            NamedKey::Space => WKey::Named(WNamed::Space),
            NamedKey::Backspace => WKey::Named(WNamed::Backspace),
            NamedKey::Delete => WKey::Named(WNamed::Delete),
            NamedKey::Escape => WKey::Named(WNamed::Escape),
            NamedKey::Insert => WKey::Named(WNamed::Insert),
            NamedKey::ArrowLeft => WKey::Named(WNamed::ArrowLeft),
            NamedKey::ArrowRight => WKey::Named(WNamed::ArrowRight),
            NamedKey::ArrowUp => WKey::Named(WNamed::ArrowUp),
            NamedKey::ArrowDown => WKey::Named(WNamed::ArrowDown),
            NamedKey::Home => WKey::Named(WNamed::Home),
            NamedKey::End => WKey::Named(WNamed::End),
            NamedKey::PageUp => WKey::Named(WNamed::PageUp),
            NamedKey::PageDown => WKey::Named(WNamed::PageDown),
            NamedKey::Shift => WKey::Named(WNamed::Shift),
            NamedKey::Control => WKey::Named(WNamed::Control),
            NamedKey::Alt => WKey::Named(WNamed::Alt),
            NamedKey::Meta => WKey::Named(WNamed::Super),
            NamedKey::CapsLock => WKey::Named(WNamed::CapsLock),
            NamedKey::NumLock => WKey::Named(WNamed::NumLock),
            NamedKey::ScrollLock => WKey::Named(WNamed::ScrollLock),
            NamedKey::ContextMenu => WKey::Named(WNamed::ContextMenu),
            NamedKey::PrintScreen => WKey::Named(WNamed::PrintScreen),
            NamedKey::Pause => WKey::Named(WNamed::Pause),
            NamedKey::F(n) => match n {
                1 => WKey::Named(WNamed::F1),
                2 => WKey::Named(WNamed::F2),
                3 => WKey::Named(WNamed::F3),
                4 => WKey::Named(WNamed::F4),
                5 => WKey::Named(WNamed::F5),
                6 => WKey::Named(WNamed::F6),
                7 => WKey::Named(WNamed::F7),
                8 => WKey::Named(WNamed::F8),
                9 => WKey::Named(WNamed::F9),
                10 => WKey::Named(WNamed::F10),
                11 => WKey::Named(WNamed::F11),
                12 => WKey::Named(WNamed::F12),
                _ => WKey::Unidentified(winit::keyboard::NativeKey::Unidentified),
            },
        },
        Key::Unidentified => WKey::Unidentified(winit::keyboard::NativeKey::Unidentified),
    }
}

/// Converts a Vitral physical key [`Code`] to `winit::keyboard::PhysicalKey`.
pub(crate) fn vitral_code_to_winit(code: Code) -> winit::keyboard::PhysicalKey {
    use winit::keyboard::{KeyCode, NativeKeyCode, PhysicalKey};
    let mapped = match code {
        Code::Backquote => Some(KeyCode::Backquote),
        Code::Backslash => Some(KeyCode::Backslash),
        Code::BracketLeft => Some(KeyCode::BracketLeft),
        Code::BracketRight => Some(KeyCode::BracketRight),
        Code::Comma => Some(KeyCode::Comma),
        Code::Equal => Some(KeyCode::Equal),
        Code::Minus => Some(KeyCode::Minus),
        Code::Period => Some(KeyCode::Period),
        Code::Quote => Some(KeyCode::Quote),
        Code::Semicolon => Some(KeyCode::Semicolon),
        Code::Slash => Some(KeyCode::Slash),
        _ => None,
    };
    mapped.map_or(
        PhysicalKey::Unidentified(NativeKeyCode::Unidentified),
        PhysicalKey::Code,
    )
}

/// Converts a Vitral [`vitral::view::KeyEvent`] into Graphite's backend-agnostic [`AppKeyEvent`].
pub(crate) fn vitral_key_event_to_app(event: &vitral::view::KeyEvent) -> AppKeyEvent {
    AppKeyEvent {
        logical_key: vitral_key_to_winit(&event.key),
        physical_key: vitral_code_to_winit(event.code),
        text: event.text.clone(),
    }
}

struct GraphiteGpuPainter {
    app: Rc<RefCell<crate::App>>,
    renderer: Option<Renderer>,
    surface_handle: GpuSurfaceHandle,
    theme_choice: Signal<ThemeChoice>,
    theme_mode: GraphiteVitralThemeMode,
    last_theme_key: Option<ThemeSyncKey>,
    last_font_px: f32,
}

impl GraphiteGpuPainter {
    fn new(
        app: Rc<RefCell<crate::App>>,
        surface_handle: GpuSurfaceHandle,
        theme_choice: Signal<ThemeChoice>,
        theme_mode: GraphiteVitralThemeMode,
    ) -> Self {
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
}

impl GpuPainter for GraphiteGpuPainter {
    fn paint(&mut self, cx: &mut GpuFrameContext<'_>) {
        let [width, height] = cx.physical_size;
        if width == 0 || height == 0 {
            return;
        }
        let Ok(mut app) = self.app.try_borrow_mut() else {
            return;
        };
        let scale = cx.scale.max(0.5);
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

        let needs_new = self
            .renderer
            .as_ref()
            .is_none_or(|renderer| renderer.format() != cx.format);
        if needs_new {
            self.renderer = Some(Renderer::new_embedded(
                cx.device.clone(),
                cx.queue.clone(),
                cx.format,
                width,
                height,
                font_px,
            ));
            self.last_font_px = font_px;
        }
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };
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
        renderer.render_into(cx.encoder, cx.target);
        if renderer.take_redraw_request() {
            self.surface_handle.request_redraw();
        }
    }
}

struct VitralHostExtension {
    app: Rc<RefCell<crate::App>>,
    bridge: VitralBridge,
    surface_handle: GpuSurfaceHandle,
    chrome: Option<ChromeState>,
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
                    app.handle_user_event(*event);
                    app.refresh_command_context();
                    app.reap_commands();
                    if let Some(chrome) = &self.chrome {
                        chrome.sync_from_app(&app);
                    }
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
        let now = Instant::now();
        let queued = self.bridge.drain_commands();
        let mut needs_redraw = !queued.is_empty();
        for command_id in queued {
            app.run_ui_command(&command_id);
        }
        let tick = app.background_tick(now);
        needs_redraw |= tick.redraw;
        if let Some(chrome) = &self.chrome {
            chrome.sync_from_app(&app);
        }
        if app.exit_requested && !app.drafts_busy() {
            app.stop_background_work();
            app.window_close();
        }
        if needs_redraw {
            self.surface_handle.request_redraw();
        }
        if let Some(wake_at) = tick.wake_at {
            cx.wake_at(wake_at);
        }
    }
}

/// The pointer moved to `(px, py)`, physical pixels of the workbench: hovers, open menus and
/// drags follow it. Returns the pointer shape Graphite asks for there.
pub(crate) fn pointer_moved(
    app: &mut crate::App,
    (px, py): (f32, f32),
    surface: GpuSurfaceHandle,
) -> winit::window::CursorIcon {
    app.mouse = winit::dpi::PhysicalPosition::new(f64::from(px), f64::from(py));
    let shape = app.workbench_cursor(px, py);
    if let Some((window_width, window_height)) = app.viewport_size() {
        app.workbench_menu_pointer_moved(px, py);
        app.activity_bar_menu_pointer_moved(px, py, window_width);
        app.settings_menu_pointer_moved(px, py, window_width, window_height);
        app.profile_menu_pointer_moved(px, py);
        app.terminal_toolbar_menu_pointer_moved(px, py);
        app.explorer_context_menu_pointer_moved(px, py);
        app.plugin_context_menu_pointer_moved(px, py);
        app.scm_graph_menu_pointer_moved(px, py);
        app.scm_more_menu_pointer_moved(px, py);
        if app.bar_drag_pointer_moved(px, py) {
            surface.request_redraw();
        }
    }
    if app.titlebar_pointer_moved(px, py) {
        surface.request_redraw();
        return shape;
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
    } else if app.quick_input_open() || app.workbench_menu.is_some() {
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
    app.mouse = winit::dpi::PhysicalPosition::new(f64::from(px), f64::from(py));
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
) -> winit::window::CursorIcon {
    app.mouse = winit::dpi::PhysicalPosition::new(f64::from(px), f64::from(py));
    if button == Some(MouseButton::Left) {
        app.handle_mouse_left_released();
    }
    app.workbench_cursor(px, py)
}

/// The wheel turned over `(px, py)`, physical pixels of the workbench.
pub(crate) fn wheel_scrolled(app: &mut crate::App, (px, py): (f32, f32), event: &WheelEvent) {
    let scale = app.sidebar_scale_factor.max(0.5);
    app.modifiers = vitral_modifiers_to_winit(event.modifiers);
    app.mouse = winit::dpi::PhysicalPosition::new(f64::from(px), f64::from(py));
    let (delta, _) = vitral_scroll_to_winit(event.delta, scale);
    // Graphite scrolls what is under the pointer, as the wheel over its own window does.
    app.handle_mouse_wheel(delta);
}

/// Shows `shape`, Graphite's pointer shape, over the viewport.
pub(crate) fn update_cursor(cursor: Signal<CursorIcon>, shape: winit::window::CursorIcon) {
    let next = vitral_cursor(shape);
    if cursor.get_untracked() != next {
        cursor.set(next);
    }
}

/// The Vitral pointer shape for Graphite's `shape`.
pub(crate) fn vitral_cursor(shape: winit::window::CursorIcon) -> CursorIcon {
    use winit::window::CursorIcon as Winit;
    match shape {
        Winit::ColResize | Winit::EwResize => CursorIcon::ResizeHorizontal,
        Winit::RowResize | Winit::NsResize => CursorIcon::ResizeVertical,
        Winit::Pointer => CursorIcon::Pointer,
        Winit::Text => CursorIcon::Text,
        _ => CursorIcon::Default,
    }
}

/// Where the element that received `event` starts in the window, in logical pixels.
fn surface_origin(event: &PointerEvent) -> (f32, f32) {
    (
        event.position.x - event.local.x,
        event.position.y - event.local.y,
    )
}

/// Runs Graphite inside the Vitral platform runtime with the existing renderer embedded in a
/// `gpu_surface`.
pub(crate) fn run_vitral_host(
    mut app: crate::App,
    events: crate::app::event_proxy::VitralEvents,
) -> vitral::Result {
    let language = app.translator.language();
    let theme_mode = GraphiteVitralThemeMode::from_env();
    let chrome_enabled = vitral_chrome_enabled();
    app.vitral_chrome_active = chrome_enabled;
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
    let chrome_state = chrome_enabled.then(ChromeState::new);
    if let (Some(chrome), Ok(app_ref)) = (&chrome_state, app.try_borrow()) {
        chrome.sync_from_app(&app_ref);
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
            let focus_handle = FocusHandle::new();
            focus_handle.focus();
            let window = use_window();
            if let Ok(mut app) = view_app.try_borrow_mut() {
                app.vitral_window = Some(window.clone());
            }
            let close_app = Rc::clone(&view_app);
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

            let painter = GraphiteGpuPainter::new(
                Rc::clone(&view_app),
                view_surface,
                theme_choice,
                theme_mode,
            );
            let move_app = Rc::clone(&view_app);
            let down_app = Rc::clone(&view_app);
            let up_app = Rc::clone(&view_app);
            let wheel_app = Rc::clone(&view_app);
            let key_app = Rc::clone(&view_app);
            let text_app = Rc::clone(&view_app);
            let drop_app = Rc::clone(&view_app);
            let blur_app = Rc::clone(&view_app);
            // The pointer shape Graphite asks for where the pointer is, such as a resize arrow
            // on the border of a side bar.
            let cursor = signal(CursorIcon::Default);

            let surface_el = gpu_surface(painter)
                .surface_handle(view_surface)
                .focus(focus_handle)
                .width(Length::Percent(1.0))
                .height(Length::Percent(1.0))
                .cursor(move || cursor.get())
                .on_pointer_move(move |event| {
                    if let Ok(mut app) = move_app.try_borrow_mut() {
                        app.vitral_surface_origin = surface_origin(event);
                        let scale = app.sidebar_scale_factor.max(0.5);
                        let point = (event.local.x * scale, event.local.y * scale);
                        update_cursor(cursor, pointer_moved(&mut app, point, view_surface));
                    }
                })
                .on_pointer_down(move |event| {
                    focus_handle.focus();
                    if let Ok(mut app) = down_app.try_borrow_mut() {
                        app.vitral_surface_origin = surface_origin(event);
                        let scale = app.sidebar_scale_factor.max(0.5);
                        let point = (event.local.x * scale, event.local.y * scale);
                        pointer_pressed(&mut app, point, event.button);
                        view_surface.request_redraw();
                    }
                })
                .on_pointer_up(move |event| {
                    if let Ok(mut app) = up_app.try_borrow_mut() {
                        let scale = app.sidebar_scale_factor.max(0.5);
                        let point = (event.local.x * scale, event.local.y * scale);
                        update_cursor(cursor, pointer_released(&mut app, point, event.button));
                        view_surface.request_redraw();
                    }
                })
                .on_wheel(move |event| {
                    if let Ok(mut app) = wheel_app.try_borrow_mut() {
                        let scale = app.sidebar_scale_factor.max(0.5);
                        let point = (event.local.x * scale, event.local.y * scale);
                        wheel_scrolled(&mut app, point, event);
                        view_surface.request_redraw();
                        return Propagation::Stop;
                    }
                    Propagation::Continue
                })
                .on_key_down(move |event| {
                    if let Ok(mut app) = key_app.try_borrow_mut() {
                        app.modifiers = vitral_modifiers_to_winit(event.modifiers);
                        let key_event = vitral_key_event_to_app(event);
                        app.handle_app_key_press(&key_event);
                        view_surface.request_redraw();
                        return Propagation::Stop;
                    }
                    Propagation::Continue
                })
                .on_text_input(move |text| {
                    if let Ok(mut app) = text_app.try_borrow_mut() {
                        app.ime_commit(text);
                        app.reveal_cursor = true;
                        view_surface.request_redraw();
                    }
                })
                .on_file_hover(|event| !event.paths.is_empty())
                .on_file_drop(move |event| {
                    if let Ok(mut app) = drop_app.try_borrow_mut() {
                        for path in &event.paths {
                            app.open_file(path.clone());
                        }
                        view_surface.request_redraw();
                    }
                })
                .on_blur(move || {
                    if let Ok(mut app) = blur_app.try_borrow_mut() {
                        // The native chrome's pickers, menus and dialogs taking the focus is
                        // not the window losing it.
                        if app.vitral_chrome_active && app.native_overlay_open() {
                            return;
                        }
                        app.autosave_window_lost_focus();
                    }
                });

            if let Some(chrome) = view_chrome {
                build_workbench_shell(
                    Rc::clone(&view_app),
                    chrome,
                    view_bridge,
                    window,
                    view_surface,
                    focus_handle,
                    surface_el,
                )
                .into_element()
            } else {
                surface_el
            }
        });

    vitral_app.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vitral_is_the_default_backend_and_legacy_is_opt_in() {
        assert!(parse_ui_backend_flag(None));
        assert!(parse_ui_backend_flag(Some("")));
        assert!(parse_ui_backend_flag(Some("vitral")));
        assert!(!parse_ui_backend_flag(Some("legacy")));
        assert!(!parse_ui_backend_flag(Some(" LEGACY ")));
    }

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
    fn maps_vitral_scroll_delta_to_winit() {
        let (delta, lines) = vitral_scroll_to_winit(ScrollDelta::Lines { x: 1.0, y: 2.0 }, 1.0);
        assert_eq!(delta, winit::event::MouseScrollDelta::LineDelta(-1.0, -2.0));
        assert_eq!(lines, 6.0);

        let (px_delta, px_lines) =
            vitral_scroll_to_winit(ScrollDelta::Pixels { x: 10.0, y: 40.0 }, 2.0);
        assert_eq!(
            px_delta,
            winit::event::MouseScrollDelta::PixelDelta(winit::dpi::PhysicalPosition::new(
                -20.0, -80.0
            ))
        );
        assert_eq!(px_lines, 2.0);
    }

    #[test]
    fn maps_vitral_modifiers_and_mouse_buttons_to_winit() {
        let mods = vitral_modifiers_to_winit(Modifiers {
            shift: true,
            control: true,
            alt: false,
            meta: true,
        });
        assert!(mods.shift_key());
        assert!(mods.control_key());
        assert!(!mods.alt_key());
        assert!(mods.super_key());

        assert_eq!(
            vitral_mouse_button_to_winit(MouseButton::Left),
            winit::event::MouseButton::Left
        );
        assert_eq!(
            vitral_mouse_button_to_winit(MouseButton::Right),
            winit::event::MouseButton::Right
        );
        assert_eq!(
            vitral_mouse_button_to_winit(MouseButton::Middle),
            winit::event::MouseButton::Middle
        );
        assert_eq!(
            vitral_mouse_button_to_winit(MouseButton::Other(7)),
            winit::event::MouseButton::Other(7)
        );
    }

    #[test]
    fn maps_vitral_keys_to_winit_keys() {
        assert_eq!(
            vitral_key_to_winit(&Key::character("a")),
            winit::keyboard::Key::Character("a".into())
        );
        assert_eq!(
            vitral_key_to_winit(&Key::Named(NamedKey::Enter)),
            winit::keyboard::Key::Named(winit::keyboard::NamedKey::Enter)
        );
        assert_eq!(
            vitral_key_to_winit(&Key::Named(NamedKey::Escape)),
            winit::keyboard::Key::Named(winit::keyboard::NamedKey::Escape)
        );
        assert_eq!(
            vitral_key_to_winit(&Key::Named(NamedKey::F(12))),
            winit::keyboard::Key::Named(winit::keyboard::NamedKey::F12)
        );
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
        assert_eq!(
            mapped.logical_key,
            winit::keyboard::Key::Character("`".into())
        );
        assert_eq!(
            mapped.physical_key,
            winit::keyboard::PhysicalKey::Code(winit::keyboard::KeyCode::Backquote)
        );
        assert_eq!(mapped.text.as_deref(), Some("`"));
        assert_eq!(
            vitral_code_to_winit(Code::Backslash),
            winit::keyboard::PhysicalKey::Code(winit::keyboard::KeyCode::Backslash)
        );
    }
}
