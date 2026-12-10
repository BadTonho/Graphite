# Themes and Graphite Simple

**Settings gear → Themes** (and **File → Preferences → Themes**) lists the visual themes first, with **Graphite Simple** at the top, then **Light**, then every installed color theme, with a check mark on the active one. Picking a theme applies it immediately and stores its name as `workbench.colorTheme` in the profile's `settings.json`; picking **Light** clears that setting and keeps the built-in light palette. With no `workbench.colorTheme` and the dark palette, the active theme is Graphite Simple.

There are two kinds of theme:

- **Visual themes** set the whole look of the workbench: colors, the interface font, corners, shadows, menu sizes and how menus and dialogs appear. Their colors and brightness are fixed, so `workbench.colorCustomizations` does not change them.
- **Color themes** set colors only. They come from imported settings, enabled extensions that contribute themes, native plugins and the themes bundled with Graphite. They are drawn with Graphite Simple's font, corners and menus, and `workbench.colorCustomizations` applies over them.

High contrast (**Toggle high contrast**) is an accessibility setting and applies over any theme.

## Graphite Simple

Graphite Simple is Graphite's default visual theme: a neutral dark look with monospaced interface text, square corners, no shadows and flat menus. It is built into the application and **cannot be changed**:

- Its definition is code ([visual_themes/graphite_simple.rs](../../../crates/graphite-app/src/visual_themes/graphite_simple.rs)), locked by [graphite_simple.lock.json](../../../crates/graphite-app/src/visual_themes/graphite_simple.lock.json). A test fails if any value differs from the lock file. A new look is a new theme, never an edit to Graphite Simple.
- No theme file can replace it. A file in the profile with the same name is refused, and a color theme with that name is hidden from the menu.

| Element | Value |
|---|---|
| Editor background / text | `#1e1e1e` / `#d4d4d4` |
| Line numbers / cursor / active line | `#858585` / `#aeafad` / `#37373d` |
| Side bar / activity bar / status bar | `#252526` / `#333333` / `#007acc` |
| Keyword / function / type | `#569cd6` / `#dcdcaa` / `#4ec9b0` |
| String / number / comment / variable | `#ce9178` / `#b5cea8` / `#6a9955` / `#9cdcfe` |
| Interface text | Monospace, line height 1.4, weight 400 |
| Corners / shadows | 0 px / none |
| Menu rows | 26 px high, 220 px minimum width |
| Menus, dialogs and hover boxes | Appear and leave at once, with no animation |

To select it without the menu, set `"workbench.colorTheme": "Graphite Simple"`, or leave the setting out with the dark palette.

Earlier versions shipped Graphite Simple as a color theme. That file is removed from the profile on startup; the name now selects the visual theme.

## Visual themes from outside Graphite

A visual theme can also be a JSON file in the profile's `visual-themes` folder (`<profile>/visual-themes/<name>.json`). Files are loaded in file-name order and appear in the Themes menu after the built-in themes. Every field except `name` is optional; a missing one takes Graphite Simple's value.

```json
{
  "name": "Ocean",
  "appearance": "light",
  "colors": {
    "editor.background": "#eef6ff",
    "sideBar.background": "#e1ecf7",
    "statusBar.background": "#1f6fd0"
  },
  "typography": { "family": "sans-serif", "lineHeight": 1.3, "weight": 400 },
  "shape": { "cornerRadius": 4, "shadows": true },
  "menus": { "rowHeight": 28, "minWidth": 240 },
  "motion": { "overlayDurationMs": 120, "overlaySlide": 4 }
}
```

- `appearance`: `dark` or `light`; colors not listed come from that palette.
- `colors`: the keys color themes use: `editor.background`, `editor.foreground`, `editorLineNumber.foreground`, `editorCursor.foreground`, `editor.lineHighlightBackground`, `sideBar.background`, `activityBar.background`, `statusBar.background`, and `syntax.keyword`, `syntax.function`, `syntax.type`, `syntax.string`, `syntax.number`, `syntax.comment`, `syntax.variable`.
- `typography.family`: `monospace`, `sans-serif`, `serif`, or `{ "named": "Family Name" }` for an installed font.
- `menus`: `rowHeight`, `verticalPadding`, `rowInset`, `markColumn`, `trailingPadding`, `shortcutGap`, `separatorHeight`, `separatorInset`, `minWidth`, in logical pixels.
- `motion`: `overlayDurationMs`, how long menus, dialogs and other layers take to appear and leave (0 to 1000; 0 shows them at once), and `overlaySlide`, how far they slide in while appearing (0 to 64 logical pixels; 0 only fades). When the system asks for less motion, layers always show and hide at once.

A file is refused, and the reason recorded in the `medium` error log once, when it is not valid JSON, has an unknown field, has no name, uses the name of a built-in theme or of an earlier file, or has a size or motion out of range.

## Adding a built-in visual theme

Graphite's own themes are written in code. Add a module next to [graphite_simple.rs](../../../crates/graphite-app/src/visual_themes/graphite_simple.rs) that returns a `VisualTheme`, and list it in `built_in()` in [registry.rs](../../../crates/graphite-app/src/visual_themes/registry.rs). Keep Graphite Simple first: it is the default.

## Graphite Classic (Dark & Light)

`Graphite Classic Dark` and `Graphite Classic Light` preserve the original built-in Graphite dark and light palettes as bundled, selectable themes. Both are installed automatically into the profile on startup and are also available as a standalone package in [assets/themes/graphite-classic/](../../../assets/themes/graphite-classic/).

| Element | Graphite Classic Dark | Graphite Classic Light |
|---|---|---|
| Editor background | `#1e1e1e` | `#ffffff` |
| Editor text | `#d4d4d4` | `#1e1e1e` |
| Line numbers / cursor | `#858585` / `#aeafad` | `#616161` / `#202020` |
| Active line | `#37373d` | `#d6ebff` |
| Side bar | `#252526` | `#f3f3f3` |
| Activity bar | `#333333` | `#e8e8e8` |
| Status bar | `#007acc` | `#005a9e` |
| Keyword / function / type | `#569cd6` / `#dcdcaa` / `#4ec9b0` | `#0000ff` / `#795e26` / `#267f99` |
| String / number / comment | `#ce9178` / `#b5cea8` / `#6a9955` | `#a31515` / `#098658` / `#008000` |
| Variable / property | `#9cdcfe` | `#001080` |
| Bracket levels 1 / 2 / 3 | `#ffd700` / `#da70d6` / `#179fff` | `#946c00` / `#9932cc` / `#1f6fd0` |

To select either variant directly, set `"workbench.colorTheme"` to `"Graphite Classic Dark"` or `"Graphite Classic Light"`.
