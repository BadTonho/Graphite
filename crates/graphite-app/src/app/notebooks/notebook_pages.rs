//! HTML outputs of notebooks shown as pages. Each HTML output keeps the box its text takes in
//! the notebook, and while the box is on screen a page with the HTML is placed over it. The
//! page shows the same part of the output as the box: when the box is partly scrolled out, the
//! page covers the part that shows and moves its content up by what is hidden. Pages run no
//! scripts, load nothing from outside, and open links in the system browser.

use super::*;
use crate::notebook::rich::{Block, RichHtml};
use std::collections::BTreeMap;

/// Most HTML output pages kept at once; the ones out of view past this are closed.
const MAX_PAGES: usize = 12;

/// Which output a page shows: the document, the cell, the block, and the outputs' revision,
/// so new outputs get a new page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct OutputKey {
    pub document: u64,
    pub cell: u64,
    pub block: usize,
    pub revision: u64,
}

/// Where an HTML output is on screen, in physical pixels of the workbench.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OutputSlot {
    pub key: OutputKey,
    pub html: String,
    /// The part of the output's box that shows, as `[x, y, width, height]`.
    pub visible: [f64; 4],
    /// How far the top of the box is above the part that shows.
    pub hidden_above: f32,
}

/// A page showing one HTML output.
pub(crate) struct OutputPage {
    host: crate::webview::WebviewHost,
    bounds: [f64; 4],
    /// The offset the page's content was last moved up by, in physical pixels.
    hidden_above: f32,
    shown: bool,
    /// When the page was last on screen, to close the oldest first.
    used: u64,
}

/// The document a page shows for `html`: the output in the editor's colors and line height,
/// with nothing loaded from outside and no scripts. `line_height` and `hidden_above` are in
/// CSS pixels.
pub(crate) fn output_document(html: &str, line_height: f32, hidden_above: f32) -> String {
    let hex = |color: u32| format!("#{:06x}", color & 0x00ff_ffff);
    let background = hex(Theme::color(Theme::BG, 0xffffff));
    let text = hex(Theme::color(Theme::TEXT, 0x1e1e1e));
    let rule = hex(Theme::color(Theme::DIM, 0x616161));
    let font_size = (line_height / 1.45).round().max(8.0);
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\">\
<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src data:; \
style-src 'unsafe-inline'; font-src data:; script-src 'none'; object-src 'none'; frame-src 'none'; \
base-uri 'none'; form-action 'none'\">\
<style>:root{{--shift:-{hidden_above}px}}\
html,body{{margin:0;padding:0;overflow:hidden;background:{background};color:{text}}}\
body{{transform:translateY(var(--shift));font:{font_size}px/{line_height}px Consolas,\"Courier New\",monospace}}\
p,pre,ul,ol,h1,h2,h3,h4,h5,h6,blockquote{{margin:0;font-size:inherit;line-height:{line_height}px}}\
table{{border-collapse:collapse;font-size:inherit}}\
th,td{{padding:0 8px;line-height:{line_height}px;text-align:right;white-space:nowrap}}\
thead th{{border-bottom:1px solid {rule}}}\
a{{color:inherit}}img,svg{{max-width:100%}}</style></head><body>{html}</body></html>"
    )
}

impl App {
    /// The HTML outputs of the notebooks on screen, with the part of each that shows.
    pub(crate) fn notebook_output_slots(&self) -> Vec<OutputSlot> {
        if self.ai_mode.is_some() {
            return Vec::new();
        }
        let Some((width, height, lh, cw)) = self.viewport_geometry() else {
            return Vec::new();
        };
        let tab_height = self.editor_tab_strip_height(lh);
        let mut slots = Vec::new();
        for rect in self.group_rectangles(width, height, lh) {
            let on_detail_page = [
                self.plugins
                    .active_graphite_detail
                    .as_ref()
                    .map(|(g, _)| *g),
                self.plugins
                    .active_installed_detail
                    .as_ref()
                    .map(|(g, _)| *g),
            ]
            .contains(&Some(rect.id));
            let Some(document) = self
                .editor_groups
                .views(rect.id)
                .and_then(|(views, active)| views.get(active))
                .and_then(|view| self.resolve_document(view.document))
            else {
                continue;
            };
            if on_detail_page || self.custom_editor_state(document).is_some() {
                continue;
            }
            let Some(session) = self.documents[document].notebook.as_deref() else {
                continue;
            };
            // The same geometry the notebook is drawn with.
            let body_top = rect.y + tab_height + lh;
            let input_height = session
                .interactive()
                .map_or(0.0, |state| (state.input_lines() + 1) as f32 * lh);
            let body_height = (rect.height - tab_height - lh - input_height).max(0.0);
            let body_bottom = body_top + body_height;
            let gutter = if session.line_numbers { cw * 5.0 } else { 0.0 };
            let text_left = rect.x + 16.0 + gutter;
            let text_width = (rect.x + rect.width - text_left - PAD).max(0.0);
            let layouts = crate::notebook::layout(session, lh);
            let hidden = session.hidden_cells();
            for (index, (state, cell)) in session.cells.iter().zip(&layouts).enumerate() {
                if hidden[index] || state.output_collapsed || cell.output_lines == 0 {
                    continue;
                }
                let mut top = body_top + cell.output_top(lh) - session.scroll;
                for (block_index, block) in state.blocks().iter().enumerate() {
                    let box_height = lh * block.rows(lh) as f32;
                    if let Block::Html(RichHtml { html, .. }) = block {
                        let shown_top = top.max(body_top);
                        let shown_bottom = (top + box_height).min(body_bottom);
                        if shown_bottom > shown_top && text_width > 0.0 {
                            slots.push(OutputSlot {
                                key: OutputKey {
                                    document: document.0,
                                    cell: state.uid,
                                    block: block_index,
                                    revision: state.outputs_revision(),
                                },
                                html: html.clone(),
                                visible: [
                                    f64::from(text_left),
                                    f64::from(shown_top),
                                    f64::from(text_width),
                                    f64::from(shown_bottom - shown_top),
                                ],
                                hidden_above: shown_top - top,
                            });
                        }
                    }
                    top += box_height;
                }
            }
        }
        slots
    }

    /// Opens, places and closes the pages of the HTML outputs on screen.
    pub(crate) fn sync_notebook_output_pages(&mut self) {
        // Graphite's own window cannot hide a page under its menus and pickers; hide them then.
        let blocked = self.gpu.is_some() && self.command_palette.is_some();
        let slots = if blocked {
            Vec::new()
        } else {
            self.notebook_output_slots()
        };
        let Some(parent) = self.webview_parent() else {
            self.notebook_output_pages.clear();
            return;
        };
        let scale = parent.scale();
        self.notebook_output_clock += 1;
        let now = self.notebook_output_clock;
        let mut on_screen = std::collections::BTreeSet::new();
        for slot in slots {
            on_screen.insert(slot.key);
            if let Some(page) = self.notebook_output_pages.get_mut(&slot.key) {
                if page.bounds != slot.visible {
                    let _ = page.host.set_overlay_bounds(&parent, slot.visible);
                    page.bounds = slot.visible;
                }
                if page.hidden_above != slot.hidden_above {
                    let shift = slot.hidden_above / scale;
                    let _ = page.host.evaluate_script(&format!(
                        "document.documentElement.style.setProperty('--shift','-{shift}px')"
                    ));
                    page.hidden_above = slot.hidden_above;
                }
                if !page.shown {
                    let _ = page.host.set_visible(true);
                    page.shown = true;
                }
                page.used = now;
                page.host.pump();
                continue;
            }
            let (_, _, lh, _) = self.viewport_geometry().unwrap_or((0.0, 0.0, 20.0, 9.0));
            let document = output_document(&slot.html, lh / scale, slot.hidden_above / scale);
            match crate::webview::WebviewHost::open_output(&parent, &document, slot.visible) {
                Ok(host) => {
                    self.notebook_output_pages.insert(
                        slot.key,
                        OutputPage {
                            host,
                            bounds: slot.visible,
                            hidden_above: slot.hidden_above,
                            shown: true,
                            used: now,
                        },
                    );
                }
                Err(error) => {
                    crate::app::error_log::record(
                        crate::app::error_log::ErrorSeverity::Low,
                        "notebook.output_page",
                        format!("An HTML output could not be shown as a page: {error}"),
                    );
                    // Its text stays in place.
                    break;
                }
            }
        }
        for (key, page) in &mut self.notebook_output_pages {
            if page.shown && !on_screen.contains(key) {
                let _ = page.host.set_visible(false);
                page.shown = false;
            }
        }
        // Pages of outputs that changed or went away are closed, and the oldest hidden ones
        // past the limit.
        let live: std::collections::BTreeSet<OutputKey> = self
            .documents
            .ids()
            .filter_map(|id| {
                self.documents[id]
                    .notebook
                    .as_deref()
                    .map(|session| (id, session))
            })
            .flat_map(|(id, session)| {
                session.cells.iter().flat_map(move |state| {
                    let blocks = state.blocks();
                    (0..blocks.len()).map(move |block| OutputKey {
                        document: id.0,
                        cell: state.uid,
                        block,
                        revision: state.outputs_revision(),
                    })
                })
            })
            .collect();
        self.notebook_output_pages
            .retain(|key, _| live.contains(key));
        while self.notebook_output_pages.len() > MAX_PAGES {
            let oldest = self
                .notebook_output_pages
                .iter()
                .filter(|(_, page)| !page.shown)
                .min_by_key(|(_, page)| page.used)
                .map(|(key, _)| *key);
            let Some(oldest) = oldest else { break };
            self.notebook_output_pages.remove(&oldest);
        }
    }
}

/// The pages of HTML outputs, by output.
pub(crate) type OutputPages = BTreeMap<OutputKey, OutputPage>;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn output_documents_run_no_scripts_and_load_nothing_from_outside() {
        let page = output_document("<table><tr><td>1</td></tr></table>", 20.0, 0.0);
        assert!(page.contains("script-src 'none'"));
        assert!(page.contains("default-src 'none'"));
        assert!(page.contains("<body><table>"));
        assert!(page.contains("line-height:20px"));
        assert!(output_document("<p>x</p>", 20.0, 35.5).contains("--shift:-35.5px"));
    }

    fn notebook_with_html(dir: &std::path::Path) -> App {
        let path = dir.join("rich.ipynb");
        let notebook = json!({
            "cells": [{
                "cell_type": "code",
                "source": ["df"],
                "metadata": {},
                "execution_count": 1,
                "outputs": [{
                    "output_type": "execute_result",
                    "execution_count": 1,
                    "metadata": {},
                    "data": {
                        "text/plain": "   a\n0  1\n1  2",
                        "text/html": "<table><thead><tr><th></th><th>a</th></tr></thead>\
        <tbody><tr><th>0</th><td>1</td></tr><tr><th>1</th><td>2</td></tr></tbody></table>"
                    }
                }]
            }],
            "metadata": {},
            "nbformat": 4,
            "nbformat_minor": 5
        });
        std::fs::write(&path, notebook.to_string()).unwrap();
        let mut app = App::new_with_options(dir.to_path_buf(), None, true);
        app.viewport_metrics = Some((1200.0, 800.0, 20.0, 9.0));
        app.open_file(path);
        app
    }

    #[test]
    fn html_outputs_on_screen_get_a_slot_over_their_text() {
        let dir = crate::test_support::TempDir::new();
        let mut app = notebook_with_html(dir.path());
        let slots = app.notebook_output_slots();
        assert_eq!(slots.len(), 1, "{slots:?}");
        let slot = &slots[0];
        assert!(slot.html.contains("<table>"));
        assert_eq!(slot.hidden_above, 0.0);
        // The box has one row per line of the output's text.
        assert_eq!(slot.visible[3], 3.0 * 20.0);

        // Scrolled so the box is partly above the view: the slot covers what shows.
        let document = app.active_document();
        let session = app.documents[document].notebook.as_deref_mut().unwrap();
        session.scroll += 50.0;
        let scrolled = app.notebook_output_slots();
        assert_eq!(scrolled[0].hidden_above, 10.0);
        assert_eq!(scrolled[0].visible[3], 50.0);

        // Out of view, or collapsed: no slot.
        let session = app.documents[document].notebook.as_deref_mut().unwrap();
        session.scroll += 500.0;
        assert!(app.notebook_output_slots().is_empty());
        let session = app.documents[document].notebook.as_deref_mut().unwrap();
        session.scroll = 0.0;
        session.cells[0].output_collapsed = true;
        assert!(app.notebook_output_slots().is_empty());
    }
}
