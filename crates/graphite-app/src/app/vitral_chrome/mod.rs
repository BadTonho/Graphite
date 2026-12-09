//! Native Vitral workbench chrome: the title bar with its menus, the activity bar and the
//! status bar, drawn by Vitral with Graphite's own geometry, colors and monospaced text so the
//! workbench looks as it does under Graphite's renderer.

pub(crate) mod activity_bar;
pub(crate) mod chat;
pub(crate) mod context_menu;
pub(crate) mod dialog;
pub(crate) mod dock_shell;
pub(crate) mod editor_chrome;
pub(crate) mod editor_text;
pub(crate) mod explorer;
pub(crate) mod extensions;
pub(crate) mod field_skin;
pub(crate) mod hovers;
pub(crate) mod icons;
pub(crate) mod look;
pub(crate) mod menus;
pub(crate) mod notices;
pub(crate) mod outline;
pub(crate) mod painted;
pub(crate) mod panel;
pub(crate) mod quick_input;
pub(crate) mod scm;
pub(crate) mod search;
pub(crate) mod settings;
pub(crate) mod status_bar;
pub(crate) mod surface_regions;
pub(crate) mod titlebar;
pub(crate) mod web_pages;

use crate::app::chat::native_view::ChatFieldView;
use crate::app::command_system::quick_input_view::QuickInputView;
use crate::app::debug_ui::debug_native::DebugInputView;
use crate::app::editing::editor_chrome_view::EditorChromeView;
use crate::app::editing::hover_popup::HoverPopupView;
use crate::app::editing::outline_view::OutlineView;
use crate::app::error_notification::ErrorNoticeView;
use crate::app::menus::context_menu_view::ContextMenuView;
use crate::app::menus::menu_bar::TitlebarGeometry;
use crate::app::menus::settings_editor::SettingsEditorView;
use crate::app::menus::workbench_dialog_view::DialogView;
use crate::app::navigation::explorer_view::ExplorerView;
use crate::app::navigation::search_view::{FindBarView, ProjectSearchView};
use crate::app::phase4_tools::StatusSegment;
use crate::app::plugins::native_view::PluginSearchView;
use crate::app::source_control::scm_native::CommitFieldView;
use crate::app::source_control::scm_tooltips::ScmTipView;
use crate::app::vitral_bridge::VitralBridge;
use crate::app::window::activity_bar_view::{ActivityBarView, BarDragGhostView};
use crate::app::window::paint::PaintedView;
use crate::app::window::surface_regions::SurfaceRegion;
use crate::app::window::workspace_trust_banner::TrustBannerView;
use crate::tooling::webview_shell::ShellPageView;
use std::cell::RefCell;
use std::rc::Rc;
use vitral::dock::DockLayout;
use vitral::layout::Length;
use vitral::prelude::{
    batch, column, dynamic, row, signal, Element, FocusHandle, GpuSurfaceHandle, Signal, View,
    WindowHandle,
};

/// Returns `true` unless `GRAPHITE_VITRAL_CHROME` is explicitly set to `"0"` or `"false"`.
pub(crate) fn vitral_chrome_enabled() -> bool {
    parse_vitral_chrome_flag(std::env::var("GRAPHITE_VITRAL_CHROME").ok().as_deref())
}

pub(crate) fn parse_vitral_chrome_flag(raw: Option<&str>) -> bool {
    !matches!(
        raw.map(str::trim),
        Some(value) if value == "0" || value.eq_ignore_ascii_case("false")
    )
}

/// The title bar's update button, while an update is available, downloading or ready.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct UpdateButtonView {
    pub(crate) label: String,
    pub(crate) tooltip: String,
    pub(crate) background: u32,
    pub(crate) hover: u32,
}

/// The search field in the middle of the title bar.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct CommandCenterView {
    pub(crate) text: String,
    /// The placeholder shows, dimmed, until something is typed.
    pub(crate) placeholder: bool,
    pub(crate) active: bool,
}

/// Reactive state mirroring the Graphite workbench into the native chrome.
#[derive(Clone)]
pub(crate) struct ChromeState {
    pub titlebar: Signal<TitlebarGeometry>,
    pub can_go_back: Signal<bool>,
    pub can_go_forward: Signal<bool>,
    pub command_center: Signal<CommandCenterView>,
    pub mode_label: Signal<String>,
    pub return_label: Signal<String>,
    pub update_button: Signal<Option<UpdateButtonView>>,
    pub maximized: Signal<bool>,
    pub primary_sidebar_visible: Signal<bool>,
    pub secondary_sidebar_visible: Signal<bool>,
    pub panel_visible: Signal<bool>,
    pub ai_mode_active: Signal<bool>,
    pub status_bar_visible: Signal<bool>,
    pub status_prefix: Signal<String>,
    pub status_segments: Signal<Vec<(StatusSegment, String)>>,
    /// Height of one line of Graphite's text, in logical pixels: the status bar's height.
    pub line_height: Signal<f32>,
    pub activity_bar: Signal<Option<ActivityBarView>>,
    pub drag_ghost: Signal<Option<BarDragGhostView>>,
    /// The command palette, file picker or symbol picker, while one is open.
    pub quick_input: Signal<Option<QuickInputView>>,
    pub context_menu: Signal<Option<ContextMenuView>>,
    pub dialog: Signal<Option<DialogView>>,
    pub error_notice: Signal<Option<ErrorNoticeView>>,
    pub trust_banner: Signal<Option<TrustBannerView>>,
    /// The hover of the language server or the debugger under the editor's cursor.
    pub hover_popup: Signal<Option<HoverPopupView>>,
    pub scm_tip: Signal<Option<ScmTipView>>,
    /// The explorer, while it is the primary side bar's view.
    pub explorer: Signal<Option<ExplorerView>>,
    /// The outline, while it is the secondary side bar's view.
    pub outline: Signal<Option<OutlineView>>,
    /// Source Control, while it is the primary side bar's view, and its commit message.
    pub scm: Signal<Option<PaintedView>>,
    pub scm_commit: Signal<Option<CommitFieldView>>,
    /// Extensions, while it is the primary side bar's view, and its search.
    pub plugins: Signal<Option<PaintedView>>,
    pub plugin_search: Signal<Option<PluginSearchView>>,
    /// The editor's find bar and the project search panel, while they are open.
    pub find_bar: Signal<Option<FindBarView>>,
    pub project_search: Signal<Option<ProjectSearchView>>,
    /// The bottom panel's header, and its Problems or Output list, while it is on screen.
    pub bottom_panel: Signal<Option<PaintedView>>,
    /// The debugger, Test Explorer or ports panel, while one covers the bottom panel.
    pub tool_panel: Signal<Option<PaintedView>>,
    /// The debug console input, while the debug panel is open.
    pub debug_input: Signal<Option<DebugInputView>>,
    /// The Process Explorer, while it is open.
    pub process_explorer: Signal<Option<PaintedView>>,
    /// The Settings editor, while it is open.
    pub settings: Signal<Option<SettingsEditorView>>,
    /// What Graphite's engines draw on the surface, marked for the keyboard and screen readers.
    pub surface_regions: Signal<Vec<SurfaceRegion>>,
    /// The focused editor's text on screen, for screen readers, while it shows a file.
    pub editor_text: Signal<Option<crate::app::editing::editor_text_view::EditorTextView>>,
    /// The breadcrumbs, scroll bars and suggestion lists around the editors.
    pub editor_chrome: Signal<EditorChromeView>,
    /// The web pages open over the workbench: extension views, custom editors and previews.
    pub web_pages: Signal<Vec<ShellPageView>>,
    /// The chat panel and its composer, while it is open.
    pub chat_panel: Signal<Option<PaintedView>>,
    pub chat_composer: Signal<Option<ChatFieldView>>,
    /// The inline chat and its prompt, while it is open.
    pub inline_chat: Signal<Option<PaintedView>>,
    pub inline_prompt: Signal<Option<ChatFieldView>>,
    /// The chat connection form and its text rows, while it is open.
    pub connection_form: Signal<Option<PaintedView>>,
    pub connection_fields: Signal<Vec<ChatFieldView>>,
    /// Physical pixels per logical pixel.
    pub scale: Signal<f32>,
    #[allow(dead_code)]
    pub dock_layout: Signal<DockLayout>,
}

impl ChromeState {
    pub(crate) fn new() -> Self {
        Self {
            titlebar: signal(TitlebarGeometry::default()),
            can_go_back: signal(false),
            can_go_forward: signal(false),
            command_center: signal(CommandCenterView::default()),
            mode_label: signal(String::new()),
            return_label: signal(String::new()),
            update_button: signal(None),
            maximized: signal(false),
            primary_sidebar_visible: signal(true),
            secondary_sidebar_visible: signal(false),
            panel_visible: signal(false),
            ai_mode_active: signal(false),
            status_bar_visible: signal(true),
            status_prefix: signal(String::new()),
            status_segments: signal(Vec::new()),
            line_height: signal(21.0),
            activity_bar: signal(None),
            drag_ghost: signal(None),
            quick_input: signal(None),
            context_menu: signal(None),
            dialog: signal(None),
            error_notice: signal(None),
            trust_banner: signal(None),
            hover_popup: signal(None),
            scm_tip: signal(None),
            explorer: signal(None),
            outline: signal(None),
            scm: signal(None),
            scm_commit: signal(None),
            plugins: signal(None),
            plugin_search: signal(None),
            find_bar: signal(None),
            project_search: signal(None),
            bottom_panel: signal(None),
            tool_panel: signal(None),
            debug_input: signal(None),
            process_explorer: signal(None),
            settings: signal(None),
            editor_text: signal(None),
            editor_chrome: signal(EditorChromeView::default()),
            web_pages: signal(Vec::new()),
            surface_regions: signal(Vec::new()),
            chat_panel: signal(None),
            chat_composer: signal(None),
            inline_chat: signal(None),
            inline_prompt: signal(None),
            connection_form: signal(None),
            connection_fields: signal(Vec::new()),
            scale: signal(1.0),
            dock_layout: signal(dock_shell::default_workbench_dock_layout()),
        }
    }

    /// Synchronizes chrome signals from `app`, writing only fields that actually changed.
    pub(crate) fn sync_from_app(&self, app: &crate::App) {
        let scale = app.sidebar_scale_factor.max(0.5);
        let titlebar = app.chrome_titlebar_geometry();
        let command_center = match app.command_center.as_ref() {
            Some(center) if !center.query.is_empty() => CommandCenterView {
                text: center.query.clone(),
                placeholder: false,
                active: true,
            },
            other => CommandCenterView {
                text: app.t("command_center.placeholder").to_owned(),
                placeholder: true,
                active: other.is_some(),
            },
        };
        let mode_label = app
            .t(if app.ai_mode.is_some() {
                "workbench.mode.editor"
            } else {
                "workbench.mode.ai"
            })
            .to_owned();
        let return_label = app
            .t("command.graphite.workbench.returnToReview")
            .to_owned();
        let update_button = app.titlebar_update_button().map(|button| UpdateButtonView {
            label: button.label,
            tooltip: button.tooltip,
            background: button.bg_hex,
            hover: button.hover_hex,
        });
        let maximized = app
            .vitral_window
            .as_ref()
            .is_some_and(WindowHandle::is_maximized);
        let (scm, scm_commit) = app
            .scm_panel_view()
            .map_or((None, None), |view| (Some(view.painted), view.commit_field));
        let (plugins, plugin_search) = app
            .plugins_panel_view()
            .map_or((None, None), |view| (Some(view.painted), Some(view.search)));
        let line_height = app
            .viewport_line_height()
            .map_or(app.font_size * 1.4, |height| height / scale);

        batch(|| {
            set_if_changed(self.titlebar, titlebar);
            set_if_changed(self.can_go_back, app.can_navigate_history(-1));
            set_if_changed(self.can_go_forward, app.can_navigate_history(1));
            set_if_changed(self.command_center, command_center);
            set_if_changed(self.mode_label, mode_label);
            set_if_changed(self.return_label, return_label);
            set_if_changed(self.update_button, update_button);
            set_if_changed(self.maximized, maximized);
            set_if_changed(
                self.primary_sidebar_visible,
                app.view_preferences.primary_sidebar_visible,
            );
            set_if_changed(
                self.secondary_sidebar_visible,
                app.view_preferences.secondary_sidebar_visible,
            );
            set_if_changed(self.panel_visible, app.view_preferences.panel_visible);
            set_if_changed(self.ai_mode_active, app.ai_mode.is_some());
            set_if_changed(
                self.status_bar_visible,
                app.view_preferences.status_bar_visible && !app.zen_mode,
            );
            set_if_changed(self.status_prefix, app.status_bar_prefix());
            set_if_changed(self.status_segments, app.status_bar_segments());
            set_if_changed(self.line_height, line_height);
            set_if_changed(self.activity_bar, app.activity_bar_view());
            set_if_changed(self.drag_ghost, app.bar_drag_ghost_view());
            set_if_changed(self.quick_input, app.quick_input_view());
            set_if_changed(self.context_menu, app.context_menu_view());
            set_if_changed(self.dialog, app.workbench_dialog_view());
            set_if_changed(self.error_notice, app.error_notice_view());
            set_if_changed(self.trust_banner, app.trust_banner_view());
            set_if_changed(self.hover_popup, app.hover_popup_view());
            set_if_changed(self.scm_tip, app.scm_tip_view());
            set_if_changed(self.explorer, app.explorer_view());
            set_if_changed(self.outline, app.outline_view());
            set_if_changed(self.scm, scm);
            set_if_changed(self.scm_commit, scm_commit);
            set_if_changed(self.plugins, plugins);
            set_if_changed(self.plugin_search, plugin_search);
            set_if_changed(self.find_bar, app.find_bar_view());
            set_if_changed(self.project_search, app.project_search_view());
            set_if_changed(self.bottom_panel, app.bottom_panel_view());
            set_if_changed(self.tool_panel, app.phase6_panel_view());
            set_if_changed(self.debug_input, app.debug_input_view());
            set_if_changed(self.process_explorer, app.process_explorer_view());
            set_if_changed(self.settings, app.settings_editor_view());
            set_if_changed(self.editor_text, app.editor_text_view());
            set_if_changed(self.editor_chrome, app.editor_chrome_view());
            set_if_changed(self.surface_regions, app.surface_regions());
            set_if_changed(self.web_pages, crate::tooling::webview_shell::pages());
            let (chat_panel, chat_composer) = app
                .chat_panel_view()
                .map_or((None, None), |view| (Some(view.painted), view.composer));
            set_if_changed(self.chat_panel, chat_panel);
            set_if_changed(self.chat_composer, chat_composer);
            let (inline_chat, inline_prompt) = app
                .inline_chat_view()
                .map_or((None, None), |view| (Some(view.painted), Some(view.prompt)));
            set_if_changed(self.inline_chat, inline_chat);
            set_if_changed(self.inline_prompt, inline_prompt);
            let (connection_form, connection_fields) = app
                .connection_form_view()
                .map_or((None, Vec::new()), |view| (Some(view.painted), view.fields));
            set_if_changed(self.connection_fields, connection_fields);
            set_if_changed(self.connection_form, connection_form);
            set_if_changed(self.scale, scale);
        });
    }
}

fn set_if_changed<T: PartialEq + Clone + 'static>(sig: Signal<T>, next: T) {
    if sig.get_untracked() != next {
        sig.set(next);
    }
}

/// Runs `action` on the app, then brings the chrome and the viewport up to date.
pub(crate) fn run_app_action(
    app: &Rc<RefCell<crate::App>>,
    chrome: &ChromeState,
    surface: GpuSurfaceHandle,
    action: impl FnOnce(&mut crate::App),
) {
    if let Ok(mut guard) = app.try_borrow_mut() {
        action(&mut guard);
        chrome.sync_from_app(&guard);
        surface.request_redraw();
    }
}

/// Composes the workbench: the title bar, the embedded viewport with the native activity bar
/// over it, and the status bar.
pub(crate) fn build_workbench_shell(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    bridge: VitralBridge,
    window: WindowHandle,
    surface: GpuSurfaceHandle,
    surface_focus: FocusHandle,
    content: Element,
) -> impl View {
    let status_chrome = chrome.clone();
    let status_app = Rc::clone(&app);
    // Bare text defaults to a sans-serif face; the chrome text uses the theme's body
    // style, which the Graphite adapter makes the same monospace face as the editor.
    let theme = vitral::prelude::use_theme();

    column((
        titlebar::build_titlebar(Rc::clone(&app), chrome.clone(), bridge, window, surface),
        // Side bar views first, then the layers that float over them.
        row(vec![
            content.grow(1.0).into_element(),
            surface_regions::build_surface_regions(Rc::clone(&app), chrome.clone(), surface)
                .into_element(),
            editor_chrome::build_editor_chrome(
                Rc::clone(&app),
                chrome.clone(),
                surface,
                surface_focus,
            )
            .into_element(),
            explorer::build_explorer(Rc::clone(&app), chrome.clone(), surface).into_element(),
            outline::build_outline(Rc::clone(&app), chrome.clone(), surface).into_element(),
            scm::build_scm(Rc::clone(&app), chrome.clone(), surface).into_element(),
            extensions::build_extensions(Rc::clone(&app), chrome.clone(), surface).into_element(),
            panel::build_bottom_panel(Rc::clone(&app), chrome.clone(), surface).into_element(),
            panel::build_tool_panel(Rc::clone(&app), chrome.clone(), surface).into_element(),
            panel::build_process_explorer(Rc::clone(&app), chrome.clone(), surface).into_element(),
            chat::build_chat_panel(Rc::clone(&app), chrome.clone(), surface).into_element(),
            chat::build_inline_chat(Rc::clone(&app), chrome.clone(), surface, surface_focus)
                .into_element(),
            search::build_find_bar(Rc::clone(&app), chrome.clone(), surface).into_element(),
            search::build_project_search(Rc::clone(&app), chrome.clone(), surface).into_element(),
            // After the side bars and editors, which would otherwise cover and hide the pages,
            // and before the popups, which hide a page while they are over it.
            web_pages::build_web_pages(chrome.clone()).into_element(),
            activity_bar::build_activity_bar(Rc::clone(&app), chrome.clone(), surface)
                .into_element(),
            activity_bar::build_drag_ghost(chrome.clone()).into_element(),
            quick_input::build_quick_input(Rc::clone(&app), chrome.clone(), surface, surface_focus)
                .into_element(),
            hovers::build_hover_popup(chrome.clone()).into_element(),
            hovers::build_scm_button_tip(chrome.clone()).into_element(),
            hovers::build_scm_commit_card(Rc::clone(&app), chrome.clone(), surface).into_element(),
            notices::build_trust_banner(Rc::clone(&app), chrome.clone(), surface).into_element(),
            notices::build_error_notification(Rc::clone(&app), chrome.clone(), surface)
                .into_element(),
            context_menu::build_context_menu(Rc::clone(&app), chrome.clone(), surface)
                .into_element(),
            settings::build_settings(Rc::clone(&app), chrome.clone(), surface).into_element(),
            chat::build_connection_form(Rc::clone(&app), chrome.clone(), surface, surface_focus)
                .into_element(),
            dialog::build_dialog(Rc::clone(&app), chrome.clone(), surface).into_element(),
        ])
        .grow(1.0)
        .width(Length::Percent(1.0))
        .height(Length::Percent(1.0)),
        dynamic(move || {
            if status_chrome.status_bar_visible.get() {
                status_bar::build_status_bar(Rc::clone(&status_app), status_chrome.clone(), surface)
                    .into_element()
            } else {
                vitral::view::empty().into_element()
            }
        }),
    ))
    .width(Length::Percent(1.0))
    .height(Length::Percent(1.0))
    .background(look::palette::sidebar)
    .text_style(move || theme.get().typography.body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_vitral_chrome_env_flag() {
        assert!(parse_vitral_chrome_flag(None));
        assert!(parse_vitral_chrome_flag(Some("1")));
        assert!(parse_vitral_chrome_flag(Some("true")));
        assert!(!parse_vitral_chrome_flag(Some("0")));
        assert!(!parse_vitral_chrome_flag(Some("false")));
        assert!(!parse_vitral_chrome_flag(Some(" FALSE ")));
    }
}
