## New features

- Visual themes set the whole look of the workbench: colors, interface font, corners, shadows and menu sizes. **Graphite Simple** is the default visual theme and is locked so it never changes; other looks are new themes. Visual themes are listed first under **Themes**.
- Install visual themes from outside Graphite as JSON files in the profile's `visual-themes` folder. They cannot replace a built-in theme, and invalid files are reported in the error log.
- The command palette, Quick Open and the other pickers (Go to Line, Go to Symbol, input prompts) now use a native input box: select text with the mouse or keyboard, copy, paste, undo and type with an input method editor, then pick a result with the arrows, the mouse wheel, Enter or a click.
- The menus of the Explorer, the Extensions view, Source Control (commit graph, changed files, commit button and **…** menu) and the terminal toolbar are now native menus: they open with the keyboard on the first row, move with the arrows or by typing, open submenus with the right arrow or the pointer, and close with Escape or a click outside.
- Dialogs and prompts are now native: confirmations (delete, discard, publish, unsaved changes), name prompts (new file, rename, branch, breakpoint condition), the GitHub sign-in code and every Help page. Prompts are real text fields with selection, clipboard, undo and input method support, buttons take keyboard focus, and Escape and Enter keep working as before.
- The error notification and the Workspace Trust banner are now native, with buttons that work from the keyboard and are announced by screen readers.
- Hover boxes are now native: the language server and debugger hover under the cursor, the labels of the Source Control buttons and the commit card of the Graph, whose **[copy]** and GitHub links are real buttons. Boxes that only show information let clicks through to the editor below.
- Visual themes can make menus, dialogs and other layers fade and slide in with the new `motion` setting. Graphite Simple keeps them instant, and layers always appear at once when the system asks for less motion.
- The Explorer and the Outline are now native views: rows keep Graphite's sizes and file icons (icon-theme font glyphs included), screen readers announce them as trees with each row's level and expanded state, and the name of a new or renamed file is typed in a real text field with selection, clipboard and undo. Clicks, drag and drop between folders, the wheel, the keyboard and the right-click menu work as before.
- Source Control is now a native view: its buttons, sections, files and Graph commits can be reached with Tab, used with Enter or Space and are announced by screen readers, and the commit message is a real text field with selection, clipboard, undo and input method support (Ctrl+Enter commits, the arrows walk the message history).
- The find bar, the project search, the bottom panel's header with its Problems and Output lists, the Extensions view and the Test Explorer are now native. Find, Replace, the project search with its include and exclude filters, and the Extensions search are real text fields with selection, clipboard, undo and input method support; the search options are check boxes; search results, problems, extensions and tests are rows that open with a click or with Enter; and the panel's tabs and toolbar buttons can be reached with Tab and are announced by screen readers. The terminal itself stays as before.
- The debug panel, the ports list and the Process Explorer are now native: stack frames, variables, watches, exception breakpoints, ports and processes can be reached with Tab, used with Enter and are announced by screen readers, each debug column keeps its text inside it, and the debug console input is a real text field (Enter evaluates, Ctrl+Enter adds a watch, Escape leaves it).
- The Settings editor is now a native dialog: the search is a real text field, User and Workspace are tabs, the categories form a tree that screen readers announce, and each setting has a real check box, list or number field that writes the setting as soon as it changes. Tab moves through every control and Escape closes the editor.
- The chat panel, the inline chat and the chat connection form are now native: the message, the inline prompt and the connection's name, endpoint, model and API key are real text fields with selection, clipboard, undo and input method support (the key stays masked), and every button, including those of the review list and the history, is reachable with Tab, pressed with Enter and announced by screen readers. Enter sends, the arrows browse past messages, and Escape leaves or closes as before.
- Text editors get a vertical scroll bar: drag its thumb or press its track to move through the file. The breadcrumbs are now buttons: a folder or the file opens Quick Open on that path, and the symbol opens the editor's symbol list. Suggestions and quick fixes can be picked with a click, and screen readers announce them as lists, while the editor keeps the keyboard.
- Editor tabs and their close buttons, the buttons of a comparison, the conflicts of the merge editor and the files of the multi-file diff can be reached with Tab and pressed with Enter or Space, and screen readers announce them. Screen readers can also read the text shown in each terminal and in the comparison and merge panes.
- Extension views, custom editors, the Markdown and image previews and the README of an extension's detail page are shown as native web pages. Each page follows its side bar or editor as they move and resize, keeps its state while hidden, and is hidden while a menu, picker or dialog is over it. Pages are not shown on Wayland sessions; run Graphite under X11 or XWayland to see them.
- Screen readers read the text editor: it is announced as a multi-line text field named after its file, with the lines on screen, the caret, the selection and whether it is read-only. They can move the selection and dictate text into it.
- Notebook outputs in SVG are drawn as images, and HTML outputs such as tables are shown as pages in the editor's colors, with no scripts and nothing loaded from outside. Where pages cannot be shown, HTML is still read as text.

## Improvements

- Typing in a very large file brings its colors up to date sooner: the rows off screen, which are colored when shown, are no longer searched again after every key (about an eighth less work per key in a 100,000-line file).
- Graphite now runs only on the Vitral runtime; the old window and its separate accessibility tree are gone. Background work reaches the window as it did before: file search and Quick Open results, language servers, terminals, source control, tasks, chat, notebook kernels, updates and files opened from the command line. Debug sessions are followed, autosave waits for its deadlines, and closing the window stops running processes, language servers and terminals.

- Graphite Simple is no longer a separate color theme: the name now selects the built-in visual theme, and the old color theme file is removed from the profile. With the dark palette and no theme selected, Graphite Simple is active and `workbench.colorCustomizations` no longer changes its colors.
- The Activity Bar items can be reached with Tab and opened with Enter or Space, Shift+F10 opens the bar's menu from the keyboard, and screen readers announce the bar as a tab list, the active view as selected and the settings and profile buttons by name.
- The input method's candidate list opens beside the editor's caret instead of at the window's corner.
- The branch picker of Source Control (checkout, merge, rebase, delete) now opens in the same quick-input box as the command palette, with mouse, wheel and keyboard selection.
- Typing in large files is much faster: a key press no longer copies the whole text when no language server, extension or JSON schema needs it, and syntax highlighting is worked out only for the lines on screen. In a 100,000-line file the key handling fell from about 12 ms to about 0.1 ms, and an edit inside one long function no longer highlights the whole function again.
- Large files open faster: only the lines on screen are highlighted when the file opens, and the others as they are scrolled to.
- Syntax highlighting runs on background threads, so typing and opening a large file no longer wait for the file to be parsed: the text appears at once and its colors follow a moment later. Small files are still colored before the frame is drawn.
- Graphite starts faster, by about three quarters of a second on Windows: looking for the built-in language servers lists each `PATH` folder once instead of checking every possible file name.

## Fixes

- Switching branches now works with compatible local changes. Graphite explains when Git blocks the switch to protect local files, including ignored files.
- Dragging the primary side bar divider now works in both directions, including when the pointer crosses into the Explorer.
- The inline chat no longer shows English text in other languages: its title, status and buttons are translated.
- With word wrap on, the mouse wheel scrolls the editor in the native window again; before, it did not move.
- In the native window, the multi-file diff now uses the window's real size for its rows and clicks instead of a fixed 1280×720.
- Menus drawn with the light palette now use light colors instead of dark ones.
- Dark color themes that set the editor text color, such as **Graphite Classic Dark**, no longer turn the editor background light. Theme colors now replace each role only in the palette they belong to.
- With the command palette or a symbol picker open, the arrow keys move the list selection instead of moving the editor cursor behind it.
- The Workspace Trust banner buttons work again.
- The pointer turns into a resize arrow over the borders of the side bars, the panel and the Source Control Graph, and keeps it while dragging.
- The window can be resized from its edges and corners again.
- View > Full Screen works again.
- Text being composed with an input method is shown in the editor again before it is committed.
- Recovered drafts from a previous session are offered for review again when Graphite starts.
- Web views that extensions open in the editor area are shown again.
- Moving between editor groups, adding cursors above or below, the help dialog, the merge editor, notebooks and the layout menu now use the window's real size instead of a fixed one.
- Dragging the border of the panel or of the Source Control Graph resizes them again, and the terminal follows the size of its panel.
- Page Up and Page Down in the Explorer move by the rows that actually fit in the side bar.
- Clicks in the Extensions view and the extension detail pages work again, the **Install from VSIX** file picker opens, and the terminal toolbar menus stay inside the window.
- The mouse wheel scrolls what is under the pointer again (terminal, Source Control, Extensions, the debug panel, the Process Explorer and open pickers) instead of always scrolling the editor.
- F10 runs Step Over again; before, it opened a hidden menu and took the arrow keys away from the editor.
- Customize Layout, from the command palette, opens the layout menu under its title bar button again.
- The Run menu reads the launch configuration each time it opens, so **Start Debugging** follows edits to `launch.json` without restarting Graphite.
- A click in the editor closes an open picker, such as the command palette, again.
- A click near the bottom of the editor is no longer taken for a click on the status bar.
- Editing a file that is not JSON no longer checks it against a JSON schema, which could report a JSON syntax error in it.
- A language server that exits right after starting, such as a `rust-analyzer` that is not installed, no longer keeps one processor core busy for as long as Graphite runs.
- The editor, the panel, the diff view and the side bar lists reach the status bar again; before, a strip one line tall stayed empty above it, and menus kept away from it. In zen mode the editor's last line is no longer painted over.
- In narrow windows the title bar's search field no longer covers the layout buttons: it moves left of them, and hides when there is no room for it. The menus always keep room for their "More" button.
- Changing the theme recolors the side bar, the panel, pickers and the other parts around the editor at once; before, some kept the previous theme's background until they were redrawn for another reason, showing dark text on a dark side bar.
- In the built-in light palette, the first level of bracket colors is darker, so brackets stay readable on the current line's highlight.
- Screen readers again read the title bar's and the status bar's buttons as buttons with their names, such as Go back, Toggle Panel, Minimize and the line ending; Tab stops at them and Enter or Space press them.
- A click on the title bar or the status bar, such as on a layout button or the line ending, no longer takes the keyboard away from the editor.
- The key chords that start with Ctrl+K work: folding (Ctrl+K Ctrl+0, Ctrl+K Ctrl+J, Ctrl+K Ctrl+[ and the others), moving between editor groups, Zen mode (Ctrl+K Z), the centered layout and the rest. Before, Ctrl+K waited only for the few keys of the File menu, and any other second key ran its own shortcut instead.
- With more than one folder in the workspace, the Explorer is titled "Untitled (Workspace)" in the interface language instead of showing the name of a missing translation.
- Moving, reversing, duplicating or deleting lines in a document with a line that ends in a lone carriage return (or another line break, such as a line separator) no longer closes Graphite or merges lines, and End stops before such a line break.
- The last lines a task prints are no longer lost when the computer is busy, and a task that prints bytes that are not UTF-8 shows the rest of its output instead of stopping there.
- Splitting the editor, or moving to another editor group, while a group is maximized no longer closes Graphite; the other groups show again, and the maximized group fills the editor once more when it gets the focus back.
- The default keyboard shortcuts follow the usual editor set: Ctrl+Shift+P always opens the Command Palette, Ctrl+K Ctrl+S opens the keyboard shortcuts, Ctrl+K S saves all files, Ctrl+/ comments lines, Shift+Alt+F formats the document, Ctrl+Shift+] unfolds, Ctrl+K Ctrl+L toggles a fold, Ctrl+Shift+\ goes to the matching bracket and Quick Chat moved to Ctrl+Shift+Alt+L. Shortcuts that clashed with these or were not part of that set were removed; their commands are still in the Command Palette and can be bound in `keybindings.json`.
