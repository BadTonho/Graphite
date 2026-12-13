//! GPU rendering for Graphite: `wgpu` for drawing, `cosmic-text` for text.

mod atlas;
mod cache;
pub mod icons;
mod renderer;

pub use renderer::{
    rasterize_icon_glyph, rgb, Color, Drawn, DrawnImage, IconFont, Image, Renderer,
};
