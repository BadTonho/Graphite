//! Bridge between Graphite's application state and the Vitral UI framework.
//!
//! Vitral never writes logs or owns translations: it returns [`vitral::Error`] values and
//! renders strings passed by the host application. This module provides:
//! - Four-tier error routing from [`vitral::Error`] into [`crate::app::error_log`].
//! - Reactive shell signals (`Language`, window title, active theme) backed by
//!   `vitral::reactive::Signal`.
//! - A thread-safe command queue so Vitral views and shortcuts can enqueue Graphite command
//!   IDs for execution in `command_system`.

use crate::app::error_log::{self, ErrorLogger, ErrorNotificationItem, ErrorSeverity};
use graphite_i18n::{Language, Translator};
use std::sync::{Arc, Mutex};
use vitral::reactive::{batch, signal, Signal};

/// Maps a [`vitral::Error`] to the corresponding Graphite severity tier and log source.
#[allow(dead_code)]
pub(crate) fn classify_vitral_error(error: &vitral::Error) -> (ErrorSeverity, &'static str) {
    match error {
        vitral::Error::EventLoop(_) => (ErrorSeverity::Critical, "vitral.event_loop"),
        vitral::Error::Window(_) => (ErrorSeverity::Critical, "vitral.window"),
        vitral::Error::Render(_) => (ErrorSeverity::Critical, "vitral.render"),
        vitral::Error::Reactive(_) => (ErrorSeverity::High, "vitral.reactive"),
        vitral::Error::FileDialog(_) => (ErrorSeverity::High, "vitral.file_dialog"),
        vitral::Error::View(_) => (ErrorSeverity::Medium, "vitral.view"),
        vitral::Error::Extension(_) => (ErrorSeverity::Medium, "vitral.extension"),
        vitral::Error::Preferences(_) => (ErrorSeverity::Low, "vitral.preferences"),
    }
}

/// Records a [`vitral::Error`] through the global four-tier error logger.
#[allow(dead_code)]
pub(crate) fn record_vitral_error(error: &vitral::Error) {
    let (severity, source) = classify_vitral_error(error);
    error_log::record(severity, source, error.to_string());
}

/// Records a [`vitral::Error`] into a specific [`ErrorLogger`] instance (used in isolated tests).
#[allow(dead_code)]
pub(crate) fn record_vitral_error_with(
    logger: &ErrorLogger,
    error: &vitral::Error,
) -> ErrorNotificationItem {
    let (severity, source) = classify_vitral_error(error);
    logger.record(severity, source, &error.to_string())
}

/// Attaches Graphite's four-tier error logging hook to a [`vitral::App`].
#[allow(dead_code)]
pub(crate) fn configure_app_error_hook(app: vitral::App) -> vitral::App {
    app.on_error(record_vitral_error)
}

/// Shared reactive state and command queue connecting Graphite to Vitral views.
#[allow(dead_code)]
#[derive(Clone)]
pub(crate) struct VitralBridge {
    language: Signal<Language>,
    window_title: Signal<String>,
    theme_name: Signal<String>,
    pending_commands: Arc<Mutex<Vec<String>>>,
}

#[allow(dead_code)]
impl VitralBridge {
    /// Creates a new bridge seeded with the current Graphite shell metadata.
    pub(crate) fn new(
        language: Language,
        window_title: impl Into<String>,
        theme_name: impl Into<String>,
    ) -> Self {
        Self {
            language: signal(language),
            window_title: signal(window_title.into()),
            theme_name: signal(theme_name.into()),
            pending_commands: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub(crate) fn language_signal(&self) -> Signal<Language> {
        self.language
    }

    pub(crate) fn window_title_signal(&self) -> Signal<String> {
        self.window_title
    }

    pub(crate) fn theme_name_signal(&self) -> Signal<String> {
        self.theme_name
    }

    pub(crate) fn set_language(&self, language: Language) {
        self.language.set(language);
    }

    /// Atomically updates shell signals inside a single Vitral reactive batch.
    pub(crate) fn sync_shell_state(
        &self,
        language: Language,
        window_title: impl Into<String>,
        theme_name: impl Into<String>,
    ) {
        let title = window_title.into();
        let theme = theme_name.into();
        batch(|| {
            self.language.set(language);
            self.window_title.set(title);
            self.theme_name.set(theme);
        });
    }

    /// Translates a `graphite-i18n` key using the currently active language signal.
    pub(crate) fn translate(&self, key: &str, fallback: &str) -> String {
        Translator::new(self.language.get())
            .text_or(key, fallback)
            .to_owned()
    }

    /// Enqueues a Graphite command ID triggered by a Vitral widget or shortcut and wakes the
    /// event loop immediately so it runs on the next turn.
    pub(crate) fn dispatch_command(&self, command_id: impl Into<String>) {
        if let Ok(mut queue) = self.pending_commands.lock() {
            queue.push(command_id.into());
        }
        crate::app::wake::request();
    }

    /// Drains all queued command IDs in FIFO order for execution by `command_system`.
    pub(crate) fn drain_commands(&self) -> Vec<String> {
        let Ok(mut queue) = self.pending_commands.lock() else {
            return Vec::new();
        };
        std::mem::take(&mut *queue)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use vitral::platform::PreferencesError;
    use vitral::reactive::ReactiveError;
    use vitral::render::RenderError;
    use vitral::view::{FileDialogError, ViewError};

    #[test]
    fn classifies_every_vitral_error_into_four_tier_severity() {
        assert_eq!(
            classify_vitral_error(&vitral::Error::EventLoop("init failed".into())),
            (ErrorSeverity::Critical, "vitral.event_loop")
        );
        assert_eq!(
            classify_vitral_error(&vitral::Error::Window("no display".into())),
            (ErrorSeverity::Critical, "vitral.window")
        );
        assert_eq!(
            classify_vitral_error(&vitral::Error::Render(RenderError::NoAdapter(
                "missing gpu".into()
            ))),
            (ErrorSeverity::Critical, "vitral.render")
        );
        assert_eq!(
            classify_vitral_error(&vitral::Error::Reactive(ReactiveError::EffectLoop)),
            (ErrorSeverity::High, "vitral.reactive")
        );
        assert_eq!(
            classify_vitral_error(&vitral::Error::FileDialog(FileDialogError::Unavailable)),
            (ErrorSeverity::High, "vitral.file_dialog")
        );
        let view_err = vitral::Error::View(ViewError::Clipboard(vitral::view::ClipboardError(
            "clipboard unavailable".into(),
        )));
        assert_eq!(
            classify_vitral_error(&view_err),
            (ErrorSeverity::Medium, "vitral.view")
        );
        assert_eq!(
            classify_vitral_error(&vitral::Error::Extension("webview failed".into())),
            (ErrorSeverity::Medium, "vitral.extension")
        );
        assert_eq!(
            classify_vitral_error(&vitral::Error::Preferences(PreferencesError(
                "portal offline".into()
            ))),
            (ErrorSeverity::Low, "vitral.preferences")
        );
    }

    #[test]
    fn records_vitral_errors_to_tier_files_with_redaction() {
        let dir = crate::test_support::TempDir::new();
        let logger = ErrorLogger::new(dir.path().to_path_buf());

        let item = record_vitral_error_with(
            &logger,
            &vitral::Error::Extension("proxy auth failed: ghp_secretToken1234567890".into()),
        );
        assert_eq!(item.severity, ErrorSeverity::Medium);
        assert_eq!(item.source, "vitral.extension");
        assert!(!item.message.contains("ghp_secretToken1234567890"));

        let medium_log = fs::read_to_string(dir.path().join("medium.jsonl")).unwrap();
        assert!(medium_log.contains("\"source\":\"vitral.extension\""));
        assert!(!medium_log.contains("ghp_secretToken1234567890"));

        let pref_item = record_vitral_error_with(
            &logger,
            &vitral::Error::Preferences(PreferencesError("no portal".into())),
        );
        assert_eq!(pref_item.severity, ErrorSeverity::Low);
        let low_log = fs::read_to_string(dir.path().join("low.jsonl")).unwrap();
        assert!(low_log.contains("\"source\":\"vitral.preferences\""));
    }

    #[test]
    fn bridge_syncs_signals_translates_and_drains_commands_fifo() {
        let bridge = VitralBridge::new(Language::fallback(), "Graphite", "Dark+");
        assert_eq!(bridge.window_title_signal().get(), "Graphite");
        assert_eq!(bridge.theme_name_signal().get(), "Dark+");
        assert_eq!(bridge.language_signal().get(), Language::fallback());

        let pt_br = Language::available()
            .find(|lang| lang.code() == "pt-BR")
            .unwrap_or_else(Language::fallback);
        bridge.sync_shell_state(pt_br, "Graphite — Workspace", "Fluent Dark");

        assert_eq!(bridge.language_signal().get(), pt_br);
        assert_eq!(bridge.window_title_signal().get(), "Graphite — Workspace");
        assert_eq!(bridge.theme_name_signal().get(), "Fluent Dark");

        // Fallback translation returns the provided fallback when a key is unknown.
        assert_eq!(
            bridge.translate("nonexistent.vitral.bridge.key", "Fallback Label"),
            "Fallback Label"
        );

        bridge.dispatch_command("workbench.action.showCommands");
        bridge.dispatch_command("workbench.action.files.save");
        assert_eq!(
            bridge.drain_commands(),
            vec![
                "workbench.action.showCommands".to_owned(),
                "workbench.action.files.save".to_owned(),
            ]
        );
        assert!(bridge.drain_commands().is_empty());
    }

    #[test]
    fn configures_vitral_app_error_hook_without_panicking() {
        let _app = configure_app_error_hook(vitral::App::new());
    }
}
