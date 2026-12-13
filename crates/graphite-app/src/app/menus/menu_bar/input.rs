//! Pointer and keyboard input of the title bar and its menus.

use super::*;

impl App {
    pub(crate) fn top_menu_height(&self) -> f32 {
        // The native chrome's title bar is outside the workbench surface.
        0.0
    }

    pub(super) fn full_titlebar_height(&self) -> f32 {
        self.font_size * self.sidebar_scale_factor * 2.1
    }

    pub(super) fn mode_button_rect(&self, mut slot: MenuItemRectLike) -> MenuItemRectLike {
        let height = self.full_titlebar_height();
        let inset = (3.0 * self.sidebar_scale_factor).min(height * 0.5);
        slot.y = inset;
        slot.height = height - 2.0 * inset;
        slot
    }

    /// The title bar layout for a bar `height` pixels tall.
    pub(super) fn titlebar_layout_with_height(
        &self,
        width: f32,
        char_width: f32,
        height: f32,
    ) -> TitlebarLayout {
        let scale = self.sidebar_scale_factor.max(0.5);
        let localized_widths = WorkbenchMenu::ALL.map(|menu| {
            self.t(menu.label_key()).chars().count() as f32 * char_width
                + MENU_HORIZONTAL_PADDING * 2.0 * scale
        });
        let update_button_width = self.titlebar_update_button().map_or(0.0, |btn| {
            btn.label.chars().count() as f32 * char_width + 16.0 * scale
        });
        let return_button_width = if self.can_return_to_review() {
            self.t("command.graphite.workbench.returnToReview")
                .chars()
                .count() as f32
                * char_width
                + 16.0 * scale
        } else {
            0.0
        };
        TitlebarLayout::new(
            width,
            height,
            char_width,
            scale,
            localized_widths,
            update_button_width,
            return_button_width,
        )
    }

    pub(crate) fn close_workbench_menu(&mut self) {
        self.run_breakpoint_submenu = false;
        self.go_submenu = None;
    }

    pub(crate) fn dismiss_workbench_menu(&mut self) {
        self.close_workbench_menu();
    }

    pub(crate) fn can_navigate_history(&self, direction: isize) -> bool {
        let Some(index) = self.navigation_history_index else {
            return false;
        };
        if direction < 0 {
            (0..index).rev().any(|candidate| {
                self.documents
                    .resolve(self.navigation_history[candidate].0)
                    .is_some()
            })
        } else {
            ((index + 1)..self.navigation_history.len()).any(|candidate| {
                self.documents
                    .resolve(self.navigation_history[candidate].0)
                    .is_some()
            })
        }
    }
}
