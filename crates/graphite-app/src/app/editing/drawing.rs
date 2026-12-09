use super::*;

impl App {
    pub(crate) fn draw(&mut self) {
        let Some(mut gpu) = self.gpu.take() else {
            return;
        };
        self.draw_into_renderer(&mut gpu.renderer);
        let (w, h) = gpu.renderer.size();
        let lh = gpu.renderer.line_height();
        gpu.accessibility
            .update_if_active(|| self.grouped_accessibility_tree(w, h, lh));
        Self::present_workbench_frame(&mut gpu);
        self.gpu = Some(gpu);
    }

    /// Draws the complete Graphite workbench frame into `r` without touching the swapchain or
    /// window handle. Shared by the legacy `winit` loop and the Vitral `gpu_surface` host.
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
        if self.vitral_chrome_active
            && !self.zen_mode
            && self.view_preferences.primary_sidebar_visible
            && !self.plugins.visible
        {
            r.draw_rect(
                ACTIVITY_BAR_WIDTH,
                0.0,
                sidebar_width - ACTIVITY_BAR_WIDTH,
                h,
                rgb(Theme::color(Theme::SIDEBAR, 0xf3f3f3)),
            );
        }
        // Sidebar
        if !self.zen_mode
            && self.view_preferences.primary_sidebar_visible
            && !self.plugins.visible
            && !self.vitral_chrome_active
        {
            r.draw_rect(
                ACTIVITY_BAR_WIDTH,
                0.0,
                sidebar_width - ACTIVITY_BAR_WIDTH,
                h,
                rgb(Theme::color(Theme::SIDEBAR, 0xf3f3f3)),
            );
            r.draw_text(
                &if self.tree.roots().len() > 1 {
                    self.t("workspace.multi_root_title").to_uppercase()
                } else {
                    self.tree.root_name().to_uppercase()
                },
                ACTIVITY_BAR_WIDTH + PAD,
                lh * 0.25,
                rgb(Theme::color(Theme::DIM, 0x616161)),
            );
            let inline_insert = self
                .explorer_inline_prompt_active()
                .then(|| self.explorer_inline_insert_index())
                .flatten();
            let draw_inline_new_row = |r: &mut Renderer, visual_i: usize, depth: usize| {
                let Some(prompt) = &self.explorer_prompt else {
                    return;
                };
                let y = sidebar_lh * 1.5 + visual_i as f32 * sidebar_lh;
                if y > h {
                    return;
                }
                let indent = ACTIVITY_BAR_WIDTH + PAD + depth as f32 * cw * 2.0;
                let chevron_slot = cw * 1.8;
                let icon_slot = sidebar_lh;
                let icon_size = (sidebar_lh * 0.85).round();
                let icon_x = indent + chevron_slot;
                let is_folder = prompt.kind
                    == crate::app::navigation::explorer_files::ExplorerPromptKind::NewFolder;
                let icon = crate::icon_theme::for_entry(&prompt.value, is_folder, false, false);
                crate::icon_theme::draw(
                    r,
                    &icon,
                    icon_x + (icon_slot - icon_size) * 0.5,
                    y + (sidebar_lh - icon_size) * 0.5,
                    icon_size,
                    |color| color,
                );
                let box_x = icon_x + icon_slot + 2.0;
                let box_w = (sidebar_width - 8.0 - box_x).max(40.0);
                self.draw_explorer_inline_input(r, box_x, y, box_w, sidebar_lh, cw, &prompt.value);
            };

            if let Some((0, depth)) = inline_insert {
                if self.explorer_scroll == 0 {
                    draw_inline_new_row(r, 0, depth);
                }
            }
            for (raw_i, row) in self.tree.rows.iter().enumerate() {
                let shifted_i = match inline_insert {
                    Some((insert_idx, _)) if raw_i >= insert_idx => raw_i + 1,
                    _ => raw_i,
                };
                if shifted_i < self.explorer_scroll {
                    continue;
                }
                let i = shifted_i - self.explorer_scroll;
                let y = sidebar_lh * 1.5 + i as f32 * sidebar_lh;
                if y > h {
                    break;
                }
                let is_open = row.entry.path.as_path()
                    == self.documents[self.active_document()]
                        .buffer
                        .path()
                        .unwrap_or(std::path::Path::new(""));
                let is_selected = self.explorer_focused
                    && self.explorer_selected.as_deref() == Some(row.entry.path.as_path());
                if is_open || is_selected {
                    r.draw_rect(
                        ACTIVITY_BAR_WIDTH,
                        y,
                        sidebar_width - ACTIVITY_BAR_WIDTH,
                        sidebar_lh,
                        rgb(Theme::color(Theme::ACTIVE_ROW, 0xd6ebff)),
                    );
                }
                let indent = ACTIVITY_BAR_WIDTH + PAD + row.depth as f32 * cw * 2.0;
                let chevron_slot = cw * 1.8;
                let icon_slot = sidebar_lh;
                let icon_size = (sidebar_lh * 0.85).round();
                let chevron_size = (sidebar_lh * 0.72).round();
                if row.entry.is_dir && !crate::icon_theme::hides_explorer_arrows() {
                    let chevron = if row.expanded {
                        crate::file_icons::CHEVRON_DOWN
                    } else {
                        crate::file_icons::CHEVRON_RIGHT
                    };
                    r.draw_icon(
                        chevron,
                        indent + (chevron_slot - chevron_size) * 0.5,
                        y + (sidebar_lh - chevron_size) * 0.5,
                        chevron_size,
                        rgb(Theme::color(Theme::DIM, 0x616161)),
                    );
                }
                let icon_x = indent + chevron_slot;
                crate::icon_theme::draw(
                    r,
                    &row.icon,
                    icon_x + (icon_slot - icon_size) * 0.5,
                    y + (sidebar_lh - icon_size) * 0.5,
                    icon_size,
                    |color| color,
                );
                if self.explorer_inline_prompt_active()
                    && self.explorer_inline_rename_match(&row.entry.path)
                {
                    if let Some(prompt) = &self.explorer_prompt {
                        let box_x = icon_x + icon_slot + 2.0;
                        let box_w = (sidebar_width - 8.0 - box_x).max(40.0);
                        self.draw_explorer_inline_input(
                            r,
                            box_x,
                            y,
                            box_w,
                            sidebar_lh,
                            cw,
                            &prompt.value,
                        );
                    }
                } else {
                    r.draw_text(
                        &row.entry.name,
                        icon_x + icon_slot + 4.0,
                        y,
                        rgb(Theme::color(Theme::TEXT, 0x1e1e1e)),
                    );
                }
                if let Some((insert_idx, depth)) = inline_insert {
                    if raw_i + 1 == insert_idx && insert_idx >= self.explorer_scroll {
                        draw_inline_new_row(r, insert_idx - self.explorer_scroll, depth);
                    }
                }
            }
            self.draw_virtual_explorer_rows(r, sidebar_lh, cw, h);
            if !self.scm.visible {
                let total = self.explorer_row_count();
                let list_top = sidebar_lh * 1.5;
                let list_height = (h - lh - list_top).max(0.0);
                let visible = ((list_height / sidebar_lh).floor() as usize).max(1);
                if total > visible && list_height > 0.0 {
                    let thumb_h = ((visible as f32 / total as f32) * list_height)
                        .max(18.0)
                        .min(list_height);
                    let max_scroll = total.saturating_sub(1).max(1) as f32;
                    let ratio = (self.explorer_scroll as f32 / max_scroll).clamp(0.0, 1.0);
                    let thumb_y = list_top + ratio * (list_height - thumb_h);
                    r.draw_rect(
                        sidebar_width - 5.0,
                        thumb_y,
                        3.0,
                        thumb_h,
                        rgb(Theme::color(Theme::DIM, 0x616161)),
                    );
                }
            }
        }
        if self.zen_mode {
            r.draw_rect(0.0, 0.0, w, h, rgb(Theme::color(Theme::BG, 0xffffff)));
        } else {
            // The native chrome shows Extensions itself.
            if !(self.vitral_chrome_active && self.plugins_shown()) {
                self.draw_plugins_sidebar(r, h, sidebar_lh, cw);
            }
            // The native chrome shows Source Control itself.
            if self.scm.visible && !(self.vitral_chrome_active && self.scm_shown()) {
                self.draw_scm_sidebar(r, h, sidebar_lh, cw);
            }
            self.draw_plugin_activity_sidebar(r, h, sidebar_lh, cw);
        }
        r.pop_translation();

        let rects = self.group_rectangles(w, h, lh);
        self.draw_editor_groups(r, &rects, lh, cw);
        let focused_rect = self.focused_group_rect(w, h, lh);
        let text_x = self.text_origin_x(focused_rect, cw);
        let (cur_line, cur_col) = self.editor().cursor_line_col();
        // Status bar
        r.set_clip(None);
        if !self.vitral_chrome_active {
            self.draw_quick_input(r, w, lh, cw);
        }
        // The native chrome shows the find bar and the project search itself.
        if let Some(search) = self
            .local_search
            .as_ref()
            .filter(|_| !self.vitral_chrome_active)
        {
            let height = if search.replace { lh * 3.5 } else { lh * 2.5 };
            let y = h - lh - height;
            r.draw_rect(
                editor_left,
                y,
                editor_width,
                height,
                rgb(Theme::color(Theme::SIDEBAR, 0xf3f3f3)),
            );
            let preedit = if search.edit_replacement {
                ""
            } else {
                &self.editor_groups.active_view().ime_preedit
            };
            let label = format!(
                "{} {}",
                if search.edit_replacement { " " } else { ">" },
                self.tf(
                    "overlay.find.prompt",
                    &[
                        ("query", &search.query),
                        ("preedit", &preedit),
                        ("message", &search.message),
                    ],
                )
            );
            r.draw_text(
                &label,
                editor_left + PAD,
                y + PAD,
                rgb(Theme::color(Theme::TEXT, 0x1e1e1e)),
            );
            if search.replace {
                let preedit = if search.edit_replacement {
                    &self.editor_groups.active_view().ime_preedit
                } else {
                    ""
                };
                let replacement = format!(
                    "{} {}",
                    if search.edit_replacement { ">" } else { " " },
                    self.tf(
                        "overlay.find.replace",
                        &[("replacement", &search.replacement), ("preedit", &preedit),],
                    )
                );
                r.draw_text(
                    &replacement,
                    editor_left + PAD,
                    y + lh + PAD,
                    rgb(Theme::color(Theme::TEXT, 0x1e1e1e)),
                );
            }
            let on = self.t("common.on");
            let off = self.t("common.off");
            let opts = self.tf(
                "overlay.find.options",
                &[
                    ("regex", &if search.options.regex { on } else { off }),
                    (
                        "case",
                        &if search.options.case_sensitive {
                            on
                        } else {
                            off
                        },
                    ),
                    ("word", &if search.options.whole_word { on } else { off }),
                    (
                        "preserve",
                        &if search.options.preserve_case {
                            on
                        } else {
                            off
                        },
                    ),
                    ("selection", &if search.scope.is_some() { on } else { off }),
                ],
            );
            r.draw_text(
                &opts,
                editor_left + PAD,
                y + height - lh,
                rgb(Theme::color(Theme::TEXT, 0x1e1e1e)),
            );
        }
        if let Some(query) = self
            .search_query
            .as_ref()
            .filter(|_| !self.vitral_chrome_active)
        {
            let label = self.tf(
                "overlay.project_search.prompt",
                &[
                    ("query", query),
                    ("preedit", &self.editor_groups.active_view().ime_preedit),
                    ("count", &self.search_results.len()),
                ],
            );
            let flags = self.search_filters.flags_label();
            let label = if flags.is_empty() {
                label
            } else {
                format!("{label}  [{flags}]")
            };
            let replacement_row = self.search_replacement.is_some();
            let details_rows = if self.search_filters.details {
                2.0
            } else {
                0.0
            };
            // Rows above the results: replacement and filter fields when shown.
            let rows_above = replacement_row as u8 as f32 + details_rows;
            let height = lh * (self.search_results.len().min(6) as f32 + 1.2 + rows_above);
            r.draw_rect(
                editor_left,
                h - lh - height,
                editor_width,
                height,
                rgb(Theme::color(Theme::SIDEBAR, 0xf3f3f3)),
            );
            r.draw_text(
                &label,
                editor_left + PAD,
                h - lh - height + PAD,
                rgb(Theme::color(Theme::TEXT, 0x1e1e1e)),
            );
            if let Some(replacement) = &self.search_replacement {
                let replacement_label = self.tf(
                    "overlay.project_search.replace_prompt",
                    &[("replacement", replacement)],
                );
                r.draw_text(
                    &replacement_label,
                    editor_left + PAD,
                    h - lh - height + PAD + lh,
                    rgb(Theme::color(Theme::TEXT, 0x1e1e1e)),
                );
            }
            if self.search_filters.details {
                let include = self.tf(
                    "overlay.project_search.include",
                    &[("filter", &self.search_filters.include)],
                );
                let exclude = self.tf(
                    "overlay.project_search.exclude",
                    &[("filter", &self.search_filters.exclude)],
                );
                let base = h - lh - height + PAD + lh * (1.0 + replacement_row as u8 as f32);
                r.draw_text(
                    &include,
                    editor_left + PAD,
                    base,
                    rgb(Theme::color(Theme::TEXT, 0x1e1e1e)),
                );
                r.draw_text(
                    &exclude,
                    editor_left + PAD,
                    base + lh,
                    rgb(Theme::color(Theme::TEXT, 0x1e1e1e)),
                );
            }
            let start = self
                .search_index
                .saturating_sub(5)
                .min(self.search_results.len().saturating_sub(6));
            for (visible_i, (i, hit)) in self
                .search_results
                .iter()
                .enumerate()
                .skip(start)
                .take(6)
                .enumerate()
            {
                let y = h - lh - height + lh * (visible_i as f32 + 1.0 + rows_above);
                if i == self.search_index {
                    r.draw_rect(
                        editor_left,
                        y,
                        editor_width,
                        lh,
                        rgb(Theme::color(Theme::ACTIVE_ROW, 0xd6ebff)),
                    );
                }
                let relative_path = self.tree.relative_path(&hit.path);
                let rel = relative_path.display();
                let row = format!("{}:{}  {}", rel, hit.line + 1, hit.text);
                r.draw_text(
                    &row,
                    editor_left + PAD,
                    y,
                    rgb(Theme::color(Theme::TEXT, 0x1e1e1e)),
                );
            }
        }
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

        if !self.completion_items.is_empty() {
            let visible_items = self
                .completion_items
                .iter()
                .take(7)
                .enumerate()
                .collect::<Vec<_>>();
            let box_height = lh * visible_items.len() as f32;
            let y = (focused_rect.y
                + lh * ((cur_line.saturating_sub(self.editor_groups.active_view_mut().scroll_line)
                    + self.lens_rows_before(cur_line)) as f32
                    + 1.5)
                + 2.0)
                .min(focused_rect.y + focused_rect.height - box_height);
            let x = (text_x + cur_col as f32 * cw).min(focused_rect.x + focused_rect.width - 300.0);
            r.draw_rect(
                x,
                y,
                300.0,
                box_height,
                rgb(Theme::color(Theme::SIDEBAR, 0xf3f3f3)),
            );
            for (i, item) in visible_items {
                let row_y = y + i as f32 * lh;
                if i == self.completion_index {
                    r.draw_rect(
                        x,
                        row_y,
                        300.0,
                        lh,
                        rgb(Theme::color(Theme::ACTIVE_ROW, 0xd6ebff)),
                    );
                }
                r.draw_text(
                    &item.label,
                    x + PAD,
                    row_y,
                    rgb(Theme::color(Theme::TEXT, 0x1e1e1e)),
                );
            }
        }
        // The native chrome shows the hover itself.
        if !self.vitral_chrome_active {
            self.draw_hover_box(r, w, h, lh, cw);
        }
        if self.quick_fix_visible {
            let items = self
                .quick_fix_actions
                .iter()
                .take(6)
                .enumerate()
                .collect::<Vec<_>>();
            let lines = items.len().max(1);
            let box_h = lh * (lines as f32 + 1.0);
            let y = (focused_rect.y + lh * 1.6).min(focused_rect.y + focused_rect.height - box_h);
            let x = (text_x + PAD).min(focused_rect.x + focused_rect.width - 360.0);
            r.draw_rect(
                x,
                y,
                360.0,
                box_h,
                rgb(Theme::color(Theme::SIDEBAR, 0xf3f3f3)),
            );
            r.draw_text(
                self.t("overlay.quick_fix.title"),
                x + PAD,
                y,
                rgb(Theme::color(Theme::TEXT, 0x1e1e1e)),
            );
            if items.is_empty() {
                r.draw_text(
                    self.t("overlay.quick_fix.empty"),
                    x + PAD,
                    y + lh,
                    rgb(Theme::color(Theme::DIM, 0x858585)),
                );
            }
            for (index, action) in items {
                let title = match action {
                    lsp_types::CodeActionOrCommand::CodeAction(action) => action.title.as_str(),
                    lsp_types::CodeActionOrCommand::Command(command) => command.title.as_str(),
                };
                let row_y = y + lh * (index as f32 + 1.0);
                if index == self.quick_fix_index {
                    r.draw_rect(
                        x,
                        row_y,
                        360.0,
                        lh,
                        rgb(Theme::color(Theme::ACTIVE_ROW, 0xd6ebff)),
                    );
                }
                r.draw_text(
                    title,
                    x + PAD,
                    row_y,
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
            self.draw_phase6_overlays(r, w, h, lh);
            self.draw_merge_editor(r, w, h, lh);
            self.draw_multi_diff(r, w, h, lh);
            self.draw_chat_overlays(r, w, h, lh);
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

        if !self.zen_mode {
            // The native chrome draws the bar and opens its menus, from the pointer and from
            // the keyboard, itself.
            if !self.vitral_chrome_active {
                self.draw_activity_bar(r, h);
            }
        }

        if self.view_preferences.status_bar_visible && !self.zen_mode && !self.vitral_chrome_active
        {
            r.draw_rect(
                0.0,
                h - lh,
                w,
                lh,
                rgb(Theme::color(Theme::STATUS, 0x005a9e)),
            );
            let prefix = self.status_bar_prefix();
            r.draw_text(&prefix, 0.0, h - lh, rgb(0xffffff));
            let mut status_x = prefix.chars().count() as f32 * cw;
            for (_, label) in self.status_bar_segments() {
                status_x += cw * 3.0;
                r.draw_text(&label, status_x, h - lh, rgb(0xffffff));
                status_x += label.chars().count() as f32 * cw;
            }
        }

        // The native chrome shows the menus, hover cards, title bar prompts and dialogs itself.
        if !self.vitral_chrome_active {
            self.draw_terminal_toolbar_menu(r);
            self.draw_explorer_context_menu(r);
            self.draw_plugin_context_menu(r);
            self.draw_bar_drag_preview(r);
            self.draw_scm_tooltip(r);
            self.draw_scm_graph_menu(r);
            self.draw_scm_more_menu(r);
            self.draw_workbench_menu(r);
            self.draw_help_modal(r);
        }
        // The native chrome shows the Settings editor itself.
        if !self.vitral_chrome_active {
            self.draw_settings_editor(r);
        }
        if !self.vitral_chrome_active {
            self.draw_unsaved_modal(r);
        }
        self.draw_sash_highlight(r, w, h, lh);
        // The native chrome shows the notices itself.
        if !self.vitral_chrome_active {
            self.draw_error_notification(r);
            self.draw_workspace_trust_banner(r);
        }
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
        self.draw_chat_overlays(r, w, h, lh);
        r.set_clip(Some([0.0, h - lh, w, h]));
        r.draw_text(
            &self.status,
            PAD,
            h - lh,
            rgb(Theme::color(Theme::DIM, 0x858585)),
        );
        r.set_clip(None);
        if !self.vitral_chrome_active {
            self.draw_quick_input(r, w, lh, cw);
            self.draw_terminal_toolbar_menu(r);
            self.draw_workbench_menu(r);
            self.draw_help_modal(r);
            self.draw_unsaved_modal(r);
        }
        if !self.vitral_chrome_active {
            self.draw_error_notification(r);
            self.draw_workspace_trust_banner(r);
        }
    }

    fn present_workbench_frame(gpu: &mut crate::Gpu) {
        let r = &mut gpu.renderer;
        r.set_clear_color(rgb(Theme::color(Theme::BG, 0xffffff)));
        r.present();
        // A full glyph or image atlas was emptied: the next frame shows what this one left out.
        if r.take_redraw_request() {
            gpu.window.request_redraw();
        }
    }
}
