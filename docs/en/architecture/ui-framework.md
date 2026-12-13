# Vitral UI Framework Workspace

Graphite's next UI layer (rounded corners, shadows, Flexbox/Grid layout, animations, accessibility and webviews) is being built as Vitral, a general-purpose Rust UI framework. Vitral lives in its own public repository, [BadTonho/vitral](https://github.com/BadTonho/vitral), and is included here as a git submodule at `framework/`.

Its crates are named `vitral-*`. The name is not reserved on crates.io until the first version is published.

## Layout

```
Graphite/
├── Cargo.toml        Graphite workspace (excludes framework/)
├── .gitmodules       Points framework/ to the Vitral repository
├── crates/           Graphite crates
└── framework/        Git submodule: the Vitral repository
    ├── Cargo.toml    Own workspace, own Cargo.lock
    ├── crates/       core, layout, render, animation, a11y, platform, workspace-checks
    ├── docs/en/  docs/pt-BR/
    ├── AGENTS.md  LICENSE-MIT  LICENSE-APACHE  README.md
```

- The root `Cargo.toml` lists `framework` under `exclude`, so the framework never inherits Graphite's workspace settings, dependency versions or lock file.
- Graphite will depend on framework crates through `path = "framework/crates/..."`. Once Vitral is published on crates.io, that becomes a version dependency and the submodule is removed.

## Working with the submodule

Clone Graphite with the submodule, or fetch it in an existing clone:

```sh
git clone --recurse-submodules https://github.com/BadTonho/Graphite.git
git submodule update --init framework
```

Without the submodule, `framework/` stays empty: Graphite still builds and tests, but the framework steps of `graphite-xtask verify` fail.

To change Vitral:

1. Edit, commit and push inside `framework/`. It is a normal clone of the Vitral repository, with its own history and its own `AGENTS.md`.
2. In Graphite, commit the new submodule pointer (`git add framework`), so Graphite records which Vitral commit it uses.

A Graphite commit never contains Vitral files, only that pointer.

## Rules

- **One direction only:** Graphite may depend on the framework; the framework never depends on Graphite or on any code outside its repository. The `vitral_workspace_is_self_contained` test enforces this.
- **Errors:** the framework does not write logs. It returns errors, and Graphite records them through `app::error_log` at the right severity tier.
- **Text:** the framework has no translations. Graphite passes the strings it displays.

## Adoption

Graphite adopts Vitral component by component, starting at Vitral's stage 3 (basic components; see the [Vitral roadmap](https://github.com/BadTonho/vitral/blob/main/docs/en/roadmap/roadmap.md)). Graphite is Vitral's first real application, so problems in the API show up early, while Vitral's general-purpose rule keeps editor-only needs out of its core crates. Editor-specific widgets stay in Graphite or in optional Vitral crates.

### Runtime

Graphite runs inside the Vitral runtime (`app/vitral_host.rs`): Vitral owns the window and the event loop, and Graphite's renderer draws the workbench into a `gpu_surface` inside it. It is the only runtime; Graphite no longer opens a window of its own. The window has no system decorations: Graphite's title bar moves it, and Vitral resizes it from a band along its edges. Background threads reach the loop through `app/event_proxy.rs`, which carries Graphite's events (finished file indexes, language server and terminal wake-ups, source control results, command results, command-line requests) to the loop once it runs; events sent before that wait and are delivered in order. Between events the loop runs `App::background_tick`: saves and autosave, drafts, the extension host, plugins, web pages, the debugger and commands. Before the window closes, `App::stop_background_work` stops processes, language servers, the debugger and terminals. The window's content (`build_window_content`), the loop's idle step (`idle_step`) and each frame's work before the GPU (`WorkbenchPainter::draw_frame`) are functions the [workbench tests](../contributing/workbench-tests.md) call too, so tests run the same code as the window.

The chrome is Vitral's alone: the title bar and its menus, the activity bar, the status bar, the pickers, the dialogs, the context menus and the notices are Vitral elements laid over the surface, and they handle their own pointer and keyboard. The surface only receives what reaches the workbench itself. A press there is outside any open picker or menu, so it closes it before the workbench handles it; the dialogs are modal and keep the surface from being pressed at all. Graphite keeps the state and the actions behind each part (for example the rows of a menu and the command each row runs), and the chrome reads that state on every sync (`vitral_chrome/mod.rs`). When a command must open a part of the chrome, such as Customize Layout opening the layout menu, Graphite records the request and the chrome opens it on its next sync.

Graphite reads input in Vitral's own types (`vitral::view`): the key and its physical code (`Key`, `NamedKey`, `Code`), the modifiers, the mouse buttons, the wheel's line or pixel delta and the pointer shapes. Every handler, from the keybindings to the side bar's wheel, receives them as Vitral delivers them, with no conversion layer, and `graphite-app` does not depend on `winit`. Keybindings spell a named key by its name in lower case, with function keys as `f1`, `f2` and so on.

### Views drawn by Graphite

Some workbench views, such as Source Control, have detailed drawing of their own (lanes of the commit graph, icons built on a pixel grid). They are written against the `Paint` trait (`app/window/paint.rs`) instead of Graphite's renderer. Under the native chrome they draw into a `DrawList`, which `vitral_chrome/painted.rs` shows with native elements: rectangles on canvases, text, icons and pictures as elements. The view also marks its controls with `Paint::region`; each region becomes an element that takes the keyboard focus (Enter or Space clicks it, Shift+F10 opens its menu) and that screen readers announce by role and name. The pointer, the wheel and the keys reach Graphite at the same point of the workbench as before, so the view keeps every behavior, and text input moves to real Vitral fields, such as the commit message.

Views drawn this way today: Source Control, Extensions (with its search as a field), the bottom panel's header and its Problems and Output lists, the debugger, Test Explorer and ports panel (with the debug console input as a field), the Process Explorer, and the chat panel, inline chat and chat connection form (`vitral_chrome/chat.rs`, with the composer, the inline prompt and the connection's text rows as fields whose models Graphite builds in `chat/native_view.rs`). A draw list keeps the clips a view sets (`Paint::set_clip`): rectangles are cut to them and other drawing is shown inside a clipped frame. The bottom panel stays partly on the workbench surface: while terminals show, only the header is native, because the terminal grid keeps Graphite's renderer. Overlays that only take text, such as the find bar and the project search, are built from Vitral widgets directly (`vitral_chrome/search.rs`), and so is the Settings editor (`vitral_chrome/settings.rs`), a modal dialog whose model, `SettingsEditorView`, Graphite builds in `menus/settings_editor.rs`.

### Specialized surfaces

Graphite's own engines keep drawing what needs them: the text editor (`graphite-text` with `graphite-syntax`), with its gutters and minimap, stays on the workbench surface. The native chrome composes the rest around it from a model Graphite builds, `EditorChromeView` (`editing/editor_chrome_view.rs`), shown by `vitral_chrome/editor_chrome.rs`: each group's breadcrumbs as buttons, a vertical scroll bar beside its text, and the suggestion and quick fix lists. These layers sit at the workbench's corner with no size of their own, so the pointer reaches the editor everywhere except over the chrome itself. The surface itself is described to screen readers as the focused editor (`vitral_chrome/editor_text.rs`, from the model in `editing/editor_text_view.rs`): a multi-line text input named after the file, holding the lines on screen with the caret, the selection and where each character is drawn. A screen reader moving the selection or dictating text reaches the editor through the surface's control. Input methods compose over the editor's caret: the surface receives the text being composed (`on_ime_preedit`) and tells Vitral where the caret is (`ime_area`), so the candidate list opens beside it. The diff and merge editors and the terminal keep their engines too; `window/surface_regions.rs` describes what they draw (editor tabs and their close buttons, the comparison's buttons, merge conflicts, multi-file diff files, terminal text) and `vitral_chrome/surface_regions.rs` places native elements over it that let the pointer through to the engine, take the keyboard focus, press the control at its point with Enter or Space, and carry the role, name and text screen readers announce.

Web pages (extension views, custom editors, the Markdown and image previews, and the README of an extension's detail page) go through `vitral-webview` in the native chrome. `WebviewHost` (`tooling/webview.rs`) opens each page over the workbench surface (`WebviewParent`), and `tooling/webview_shell.rs` lists it with the rectangle its owner gives it. `vitral_chrome/web_pages.rs` places a webview element for each listed page, keyed by the page, so moving, resizing or hiding it keeps the page loaded. The layer comes after the side bars and editors and before the popups: a popup over a page hides it while it is there. Pages keep a strict policy (scripts only where allowed, navigation limited to the page's own origin, other https addresses sent to the system browser, downloads and permission requests refused) and keep their storage under Graphite's configuration folder. Vitral cannot place pages inside Wayland windows, so on Wayland pages are not shown and the error log records why.

## Checks

The framework has its own build, lint and tests:

```sh
cargo fmt --all --manifest-path framework/Cargo.toml -- --check
cargo clippy --workspace --all-targets --manifest-path framework/Cargo.toml -- -D warnings
cargo test --workspace --manifest-path framework/Cargo.toml
```

`cargo run -p graphite-xtask -- verify` runs these after Graphite's own checks.

CI checks out the submodule at the Vitral commit Graphite pins and runs the same three checks. Vitral also has its own CI on Windows and Linux in its repository.
