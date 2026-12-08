//! Phase 3 native Vitral workbench chrome: Titlebar, Activity Bar, Status Bar,
//! Workspace Trust banner, Toasts and `vitral-dock` layout persistence.

pub(crate) mod activity_bar;
pub(crate) mod dock_shell;
pub(crate) mod icons;
pub(crate) mod menus;
pub(crate) mod status_bar;
pub(crate) mod titlebar;

use crate::app::error_log::{ErrorNotificationItem, ErrorSeverity};
use crate::app::vitral_bridge::VitralBridge;
use std::cell::RefCell;
use std::rc::Rc;
use vitral::dock::DockLayout;
use vitral::layout::{Align, Length};
use vitral::prelude::{
    batch, column, container, dynamic, row, signal, text, toast_host, toaster, use_theme, Edges,
    Element, GpuSurfaceHandle, Signal, Toast, ToastKind, View, WindowHandle,
};
use vitral::widgets::{button, Emphasis, Toaster};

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

/// Reactive state mirroring the Graphite workbench chrome into Vitral widgets.
#[derive(Clone)]
pub(crate) struct ChromeState {
    pub title: Signal<String>,
    pub status_prefix: Signal<String>,
    pub status_segments: Signal<String>,
    pub active_activity: Signal<String>,
    pub primary_sidebar_visible: Signal<bool>,
    pub secondary_sidebar_visible: Signal<bool>,
    pub panel_visible: Signal<bool>,
    pub status_bar_visible: Signal<bool>,
    pub zen_mode: Signal<bool>,
    pub workspace_restricted: Signal<bool>,
    pub scm_badge_count: Signal<usize>,
    pub ai_mode_active: Signal<bool>,
    pub extension_activities: Signal<Vec<String>>,
    #[allow(dead_code)]
    pub dock_layout: Signal<DockLayout>,
    pub toaster: Toaster,
}

impl ChromeState {
    pub(crate) fn new() -> Self {
        Self {
            title: signal("Graphite".to_owned()),
            status_prefix: signal(String::new()),
            status_segments: signal(String::new()),
            active_activity: signal("explorer".to_owned()),
            primary_sidebar_visible: signal(true),
            secondary_sidebar_visible: signal(false),
            panel_visible: signal(false),
            status_bar_visible: signal(true),
            zen_mode: signal(false),
            workspace_restricted: signal(false),
            scm_badge_count: signal(0),
            ai_mode_active: signal(false),
            extension_activities: signal(Vec::new()),
            dock_layout: signal(dock_shell::default_workbench_dock_layout()),
            toaster: toaster(),
        }
    }

    /// Synchronizes chrome signals from `app`, writing only fields that actually changed.
    pub(crate) fn sync_from_app(&self, app: &crate::App) {
        let title = format!("Graphite — {}", app.tree.root_name());
        let prefix = app.status_bar_prefix();
        let segments = app
            .status_bar_segments()
            .into_iter()
            .map(|(_, label)| label)
            .filter(|label| !label.is_empty())
            .collect::<Vec<_>>()
            .join("   ");
        let active_activity = if let Some(plugin) = &app.active_plugin_activity {
            format!("plugin:{plugin}")
        } else if app.scm.visible {
            "scm".to_owned()
        } else if app.plugins.visible {
            "plugins".to_owned()
        } else if app.search_query.is_some() {
            "search".to_owned()
        } else {
            "explorer".to_owned()
        };
        let restricted = app.chat_workspace_restricted();
        let scm_badge = app.scm_badge_count();
        let ai_active = app.ai_mode.is_some();
        let ext_titles: Vec<String> = app
            .visible_extension_activities()
            .into_iter()
            .map(|entry| entry.title)
            .collect();

        batch(|| {
            set_if_changed(self.title, title);
            set_if_changed(self.status_prefix, prefix);
            set_if_changed(self.status_segments, segments);
            set_if_changed(self.active_activity, active_activity);
            set_if_changed(
                self.primary_sidebar_visible,
                app.view_preferences.primary_sidebar_visible,
            );
            set_if_changed(
                self.secondary_sidebar_visible,
                app.view_preferences.secondary_sidebar_visible,
            );
            set_if_changed(self.panel_visible, app.view_preferences.panel_visible);
            set_if_changed(
                self.status_bar_visible,
                app.view_preferences.status_bar_visible,
            );
            set_if_changed(self.zen_mode, app.zen_mode);
            set_if_changed(self.workspace_restricted, restricted);
            set_if_changed(self.scm_badge_count, scm_badge);
            set_if_changed(self.ai_mode_active, ai_active);
            set_if_changed(self.extension_activities, ext_titles);
        });
    }

    /// Surfaces a Graphite [`ErrorNotificationItem`] as a native Vitral toast.
    pub(crate) fn push_error_toast(&self, item: &ErrorNotificationItem, close_label: &str) {
        let kind = match item.severity {
            ErrorSeverity::Critical | ErrorSeverity::High => ToastKind::Error,
            ErrorSeverity::Medium => ToastKind::Warning,
            ErrorSeverity::Low => ToastKind::Info,
        };
        let message = format!("[{}] {}", item.source, item.message);
        self.toaster.show(
            Toast::new(message)
                .kind(kind)
                .close_button(close_label.to_owned()),
        );
    }
}

fn set_if_changed<T: PartialEq + Clone + 'static>(sig: Signal<T>, next: T) {
    if sig.get_untracked() != next {
        sig.set(next);
    }
}

/// Composes the full Vitral workbench shell around `content` (the embedded `gpu_surface`
/// during the incremental migration).
pub(crate) fn build_workbench_shell(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    bridge: VitralBridge,
    window: WindowHandle,
    surface: GpuSurfaceHandle,
    content: Element,
) -> impl View {
    let theme = use_theme();
    let trust_chrome = chrome.clone();
    let trust_bridge = bridge.clone();
    let status_chrome = chrome.clone();
    let status_bridge = bridge.clone();
    let body_chrome = chrome.clone();
    let body_bridge = bridge.clone();
    let title_app = Rc::clone(&app);
    let body_app = Rc::clone(&app);
    let toasts = chrome.toaster;

    column((
        titlebar::build_titlebar(title_app, chrome.clone(), bridge.clone(), window, surface),
        // 1px horizontal separator beneath the titlebar
        container(vitral::view::empty())
            .width(Length::Percent(1.0))
            .height(Length::Px(1.0))
            .background(move || theme.get().colors.border),
        dynamic(move || {
            if trust_chrome.workspace_restricted.get() {
                build_trust_banner(trust_bridge.clone()).into_element()
            } else {
                vitral::view::empty().into_element()
            }
        }),
        row((
            activity_bar::build_activity_bar(body_app, body_chrome, body_bridge, surface),
            container(content)
                .grow(1.0)
                .width(Length::Percent(1.0))
                .height(Length::Percent(1.0)),
        ))
        .grow(1.0)
        .width(Length::Percent(1.0))
        .height(Length::Percent(1.0)),
        dynamic(move || {
            if status_chrome.status_bar_visible.get() && !status_chrome.zen_mode.get() {
                status_bar::build_status_bar(status_chrome.clone(), status_bridge.clone())
                    .into_element()
            } else {
                vitral::view::empty().into_element()
            }
        }),
        toast_host(toasts),
    ))
    .width(Length::Percent(1.0))
    .height(Length::Percent(1.0))
    .background(move || theme.get().colors.surface)
}

fn build_trust_banner(bridge: VitralBridge) -> impl View {
    let theme = use_theme();
    let label = bridge.translate(
        "trust.restricted_banner",
        "Restricted Mode: some workspace features are disabled until you trust this folder.",
    );
    let action_label = bridge.translate("trust.manage_button", "Manage Trust");
    let action_bridge = bridge.clone();

    row((
        text(label)
            .font_size(12.0)
            .color(move || theme.get().colors.text)
            .grow(1.0),
        button(action_label)
            .emphasis(Emphasis::Normal)
            .on_click(move || action_bridge.dispatch_command("graphite.security.trustWorkspace")),
    ))
    .align_items(Align::Center)
    .gap(8.0)
    .padding(Edges::symmetric(4.0, 12.0))
    .width(Length::Percent(1.0))
    .background(move || theme.get().colors.raised_surface)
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
