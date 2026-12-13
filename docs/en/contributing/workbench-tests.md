# Workbench tests

Most regressions of the move to Vitral were not inside one component: they sat where the pieces meet. The wheel scrolled the editor instead of the list under the pointer, a view used a fixed 1280×720 instead of the window's size, a click near the bottom of the editor was taken for the status bar. Tests of one component beside a placeholder for the editor cannot see those. Workbench tests run Graphite's whole window instead.

## The workbench harness

`app/workbench_harness.rs` (test builds only) provides `Workbench`: Graphite's window running in a test, without a window on screen or a GPU.

- **The same window as the editor.** The harness builds the window's content with `build_window_content` from `app/vitral_host.rs`, the function the running editor uses: Graphite's surface with every pointer, wheel, key, text and file drop handler, inside the complete native chrome. Only the painter differs.
- **The same loop.** Each frame delivers the events background threads sent, runs `idle_step` (the commands the chrome queued, background work and the chrome sync, as `about_to_wait` does), draws a frame and runs `idle_step` again.
- **The same frame code.** `WorkbenchPainter::draw_frame` sets the scale, the font size, the surface metrics and the theme, then calls `draw_into_renderer`, exactly as on the GPU. The harness passes a recording renderer instead of a GPU one.
- **Real input.** Clicks, drags, the wheel, shortcuts and typing go through Vitral's test harness, so they land on whatever element is at that point of the window, chrome or surface, as under a real pointer.

```rust
let mut workbench = Workbench::new();               // 1200×760 at scale 1, small Rust workspace
workbench.open("notes.txt");
workbench.click_drawn_text("first line", 0);        // click where the text was drawn
workbench.type_text("zz");
assert!(workbench.surface_shows("zzfirst line"));
```

`Workbench::options()` sets the window size, the display scale and extra workspace files. `resize` and `set_scale` change them during a test. A workspace lives in a temporary folder and the app uses an isolated profile, so tests never read or write personal settings.

### What can be checked

| Question | Helper |
|---|---|
| What the surface drew, and where | `drawn`, `drawn_texts`, `surface_shows`, `drawn_text_at` |
| What the native chrome shows | `chrome_shows`, `names(Role)`, and the Vitral harness in `ui` |
| The app's state | `app` (the `App`), `chrome` (the chrome's signals), `active_path`, `active_text` |
| The surface's place and size | `surface_rect`, `surface_point`, `metrics` |

Coordinates are logical window pixels unless a name says physical. The surface's physical pixels are its logical pixels times the scale, as on a high-density display.

## The recording renderer

`graphite_render::Renderer::recording(width, height, font_size)` makes a renderer without a GPU. It runs the same drawing calls as the GPU renderer but keeps what it is asked to draw: `take_recording` returns the frame's rectangles, lines of text, icons and images, with translations and clips already applied, in drawing order. It loads no system font and does not shape text. The monospace cell is six tenths of the font size, so layouts are the same on every machine.

## Suites

Workbench tests live in `app/workbench_tests/`, one module per concern.

| Module | What it guards |
|---|---|
| `regressions` | One test for each regression of the move to Vitral that 0.2.0 fixed, named after its changelog entry: the wheel with word wrap, full screen, arrow keys in pickers, the Workspace Trust buttons, the resize arrow, text composed with an input method, the panel's border, Page Down in the Explorer, the wheel over the Explorer and over pickers, F10, a click closing a picker, a click on the editor's last row, Customize Layout, and editor groups and cursors at any window size. |
| `layout` | Invariants of the window's geometry at four window sizes and four scale factors: the surface fills the space between the title bar and the status bar and takes the status bar's space when it hides, the parts of the surface never overlap and draw inside it, pickers, menus and dialogs stay inside the window, the smallest window at the largest scale still shows the editor, and the title bar's controls never overlap. |
| `snapshots` | What the window shows in ten states (as it opens, a file open, the command palette, the File menu, the Explorer's context menu, Find, the problems panel with two editor groups, settings, the light theme and the window in Portuguese) is compared with a text file in `workbench_tests/snapshots/`: every text the surface draws with its place and color, every text of the chrome with its box, and the role and name of every node screen readers get. See [snapshots](#snapshots). |
| `themes` | Every built-in theme (both built-in palettes, every built-in visual theme, the bundled color themes and high contrast): every text the surface and the chrome draw keeps a contrast of at least 3:1 with what lies under it, with the command palette and a context menu open too; a light palette gives light menus and pickers and a dark one dark ones; switching the theme recolors the side bar at once; and one test's theme never reaches another. |
| `accessibility` | What screen readers and keyboard users get, in fourteen states of the window (pickers, menus, side bar views, the panel, settings and dialogs): everything a user can act on has a name, a role that says it acts, and can be reached from the keyboard; the title bar's and status bar's buttons are named, Enter and Space press them, Tab goes through them, and a click on them leaves the keys with the editor. |
| `commands` | Every registered command, except those that would leave the test (quitting, new windows, the browser, the network, shells, tasks, debuggers and kernels), runs once in a fresh window and once more after all the others in the same window: none panics and the window still draws. |
| `keybindings` | Every default key binding is pressed in the window, and the command the key map gives for it in that state must run, so no part of the window takes keys it should pass on. |
| `i18n` | The window started in Portuguese, in twenty-three states (menus, pickers, context menus, side bar views, panels, Find, Settings and the keyboard shortcuts): no text it draws or gives screen readers is the English of a key that Portuguese translates differently, and the menu bar shows Portuguese. See [localization](../features/localization.md#verification). |
| `performance` | Budgets that run with every test run. Without a clock: what a frame draws, the chrome's texts and the accessibility nodes are the same for a file of 1,000 lines and one of 100,000, at its start and in its middle, and the Explorer of 3,000 files builds only the rows in view. With a clock, with wide margins: a key or a wheel turn in the large file takes at most 40 times what it takes in the small one, so work that grows faster than the document fails; a new window, opening the large file and Quick Open over 3,000 files stay within budgets far above their usual times. |
| `fuzz` | Long runs of random actions in one window (typed text, keys, default bindings, commands, clicks, drags and wheel turns in the editor, resizes and opened files), chosen by a seeded generator so a run always repeats: after every action the window still draws, nothing stays borrowed and the caret lies inside the document. A second test makes random edits, undoes them all to get the file back and redoes them all to get the edits back. A failure names the seed, the step and the last actions. |

Some fixes are guarded elsewhere, at the level where they can be reached: JSON schema checks only for JSON files (`schema_tests`), the language server error reader (`stderr_tests`), the Run menu reading `launch.json` (`vitral_chrome::menus`) and draft recovery after a crash (`draft_recovery`, with real processes). Resizing the window from its edges is done by Vitral's platform layer, outside the window's content; the **Install from VSIX** picker is a system dialog; and web pages need the system's web view. Those stay in the [manual verification checklist](manual-verification.md).

The primary side bar resize tests drag the divider into the Explorer and verify that releasing the mouse or cancelling the drag ends the resize.

## Running

```sh
cargo test -p graphite-app --bin graphite workbench_
```

Workbench tests are ordinary unit tests: `cargo test --workspace` and `graphite-xtask verify` run them. They take milliseconds each and need no GPU, network or installed language server.

## Longer random runs

Each `fuzz` seed runs 300 actions. To look for rarer failures by hand, set `GRAPHITE_FUZZ_STEPS` for longer runs and `GRAPHITE_FUZZ_SEED` to add a number to every seed, which gives other runs:

```sh
GRAPHITE_FUZZ_STEPS=15000 GRAPHITE_FUZZ_SEED=1000 cargo test -p graphite-app --bin graphite workbench_tests::fuzz
```

A failure names its seed; the same variables repeat it. The runs skip what `commands` skips, plus the command palette, the menus and Ctrl+Shift+N, where a stray key could start another program, and click only in the editor's text.

## Snapshots

A snapshot test fails on any change to what the window shows and prints the first lines that differ. When the change is intended, write the files again and review them in the diff before committing:

```sh
GRAPHITE_UPDATE_SNAPSHOTS=1 cargo test -p graphite-app --bin graphite workbench_tests::snapshots
```

The files are the same on every machine: the chrome measures text with the fonts Graphite ships and the surface's recording renderer with a fixed cell, test workspaces have names of one length, the workspace's name becomes `<workspace>`, paths use `/`, and the status message, which names the full path of an opened file, is cleared first. `the_same_window_gives_the_same_snapshot` checks that two identical windows give the same file.

## Themes in parallel tests

The active theme (the dark and high contrast switches, the theme's colors and the visual theme) is shared by the whole process in the editor. Tests run in parallel threads, so in tests each thread keeps its own copy: a test that picks a theme never changes the colors of another. The chrome's colors read the window's theme choice, so every part of it redraws when the theme changes.

## Dialogs and the clipboard in tests

In tests, the system's file dialogs never open: `app::file_dialog` records each request on the thread that made it and answers as if the person cancelled, and `take_requests` lists them. The system clipboard is a clipboard in memory, one per thread, so tests never read or replace what the person running them copied. `command_execution::take_executed` lists the commands a thread asked to run.

## Limits

The recording renderer does not draw pixels, so it cannot catch a shader or GPU fault; the GPU renderer's own tests in `graphite-render` cover those where a GPU is available. Web pages and system dialogs are not shown in tests. Manual checks remain in the [manual verification checklist](manual-verification.md).
