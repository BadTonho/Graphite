use super::*;
use crate::app::editor_groups::GroupRect;
use crate::app::menus::menu_bar::ChromeRect;
use crate::app::navigation::explorer_view::RESIZE_GRIP;
use crate::app::paint::{DrawList, Paint, PaintRegion, PaintedView, RegionRole};
use crate::test_explorer::{TestItem, TestState};

const PANEL_LINES: usize = 9;

impl App {
    pub(crate) fn phase6_panel_visible(&self) -> bool {
        self.debug_panel_visible || self.tests_visible || self.ports_visible
    }

    pub(crate) fn phase6_panel_click(
        &mut self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        line_height: f32,
    ) -> bool {
        if !self.view_preferences.panel_visible || !self.phase6_panel_visible() {
            return false;
        }
        let bounds = self.panel_bounds(width, height, line_height);
        if x < bounds.x
            || x >= bounds.x + bounds.width
            || y < bounds.y
            || y >= bounds.y + bounds.height
        {
            return false;
        }
        self.debug_input_focused =
            self.debug_panel_visible && y >= bounds.y + bounds.height - line_height * 1.8;
        if self.debug_panel_visible {
            let geometry = super::debug_panel::DebugPanelGeometry::new(&bounds, line_height);
            let char_width = self
                .viewport_geometry()
                .map_or(8.0, |(_, _, _, char_width)| char_width);
            self.debug_panel_click(&geometry, x, y, char_width);
            return true;
        }
        if self.tests_visible {
            let row = ((y - bounds.y - line_height) / line_height)
                .floor()
                .max(0.0) as usize;
            if let Some(item) = test_items(
                &self
                    .test_explorer
                    .controllers
                    .values()
                    .flat_map(|controller| controller.roots.iter())
                    .cloned()
                    .collect::<Vec<_>>(),
            )
            .get(row)
            {
                self.test_explorer.selected = Some(item.1.id.clone());
                return true;
            }
        }
        if self.ports_visible {
            let row = ((y - bounds.y - line_height) / line_height)
                .floor()
                .max(0.0) as usize;
            if let Some(port) = self.ports.listeners.get(row) {
                self.selected_port_process = Some(port.process_id);
                self.status = format!(
                    "{}:{} · process {}",
                    port.address, port.port, port.process_id
                );
                return true;
            }
        }
        let _ = (x, width);
        true
    }

    /// The tests the Test Explorer lists, with their depth, in order.
    fn listed_tests(&self) -> Vec<(usize, TestItem)> {
        let roots = self
            .test_explorer
            .controllers
            .values()
            .flat_map(|controller| controller.roots.iter().cloned())
            .collect::<Vec<_>>();
        test_items(&roots)
    }

    /// Marks the rows of the Test Explorer and of the ports list.
    fn phase6_regions(&self, paint: &mut impl Paint, bounds: &GroupRect, line_height: f32) {
        let mut row = |index: usize, selected: bool, label: String| {
            paint.region(PaintRegion {
                x: bounds.x,
                y: bounds.y + line_height * (index as f32 + 1.0),
                width: bounds.width,
                height: line_height,
                role: RegionRole::Row { selected },
                label,
            });
        };
        if self.debug_panel_visible {
            return;
        }
        if self.tests_visible {
            for (index, (_, item)) in self
                .listed_tests()
                .into_iter()
                .take(PANEL_LINES - 2)
                .enumerate()
            {
                let selected = self.test_explorer.selected.as_deref() == Some(item.id.as_str());
                row(
                    index,
                    selected,
                    format!("{} {}", test_state_glyph(&item.state), item.label),
                );
            }
        } else {
            for (index, port) in self
                .ports
                .listeners
                .iter()
                .take(PANEL_LINES - 2)
                .enumerate()
            {
                row(
                    index,
                    self.selected_port_process == Some(port.process_id),
                    format!("{}:{} · {}", port.address, port.port, port.process_id),
                );
            }
        }
    }

    /// Whether the debugger, Test Explorer or ports panel is on screen.
    pub(crate) fn phase6_panel_view_shown(&self) -> bool {
        !self.zen_mode && self.view_preferences.panel_visible && self.phase6_panel_visible()
    }

    /// The debugger, Test Explorer or ports panel for the native chrome, while one is open.
    pub(crate) fn phase6_panel_view(&self) -> Option<PaintedView> {
        if !self.phase6_panel_view_shown() {
            return None;
        }
        let (width, height, lh, cw) = self.viewport_geometry()?;
        let scale = self.sidebar_scale_factor.max(0.5);
        let bounds = self.panel_bounds(width, height, lh);
        // The top edge the panel is resized by stays with the workbench.
        let top = bounds.y + RESIZE_GRIP;
        if bounds.width <= 0.0 || bounds.height <= RESIZE_GRIP {
            return None;
        }
        let mut list = DrawList::new((bounds.x, top), (width, height), lh, cw);
        self.draw_phase6_panel(&mut list, width, height, lh);
        self.phase6_regions(&mut list, &bounds, lh);
        Some(PaintedView {
            rect: ChromeRect::from_physical(
                (bounds.x, top, bounds.width, bounds.height - RESIZE_GRIP),
                scale,
            ),
            scale,
            list,
        })
    }

    pub(crate) fn draw_phase6_overlays(
        &self,
        r: &mut Renderer,
        width: f32,
        height: f32,
        line_height: f32,
    ) {
        // The native chrome shows the panel itself.
        if !self.vitral_chrome_active {
            self.draw_phase6_panel(r, width, height, line_height);
        }
    }

    fn draw_phase6_panel(&self, r: &mut impl Paint, width: f32, height: f32, line_height: f32) {
        if !self.view_preferences.panel_visible || !self.phase6_panel_visible() {
            return;
        }
        let bounds = self.panel_bounds(width, height, line_height);
        let top = bounds.y;
        r.set_clip(None);
        r.draw_rect(
            bounds.x,
            top,
            bounds.width,
            bounds.height,
            rgb(Theme::color(Theme::SIDEBAR, 0xf3f3f3)),
        );
        let heading = if self.debug_panel_visible {
            format!(
                "Debug · {} · F5 Continue · F10 Over · F11 Into · Shift+F5 Stop · Enter evaluate · Ctrl+Enter watch",
                debug_state_label(&self.debug.state)
            )
        } else if self.tests_visible {
            format!(
                "Test Explorer · Enter Run · Esc Close · {} controller(s)",
                self.test_explorer.controllers.len()
            )
        } else {
            format!(
                "Local Ports · Ctrl+Shift+P → Refresh Local Ports · {} listener(s)",
                self.ports.listeners.len()
            )
        };
        r.draw_text(
            &heading,
            bounds.x + PAD,
            top + PAD * 0.3,
            rgb(Theme::color(Theme::TEXT, 0x1e1e1e)),
        );
        if self.debug_panel_visible {
            self.draw_debug_panel(r, &bounds, line_height);
        } else if self.tests_visible {
            for (index, (depth, item)) in
                self.listed_tests().iter().take(PANEL_LINES - 2).enumerate()
            {
                let y = top + line_height * (index as f32 + 1.0);
                if self.test_explorer.selected.as_deref() == Some(item.id.as_str()) {
                    r.draw_rect(
                        bounds.x,
                        y,
                        bounds.width,
                        line_height,
                        rgb(Theme::color(Theme::ACTIVE_ROW, 0xd6ebff)),
                    );
                }
                r.draw_text(
                    &format!(
                        "{}{} {}",
                        "  ".repeat(*depth),
                        test_state_glyph(&item.state),
                        item.label
                    ),
                    bounds.x + PAD,
                    y,
                    rgb(Theme::color(Theme::TEXT, 0x1e1e1e)),
                );
            }
        } else {
            for (index, port) in self
                .ports
                .listeners
                .iter()
                .take(PANEL_LINES - 2)
                .enumerate()
            {
                r.draw_text(
                    &format!(
                        "{}:{} · process {} · {}",
                        port.address, port.port, port.process_id, port.state
                    ),
                    bounds.x + PAD,
                    top + line_height * (index as f32 + 1.0),
                    rgb(Theme::color(Theme::TEXT, 0x1e1e1e)),
                );
            }
        }
    }
}

fn debug_state_label(state: &crate::debugger::DebugState) -> String {
    match state {
        crate::debugger::DebugState::Stopped => "stopped".into(),
        crate::debugger::DebugState::Initializing => "initializing".into(),
        crate::debugger::DebugState::Running => "running".into(),
        crate::debugger::DebugState::Paused { reason, .. } => format!("paused: {reason}"),
        crate::debugger::DebugState::Failed(error) => format!("failed: {error}"),
    }
}

fn test_state_glyph(state: &TestState) -> &'static str {
    match state {
        TestState::Passed => "✓",
        TestState::Failed { .. } | TestState::Errored(_) => "×",
        TestState::Running => "●",
        TestState::Skipped => "–",
        _ => "○",
    }
}

pub(crate) fn test_items(items: &[TestItem]) -> Vec<(usize, TestItem)> {
    fn visit(items: &[TestItem], depth: usize, output: &mut Vec<(usize, TestItem)>) {
        for item in items {
            output.push((depth, item.clone()));
            visit(&item.children, depth + 1, output);
        }
    }
    let mut result = Vec::new();
    visit(items, 0, &mut result);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_explorer::TestController;
    use crate::test_support::TempDir;

    fn test(id: &str, state: TestState, children: Vec<TestItem>) -> TestItem {
        TestItem {
            id: id.into(),
            label: id.into(),
            uri: None,
            line: None,
            state,
            output: Vec::new(),
            children,
        }
    }

    #[test]
    fn the_test_explorer_lists_each_test_as_a_row_and_hides_the_panel_header() {
        let dir = TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 2.0;
        app.viewport_metrics = Some((2000.0, 1200.0, 40.0, 18.0));
        app.view_preferences.panel_visible = true;
        app.terminal_visible = true;
        assert!(app.phase6_panel_view().is_none());
        assert!(app.bottom_panel_view().is_some());

        app.test_explorer.controllers.insert(
            "cargo".into(),
            TestController {
                id: "cargo".into(),
                label: "Cargo".into(),
                roots: vec![test(
                    "suite",
                    TestState::Discovered,
                    vec![test("adds", TestState::Passed, Vec::new())],
                )],
                run_profiles: Vec::new(),
            },
        );
        app.test_explorer.selected = Some("adds".into());
        app.tests_visible = true;
        let view = app.phase6_panel_view().expect("the Test Explorer");
        assert!(
            app.bottom_panel_view().is_none(),
            "the Test Explorer covers it"
        );
        let rows: Vec<_> = view
            .list
            .regions
            .iter()
            .map(|region| (region.label.as_str(), region.role))
            .collect();
        assert_eq!(
            rows,
            [
                ("○ suite", RegionRole::Row { selected: false }),
                ("✓ adds", RegionRole::Row { selected: true }),
            ]
        );
        assert!(view
            .list
            .texts()
            .iter()
            .any(|text| text.starts_with("Test Explorer")));
    }
}
