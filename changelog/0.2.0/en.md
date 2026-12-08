## New features

- Visual themes set the whole look of the workbench: colors, interface font, corners, shadows and menu sizes. **Graphite Simple** is the default visual theme and is locked so it never changes; other looks are new themes. Visual themes are listed first under **Themes**.
- Install visual themes from outside Graphite as JSON files in the profile's `visual-themes` folder. They cannot replace a built-in theme, and invalid files are reported in the error log.
- The command palette, Quick Open and the other pickers (Go to Line, Go to Symbol, input prompts) now use a native input box: select text with the mouse or keyboard, copy, paste, undo and type with an input method editor, then pick a result with the arrows, the mouse wheel, Enter or a click.
- The menus of the Explorer, the Extensions view, Source Control (commit graph, changed files, commit button and **…** menu) and the terminal toolbar are now native menus: they open with the keyboard on the first row, move with the arrows or by typing, open submenus with the right arrow or the pointer, and close with Escape or a click outside.

## Improvements

- Graphite Simple is no longer a separate color theme: the name now selects the built-in visual theme, and the old color theme file is removed from the profile. With the dark palette and no theme selected, Graphite Simple is active and `workbench.colorCustomizations` no longer changes its colors.

## Fixes

- Menus drawn with the light palette now use light colors instead of dark ones.
- Dark color themes that set the editor text color, such as **Graphite Classic Dark**, no longer turn the editor background light. Theme colors now replace each role only in the palette they belong to.
- With the command palette or a symbol picker open, the arrow keys move the list selection instead of moving the editor cursor behind it.
