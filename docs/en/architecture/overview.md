# Architecture Overview

## Crates

```
graphite-app ──► vitral              (window, event loop, native chrome)
           ├─► graphite-render     (wgpu + cosmic-text, drawn into a Vitral gpu_surface)
           ├─► graphite-text       (ropey buffer)
           ├─► graphite-workspace  (ignore crate)
           └─► graphite-syntax     (tree-sitter)
```

## Module responsibilities

- `graphite-core-api` supplies UI-independent service contracts and serializable data. `graphite-extension-host` supplies a reusable process supervisor and an opt-in Rust simulation peer. LSP uses the same services with its own transport and instance lifecycle. See [Services and simulated host](services-host.md).
- `graphite-app` separates window events, editor input, document operations, drawing, accessibility, theme and LSP/terminal integration under `app/`. Configuration modules separate settings, themes, snippets, paths and VS Code import; LSP modules separate the manager, worker, message dispatch and protocol conversion. Window state is grouped by area instead of kept as loose `App` fields: source control state lives in `ScmState` (`app/source_control/state.rs`), reached as `app.scm`.
- `graphite-text` separates filesystem I/O, edits and history, and cursor navigation. `graphite-workspace` separates project search from folder listing.
- `graphite-render` separates text shaping and glyph rasterization from the GPU pipeline. It owns no window or surface: it uses the device and queue of the Vitral `gpu_surface` and records each frame into the texture and command encoder Vitral hands it, and Vitral submits and shows the frame. `graphite-syntax` keeps its incremental and full-document highlighters in separate modules.

## Rendering

- **UI stack:** the Vitral framework (`framework/`) owns the window, input, accessibility and the native chrome; Graphite's renderer, on `wgpu` (GPU drawing) and `cosmic-text` (shaping, fonts, bidi, fallback), draws the editor and the other engines into a Vitral `gpu_surface`. See [UI framework](ui-framework.md).
- **Pipeline:** one textured-quad pipeline. Rectangles sample a reserved solid 2×2 block of the atlas; glyphs sample an `R8` coverage atlas filled lazily by a shelf packer.
- **Text cache:** shaped lines are cached by `(text, font size)`; glyph images are rasterized once per `CacheKey`.
- **Surface format:** non-sRGB when available, so colors appear as authored.
- **Clipping:** rectangles and glyphs are clipped to editor bounds, with texture coordinates adjusted for partially visible glyphs. The same primitive can constrain future split panes.

## Text and highlighting

- Text lives in a `ropey::Rope`; the cursor is a character offset. Every edit bumps a `revision` counter.
- Documents use stable keys and share text/history across views. Each view exclusively owns selections, scroll, IME composition and selection navigation. Borrowed edit sessions remap peers and synchronize LSP; undo/redo preserve focus. See [Document and view](document-view.md). Native UI/GPU verification is pending on Windows and Linux.
- Visual-line mapping computes wrapped rows and maps Unicode character positions and pointer columns without modifying the document. Rendering, pointer input and vertical cursor movement use this mapping when wrapping is enabled; interactive verification is pending.
- `graphite-syntax` provides incremental tree-sitter parsing over Rope chunks and a full-document highlighter; both return per-line byte-range spans with a semantic `Class`. The incremental highlighter keeps the syntax tree up to date with every change (`update`) but queries spans only for the rows asked for (`highlight_rows`); rows a change may have affected stay out of date until they are shown. The app asks for the rows its views show, so opening or editing a large file costs the parse plus the rows on screen, not the whole document. The app maps classes to colors.
- The parse runs off the event loop (`documents/syntax_worker.rs`): each document's highlighter sits behind a `DocumentSyntax`, which sends every new revision with its changes to a small pool of background threads. A document's jobs run one at a time and in order, and changes sent while one runs merge into the next. A frame waits up to 8 ms for the result, so a small file is drawn with its new colors at once; a large one is drawn with its previous colors, moved with the inserted and deleted lines, until the result wakes the event loop. Rows scrolled into view while the tree is current are highlighted on the event loop at once. Features that read the syntax tree (sticky scroll, breadcrumbs, outline, Go to Symbol) use the tree snapshot of the last parse; smart selection waits for the tree of the current text.

## Commands

`CommandRegistry` centralizes metadata, explicit targets, enablement and typed execution results. Domain handlers share the same entry point for keyboard, widgets and accessibility. Global, view and widget contexts resolve through their ancestors. Workers return results to the event loop with cancellation and version checks; inactive-view edits preserve focus. See [Commands and context](commands-context.md).

## Event loop

The loop waits for input or for an event from a background thread; it does not poll. A thread that leaves results in a queue the loop reads (file writes, debug adapter messages, web page messages) calls `app::wake::request`, which sends one coalesced wake-up. Extension hosts, tasks, language servers, and notebook kernels send their own events. While background work runs, the loop also checks deadlines every 250 ms.

## Platforms

Windows and Linux; platform differences are delegated to Vitral, `wgpu` and `cosmic-text`.

Never duplicate a TCP connection with `TcpStream::try_clone`. On Windows the duplicate is inheritable, so every process started afterwards (a terminal, a task, a notebook kernel, a command run by Chat) holds the connection, and closing it in Graphite does not end it. Read and write through `&TcpStream`, which implements `Read` and `Write`, and share a connection between threads with `Arc<TcpStream>`. Sockets returned by `TcpListener::accept` and files duplicated with `File::try_clone` are not inheritable.

## Known limitations

- Tree-sitter's incremental parse and its changed ranges scan every child of a node, so after an edit inside one very long item (a function of tens of thousands of statements) the new colors take about 0.1 s to appear.
- In a file of about 100,000 lines the incremental parse takes about 60 ms, so for a few frames after each edit the edited lines keep their previous colors.
- On Windows, about 1.4 s of startup pass between Graphite's own initialization and the first frame, inside the framework's window and GPU setup; this was measured but not yet broken down.
- The glyph cache is never evicted.
- Color glyphs (emoji) render as alpha masks.
- Interactive verification of the window and GPU recovery is still pending on Windows and Linux.

