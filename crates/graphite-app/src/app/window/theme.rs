use super::*;

pub(crate) struct Theme;
/// Whether the dark palette is active.
pub(crate) static DARK_THEME: ThemeFlag = theme_flag!(DARK_LOCAL, true);
/// High contrast uses the dark palette with near-black and near-white surfaces.
pub(crate) static HIGH_CONTRAST: ThemeFlag = theme_flag!(HIGH_CONTRAST_LOCAL, false);

/// A switch of the active theme, shared by the whole process. Tests run in parallel threads,
/// so there each thread keeps its own value and one test's theme never leaks into another.
pub(crate) struct ThemeFlag {
    #[cfg(not(test))]
    value: AtomicBool,
    #[cfg(test)]
    value: &'static std::thread::LocalKey<std::cell::Cell<bool>>,
}

macro_rules! theme_flag {
    ($local:ident, $initial:expr) => {{
        #[cfg(test)]
        thread_local! {
            static $local: std::cell::Cell<bool> = const { std::cell::Cell::new($initial) };
        }
        ThemeFlag {
            #[cfg(not(test))]
            value: AtomicBool::new($initial),
            #[cfg(test)]
            value: &$local,
        }
    }};
}
use theme_flag;

impl ThemeFlag {
    pub(crate) fn load(&self, ordering: Ordering) -> bool {
        #[cfg(not(test))]
        return self.value.load(ordering);
        #[cfg(test)]
        {
            let _ = ordering;
            self.value.get()
        }
    }

    pub(crate) fn store(&self, value: bool, ordering: Ordering) {
        #[cfg(not(test))]
        self.value.store(value, ordering);
        #[cfg(test)]
        {
            let _ = ordering;
            self.value.set(value);
        }
    }
}

/// Maps one palette color to its high-contrast value. Dark surfaces become pure black and light
/// text becomes pure white; mid-tones (syntax colors, dim text) are kept. The active row gets a
/// saturated blue so the selection stays visible.
pub(crate) fn high_contrast_color(color: u32) -> u32 {
    if color == Theme::ACTIVE_ROW {
        return 0x006ab1;
    }
    let (red, green, blue) = ((color >> 16) & 0xff, (color >> 8) & 0xff, color & 0xff);
    let luma = (red * 299 + green * 587 + blue * 114) / 1000;
    if luma <= 0x50 {
        0x000000
    } else if luma >= 0xa0 {
        0xffffff
    } else {
        color
    }
}
/// Colors a theme replaces, kept apart for the dark and the light palette: a value of one
/// palette can be a different role in the other (the light text, `0x1e1e1e`, is the dark editor
/// background), so one shared map would recolor the wrong element.
#[derive(Debug, Default)]
struct Overrides {
    dark: HashMap<u32, u32>,
    light: HashMap<u32, u32>,
}

impl Overrides {
    fn from_colors(colors: &HashMap<String, String>) -> Self {
        let mut overrides = Self::default();
        for (key, dark, light) in COLOR_MAPPINGS {
            if let Some(value) = colors.get(*key).and_then(|v| parse_hex_color(v)) {
                overrides.dark.insert(*dark, value);
                overrides.light.insert(*light, value);
            }
        }
        overrides
    }

    fn resolve(&self, dark_palette: bool, dark: u32, light: u32) -> u32 {
        let (map, base) = if dark_palette {
            (&self.dark, dark)
        } else {
            (&self.light, light)
        };
        map.get(&base).copied().unwrap_or(base)
    }
}

#[cfg(not(test))]
static THEME_OVERRIDES: OnceLock<RwLock<Overrides>> = OnceLock::new();

#[cfg(test)]
thread_local! {
    /// Tests run in parallel threads; each keeps its own colors (see [`ThemeFlag`]).
    static THEME_OVERRIDES: std::cell::RefCell<Overrides> = std::cell::RefCell::default();
}

fn with_overrides<T>(read: impl FnOnce(&Overrides) -> T) -> Option<T> {
    #[cfg(not(test))]
    return THEME_OVERRIDES
        .get_or_init(Default::default)
        .read()
        .ok()
        .map(|overrides| read(&overrides));
    #[cfg(test)]
    THEME_OVERRIDES.with(|overrides| Some(read(&overrides.borrow())))
}

fn replace_overrides(overrides: Overrides) {
    #[cfg(not(test))]
    if let Ok(mut current) = THEME_OVERRIDES.get_or_init(Default::default).write() {
        *current = overrides;
    }
    #[cfg(test)]
    THEME_OVERRIDES.with(|current| *current.borrow_mut() = overrides);
}
impl Theme {
    pub(crate) const BG: u32 = 0x1e1e1e;
    pub(crate) const ACTIVITY_BAR: u32 = 0x333333;
    pub(crate) const SIDEBAR: u32 = 0x252526;
    pub(crate) const TEXT: u32 = 0xd4d4d4;
    pub(crate) const DIM: u32 = 0x858585;
    pub(crate) const CURSOR: u32 = 0xaeafad;
    pub(crate) const ACTIVE_ROW: u32 = 0x37373d;
    pub(crate) const STATUS: u32 = 0x007acc;

    pub(crate) fn color(dark: u32, light: u32) -> u32 {
        if HIGH_CONTRAST.load(Ordering::Relaxed) {
            return high_contrast_color(dark);
        }
        let dark_palette = DARK_THEME.load(Ordering::Relaxed);
        with_overrides(|overrides| overrides.resolve(dark_palette, dark, light))
            .unwrap_or(if dark_palette { dark } else { light })
    }

    pub(crate) fn class_color(class: Class) -> u32 {
        match class {
            Class::Default | Class::Punctuation | Class::Operator => {
                Self::color(Self::TEXT, 0x1e1e1e)
            }
            Class::Keyword => Self::color(0x569cd6, 0x0000ff),
            Class::Function => Self::color(0xdcdcaa, 0x795e26),
            Class::Type => Self::color(0x4ec9b0, 0x267f99),
            Class::String => Self::color(0xce9178, 0xa31515),
            Class::Number | Class::Constant => Self::color(0xb5cea8, 0x098658),
            Class::Comment => Self::color(0x6a9955, 0x008000),
            Class::Property | Class::Variable => Self::color(0x9cdcfe, 0x001080),
            Class::BracketLevel1 => Self::color(0xffd700, 0x946c00),
            Class::BracketLevel2 => Self::color(0xda70d6, 0x9932cc),
            Class::BracketLevel3 => Self::color(0x179fff, 0x1f6fd0),
        }
    }

    pub(crate) fn set_imported_colors(colors: HashMap<String, String>) {
        replace_overrides(Overrides::from_colors(&colors));
    }

    /// Applies a resolved theme: its colors, its visual theme and, when the visual theme fixes
    /// the palette, its brightness. High contrast, an accessibility setting, still applies.
    pub(crate) fn apply_active(theme: crate::config::ActiveTheme) {
        if theme.fixed {
            DARK_THEME.store(theme.visual.is_dark(), Ordering::Relaxed);
        }
        Self::set_imported_colors(theme.colors);
        crate::visual_themes::set_active(theme.visual);
    }
}

/// The colors a theme can set, by key, with the dark and light palette values they replace.
const COLOR_MAPPINGS: &[(&str, u32, u32)] = &[
    ("editor.background", Theme::BG, 0xffffff),
    ("activityBar.background", Theme::ACTIVITY_BAR, 0xe8e8e8),
    ("sideBar.background", Theme::SIDEBAR, 0xf3f3f3),
    ("editor.foreground", Theme::TEXT, 0x1e1e1e),
    ("editorLineNumber.foreground", Theme::DIM, 0x616161),
    ("editorCursor.foreground", Theme::CURSOR, 0x202020),
    (
        "editor.lineHighlightBackground",
        Theme::ACTIVE_ROW,
        0xd6ebff,
    ),
    ("statusBar.background", Theme::STATUS, 0x005a9e),
    ("syntax.keyword", 0x569cd6, 0x0000ff),
    ("syntax.function", 0xdcdcaa, 0x795e26),
    ("syntax.type", 0x4ec9b0, 0x267f99),
    ("syntax.string", 0xce9178, 0xa31515),
    ("syntax.number", 0xb5cea8, 0x098658),
    ("syntax.comment", 0x6a9955, 0x008000),
    ("syntax.variable", 0x9cdcfe, 0x001080),
];

/// The keys of every color a theme can set.
#[cfg(test)]
pub(crate) fn themable_color_keys() -> impl Iterator<Item = &'static str> {
    COLOR_MAPPINGS.iter().map(|(key, _, _)| *key)
}

/// `#RGB`, `#RGBA`, `#RRGGBB`, or `#RRGGBBAA` as `0xRRGGBB`; the alpha part is ignored. Anything
/// else, including text with non-ASCII characters, is not a color.
fn parse_hex_color(s: &str) -> Option<u32> {
    let digits = s.trim().strip_prefix('#')?;
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let rgb = match digits.len() {
        3 | 4 => digits[..3].chars().flat_map(|c| [c, c]).collect(),
        6 | 8 => digits[..6].to_owned(),
        _ => return None,
    };
    u32::from_str_radix(&rgb, 16).ok()
}

#[cfg(test)]
mod high_contrast_tests {
    use super::*;

    #[test]
    fn a_theme_recolors_each_role_only_in_its_own_palette() {
        let colors: HashMap<String, String> = crate::visual_themes::graphite_simple::theme()
            .colors
            .into_iter()
            .collect();
        let overrides = Overrides::from_colors(&colors);
        // Graphite Simple's light text color is the dark editor background; the editor
        // background must stay dark.
        assert_eq!(overrides.resolve(true, Theme::BG, 0xffffff), 0x1e1e1e);
        assert_eq!(overrides.resolve(true, Theme::TEXT, 0x1e1e1e), 0xd4d4d4);
        assert_eq!(overrides.resolve(true, Theme::SIDEBAR, 0xf3f3f3), 0x252526);
        // In the light palette the same keys recolor the light values.
        let light: HashMap<String, String> =
            [("editor.background".to_owned(), "#fafafa".to_owned())].into();
        let overrides = Overrides::from_colors(&light);
        assert_eq!(overrides.resolve(false, Theme::BG, 0xffffff), 0xfafafa);
        assert_eq!(overrides.resolve(false, Theme::TEXT, 0x1e1e1e), 0x1e1e1e);
        // Colors no theme sets are the palette's own.
        assert_eq!(overrides.resolve(true, 0x123456, 0x654321), 0x123456);
    }

    #[test]
    fn surfaces_and_text_snap_to_black_and_white_while_accents_are_kept() {
        assert_eq!(high_contrast_color(0x1e1e1e), 0x000000);
        assert_eq!(high_contrast_color(0x252526), 0x000000);
        assert_eq!(high_contrast_color(0xd4d4d4), 0xffffff);
        assert_eq!(high_contrast_color(0x569cd6), 0x569cd6);
        assert_eq!(high_contrast_color(0x858585), 0x858585);
        assert_eq!(high_contrast_color(Theme::ACTIVE_ROW), 0x006ab1);
    }

    #[test]
    fn hex_colors_parse_in_every_css_length() {
        assert_eq!(parse_hex_color("#1e1e1e"), Some(0x1e1e1e));
        assert_eq!(parse_hex_color("#1E1E1E80"), Some(0x1e1e1e));
        assert_eq!(parse_hex_color("#abc"), Some(0xaabbcc));
        assert_eq!(parse_hex_color("#abcd"), Some(0xaabbcc));
        assert_eq!(parse_hex_color(" #ffffff "), Some(0xffffff));
    }

    #[test]
    fn malformed_colors_are_ignored_without_panicking() {
        for value in [
            "",
            "#",
            "1e1e1e",
            "#12345",
            "#1234567",
            "#12345é",
            "#abcdeé",
            "#éééé",
            "#+12345",
            "#gggggg",
            "#1e1e1e1e1e",
        ] {
            assert_eq!(parse_hex_color(value), None, "{value}");
        }
    }
}
