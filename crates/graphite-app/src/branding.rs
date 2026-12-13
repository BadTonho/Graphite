//! Embedded artwork: startup never depends on a PNG next to the executable.

pub(crate) const ICON_SIZE: u32 = 256;

pub(crate) fn icon_rgba_bytes() -> &'static [u8] {
    include_bytes!(concat!(env!("OUT_DIR"), "/graphite-icon.rgba"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_embedded_icon_has_every_pixel() {
        let size = super::ICON_SIZE as usize;
        assert_eq!(super::icon_rgba_bytes().len(), size * size * 4);
    }
}
