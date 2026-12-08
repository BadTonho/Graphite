## New features

- Connect Chat to OpenAI, Claude, OpenCode Console, OpenCode Go, Gemini, OpenRouter, or an OpenAI-compatible service. Chats keep their original provider and model, API keys use the system credential store, and editor context can be attached to individual messages.
- Review and recover local drafts for unsaved text files and untitled tabs after an unexpected exit.
- Choose which components to install on Windows. VSIX Plugins, Copilot SDK and Foundry Local SDK can be selected independently and are all enabled by default.
- Switch between Editor and AI mode with one title bar button. AI mode shows Chat, opens editable files alongside the conversation, and provides an integrated terminal on demand.
- Review file proposals from Chat before writing them to disk. Apply or discard one file at a time or process all proposals together, with conflicts reported per file.
- Recover interrupted Chat tasks with a per-turn summary of proposed changes and recorded command results. Continue the task in the same conversation.
- Preserve the built-in Graphite dark and light palettes as bundled, selectable **Graphite Classic Dark** and **Graphite Classic Light** color themes (also published in `assets/themes/graphite-classic/`).

## Improvements

- AI mode gives wide proposal diffs more space, offers Chat and Review tabs in narrow windows, and lets you edit a hunk in the Editor before returning to the same review position.

- The undo history of a file no longer grows without limit: it keeps the latest 10,000 steps and up to 64 MiB of text, forgetting the oldest steps first.
- Each rectangle and glyph now sends 52 bytes to the GPU per frame instead of 216: the renderer draws them as instances and the shader places the corners.
- Search across files reads the workspace on several threads and no longer resolves the full path of every file it searches; results are listed by file and position, in the same order every time.
- **Go to Symbol in Workspace** reads files on several threads, uses the Quick Open file list when it is ready, skips files over 2 MiB, no longer copies every open file on the editor thread, and stops a search that is no longer needed when the picker closes or reopens. **Go to Symbol in Editor** reuses the syntax tree that highlighting keeps.
- Quick Open no longer walks the whole workspace for every character typed. It keeps a list of the workspace files, built once in the background and rebuilt only when files are created or removed, and ranks only the best results instead of sorting every match.
- Typing in a file with a language server no longer copies the whole file several times per keystroke. Language servers that accept incremental changes receive exactly the edits made, and the text is shared with the server thread instead of copied; full-text servers get their copy on that thread, away from the editor.
- Graphite no longer wakes up 100 times a second while a web view (such as the Markdown preview or an extension view) is open, a debug session runs, a file is being saved, or an extension host or task is busy. Those parts now wake the editor when they have something for it, which saves CPU time and battery; on Linux, open web views are still serviced every 16 ms.
- Bracket pair colors no longer scan the document from its first line on every frame. The bracket depth is remembered every 256 lines and only what an edit can change is found again, so scrolling near the end of a large file stays fast.
- Syntax highlighting after an edit now looks again only at the changed lines and at what their syntax affects, instead of everything from the edit to the end of the file, and no longer copies and sorts the highlights of every line. Several edits made between two frames, such as a multi-cursor paste, are applied incrementally instead of highlighting the whole file again. While the code has a syntax error, everything after the edit is still checked, so highlighting stays exact.
- Breadcrumbs, Sticky Scroll, and the Outline reuse the syntax tree that highlighting keeps up to date instead of parsing the whole file again; breadcrumbs used to copy and parse the file on every frame, which slowed scrolling in large files. The Outline also no longer rescans the file once per declaration to measure its indentation.
- Builds, package installs, and other bursts of file changes no longer start one `git status` and commit-graph load per changed file. Changes are collected for a quarter of a second, paths excluded by `.gitignore` (such as `node_modules`) no longer refresh Source Control, and only one refresh runs at a time.
- Drawing text no longer allocates for lines already on screen, and reaching the shaped-text cache limit keeps the lines still in view instead of shaping everything again.
- The Chat panel now has a guided connection setup, labeled conversation controls, and a message field with send, stop, and removable context attachments.
- Simplify the secondary sidebar by moving access to Outline to the command palette.

## Fixes

- Brackets on lines shown below a folded region, or on the line that owns a fold the view is scrolled into, are colored again.
- Text no longer disappears for good after zooming several times or opening files with many different characters, such as CJK text or emoji. When the glyph atlas fills up it is emptied and the next frame draws every glyph again; images left out by a full image atlas now reappear right away too.
- On Windows, terminals, tasks, notebook kernels, and Chat commands no longer inherit Graphite's extension webview, notebook kernel, and debug adapter connections. Previously a process started while such a connection was open kept it alive after Graphite closed it, so a webview could wait for a response that had already been sent.
- Saving the active profile, workspace trust, and plugin storage can no longer leave a half-written file when the file system rejects the fast replacement or Graphite stops mid-save. The new file is flushed first and swapped in one step, and a failed save keeps the previous file.
- A theme color written with a non-ASCII character, such as `#abcdeé`, no longer crashes Graphite; malformed colors are ignored. Short `#RGB` and `#RGBA` colors are now accepted too.
- The GitHub sign-in token is now kept in Windows Credential Manager or the Linux Secret Service instead of in plain text in the profile folder. Tokens saved by earlier versions are moved there automatically, and failures to keep the sign-in are recorded in the error log.
- The error log now redacts GitHub sign-in tokens (`gho_`) and other GitHub, Google, GitLab, Slack, and AWS tokens, `Basic` and `x-api-key` credentials, `key=value` secrets, and passwords in URLs, which could previously be written to disk. The error log and the issue reporter now share one set of redaction rules.
- Chat tools can no longer reach files outside the workspace through a symbolic link or junction: creating a file under a linked folder is refused like reading one, and workspace search no longer follows links, which also prevents it from looping.
- Chat conversations and tool approvals that cannot be saved are now recorded in the medium-severity error log instead of being lost silently, Chat commands no longer write to an isolated profile, and **Chat: Open Chat Edit in Diff** reports when its comparison file cannot be created.
- Chat now stops a reply with an error when a model service sends a single event larger than 8 MiB, instead of using ever more memory, and no longer slows down on replies whose lines arrive in many small pieces.
- Chat terminal commands no longer crash the reply when long output ends in the middle of an accented character or emoji, and no longer hang it forever: a command that runs longer than 2 minutes, or is stopped with **Stop**, is ended along with the processes it started. Output is capped while it is read, and quoted arguments now reach `cmd` on Windows exactly as written.
- **Always allow** in Chat now applies only to the current workspace, and for terminal commands only to the exact command that was approved. Previously one approval let the assistant run any command or edit any file in every workspace. Restricted workspaces never remember approvals, and approvals saved by earlier versions are asked for again.
- Chat edits no longer overwrite, discard, undo, or redo a file whose editor has unsaved changes, which previously erased those changes and the editor's undo history. The model is now told whether an edit was really written, and failed writes are reported and logged instead of being shown as applied. Native plugins writing workspace files are protected the same way.
- Failed `graphite plugin` commands now write one entry to the high-severity error log.
- Render plugin-contributed SVG, bitmap, and codicon icons in the Activity Bar and Secondary Side Bar instead of showing only the first letter of the container title.
- Initialize and sync `vscode.window.tabGroups` (`ExtHostEditorTabs`) in the VSIX extension host so extensions reading `activeTabGroup` on activation no longer fail, raise extension-host queue capacity for concurrent startup activations, and record extension activation/runtime errors in the medium-severity error log.
- Serve extension webviews on a loopback `127.0.0.1` origin with `POST /__graphite_ipc` (avoiding read-only `window.ipc` collisions and `frame-ancestors` blocks for nested local iframes), and accept `MainThreadComments` feature/range updates without surfacing an error.
- Scroll the file Explorer with the mouse wheel when hovering the primary sidebar and render its scrollbar when entries exceed the viewport.
- Add horizontal padding between the editor line-number gutter and the start of text.
