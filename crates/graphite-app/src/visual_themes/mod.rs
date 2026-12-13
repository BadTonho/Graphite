//! Visual themes: complete looks for the workbench (colors, typography, shape and menu
//! metrics), picked in the Themes menu like color themes.
//!
//! Graphite's own themes are written in code (see [`graphite_simple`]). Themes from outside
//! Graphite are JSON files of the same structure in the profile's `visual-themes` folder (see
//! [`registry`]). Built-in themes are read-only: no file can replace or change them.

pub(crate) mod graphite_simple;
pub(crate) mod model;
pub(crate) mod registry;

pub(crate) use model::VisualTheme;
pub(crate) use registry::Registry;

use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(not(test))]
use std::sync::RwLock;
use std::sync::{Arc, OnceLock};

#[cfg(not(test))]
static ACTIVE: OnceLock<RwLock<Arc<VisualTheme>>> = OnceLock::new();
static GENERATION: AtomicU64 = AtomicU64::new(0);

#[cfg(test)]
thread_local! {
    /// Tests run in parallel threads; each keeps its own visual theme.
    static ACTIVE: std::cell::RefCell<Arc<VisualTheme>> =
        std::cell::RefCell::new(Arc::new(graphite_simple::theme()));
}

#[cfg(not(test))]
fn slot() -> &'static RwLock<Arc<VisualTheme>> {
    ACTIVE.get_or_init(|| RwLock::new(Arc::new(graphite_simple::theme())))
}

/// The visual theme the workbench is drawn with. Graphite Simple until another is applied.
pub(crate) fn active() -> Arc<VisualTheme> {
    #[cfg(not(test))]
    return slot()
        .read()
        .map(|theme| Arc::clone(&theme))
        .unwrap_or_else(|_| Arc::new(graphite_simple::theme()));
    #[cfg(test)]
    ACTIVE.with(|theme| Arc::clone(&theme.borrow()))
}

/// Makes `theme` the active visual theme.
pub(crate) fn set_active(theme: Arc<VisualTheme>) {
    #[cfg(not(test))]
    if let Ok(mut current) = slot().write() {
        if **current != *theme {
            *current = theme;
            GENERATION.fetch_add(1, Ordering::Relaxed);
        }
    }
    #[cfg(test)]
    ACTIVE.with(|current| {
        let mut current = current.borrow_mut();
        if **current != *theme {
            *current = theme;
            GENERATION.fetch_add(1, Ordering::Relaxed);
        }
    });
}

/// Changes each time a different visual theme becomes active, so views can tell when to
/// rebuild what they derived from it.
pub(crate) fn generation() -> u64 {
    GENERATION.load(Ordering::Relaxed)
}

/// Records each refused theme file in the error log, once per file and reason for the life of
/// the process, so a broken download is reported without repeating at every theme change.
pub(crate) fn report_rejected(registry: &Registry) {
    use registry::RejectReason;
    use std::collections::HashSet;
    use std::sync::Mutex;
    static REPORTED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let Ok(mut reported) = REPORTED.get_or_init(Default::default).lock() else {
        return;
    };
    for rejected in &registry.rejected {
        let file = rejected
            .path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let reason = match &rejected.reason {
            RejectReason::Unreadable => "the file cannot be read".to_owned(),
            RejectReason::Invalid(error) => format!("the file is not a valid theme: {error}"),
            RejectReason::NoName => "the theme has no name".to_owned(),
            RejectReason::BuiltInName => {
                "its name belongs to a built-in theme, which cannot be replaced".to_owned()
            }
            RejectReason::Duplicate => "another theme already has its name".to_owned(),
            RejectReason::BadMetrics => "a size in the theme is out of range".to_owned(),
        };
        let message = format!("visual theme {file} was not loaded: {reason}");
        if reported.insert(message.clone()) {
            crate::app::error_log::record(
                crate::app::error_log::ErrorSeverity::Medium,
                "visual_themes.load",
                message,
            );
        }
    }
}
