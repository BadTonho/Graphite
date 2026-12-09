//! Pages shown as elements of the Vitral shell instead of native children of Graphite's own
//! window. Each open page is listed here with the rectangle it should cover; the shell reads the
//! list and places a webview element for each page, keyed by its id so a page keeps its state
//! while it moves, resizes or is hidden.

use crate::app::error_log::{self, ErrorSeverity};
use crate::app::menu_bar::ChromeRect;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use vitral::webview::{WebView, WebViewError};

/// Where the shell shows one page, in logical pixels of the workbench surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ShellPageView {
    pub id: u64,
    pub rect: ChromeRect,
    pub visible: bool,
}

impl ShellPageView {
    /// The rectangle the page's element takes: nothing while it is hidden, so the page is
    /// hidden with its state kept.
    pub(crate) fn placed(&self) -> ChromeRect {
        if self.visible {
            self.rect
        } else {
            ChromeRect {
                x: self.rect.x,
                y: self.rect.y,
                width: 0.0,
                height: 0.0,
            }
        }
    }
}

struct Entry {
    page: WebView,
    rect: ChromeRect,
    visible: bool,
}

#[derive(Default)]
struct Registry {
    next: u64,
    entries: BTreeMap<u64, Entry>,
}

thread_local! {
    static REGISTRY: RefCell<Registry> = RefCell::default();
}

/// One open page, listed for the shell until it is dropped.
pub(crate) struct ShellPage {
    id: u64,
    page: WebView,
    reported: Cell<bool>,
}

impl ShellPage {
    /// Lists `page` to be shown over `rect`.
    pub(crate) fn open(page: WebView, rect: ChromeRect) -> Self {
        let id = REGISTRY.with(|registry| {
            let mut registry = registry.borrow_mut();
            registry.next += 1;
            let id = registry.next;
            registry.entries.insert(
                id,
                Entry {
                    page: page.clone(),
                    rect,
                    visible: true,
                },
            );
            id
        });
        Self {
            id,
            page,
            reported: Cell::new(false),
        }
    }

    fn update(&self, change: impl FnOnce(&mut Entry)) {
        REGISTRY.with(|registry| {
            if let Some(entry) = registry.borrow_mut().entries.get_mut(&self.id) {
                change(entry);
            }
        });
    }

    pub(crate) fn set_rect(&self, rect: ChromeRect) {
        self.update(|entry| entry.rect = rect);
    }

    pub(crate) fn set_visible(&self, visible: bool) {
        self.update(|entry| entry.visible = visible);
    }

    pub(crate) fn page(&self) -> &WebView {
        &self.page
    }

    /// Records, once per page, why the page could not be shown.
    pub(crate) fn report_error(&self) {
        if self.reported.get() {
            return;
        }
        let Some(error) = vitral::reactive::untrack(|| self.page.error()) else {
            return;
        };
        self.reported.set(true);
        let detail = match &error {
            WebViewError::Unsupported(_) => {
                format!("Pages cannot be shown in this window: {error}")
            }
            _ => format!("A page could not be shown: {error}"),
        };
        error_log::record(ErrorSeverity::Medium, "webview.page", detail);
    }
}

impl Drop for ShellPage {
    fn drop(&mut self) {
        let id = self.id;
        // At thread exit the list may already be gone; nothing is left to show then.
        let _ = REGISTRY.try_with(|registry| {
            if let Ok(mut registry) = registry.try_borrow_mut() {
                registry.entries.remove(&id);
            }
        });
    }
}

/// The open pages, in the order they were opened.
pub(crate) fn pages() -> Vec<ShellPageView> {
    REGISTRY.with(|registry| {
        registry
            .borrow()
            .entries
            .iter()
            .map(|(id, entry)| ShellPageView {
                id: *id,
                rect: entry.rect,
                visible: entry.visible,
            })
            .collect()
    })
}

/// The page listed as `id`, while it is open.
pub(crate) fn page(id: u64) -> Option<WebView> {
    REGISTRY.with(|registry| {
        registry
            .borrow()
            .entries
            .get(&id)
            .map(|entry| entry.page.clone())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32) -> ChromeRect {
        ChromeRect {
            x,
            y: 10.0,
            width: 200.0,
            height: 100.0,
        }
    }

    #[test]
    fn pages_are_listed_while_open_and_follow_their_rectangle_and_visibility() {
        let first = ShellPage::open(WebView::html("<p>a</p>"), rect(0.0));
        let second = ShellPage::open(WebView::html("<p>b</p>"), rect(50.0));
        let listed = pages();
        assert_eq!(listed.len(), 2);
        assert!(listed[0].id < listed[1].id);
        assert!(page(listed[0].id).is_some());

        second.set_rect(rect(80.0));
        second.set_visible(false);
        let moved = pages()[1];
        assert_eq!(moved.rect.x, 80.0);
        assert!(!moved.visible);
        assert_eq!(moved.placed().width, 0.0);
        assert_eq!(pages()[0].placed(), rect(0.0));

        let gone = second.id;
        drop(second);
        assert_eq!(pages().len(), 1);
        assert!(page(gone).is_none());
        drop(first);
        assert!(pages().is_empty());
    }
}
