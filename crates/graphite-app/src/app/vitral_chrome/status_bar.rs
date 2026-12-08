//! Native Vitral Status Bar: displays editor status, cursor position, Git branch and
//! document settings synchronized from Graphite with high-contrast white text on the status bar.

use super::ChromeState;
use crate::app::vitral_bridge::VitralBridge;
use vitral::core::Color;
use vitral::layout::{Align, Length};
use vitral::prelude::{container, row, text, use_theme, Edges, View};

pub(crate) const STATUS_BAR_HEIGHT: f32 = 24.0;

pub(crate) fn build_status_bar(chrome: ChromeState, _bridge: VitralBridge) -> impl View {
    let theme = use_theme();
    let prefix = chrome.status_prefix;
    let segments = chrome.status_segments;

    row((
        text(move || prefix.get())
            .font_size(12.5)
            .color(Color::WHITE),
        container(vitral::view::empty()).grow(1.0),
        text(move || segments.get())
            .font_size(12.5)
            .color(Color::WHITE),
    ))
    .align_items(Align::Center)
    .padding(Edges::symmetric(2.0, 12.0))
    .width(Length::Percent(1.0))
    .height(Length::Px(STATUS_BAR_HEIGHT))
    .background(move || theme.get().colors.accent)
}
