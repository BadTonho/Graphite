use super::*;

impl App {
    /// Draws the complete Graphite workbench frame into `r`, the renderer of the Vitral
    /// `gpu_surface` the workbench is embedded in.
    pub(crate) fn draw_into_renderer(&mut self, r: &mut Renderer) {
        self.reconcile_ai_review();
        self.refresh_debug_inline_values();
        self.resize_terminal();
        let sidebar_width = self.sidebar_layout_width_px();
        let (w, h) = r.size();
        let (lh, cw) = (r.line_height(), r.char_width());
        let sidebar_lh = lh;
        r.set_clear_color(rgb(Theme::color(Theme::BG, 0xffffff)));
        if self.ai_mode.is_some() {
            self.draw_ai_workbench(r, w, h, lh, cw);
            return;
        }
        let (editor_left, editor_right) = self.editor_column(w);
        let editor_width = (editor_right - editor_left).max(0.0);

        let visible = self.visible_lines(r);
        if self.reveal_cursor {
            // Rows that hold code lenses are not available to lines.
            let for_lines = visible
                .saturating_sub(self.lens_rows_in_view(visible))
                .max(1);
            self.keep_cursor_visible(for_lines, w, h, lh, cw);
            self.reveal_cursor = false;
        }
        self.clamp_horizontal_scroll(w, h, lh, cw);
        self.refresh_highlights();

        // Sidebar views share one transform so activity position and side affect
        // Explorer, Source Control and Plugins consistently.
        r.push_translation(
            self.sidebar_translation(w),
            self.activity_bar_vertical_offset(),
        );
        // The native chrome draws the explorer itself, over the side bar's background, leaving
        // the edge the side bar is resized by.
        r.draw_rect(
            ACTIVITY_BAR_WIDTH,
            0.0,
            sidebar_width - ACTIVITY_BAR_WIDTH,
            h,
            rgb(Theme::color(Theme::SIDEBAR, 0xf3f3f3)),
        );

        if self.zen_mode {
            r.draw_rect(0.0, 0.0, w, h, rgb(Theme::color(Theme::BG, 0xffffff)));
        } else {
            // The native chrome shows Extensions itself.
            if !self.plugins_shown() {
                self.draw_plugins_sidebar(r, h, sidebar_lh, cw);
            }
            // The native chrome shows Source Control itself.
            if self.scm.visible && !self.scm_shown() {
                self.draw_scm_sidebar(r, h, sidebar_lh, cw);
            }
            self.draw_plugin_activity_sidebar(r, h, sidebar_lh, cw);
        }
        r.pop_translation();

        let rects = self.group_rectangles(w, h, lh);
        self.draw_editor_groups(r, &rects, lh, cw);
        // Status bar
        r.set_clip(None);
        if let Some(query) = &self.snippet_query {
            let matches: Vec<_> = self
                .snippets
                .iter()
                .filter(|s| s.prefix.starts_with(query) && self.snippet_scope_matches(s))
                .take(6)
                .collect();
            let y = h - lh * (matches.len() as f32 + 1.0);
            r.draw_rect(
                editor_left,
                y,
                editor_width,
                lh * (matches.len() as f32 + 1.0),
                rgb(Theme::color(Theme::SIDEBAR, 0xf3f3f3)),
            );
            r.draw_text(
                &self.tf(
                    "overlay.snippet.prompt",
                    &[
                        ("query", query),
                        ("preedit", &self.editor_groups.active_view().ime_preedit),
                    ],
                ),
                editor_left + PAD,
                y,
                rgb(Theme::color(Theme::TEXT, 0x1e1e1e)),
            );
            for (i, s) in matches.iter().enumerate() {
                r.draw_text(
                    &s.prefix,
                    editor_left + PAD,
                    y + lh * (i as f32 + 1.0),
                    rgb(Theme::color(Theme::TEXT, 0x1e1e1e)),
                );
            }
        }

        if !self.zen_mode && self.view_preferences.panel_visible && self.terminal_visible {
            self.draw_terminal_panel(r, w, h, lh, cw);
            let bounds = self.panel_bounds(w, h, lh);
            let hovered = !self.panel_resize_dragging
                && self.is_over_terminal_resize_handle(self.mouse.x as f32, self.mouse.y as f32);
            if hovered || self.panel_resize_dragging {
                r.draw_rect(
                    bounds.x,
                    bounds.y - 1.5,
                    bounds.width,
                    3.0,
                    rgb(Theme::color(Theme::STATUS, 0x007acc)),
                );
            }
        }
        if self.zen_mode {
            r.draw_rect(0.0, h - lh, w, lh, rgb(Theme::color(Theme::BG, 0xffffff)));
        }
        if !self.zen_mode {
            self.draw_secondary_sidebar(r, w, h, lh, cw);
            self.draw_phase4_overlays(r, w, h, lh);
            self.draw_merge_editor(r, w, h, lh);
            self.draw_multi_diff(r, w, h, lh);
        }
        if self.chat_review_open() {
            self.draw_diff_view(r, w, h, lh);
        }
        if !self.zen_mode && self.view_preferences.primary_sidebar_visible {
            let split = self.sidebar_width_px();
            let hovered =
                !self.sidebar_resize_dragging && (self.mouse.x as f32 - split).abs() <= 4.0;
            r.draw_rect(
                split - 0.5,
                0.0,
                1.0,
                h,
                rgb(Theme::color(0x3f3f46, 0xd0d0d0)),
            );
            if hovered || self.sidebar_resize_dragging {
                r.draw_rect(
                    split - 1.5,
                    0.0,
                    3.0,
                    h,
                    rgb(Theme::color(Theme::STATUS, 0x007acc)),
                );
            }
        }

        self.draw_sash_highlight(r, w, h, lh);
    }

    fn draw_ai_workbench(&mut self, r: &mut Renderer, w: f32, h: f32, lh: f32, cw: f32) {
        let layout = self.ai_layout(w, h, lh);
        if let Some((header, editor)) = layout.file {
            if self.reveal_cursor {
                let visible = (editor.height / lh).max(1.0) as usize;
                self.keep_cursor_visible(visible, w, h, lh, cw);
                self.reveal_cursor = false;
            }
            self.clamp_horizontal_scroll(w, h, lh, cw);
            self.draw_editor_groups(r, &[editor], lh, cw);
            self.draw_ai_file_header(r, header, lh);
        }
        if self.terminal_visible {
            self.draw_terminal_panel(r, w, h, lh, cw);
        }
        if self.diff_view.is_some() {
            self.draw_diff_view(r, w, h, lh);
        }
        self.draw_ai_review_tabs(r, &layout, lh);
        r.set_clip(Some([0.0, h - lh, w, h]));
        r.draw_text(
            &self.status,
            PAD,
            h - lh,
            rgb(Theme::color(Theme::DIM, 0x858585)),
        );
        r.set_clip(None);
    }
}
