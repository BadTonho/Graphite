//! Native status bar, as Graphite draws it: one line of white monospaced text on the status
//! color, the editor state first and then each segment three spaces apart. A click on a
//! segment runs what a click on it does in Graphite's own status bar.

use super::look::palette;
use super::pressable::Pressable;
use super::{run_app_action, ChromeState};
use std::cell::RefCell;
use std::rc::Rc;
use vitral::core::Color;
use vitral::layout::{Align, Length};
use vitral::prelude::{dynamic, row, text, Element, GpuSurfaceHandle};

/// Space between the segments, as Graphite's status bar leaves it.
const SEGMENT_GAP: &str = "   ";

pub(crate) fn build_status_bar(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Element {
    let prefix = chrome.status_prefix;
    let segments = chrome.status_segments;
    let line_height = chrome.line_height;
    let parts = dynamic(move || {
        let mut parts: Vec<Element> = vec![text(move || prefix.get()).color(Color::WHITE)];
        for (segment, label) in segments.get() {
            let (app, chrome) = (Rc::clone(&app), chrome.clone());
            parts.push(text(SEGMENT_GAP).color(Color::WHITE));
            parts.push(
                text(label.clone())
                    .color(Color::WHITE)
                    .pressable(label, move || {
                        run_app_action(&app, &chrome, surface, |app| {
                            app.run_status_segment(segment)
                        });
                    }),
            );
        }
        row(parts)
            .align_items(Align::Center)
            .height(Length::Percent(1.0))
    })
    .height(Length::Percent(1.0));
    row(parts)
        .align_items(Align::Center)
        .clip()
        .shrink(0.0)
        .width(Length::Percent(1.0))
        .height(move || Length::Px(line_height.get()))
        .background(palette::status)
        // A click on the status bar leaves the keys with the editor.
        .focus_on_click(false)
}
