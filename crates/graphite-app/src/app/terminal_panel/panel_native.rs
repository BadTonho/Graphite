//! The bottom panel as the native chrome shows it: Graphite's drawing of the panel's header and
//! of the Problems and Output lists, with the tabs, the toolbar buttons and the problems marked
//! for the keyboard and assistive technology. The terminals stay on the workbench surface, so
//! while they show only the header is native.

use super::editor_groups::GroupRect;
use super::terminal_drawing::{
    PanelBody, TerminalHeaderTab, TerminalToolbarAction, TERMINAL_HEADER_HEIGHT,
};
use super::*;
use crate::app::menus::menu_bar::ChromeRect;
use crate::app::navigation::explorer_view::RESIZE_GRIP;
use crate::app::window::paint::{DrawList, Paint, PaintRegion, PaintedView, RegionRole};

impl App {
    fn toolbar_action_label(&self, action: TerminalToolbarAction) -> String {
        let key = match action {
            TerminalToolbarAction::SelectSession(index) => {
                return self.terminal_names.get(index).cloned().unwrap_or_default();
            }
            TerminalToolbarAction::PrevSessionTabs => "terminal.action.previous_sessions",
            TerminalToolbarAction::NextSessionTabs => "terminal.action.next_sessions",
            TerminalToolbarAction::CycleProfile => "terminal.action.profile",
            TerminalToolbarAction::NewTerminal => "terminal.menu.new_terminal",
            TerminalToolbarAction::SplitTerminal => "terminal.menu.split_terminal",
            TerminalToolbarAction::KillTerminal => "terminal.menu.kill_terminal",
            TerminalToolbarAction::MoreActions => "terminal.action.more",
            TerminalToolbarAction::ToggleMaximize => "terminal.action.maximize",
            TerminalToolbarAction::ClosePanel => "terminal.action.close_panel",
        };
        self.t(key).to_owned()
    }

    /// Marks the panel's tabs, toolbar buttons and problems.
    fn panel_regions(&self, paint: &mut impl Paint, bounds: &GroupRect, lh: f32, cw: f32) {
        let layout = self.terminal_header_layout(bounds.x, bounds.y, bounds.width, cw);
        let shown = if self.terminal_problems {
            TerminalHeaderTab::Problems
        } else {
            TerminalHeaderTab::Terminal
        };
        let mut add = |x: f32, y: f32, width: f32, height: f32, role, label: String| {
            paint.region(PaintRegion {
                x,
                y,
                width,
                height,
                role,
                label,
            });
        };
        for tab in &layout.tabs {
            add(
                tab.x,
                tab.y,
                tab.w,
                tab.h,
                RegionRole::Tab {
                    selected: tab.item == shown,
                },
                self.header_tab_label(tab.item).to_owned(),
            );
        }
        if let Some(overflow) = layout.overflow {
            add(
                overflow.x,
                overflow.y,
                overflow.w,
                overflow.h,
                RegionRole::Button,
                self.t("terminal.action.hidden_tabs").to_owned(),
            );
        }
        for action in &layout.actions {
            let shell = action.x == layout.shell_rect.x && action.w == layout.shell_rect.w;
            let label = if shell {
                self.tf("terminal.shell", &[("name", &layout.shell_label)])
            } else {
                self.toolbar_action_label(action.item)
            };
            let role = match action.item {
                TerminalToolbarAction::SelectSession(index) => RegionRole::Tab {
                    selected: index == self.active_terminal,
                },
                _ => RegionRole::Button,
            };
            add(action.x, action.y, action.w, action.h, role, label);
        }
        if self.panel_body() == PanelBody::Problems {
            let body_top = bounds.y + TERMINAL_HEADER_HEIGHT + 4.0;
            let body_height = (bounds.height - TERMINAL_HEADER_HEIGHT - 4.0).max(0.0);
            let visible = (body_height / lh).max(0.0) as usize;
            for (index, line) in self.problem_lines().into_iter().take(visible).enumerate() {
                add(
                    bounds.x,
                    body_top + lh * index as f32,
                    bounds.width,
                    lh,
                    RegionRole::Row { selected: false },
                    line,
                );
            }
        }
    }

    /// The bottom panel for the native chrome, while it is on screen: its header, and its body
    /// too unless the terminals show there.
    pub(crate) fn bottom_panel_view(&self) -> Option<PaintedView> {
        // The debugger, Test Explorer and ports panel cover the bottom panel while one is open.
        if !self.panel_shown() || self.phase6_panel_view_shown() {
            return None;
        }
        let (width, height, lh, cw) = self.viewport_geometry()?;
        let scale = self.sidebar_scale_factor.max(0.5);
        let bounds = self.panel_bounds(width, height, lh);
        // The top edge the panel is resized by stays with the workbench.
        let top = bounds.y + RESIZE_GRIP;
        let view_height = match self.panel_body() {
            PanelBody::Terminals => TERMINAL_HEADER_HEIGHT - RESIZE_GRIP,
            _ => bounds.height - RESIZE_GRIP,
        };
        if bounds.width <= 0.0 || view_height <= 0.0 {
            return None;
        }
        let mut list = DrawList::new((bounds.x, top), (width, height), lh, cw);
        self.draw_panel_chrome(&mut list, &bounds, lh, cw);
        self.panel_regions(&mut list, &bounds, lh, cw);
        Some(PaintedView {
            rect: ChromeRect::from_physical((bounds.x, top, bounds.width, view_height), scale),
            scale,
            list,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    fn app() -> (App, TempDir) {
        let dir = TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 2.0;
        app.viewport_metrics = Some((2000.0, 1200.0, 40.0, 18.0));
        app.view_preferences.panel_visible = true;
        app.terminal_visible = true;
        (app, dir)
    }

    fn labels(view: &PaintedView) -> Vec<&str> {
        view.list
            .regions
            .iter()
            .map(|region| region.label.as_str())
            .collect()
    }

    #[test]
    fn the_panel_header_names_its_tabs_and_buttons() {
        let (app, _dir) = app();
        let view = app.bottom_panel_view().expect("the panel is shown");
        let labels = labels(&view);
        assert!(labels.contains(&app.t("terminal.tab.problems")));
        assert!(labels.contains(&app.t("terminal.menu.new_terminal")));
        assert!(labels.contains(&app.t("terminal.action.close_panel")));
        let terminal = view
            .list
            .regions
            .iter()
            .find(|region| region.label == app.t("terminal.tab.terminal"))
            .expect("the Terminal tab");
        assert_eq!(terminal.role, RegionRole::Tab { selected: true });
        assert!(view.list.regions.iter().all(|region| region.y >= -1.0));
    }

    #[test]
    fn the_problems_body_lists_each_problem_while_terminals_keep_only_the_header() {
        let (mut app, _dir) = app();
        app.task_output = vec!["Compiling graphite".into()];
        let output = app.bottom_panel_view().unwrap();
        assert!(output.list.texts().contains(&"Compiling graphite"));
        assert!(output.rect.height > TERMINAL_HEADER_HEIGHT);

        app.task_output.clear();
        app.terminal_problems = true;
        let problems = app.bottom_panel_view().unwrap();
        assert!(problems
            .list
            .texts()
            .contains(&app.t("terminal.no_diagnostics")));
        let problems_tab = problems
            .list
            .regions
            .iter()
            .find(|region| region.label == app.t("terminal.tab.problems"))
            .unwrap();
        assert_eq!(problems_tab.role, RegionRole::Tab { selected: true });

        app.terminal_visible = false;
        assert!(app.bottom_panel_view().is_none());
    }
}
