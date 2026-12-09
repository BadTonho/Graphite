//! What workbench views draw on: Graphite's renderer, or a [`DrawList`] that records the same
//! drawing for the native chrome to show with its own elements.
//!
//! A view written against [`Paint`] is drawn the same way by both, so a view moves to the
//! native chrome without being drawn twice. Views also mark their controls with
//! [`Paint::region`], which the renderer ignores and the native chrome turns into elements
//! that take the keyboard focus and that assistive technology announces.

use graphite_render::{Color, IconFont, Image, Renderer};

/// What a marked area of a view is, for assistive technology.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RegionRole {
    Button,
    /// A row of a list or a tree; `selected` says whether it is the current one.
    Row {
        selected: bool,
    },
    /// A section heading that folds; `expanded` says whether it is open.
    Heading {
        expanded: bool,
    },
    /// A tab of a tab strip; `selected` says whether its view is the one shown.
    Tab {
        selected: bool,
    },
}

/// A control of a view: where it is, what it is and its name.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PaintRegion {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub role: RegionRole,
    pub label: String,
}

/// Drawing a workbench view needs.
pub(crate) trait Paint {
    fn draw_rect(&mut self, x: f32, y: f32, width: f32, height: f32, color: Color);
    fn draw_text(&mut self, text: &str, x: f32, y: f32, color: Color);
    fn draw_icon(&mut self, glyph: char, x: f32, y: f32, size: f32, color: Color);
    fn draw_font_icon(
        &mut self,
        font: &IconFont,
        glyph: char,
        x: f32,
        y: f32,
        size: f32,
        color: Color,
    );
    fn draw_image(&mut self, image: &Image, x: f32, y: f32, width: f32, height: f32);
    fn line_height(&self) -> f32;
    #[allow(dead_code)]
    fn char_width(&self) -> f32;
    #[allow(dead_code)]
    fn size(&self) -> (f32, f32);
    /// Marks a control. Only the native chrome uses it.
    fn region(&mut self, _region: PaintRegion) {}
    /// Limits drawing to `[left, top, right, bottom]`. A draw list is clipped where it is shown,
    /// so only the renderer uses it.
    fn set_clip(&mut self, _clip: Option<[f32; 4]>) {}
}

impl Paint for Renderer {
    fn draw_rect(&mut self, x: f32, y: f32, width: f32, height: f32, color: Color) {
        Renderer::draw_rect(self, x, y, width, height, color);
    }

    fn draw_text(&mut self, text: &str, x: f32, y: f32, color: Color) {
        Renderer::draw_text(self, text, x, y, color);
    }

    fn draw_icon(&mut self, glyph: char, x: f32, y: f32, size: f32, color: Color) {
        Renderer::draw_icon(self, glyph, x, y, size, color);
    }

    fn draw_font_icon(
        &mut self,
        font: &IconFont,
        glyph: char,
        x: f32,
        y: f32,
        size: f32,
        color: Color,
    ) {
        Renderer::draw_font_icon(self, font, glyph, x, y, size, color);
    }

    fn draw_image(&mut self, image: &Image, x: f32, y: f32, width: f32, height: f32) {
        Renderer::draw_image(self, image, x, y, width, height);
    }

    fn line_height(&self) -> f32 {
        Renderer::line_height(self)
    }

    fn char_width(&self) -> f32 {
        Renderer::char_width(self)
    }

    fn size(&self) -> (f32, f32) {
        Renderer::size(self)
    }

    fn set_clip(&mut self, clip: Option<[f32; 4]>) {
        Renderer::set_clip(self, clip);
    }
}

/// A view drawn into a [`DrawList`], placed in the workbench for the native chrome.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PaintedView {
    /// Where the view is, in logical pixels relative to the workbench area.
    pub rect: crate::app::menus::menu_bar::ChromeRect,
    /// Physical pixels per logical pixel.
    pub scale: f32,
    pub list: DrawList,
}

impl PaintedView {
    /// The point `(x, y)` of the view, in logical pixels from its corner, in the workbench's
    /// physical pixels, where Graphite reads the pointer.
    pub(crate) fn workbench_point(&self, x: f32, y: f32) -> (f32, f32) {
        (
            (self.rect.x + x) * self.scale,
            (self.rect.y + y) * self.scale,
        )
    }
}

/// One drawing call, in physical pixels from the top-left corner of a [`DrawList`].
#[derive(Clone, Debug)]
pub(crate) enum DrawOp {
    Rect {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        color: Color,
    },
    Text {
        text: String,
        x: f32,
        y: f32,
        color: Color,
    },
    Icon {
        glyph: char,
        x: f32,
        y: f32,
        size: f32,
        color: Color,
    },
    /// A glyph of an icon theme's font, as a white mask to tint.
    Mask {
        image: Image,
        x: f32,
        y: f32,
        size: f32,
        color: Color,
    },
    Image {
        image: Image,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    },
    /// What follows shows only inside `[left, top, right, bottom]`, or everywhere when absent.
    /// Rectangles are cut to it as they are recorded.
    Clip(Option<[f32; 4]>),
}

impl PartialEq for DrawOp {
    fn eq(&self, other: &Self) -> bool {
        use DrawOp::*;
        match (self, other) {
            (
                Rect {
                    x,
                    y,
                    width,
                    height,
                    color,
                },
                Rect {
                    x: x2,
                    y: y2,
                    width: w2,
                    height: h2,
                    color: c2,
                },
            ) => (x, y, width, height, color) == (x2, y2, w2, h2, c2),
            (
                Text { text, x, y, color },
                Text {
                    text: t2,
                    x: x2,
                    y: y2,
                    color: c2,
                },
            ) => (text, x, y, color) == (t2, x2, y2, c2),
            (
                Icon {
                    glyph,
                    x,
                    y,
                    size,
                    color,
                },
                Icon {
                    glyph: g2,
                    x: x2,
                    y: y2,
                    size: s2,
                    color: c2,
                },
            ) => (glyph, x, y, size, color) == (g2, x2, y2, s2, c2),
            (
                Mask {
                    image,
                    x,
                    y,
                    size,
                    color,
                },
                Mask {
                    image: i2,
                    x: x2,
                    y: y2,
                    size: s2,
                    color: c2,
                },
            ) => (image.id, x, y, size, color) == (i2.id, x2, y2, s2, c2),
            (
                Image {
                    image,
                    x,
                    y,
                    width,
                    height,
                },
                Image {
                    image: i2,
                    x: x2,
                    y: y2,
                    width: w2,
                    height: h2,
                },
            ) => (image.id, x, y, width, height) == (i2.id, x2, y2, w2, h2),
            (Clip(a), Clip(b)) => a == b,
            _ => false,
        }
    }
}

/// Records drawing instead of showing it. Calls are in the coordinates of the view that
/// draws; they are recorded from `origin`, which becomes the list's top-left corner.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DrawList {
    pub ops: Vec<DrawOp>,
    pub regions: Vec<PaintRegion>,
    pub origin: (f32, f32),
    pub line_height: f32,
    pub char_width: f32,
    /// The size the view is drawn for, in its own coordinates.
    pub size: (f32, f32),
    /// The clip in force, from the list's corner.
    clip: Option<[f32; 4]>,
}

impl DrawList {
    pub(crate) fn new(
        origin: (f32, f32),
        size: (f32, f32),
        line_height: f32,
        char_width: f32,
    ) -> Self {
        Self {
            ops: Vec::new(),
            regions: Vec::new(),
            origin,
            line_height,
            char_width,
            size,
            clip: None,
        }
    }

    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (x - self.origin.0, y - self.origin.1)
    }

    /// The texts drawn, in order; for tests.
    #[cfg(test)]
    pub(crate) fn texts(&self) -> Vec<&str> {
        self.ops
            .iter()
            .filter_map(|op| match op {
                DrawOp::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }
}

impl Paint for DrawList {
    fn draw_rect(&mut self, x: f32, y: f32, width: f32, height: f32, color: Color) {
        if width <= 0.0 || height <= 0.0 || color[3] <= 0.0 {
            return;
        }
        let (mut x, mut y) = self.at(x, y);
        let (mut width, mut height) = (width, height);
        if let Some([left, top, right, bottom]) = self.clip {
            let (x2, y2) = ((x + width).min(right), (y + height).min(bottom));
            x = x.max(left);
            y = y.max(top);
            width = x2 - x;
            height = y2 - y;
            if width <= 0.0 || height <= 0.0 {
                return;
            }
        }
        self.ops.push(DrawOp::Rect {
            x,
            y,
            width,
            height,
            color,
        });
    }

    fn draw_text(&mut self, text: &str, x: f32, y: f32, color: Color) {
        if text.trim().is_empty() {
            return;
        }
        let (x, y) = self.at(x, y);
        self.ops.push(DrawOp::Text {
            text: text.to_owned(),
            x,
            y,
            color,
        });
    }

    fn draw_icon(&mut self, glyph: char, x: f32, y: f32, size: f32, color: Color) {
        if size <= 0.0 {
            return;
        }
        let (x, y) = self.at(x, y);
        self.ops.push(DrawOp::Icon {
            glyph,
            x,
            y,
            size,
            color,
        });
    }

    fn draw_font_icon(
        &mut self,
        font: &IconFont,
        glyph: char,
        x: f32,
        y: f32,
        size: f32,
        color: Color,
    ) {
        let Some(image) = graphite_render::rasterize_icon_glyph(font, glyph, size.round() as u32)
        else {
            return;
        };
        let (x, y) = self.at(x, y);
        self.ops.push(DrawOp::Mask {
            image,
            x,
            y,
            size,
            color,
        });
    }

    fn draw_image(&mut self, image: &Image, x: f32, y: f32, width: f32, height: f32) {
        let (x, y) = self.at(x, y);
        self.ops.push(DrawOp::Image {
            image: image.clone(),
            x,
            y,
            width,
            height,
        });
    }

    fn line_height(&self) -> f32 {
        self.line_height
    }

    fn char_width(&self) -> f32 {
        self.char_width
    }

    fn size(&self) -> (f32, f32) {
        self.size
    }

    fn set_clip(&mut self, clip: Option<[f32; 4]>) {
        let clip = clip.map(|[left, top, right, bottom]| {
            let (left, top) = self.at(left, top);
            let (right, bottom) = self.at(right, bottom);
            [left, top, right, bottom]
        });
        if clip != self.clip {
            self.clip = clip;
            self.ops.push(DrawOp::Clip(clip));
        }
    }

    fn region(&mut self, region: PaintRegion) {
        if region.width <= 0.0 || region.height <= 0.0 {
            return;
        }
        let (x, y) = self.at(region.x, region.y);
        self.regions.push(PaintRegion { x, y, ..region });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use graphite_render::rgb;

    #[test]
    fn a_clip_cuts_rectangles_and_is_recorded_for_the_rest() {
        let mut list = DrawList::new((10.0, 10.0), (300.0, 400.0), 18.0, 8.0);
        list.set_clip(Some([20.0, 20.0, 60.0, 60.0]));
        list.draw_rect(0.0, 30.0, 100.0, 10.0, rgb(0xff0000));
        list.draw_rect(80.0, 30.0, 10.0, 10.0, rgb(0xff0000));
        list.draw_text("cut", 15.0, 30.0, rgb(0xffffff));
        list.set_clip(None);
        assert_eq!(list.ops[0], DrawOp::Clip(Some([10.0, 10.0, 50.0, 50.0])));
        assert!(matches!(
            list.ops[1],
            DrawOp::Rect { x, width, .. } if x == 10.0 && width == 40.0
        ));
        assert!(
            matches!(list.ops[2], DrawOp::Text { .. }),
            "the outside rect is dropped"
        );
        assert_eq!(list.ops[3], DrawOp::Clip(None));
    }

    #[test]
    fn a_draw_list_records_calls_from_its_origin_and_skips_what_shows_nothing() {
        let mut list = DrawList::new((10.0, 20.0), (300.0, 400.0), 18.0, 8.0);
        list.draw_rect(10.0, 20.0, 5.0, 6.0, rgb(0xff0000));
        list.draw_rect(0.0, 0.0, 0.0, 6.0, rgb(0xff0000));
        list.draw_text("Changes", 30.0, 40.0, rgb(0xffffff));
        list.draw_text("   ", 30.0, 40.0, rgb(0xffffff));
        list.draw_icon('x', 12.0, 22.0, 14.0, rgb(0x00ff00));
        list.region(PaintRegion {
            x: 12.0,
            y: 24.0,
            width: 20.0,
            height: 18.0,
            role: RegionRole::Button,
            label: "Refresh".into(),
        });
        assert_eq!(
            list.ops[0],
            DrawOp::Rect {
                x: 0.0,
                y: 0.0,
                width: 5.0,
                height: 6.0,
                color: rgb(0xff0000)
            }
        );
        assert_eq!(list.ops.len(), 3);
        assert_eq!(list.texts(), ["Changes"]);
        assert_eq!((list.regions[0].x, list.regions[0].y), (2.0, 4.0));
        assert_eq!(list.size(), (300.0, 400.0));
        assert_eq!((list.line_height(), list.char_width()), (18.0, 8.0));
    }
}
