//! A renderer without a GPU that keeps what it is asked to draw.
//!
//! Tests run the application's real drawing code against it and read back the rectangles,
//! text, icons and images of the frame, with translations and clips already applied, as they
//! would reach the screen. Text is not shaped: a recording renderer measures the monospace
//! cell as six tenths of the font size, so layouts are the same on every machine whatever
//! fonts it has installed.

use super::{clip, Color, Image, Renderer};
use cosmic_text::{fontdb, FontSystem, Metrics};

/// One thing a recording renderer was asked to draw, in pixels of the frame.
#[derive(Clone, Debug, PartialEq)]
pub enum Drawn {
    /// A solid rectangle, already cut to the clip: left, top, right, bottom.
    Rect {
        rect: [f32; 4],
        color: Color,
    },
    /// A line of text with its top-left corner at `x`, `y`, and the clip it was drawn under.
    Text {
        text: String,
        x: f32,
        y: f32,
        color: Color,
        clip: Option<[f32; 4]>,
    },
    /// An icon glyph centered in a `size` square at `x`, `y`; `font` is the run-time icon
    /// font's id, `None` for the embedded file-icon font.
    Icon {
        icon: char,
        font: Option<u64>,
        x: f32,
        y: f32,
        size: f32,
        color: Color,
    },
    Image(DrawnImage),
}

/// An image a recording renderer was asked to draw.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnImage {
    pub id: u64,
    /// Where it lands, already cut to the clip: left, top, right, bottom.
    pub rect: [f32; 4],
    /// The tint of an alpha mask, `None` for an image drawn in its own colors.
    pub tint: Option<Color>,
}

impl Drawn {
    /// The text of a [`Drawn::Text`].
    pub fn text(&self) -> Option<&str> {
        match self {
            Drawn::Text { text, .. } => Some(text),
            _ => None,
        }
    }
}

/// The width of one monospace cell for `font_size` on a recording renderer.
pub(super) fn char_width(font_size: f32) -> f32 {
    font_size * 0.6
}

fn overlaps(bounds: [f32; 4], clip: Option<[f32; 4]>) -> bool {
    clip.is_none_or(|[left, top, right, bottom]| {
        bounds[0] < right && bounds[2] > left && bounds[1] < bottom && bounds[3] > top
    })
}

impl Renderer {
    /// A renderer of `width` by `height` pixels that keeps what it is asked to draw instead of
    /// drawing it. It needs no GPU and loads no system font; see [`Renderer::take_recording`].
    pub fn recording(width: u32, height: u32, font_size: f32) -> Self {
        let mut font_system =
            FontSystem::new_with_locale_and_db("en-US".to_owned(), fontdb::Database::new());
        font_system
            .db_mut()
            .load_font_data(crate::icons::FONT.to_vec());
        let metrics = Metrics::new(font_size, (font_size * 1.4).round());
        let mut renderer = Self::with_parts(
            None,
            font_system,
            width,
            height,
            metrics,
            char_width(font_size),
        );
        renderer.suspended = width == 0 || height == 0;
        renderer
    }

    /// Whether this renderer records instead of drawing.
    pub fn is_recording(&self) -> bool {
        self.gpu.is_none()
    }

    /// What was drawn since the last call, in drawing order. Always empty on a GPU renderer.
    pub fn take_recording(&mut self) -> Vec<Drawn> {
        std::mem::take(&mut self.recording)
    }

    /// The color the frame is cleared to before anything is drawn.
    pub fn clear_color(&self) -> Color {
        self.clear
    }

    pub(super) fn record_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        let (tx, ty) = self.translation;
        let rect = [x + tx, y + ty, x + w + tx, y + h + ty];
        if let Some((rect, _, _)) = clip::clip_quad(rect, [0.0; 2], [0.0; 2], self.clip) {
            self.recording.push(Drawn::Rect { rect, color });
        }
    }

    pub(super) fn record_text(&mut self, text: &str, x: f32, y: f32, color: Color) {
        let (x, y) = (x + self.translation.0, y + self.translation.1);
        let width = text.chars().count() as f32 * self.char_width;
        let bounds = [x, y, x + width, y + self.metrics.line_height];
        if overlaps(bounds, self.clip) {
            self.recording.push(Drawn::Text {
                text: text.to_owned(),
                x,
                y,
                color,
                clip: self.clip,
            });
        }
    }

    pub(super) fn record_icon(
        &mut self,
        font: Option<u64>,
        icon: char,
        x: f32,
        y: f32,
        size: f32,
        color: Color,
    ) {
        if !size.is_finite() || size <= 0.0 {
            return;
        }
        let (x, y) = (x + self.translation.0, y + self.translation.1);
        if overlaps([x, y, x + size, y + size], self.clip) {
            self.recording.push(Drawn::Icon {
                icon,
                font,
                x,
                y,
                size,
                color,
            });
        }
    }

    pub(super) fn record_image(
        &mut self,
        image: &Image,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        tint: Option<Color>,
    ) {
        let (tx, ty) = self.translation;
        let rect = [x + tx, y + ty, x + w + tx, y + h + ty];
        if let Some((rect, _, _)) = clip::clip_quad(rect, [0.0; 2], [0.0; 2], self.clip) {
            self.recording.push(Drawn::Image(DrawnImage {
                id: image.id,
                rect,
                tint,
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    const RED: Color = [1.0, 0.0, 0.0, 1.0];

    #[test]
    fn records_rectangles_text_icons_and_images_in_order() {
        let mut renderer = Renderer::recording(200, 100, 10.0);
        assert!(renderer.is_recording());
        renderer.draw_rect(1.0, 2.0, 3.0, 4.0, RED);
        renderer.draw_text("hello", 10.0, 20.0, RED);
        renderer.draw_icon('x', 5.0, 6.0, 16.0, RED);
        let image = Image::new(7, 1, 1, Arc::from(vec![0u8; 4])).unwrap();
        renderer.draw_image(&image, 0.0, 0.0, 8.0, 8.0);
        renderer.draw_image_tinted(&image, 0.0, 0.0, 8.0, 8.0, RED);

        let drawn = renderer.take_recording();
        assert_eq!(drawn.len(), 5);
        assert_eq!(
            drawn[0],
            Drawn::Rect {
                rect: [1.0, 2.0, 4.0, 6.0],
                color: RED
            }
        );
        assert_eq!(drawn[1].text(), Some("hello"));
        assert!(matches!(
            drawn[2],
            Drawn::Icon {
                icon: 'x',
                font: None,
                ..
            }
        ));
        assert!(matches!(&drawn[3], Drawn::Image(image) if image.tint.is_none()));
        assert!(matches!(&drawn[4], Drawn::Image(image) if image.tint == Some(RED)));
        assert!(renderer.take_recording().is_empty(), "taking empties it");
    }

    #[test]
    fn translations_and_clips_apply_as_on_screen() {
        let mut renderer = Renderer::recording(200, 100, 10.0);
        renderer.push_translation(100.0, 10.0);
        renderer.set_clip(Some([0.0, 0.0, 50.0, 50.0]));
        renderer.draw_rect(40.0, 0.0, 20.0, 20.0, RED);
        renderer.draw_text("inside", 0.0, 0.0, RED);
        renderer.draw_text("outside", 60.0, 0.0, RED);
        renderer.set_clip(None);
        renderer.pop_translation();
        renderer.draw_text("back", 0.0, 0.0, RED);

        let drawn = renderer.take_recording();
        assert_eq!(
            drawn[0],
            Drawn::Rect {
                rect: [140.0, 10.0, 150.0, 30.0],
                color: RED
            },
            "cut to the translated clip"
        );
        let texts: Vec<_> = drawn.iter().filter_map(Drawn::text).collect();
        assert_eq!(texts, ["inside", "back"]);
        assert!(matches!(
            &drawn[1],
            Drawn::Text { x, y, clip: Some(_), .. } if (*x, *y) == (100.0, 10.0)
        ));
    }

    #[test]
    fn metrics_do_not_depend_on_installed_fonts() {
        let mut renderer = Renderer::recording(10, 10, 20.0);
        assert_eq!(renderer.char_width(), 12.0);
        assert_eq!(renderer.line_height(), 28.0);
        renderer.set_font_size(10.0);
        assert_eq!(renderer.char_width(), 6.0);
        assert_eq!(renderer.line_height(), 14.0);
    }

    #[test]
    fn a_frame_of_zero_size_is_suspended_and_records_rectangles_anyway() {
        // The app may draw before the first resize; recording must not panic.
        let mut renderer = Renderer::recording(0, 0, 10.0);
        renderer.draw_rect(0.0, 0.0, 1.0, 1.0, RED);
        assert_eq!(renderer.size(), (1.0, 1.0));
        assert_eq!(renderer.take_recording().len(), 1);
    }
}
