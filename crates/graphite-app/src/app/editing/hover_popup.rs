//! The hover box under the cursor: what the language server or the debugger says about the
//! symbol there, followed by the hover messages of plugin decorations on the same spot.

use super::*;

/// How many lines of a hover are shown.
const MAX_HOVER_LINES: usize = 6;

/// The hover box, laid out in the surface's physical pixels.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HoverBox {
    pub lines: Vec<String>,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// The hover box as the native chrome shows it, in logical pixels of the workbench area.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HoverPopupView {
    pub lines: Vec<String>,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    /// Height of one line of text, in logical pixels.
    pub line_height: f32,
    /// Padding around the text, in logical pixels.
    pub padding: f32,
}

impl App {
    /// The hover text with the decorations' hover messages that it does not already hold.
    fn hover_with_decorations(&self) -> Option<String> {
        let hover = self.hover_text.as_deref().filter(|text| !text.is_empty())?;
        Some(match self.decoration_hover_at_cursor() {
            Some(extra) if !hover.contains(&extra) => format!("{hover}\n{extra}"),
            _ => hover.to_owned(),
        })
    }

    /// The hover box of the focused editor in a `w` by `h` surface, if there is a hover.
    pub(crate) fn hover_box(&self, w: f32, h: f32, lh: f32, cw: f32) -> Option<HoverBox> {
        if self.ai_mode.is_some() {
            return None;
        }
        let hover = self.hover_with_decorations()?;
        let lines: Vec<String> = hover
            .lines()
            .take(MAX_HOVER_LINES)
            .map(str::to_owned)
            .collect();
        let focused_rect = self.focused_group_rect(w, h, lh);
        let text_x = self.text_origin_x(focused_rect, cw);
        let height = lh * lines.len() as f32 + PAD;
        let y = (focused_rect.y + lh * 1.6).min(focused_rect.y + focused_rect.height - height);
        Some(HoverBox {
            lines,
            x: text_x,
            y,
            width: (focused_rect.x + focused_rect.width - text_x - PAD).max(0.0),
            height,
        })
    }

    /// The hover box for the native chrome.
    pub(crate) fn hover_popup_view(&self) -> Option<HoverPopupView> {
        let (w, h, lh, cw) = self.viewport_geometry()?;
        let hover = self.hover_box(w, h, lh, cw)?;
        let scale = self.sidebar_scale_factor.max(0.5);
        Some(HoverPopupView {
            lines: hover.lines,
            x: hover.x / scale,
            y: hover.y / scale,
            width: hover.width / scale,
            line_height: lh / scale,
            padding: PAD / scale,
        })
    }

    pub(crate) fn draw_hover_box(&self, r: &mut Renderer, w: f32, h: f32, lh: f32, cw: f32) {
        let Some(hover) = self.hover_box(w, h, lh, cw) else {
            return;
        };
        r.draw_rect(
            hover.x,
            hover.y,
            hover.width,
            hover.height,
            rgb(Theme::color(Theme::SIDEBAR, 0xf3f3f3)),
        );
        for (i, line) in hover.lines.iter().enumerate() {
            r.draw_text(
                line,
                hover.x + PAD,
                hover.y + i as f32 * lh + PAD * 0.5,
                rgb(Theme::color(Theme::TEXT, 0x1e1e1e)),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hover_shows_at_most_six_lines_under_the_cursor_in_logical_pixels() {
        let dir = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(dir.path().into(), None, true);
        app.viewport_metrics = Some((1600.0, 1000.0, 20.0, 9.0));
        app.sidebar_scale_factor = 2.0;
        assert!(app.hover_popup_view().is_none());
        app.hover_text = Some(String::new());
        assert!(
            app.hover_popup_view().is_none(),
            "an empty hover shows nothing"
        );

        app.hover_text = Some((1..=9).map(|n| format!("line {n}\n")).collect());
        let view = app.hover_popup_view().expect("a hover box");
        assert_eq!(view.lines.len(), 6);
        assert_eq!(view.lines[0], "line 1");
        let physical = app.hover_box(1600.0, 1000.0, 20.0, 9.0).unwrap();
        assert_eq!(view.x, physical.x / 2.0);
        assert_eq!(view.y, physical.y / 2.0);
        assert_eq!(view.line_height, 10.0);
        assert!(view.width > 0.0);
    }
}
