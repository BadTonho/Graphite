//! Bottom-right error notification card with View Full Error and Report Error actions.

use super::error_log::{ErrorNotificationItem, ErrorSeverity};
use crate::App;
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy)]
pub(crate) struct ToastRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Default)]
pub(crate) struct ErrorNotificationState {
    pub active: Option<ErrorNotificationItem>,
    pub queued: VecDeque<ErrorNotificationItem>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ErrorNotificationLayout {
    pub card_rect: ToastRect,
    pub max_chars_per_line: usize,
}

fn severity_accent(severity: ErrorSeverity) -> u32 {
    match severity {
        ErrorSeverity::Critical => 0xe51400,
        ErrorSeverity::High => 0xf14c4c,
        ErrorSeverity::Medium => 0xcca700,
        ErrorSeverity::Low => 0x3794ff,
    }
}

fn severity_label(app: &App, severity: ErrorSeverity) -> &str {
    let key = match severity {
        ErrorSeverity::Critical => "error_notification.severity.critical",
        ErrorSeverity::High => "error_notification.severity.high",
        ErrorSeverity::Medium => "error_notification.severity.medium",
        ErrorSeverity::Low => "error_notification.severity.low",
    };
    app.t(key)
}

pub(crate) fn error_notification_layout(
    window_w: f32,
    window_h: f32,
    line_height: f32,
    char_width: f32,
) -> ErrorNotificationLayout {
    let cw = char_width.max(7.0);
    let lh = line_height.max(16.0);
    let card_w = (window_w - 32.0).clamp(260.0, 410.0);
    let card_h = (lh * 6.2).clamp(112.0, 148.0);
    let card_x = (window_w - card_w - 16.0).max(8.0);
    let card_y = (window_h - card_h - 14.0).max(8.0);
    ErrorNotificationLayout {
        card_rect: ToastRect {
            x: card_x,
            y: card_y,
            w: card_w,
            h: card_h,
        },
        max_chars_per_line: ((card_w - 24.0) / cw).floor().max(24.0) as usize,
    }
}

fn wrap_preview_lines(text: &str, max_chars: usize, max_lines: usize) -> Vec<String> {
    let single_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if single_line.is_empty() {
        return vec!["Unknown error".to_owned()];
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in single_line.split(' ') {
        let word_len = word.chars().count();
        let cur_len = current.chars().count();
        if !current.is_empty() && cur_len + 1 + word_len > max_chars {
            lines.push(current);
            current = String::new();
            if lines.len() >= max_lines {
                break;
            }
        }
        if current.is_empty() {
            if word_len > max_chars {
                let truncated: String = word.chars().take(max_chars.saturating_sub(1)).collect();
                current = format!("{truncated}…");
            } else {
                current.push_str(word);
            }
        } else {
            current.push(' ');
            current.push_str(word);
        }
    }
    if lines.len() < max_lines && !current.is_empty() {
        lines.push(current);
    } else if lines.len() == max_lines && !current.is_empty() {
        if let Some(last) = lines.last_mut() {
            let trimmed: String = last.chars().take(max_chars.saturating_sub(1)).collect();
            *last = format!("{trimmed}…");
        }
    }
    lines
}

/// Shortens a native overlay (`[x, y, width, height]`) so it ends above `card`. Native webview
/// surfaces are drawn over everything the renderer paints, so without this they would hide the
/// card. An overlay that does not overlap the card horizontally, or that starts below its top, is
/// returned unchanged; one with no room above it keeps a single row of pixels.
pub(crate) fn clip_overlay_above(bounds: [f64; 4], card: ToastRect) -> [f64; 4] {
    let [x, y, w, h] = bounds;
    let (card_x, card_y) = (f64::from(card.x), f64::from(card.y));
    let overlaps_horizontally = x < card_x + f64::from(card.w) && x + w > card_x;
    let reaches_card = y + h > card_y;
    if !overlaps_horizontally || !reaches_card {
        return bounds;
    }
    [x, y, w, (card_y - 4.0 - y).max(1.0)]
}

/// The visible error notification, as the native chrome shows it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ErrorNoticeView {
    /// Severity and source, such as `HIGH · lsp`.
    pub badge: String,
    pub accent: u32,
    /// The start of the message, wrapped to the card.
    pub lines: Vec<String>,
    pub close_label: String,
    pub view_full_label: String,
    pub report_label: String,
    /// Logical pixels between the card and the right edge of the workbench area.
    pub right: f32,
    /// Logical pixels between the card and the bottom edge of the workbench area.
    pub bottom: f32,
    /// Width of the card, in logical pixels.
    pub width: f32,
}

/// A button of the error notification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ErrorNoticeAction {
    Close,
    ViewFull,
    Report,
}

impl App {
    /// The card of the visible error notification, in the surface's physical pixels. The status
    /// bar sits outside the surface, so the card does not leave room for it.
    fn error_notification_card(&self) -> Option<ErrorNotificationLayout> {
        self.error_notifications.active.as_ref()?;
        let (width, height, lh, cw) = self.viewport_geometry()?;
        Some(error_notification_layout(width, height, lh, cw))
    }

    /// `bounds` made to leave room for the visible error notification, if any.
    pub(crate) fn clip_overlay_for_notification(&self, bounds: [f64; 4]) -> [f64; 4] {
        match self.error_notification_card() {
            Some(layout) => clip_overlay_above(bounds, layout.card_rect),
            None => bounds,
        }
    }

    /// The visible error notification, for the native chrome.
    pub(crate) fn error_notice_view(&self) -> Option<ErrorNoticeView> {
        let item = self.error_notifications.active.as_ref()?;
        let layout = self.error_notification_card()?;
        let (width, height, _, _) = self.viewport_geometry()?;
        let scale = self.sidebar_scale_factor.max(0.5);
        let card = layout.card_rect;
        Some(ErrorNoticeView {
            badge: format!("{} · {}", severity_label(self, item.severity), item.source),
            accent: severity_accent(item.severity),
            lines: wrap_preview_lines(&item.message, layout.max_chars_per_line, 2),
            close_label: self.t("error_notification.close").to_owned(),
            view_full_label: self.t("error_notification.view_full").to_owned(),
            report_label: self.t("error_notification.report_issue").to_owned(),
            right: (width - card.x - card.w).max(0.0) / scale,
            bottom: (height - card.y - card.h).max(0.0) / scale,
            width: card.w / scale,
        })
    }

    /// Runs a button of the visible error notification, which then gives way to the next one.
    pub(crate) fn error_notice_activate(&mut self, action: ErrorNoticeAction) {
        let Some(active) = self.error_notifications.active.clone() else {
            return;
        };
        match action {
            ErrorNoticeAction::Close => {}
            ErrorNoticeAction::ViewFull => self.view_full_error_notification(&active),
            ErrorNoticeAction::Report => self.report_error_to_github_issues(&active),
        }
        self.dismiss_error_notification();
    }

    pub(crate) fn push_error_notification(&mut self, item: ErrorNotificationItem) {
        if self.error_notifications.active.is_none() {
            self.error_notifications.active = Some(item);
        } else {
            self.error_notifications.queued.push_back(item);
        }
    }

    pub(crate) fn dismiss_error_notification(&mut self) {
        self.error_notifications.active = self.error_notifications.queued.pop_front();
    }

    pub(crate) fn view_full_error_notification(&mut self, item: &ErrorNotificationItem) {
        self.new_untitled_document();
        let details = format!(
            "# Graphite Error Details\n\n- Severity: `{:?}`\n- Source: `{}`\n- Timestamp (unix ms): `{}`\n- OS: `{}`\n- Version: `{}`\n- Log File: `{}`\n\n## Message\n\n```\n{}\n```\n",
            item.severity,
            item.source,
            item.timestamp_unix_ms,
            std::env::consts::OS,
            env!("CARGO_PKG_VERSION"),
            item.log_file.display(),
            item.message
        );
        self.editor_mut().insert(&details);
        self.status = format!("Opened full error details ({})", item.source);
    }

    pub(crate) fn report_error_to_github_issues(&mut self, item: &ErrorNotificationItem) {
        let summary = format!("[{:?}] {}: {}", item.severity, item.source, item.message);
        let draft = self.build_issue_report_draft(Some(&summary));
        crate::tooling::webview::open_external_https(&draft.github_url);
        self.status = self.t("error_notification.opened_issue_page").to_owned();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn sample_item(source: &str, message: &str) -> ErrorNotificationItem {
        ErrorNotificationItem {
            severity: ErrorSeverity::High,
            source: source.into(),
            message: message.into(),
            timestamp_unix_ms: 1_700_000_000_000,
            log_file: PathBuf::from("logs/errors/high.jsonl"),
        }
    }

    #[test]
    fn layout_anchors_the_card_bottom_right_inside_the_surface() {
        let layout = error_notification_layout(1280.0, 720.0, 18.0, 8.0);
        assert!(layout.card_rect.x + layout.card_rect.w <= 1280.0);
        assert!(layout.card_rect.y + layout.card_rect.h <= 720.0);
        assert!(layout.card_rect.x > 640.0 && layout.card_rect.y > 360.0);
        assert!(layout.max_chars_per_line >= 24);
    }

    #[test]
    fn overlays_stop_above_the_notification_card_and_are_otherwise_untouched() {
        let card = ToastRect {
            x: 800.0,
            y: 600.0,
            w: 400.0,
            h: 120.0,
        };
        // A side bar column reaching the bottom is cut off above the card.
        assert_eq!(
            clip_overlay_above([900.0, 100.0, 300.0, 900.0], card),
            [900.0, 100.0, 300.0, 496.0]
        );
        // Left of the card, or ending above it: unchanged.
        let left = [0.0, 100.0, 500.0, 900.0];
        assert_eq!(clip_overlay_above(left, card), left);
        let short = [900.0, 100.0, 300.0, 400.0];
        assert_eq!(clip_overlay_above(short, card), short);
        // No room above the card: one row stays so the surface is still valid.
        assert_eq!(
            clip_overlay_above([900.0, 610.0, 300.0, 50.0], card)[3],
            1.0
        );
    }

    #[test]
    fn view_full_error_opens_untitled_tab_with_error_details() {
        let dir = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(dir.path().into(), None, true);
        let item = sample_item("updates.verify", "SHA-256 verification failed");

        app.view_full_error_notification(&item);
        let content = app.editor().text();
        assert!(content.contains("updates.verify"));
        assert!(content.contains("SHA-256 verification failed"));
        assert!(content.contains("high.jsonl"));
    }

    #[test]
    fn report_error_builds_github_issues_url_and_queue_advances_on_dismiss() {
        let dir = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(dir.path().into(), None, true);
        let first = sample_item("lsp", "server crashed");
        let second = sample_item("git", "fetch failed");

        app.push_error_notification(first.clone());
        app.push_error_notification(second);
        assert_eq!(
            app.error_notifications
                .active
                .as_ref()
                .map(|i| i.source.as_str()),
            Some("lsp")
        );

        let draft = app.build_issue_report_draft(Some(&format!(
            "[{:?}] {}: {}",
            first.severity, first.source, first.message
        )));
        assert!(draft.github_url.starts_with("https://github.com/"));
        assert!(draft.github_url.contains("/issues/new?title="));

        app.dismiss_error_notification();
        assert_eq!(
            app.error_notifications
                .active
                .as_ref()
                .map(|i| i.source.as_str()),
            Some("git")
        );
    }
}
