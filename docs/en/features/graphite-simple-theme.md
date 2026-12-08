# Color themes and Graphite Simple

**Settings gear → Themes** (and **File → Preferences → Themes**) lists **Dark** and **Light**, followed by every installed color theme, with a check mark on the active one. Picking a theme applies it immediately and stores it as `workbench.colorTheme` in the profile's `settings.json`; picking **Dark** or **Light** clears that setting again. Themes come from imported settings, enabled extensions that contribute themes, native plugins, and the themes bundled with Graphite.

## Graphite Simple

Graphite Simple is a clean, neutral dark theme that ships with the application and is installed into the profile on startup, so it appears in the menu without any setup. It is also published as a standalone color-theme package in [assets/themes/graphite-simple/](../../../assets/themes/graphite-simple/) (`package.json` plus a theme JSON file, no code), which can be installed like any extension that contributes themes.

| Element | Color |
|---|---|
| Editor background | `#1e1e1e` |
| Editor text | `#d4d4d4` |
| Side bar | `#252526` |
| Activity bar | `#333333` |
| Status bar | `#007acc` |
| Keyword / function / type | `#569cd6` / `#dcdcaa` / `#4ec9b0` |
| String / number / comment | `#ce9178` / `#b5cea8` / `#6a9955` |

To select it without the menu, set `"workbench.colorTheme": "Graphite Simple"`. See [Extension API](extension-api.md) for how contributed themes are applied.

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
| Bracket levels 1 / 2 / 3 | `#ffd700` / `#da70d6` / `#179fff` | `#b8860b` / `#9932cc` / `#1f6fd0` |

To select either variant directly, set `"workbench.colorTheme"` to `"Graphite Classic Dark"` or `"Graphite Classic Light"`.
