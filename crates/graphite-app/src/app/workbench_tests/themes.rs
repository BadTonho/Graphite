//! Every built-in theme, drawn through the whole window: text stays readable on what it is drawn
//! over, in the surface and in the chrome, and a light palette gives light menus and pickers.

use crate::app::window::theme::{Theme, DARK_THEME, HIGH_CONTRAST};
use crate::app::workbench_harness::Workbench;
use graphite_render::Drawn;
use std::sync::atomic::Ordering;
use std::time::Duration;
use vitral::core::{Color, Point, Rect};
use vitral::render::Primitive;
use vitral::view::Role;

/// One way to pick a theme, as the Themes menu does.
#[derive(Clone, Debug)]
enum Pick {
    /// The palette without a selected theme: dark is Graphite Simple, light the built-in Light.
    Builtin { dark: bool },
    /// A visual theme or an installed color theme, by name.
    Named(String),
    /// High contrast, an accessibility setting over the dark palette.
    HighContrast,
}

impl Pick {
    fn label(&self) -> String {
        match self {
            Pick::Builtin { dark: true } => "the built-in dark palette".to_owned(),
            Pick::Builtin { dark: false } => "the built-in light palette".to_owned(),
            Pick::Named(name) => name.clone(),
            Pick::HighContrast => "high contrast".to_owned(),
        }
    }

    fn apply(&self, workbench: &mut Workbench) {
        match self {
            Pick::Builtin { dark } => workbench.app.borrow_mut().select_builtin_theme(*dark),
            Pick::Named(name) => workbench.app.borrow_mut().select_color_theme(name),
            Pick::HighContrast => workbench.run("workbench.action.toggleHighContrast"),
        }
        workbench.frame();
    }
}

/// Every theme a fresh profile offers: the built-in palettes, every built-in visual theme, the
/// color themes bundled with Graphite and high contrast.
fn every_theme() -> Vec<Pick> {
    let workbench = Workbench::new();
    let profile = workbench.app.borrow().profile_root.clone();
    crate::config::install_bundled_themes(&profile);
    let mut picks = vec![Pick::Builtin { dark: true }, Pick::Builtin { dark: false }];
    picks.extend(
        crate::visual_themes::Registry::built_in_only()
            .themes
            .into_iter()
            .map(|theme| Pick::Named(theme.name)),
    );
    picks.extend(
        crate::config::list_color_themes(&profile)
            .into_iter()
            .map(|theme| Pick::Named(theme.name)),
    );
    picks.push(Pick::HighContrast);
    picks
}

/// A workbench drawn with `pick`.
fn themed(pick: &Pick) -> Workbench {
    let mut workbench = Workbench::new();
    let profile = workbench.app.borrow().profile_root.clone();
    crate::config::install_bundled_themes(&profile);
    pick.apply(&mut workbench);
    workbench.open("src/main.rs");
    workbench
}

/// The relative luminance of a color, as WCAG defines it.
fn luminance(color: [f32; 3]) -> f32 {
    let channel = |value: f32| {
        if value <= 0.039_28 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(color[0]) + 0.7152 * channel(color[1]) + 0.0722 * channel(color[2])
}

/// The WCAG contrast ratio of two colors, from 1 (none) to 21 (black on white).
fn contrast(a: [f32; 3], b: [f32; 3]) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `top`, `alpha` solid, over `under`.
fn over(top: [f32; 3], alpha: f32, under: [f32; 3]) -> [f32; 3] {
    let alpha = alpha.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| top[i] * alpha + under[i] * (1.0 - alpha))
}

fn rgb(hex: u32) -> [f32; 3] {
    [16, 8, 0].map(|shift| ((hex >> shift) & 0xff) as f32 / 255.0)
}

fn hex(color: [f32; 3]) -> String {
    let [r, g, b] = color.map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// One piece of text that is hard to read.
struct Faint {
    text: String,
    ratio: f32,
    color: [f32; 3],
    background: [f32; 3],
}

impl std::fmt::Display for Faint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{:?}: {} on {} is {:.2}:1",
            self.text,
            hex(self.color),
            hex(self.background),
            self.ratio
        )
    }
}

/// The lowest contrast a piece of text may have. Text that only helps, such as a placeholder,
/// a line number or a hint, is drawn dimmer than the rest on purpose; WCAG asks large text and
/// parts of the interface for 3:1, so nothing may fall below that.
const MINIMUM_CONTRAST: f32 = 3.0;

/// The text the surface drew, each over the rectangles drawn under it before it.
fn faint_surface_text(workbench: &Workbench) -> Vec<Faint> {
    let page = rgb(Theme::color(Theme::BG, 0xffffff));
    let mut faint = Vec::new();
    for (index, drawn) in workbench.drawn.iter().enumerate() {
        let Drawn::Text {
            text, x, y, color, ..
        } = drawn
        else {
            continue;
        };
        if text.trim().is_empty() || color[3] <= 0.01 {
            continue;
        }
        let point = (x + 1.0, y + 2.0);
        let background = workbench.drawn[..index]
            .iter()
            .filter_map(|drawn| match drawn {
                Drawn::Rect { rect, color }
                    if rect[0] <= point.0
                        && point.0 < rect[2]
                        && rect[1] <= point.1
                        && point.1 < rect[3] =>
                {
                    Some(*color)
                }
                _ => None,
            })
            .fold(page, |under, color| {
                over([color[0], color[1], color[2]], color[3], under)
            });
        let shown = over([color[0], color[1], color[2]], color[3], background);
        let ratio = contrast(shown, background);
        if ratio < MINIMUM_CONTRAST {
            faint.push(Faint {
                text: text.clone(),
                ratio,
                color: shown,
                background,
            });
        }
    }
    faint
}

/// Whether `c` is a glyph of an icon font, which fonts keep in the private use area.
fn is_icon_glyph(c: char) -> bool {
    ('\u{e000}'..='\u{f8ff}').contains(&c) || c.is_whitespace()
}

fn channels(color: Color) -> [f32; 3] {
    [color.r, color.g, color.b]
}

fn contains(rect: Rect, point: Point) -> bool {
    rect.origin.x <= point.x
        && point.x < rect.origin.x + rect.size.width
        && rect.origin.y <= point.y
        && point.y < rect.origin.y + rect.size.height
}

/// The text the chrome drew, each over the boxes drawn under it before it.
fn faint_chrome_text(workbench: &mut Workbench) -> Vec<Faint> {
    let labels = workbench.ui.texts();
    let scene = workbench.ui.scene();
    let items = scene.items();
    let page = rgb(Theme::color(Theme::BG, 0xffffff));
    let mut faint = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let Primitive::Text {
            layout,
            origin,
            color,
        } = &item.primitive
        else {
            continue;
        };
        let size = layout.size();
        if size.width < 1.0 || color.a * item.opacity <= 0.01 {
            continue;
        }
        let point = Point::new(origin.x + 1.0, origin.y + size.height * 0.5);
        if item.clip.is_some_and(|clip| !contains(clip, point)) {
            continue;
        }
        let Some(label) = labels
            .iter()
            .find(|label| contains(label.rect, point) && !label.text.trim().is_empty())
        else {
            // Text no element reports.
            continue;
        };
        if label.text.chars().all(is_icon_glyph) {
            // File icons carry the colors of their languages; the name beside each says
            // the same.
            continue;
        }
        let background = items[..index]
            .iter()
            .filter_map(|under| match &under.primitive {
                Primitive::Box { rect, paint }
                    if contains(*rect, point)
                        && under.clip.is_none_or(|clip| contains(clip, point)) =>
                {
                    Some((paint.background, under.opacity))
                }
                Primitive::Surface { rect, .. } if contains(*rect, point) => {
                    Some((Color::rgba(page[0], page[1], page[2], 1.0), 1.0))
                }
                _ => None,
            })
            .fold(page, |under, (color, opacity)| {
                over(channels(color), color.a * opacity, under)
            });
        let shown = over(channels(*color), color.a * item.opacity, background);
        let ratio = contrast(shown, background);
        if ratio < MINIMUM_CONTRAST {
            faint.push(Faint {
                text: label.text.clone(),
                ratio,
                color: shown,
                background,
            });
        }
    }
    faint
}

/// Asserts that no text of the window is hard to read, naming each that is.
fn assert_readable(workbench: &mut Workbench, case: &str) {
    let mut faint: Vec<String> = faint_surface_text(workbench)
        .iter()
        .map(|faint| format!("surface {faint}"))
        .collect();
    faint.extend(
        faint_chrome_text(workbench)
            .iter()
            .map(|faint| format!("chrome {faint}")),
    );
    faint.dedup();
    assert!(
        faint.is_empty(),
        "{case}: text below {MINIMUM_CONTRAST}:1:\n  {}",
        faint.join("\n  ")
    );
}

/// The color filling the first element with `role`, over the window.
fn fill_of(workbench: &mut Workbench, role: Role) -> Option<[f32; 3]> {
    let node = workbench
        .ui
        .all_by_role(role)
        .into_iter()
        .next()
        .map(|node| node.bounds)?;
    Some(fill_at(
        workbench,
        Point::new(
            node.origin.x + node.size.width * 0.5,
            node.origin.y + node.size.height * 0.5,
        ),
    ))
}

/// The color the chrome's boxes fill `center` with, over the editor's background.
fn fill_at(workbench: &mut Workbench, center: Point) -> [f32; 3] {
    let scene = workbench.ui.scene();
    let page = rgb(Theme::color(Theme::BG, 0xffffff));
    scene
        .items()
        .iter()
        .filter_map(|item| match &item.primitive {
            Primitive::Box { rect, paint }
                if contains(*rect, center)
                    && item.clip.is_none_or(|clip| contains(clip, center)) =>
            {
                Some((paint.background, item.opacity))
            }
            _ => None,
        })
        .fold(page, |under, (color, opacity)| {
            over(channels(color), color.a * opacity, under)
        })
}

fn is_light(color: [f32; 3]) -> bool {
    luminance(color) > 0.4
}

#[test]
fn every_built_in_theme_is_offered() {
    let labels: Vec<String> = every_theme().iter().map(Pick::label).collect();
    assert!(
        labels.iter().any(|label| label == "Graphite Simple"),
        "{labels:?}"
    );
    assert!(
        labels
            .iter()
            .any(|label| label.starts_with("Graphite Classic")),
        "{labels:?}"
    );
}

#[test]
fn every_theme_keeps_the_editor_and_the_chrome_readable() {
    for pick in every_theme() {
        let mut workbench = themed(&pick);
        assert_readable(&mut workbench, &pick.label());
    }
}

#[test]
fn every_theme_keeps_open_pickers_and_menus_readable() {
    for pick in every_theme() {
        let mut workbench = themed(&pick);
        workbench.press("F1");
        assert!(
            workbench.frame_until(Duration::from_secs(5), |w| !w
                .ui
                .all_by_role(Role::ListBox)
                .is_empty()),
            "{}: the command palette did not open",
            pick.label()
        );
        assert_readable(
            &mut workbench,
            &format!("{} with the palette open", pick.label()),
        );
        workbench.press("Escape");
        let root = workbench.surface_point(40.0, 60.0);
        let explorer = workbench
            .ui
            .find_text("README.md")
            .map(|rect| Point::new(rect.origin.x + 4.0, rect.origin.y + 4.0))
            .unwrap_or(root);
        workbench.right_click(explorer);
        assert_readable(
            &mut workbench,
            &format!("{} with the Explorer's menu open", pick.label()),
        );
    }
}

#[test]
fn a_light_palette_gives_light_menus_and_pickers_and_a_dark_one_dark() {
    for pick in every_theme() {
        let mut workbench = themed(&pick);
        let dark = DARK_THEME.load(Ordering::Relaxed) || HIGH_CONTRAST.load(Ordering::Relaxed);
        let editor = rgb(Theme::color(Theme::BG, 0xffffff));
        assert_eq!(
            is_light(editor),
            !dark,
            "{}: the editor's background {} does not match the palette",
            pick.label(),
            hex(editor)
        );
        workbench.press("F1");
        workbench.frame_until(Duration::from_secs(5), |w| {
            !w.ui.all_by_role(Role::ListBox).is_empty()
        });
        let picker = fill_of(&mut workbench, Role::Dialog)
            .or_else(|| fill_of(&mut workbench, Role::ListBox))
            .expect("the palette shows");
        assert_eq!(
            is_light(picker),
            !dark,
            "{}: the palette is drawn on {}",
            pick.label(),
            hex(picker)
        );
        workbench.press("Escape");
        workbench.click_text("File");
        let menu = fill_of(&mut workbench, Role::Menu).expect("the File menu opens");
        assert_eq!(
            is_light(menu),
            !dark,
            "{}: the File menu is drawn on {}",
            pick.label(),
            hex(menu)
        );
    }
}

#[test]
fn themes_change_in_one_test_without_reaching_another() {
    let mut light = themed(&Pick::Builtin { dark: false });
    let handle = std::thread::spawn(|| {
        let workbench = Workbench::new();
        drop(workbench);
        DARK_THEME.load(Ordering::Relaxed)
    });
    assert!(handle.join().expect("the other thread runs"));
    assert!(!DARK_THEME.load(Ordering::Relaxed));
    light.frame();
    assert!(!is_light(rgb(Theme::BG)));
    assert!(is_light(rgb(Theme::color(Theme::BG, 0xffffff))));
}

#[test]
fn switching_the_theme_recolors_the_side_bar_at_once() {
    let mut workbench = Workbench::new();
    let explorer = |workbench: &mut Workbench| {
        let rect = workbench
            .ui
            .find_text("src")
            .expect("the Explorer shows src");
        Point::new(rect.origin.x + 1.0, rect.origin.y + rect.size.height * 0.5)
    };
    let point = explorer(&mut workbench);
    assert!(!is_light(fill_at(&mut workbench, point)));
    Pick::Builtin { dark: false }.apply(&mut workbench);
    let point = explorer(&mut workbench);
    let side_bar = fill_at(&mut workbench, point);
    assert!(
        is_light(side_bar),
        "the side bar stayed {} in the light palette",
        hex(side_bar)
    );
    Pick::Builtin { dark: true }.apply(&mut workbench);
    let point = explorer(&mut workbench);
    let side_bar = fill_at(&mut workbench, point);
    assert!(
        !is_light(side_bar),
        "the side bar stayed {} in the dark palette",
        hex(side_bar)
    );
}
