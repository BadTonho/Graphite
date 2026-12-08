//! Built-in crisp SVG icons for the native Vitral workbench chrome (Titlebar and Activity Bar).

use vitral::layout::Length;
use vitral::prelude::{svg, Element};
use vitral::render::Svg;

fn icon_svg(size: f32, view_box: &str, body: &str, color_hex: &str) -> Element {
    let source = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{view_box}" fill="none" stroke="{color_hex}" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"##
    );
    match Svg::from_str(&source) {
        Ok(parsed) => svg(parsed).width(Length::Px(size)).height(Length::Px(size)),
        Err(_) => vitral::view::empty()
            .width(Length::Px(size))
            .height(Length::Px(size)),
    }
}

pub(crate) fn explorer(active: bool) -> Element {
    let color = if active { "#ffffff" } else { "#9d9d9d" };
    icon_svg(
        20.0,
        "0 0 24 24",
        r##"<path d="M14 2H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V7z"/><path d="M14 2v5h5"/><path d="M9 13h6"/><path d="M9 17h4"/>"##,
        color,
    )
}

pub(crate) fn search(active: bool) -> Element {
    let color = if active { "#ffffff" } else { "#9d9d9d" };
    icon_svg(
        20.0,
        "0 0 24 24",
        r##"<circle cx="10.5" cy="10.5" r="6.5"/><path d="M15.5 15.5L21 21"/>"##,
        color,
    )
}

pub(crate) fn scm(active: bool) -> Element {
    let color = if active { "#ffffff" } else { "#9d9d9d" };
    icon_svg(
        20.0,
        "0 0 24 24",
        r##"<circle cx="6" cy="6" r="2.5"/><circle cx="6" cy="18" r="2.5"/><circle cx="18" cy="8" r="2.5"/><path d="M6 8.5v7"/><path d="M18 10.5c0 4-3 5-12 5"/>"##,
        color,
    )
}

pub(crate) fn extensions(active: bool) -> Element {
    let color = if active { "#ffffff" } else { "#9d9d9d" };
    icon_svg(
        20.0,
        "0 0 24 24",
        r##"<rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="3" width="7" height="7" rx="1"/><rect x="3" y="14" width="7" height="7" rx="1"/><rect x="14" y="14" width="7" height="7" rx="1"/>"##,
        color,
    )
}

pub(crate) fn chat(active: bool) -> Element {
    let color = if active { "#ffffff" } else { "#9d9d9d" };
    icon_svg(
        20.0,
        "0 0 24 24",
        r##"<path d="M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8z"/><path d="M18.5 16l.8 2.2 2.2.8-2.2.8-.8 2.2-.8-2.2-2.2-.8 2.2-.8z"/>"##,
        color,
    )
}

pub(crate) fn profile() -> Element {
    icon_svg(
        20.0,
        "0 0 24 24",
        r##"<circle cx="12" cy="8.5" r="3.5"/><path d="M5 20a7 7 0 0 1 14 0"/>"##,
        "#9d9d9d",
    )
}

pub(crate) fn settings() -> Element {
    icon_svg(
        20.0,
        "0 0 24 24",
        r##"<circle cx="12" cy="12" r="3"/><path d="M12 2v3M12 19v3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M2 12h3M19 12h3M4.9 19.1L7 17M17 7l2.1-2.1"/>"##,
        "#9d9d9d",
    )
}

pub(crate) fn nav_back() -> Element {
    icon_svg(
        14.0,
        "0 0 16 16",
        r##"<path d="M10 3L5 8l5 5"/><path d="M5 8h8"/>"##,
        "#cccccc",
    )
}

pub(crate) fn nav_forward() -> Element {
    icon_svg(
        14.0,
        "0 0 16 16",
        r##"<path d="M6 3l5 5-5 5"/><path d="M11 8H3"/>"##,
        "#cccccc",
    )
}

pub(crate) fn layout_customize() -> Element {
    icon_svg(
        15.0,
        "0 0 16 16",
        r##"<rect x="2" y="2" width="5" height="5" rx="0.8"/><rect x="9" y="2" width="5" height="5" rx="0.8"/><rect x="2" y="9" width="5" height="5" rx="0.8"/><rect x="9" y="9" width="5" height="5" rx="0.8"/>"##,
        "#cccccc",
    )
}

pub(crate) fn layout_primary_sidebar(active: bool) -> Element {
    let body = if active {
        r##"<rect x="1.5" y="2.5" width="13" height="11" rx="1.2"/><rect x="2.5" y="3.5" width="4" height="9" fill="#cccccc" stroke="none"/>"##
    } else {
        r##"<rect x="1.5" y="2.5" width="13" height="11" rx="1.2"/><path d="M6 2.5v11"/>"##
    };
    icon_svg(15.0, "0 0 16 16", body, "#cccccc")
}

pub(crate) fn layout_bottom_panel(active: bool) -> Element {
    let body = if active {
        r##"<rect x="1.5" y="2.5" width="13" height="11" rx="1.2"/><rect x="2.5" y="9.5" width="11" height="3" fill="#cccccc" stroke="none"/>"##
    } else {
        r##"<rect x="1.5" y="2.5" width="13" height="11" rx="1.2"/><path d="M1.5 9.5h13"/>"##
    };
    icon_svg(15.0, "0 0 16 16", body, "#cccccc")
}

pub(crate) fn layout_secondary_sidebar(active: bool) -> Element {
    let body = if active {
        r##"<rect x="1.5" y="2.5" width="13" height="11" rx="1.2"/><rect x="9.5" y="3.5" width="4" height="9" fill="#cccccc" stroke="none"/>"##
    } else {
        r##"<rect x="1.5" y="2.5" width="13" height="11" rx="1.2"/><path d="M10 2.5v11"/>"##
    };
    icon_svg(15.0, "0 0 16 16", body, "#cccccc")
}

pub(crate) fn win_minimize() -> Element {
    icon_svg(13.0, "0 0 16 16", r##"<path d="M3 8.5h10"/>"##, "#cccccc")
}

pub(crate) fn win_maximize() -> Element {
    icon_svg(
        13.0,
        "0 0 16 16",
        r##"<rect x="3" y="3" width="10" height="10" rx="1"/>"##,
        "#cccccc",
    )
}

pub(crate) fn win_close() -> Element {
    icon_svg(
        13.0,
        "0 0 16 16",
        r##"<path d="M3.5 3.5l9 9M12.5 3.5l-9 9"/>"##,
        "#cccccc",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_builtin_chrome_svg_icons_build_without_panicking() {
        let _ = explorer(true);
        let _ = search(false);
        let _ = scm(true);
        let _ = extensions(false);
        let _ = chat(false);
        let _ = profile();
        let _ = settings();
        let _ = nav_back();
        let _ = nav_forward();
        let _ = layout_customize();
        let _ = layout_primary_sidebar(true);
        let _ = layout_bottom_panel(false);
        let _ = layout_secondary_sidebar(true);
        let _ = win_minimize();
        let _ = win_maximize();
        let _ = win_close();
    }
}
