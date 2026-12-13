use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ViewPage {
    Root,
    Appearance,
    EditorLayout,
    ActivityPosition,
    ActivitySize,
    PanelPosition,
    PanelAlignment,
    TabBar,
    EditorActions,
    Whitespace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ViewAction {
    Palette,
    OpenView,
    Explorer,
    Search,
    SourceControl,
    Run,
    Extensions,
    Chat,
    PluginActivity,
    Problems,
    Output,
    DebugConsole,
    Terminal,
    WordWrap,
    FullScreen,
    Zen,
    Centered,
    MenuBar,
    PrimarySidebar,
    SecondarySidebar,
    StatusBar,
    Panel,
    MoveSidebar,
    ActivityDefault,
    ActivityTop,
    ActivityBottom,
    ActivityHidden,
    ActivitySizeDefault,
    ActivitySizeCompact,
    PanelBottom,
    PanelRight,
    PanelAlignLeft,
    PanelAlignCenter,
    PanelAlignRight,
    TabsDefault,
    TabsSingle,
    TabsNone,
    EditorActionsRight,
    EditorActionsLeft,
    Minimap,
    Breadcrumbs,
    StickyScroll,
    WhitespaceNone,
    WhitespaceBoundary,
    WhitespaceSelection,
    WhitespaceAll,
    ControlCharacters,
    ZoomIn,
    ZoomOut,
    ResetZoom,
    SplitUp,
    SplitDown,
    SplitLeft,
    SplitRight,
    Single,
    TwoColumns,
    ThreeColumns,
    TwoRows,
    ThreeRows,
    Grid,
    TwoRowsRight,
    TwoColumnsBottom,
    FlipLayout,
    MoveEditorNewWindow,
    CopyEditorNewWindow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ViewRow {
    pub(crate) label: &'static str,
    pub(crate) shortcut: &'static str,
    pub(crate) action: Option<ViewAction>,
    pub(crate) submenu: Option<ViewPage>,
    pub(crate) separator: bool,
    pub(crate) enabled: bool,
    pub(crate) checked: bool,
    pub(crate) extension_index: Option<usize>,
}

impl ViewRow {
    fn item(label: &'static str, action: ViewAction, shortcut: &'static str) -> Self {
        Self {
            label,
            shortcut,
            action: Some(action),
            submenu: None,
            separator: false,
            enabled: true,
            checked: false,
            extension_index: None,
        }
    }
    fn submenu(label: &'static str, page: ViewPage) -> Self {
        Self {
            label,
            shortcut: "",
            action: None,
            submenu: Some(page),
            separator: false,
            enabled: true,
            checked: false,
            extension_index: None,
        }
    }
    fn disabled(label: &'static str) -> Self {
        Self {
            label,
            shortcut: "",
            action: None,
            submenu: None,
            separator: false,
            enabled: false,
            checked: false,
            extension_index: None,
        }
    }
    fn separator() -> Self {
        Self {
            label: "",
            shortcut: "",
            action: None,
            submenu: None,
            separator: true,
            enabled: false,
            checked: false,
            extension_index: None,
        }
    }
}

/// The rows of the View menu's pages.
pub(crate) struct ViewMenuRows;

impl ViewMenuRows {
    pub(crate) fn rows_for(page: ViewPage, app: &App) -> Vec<ViewRow> {
        use ViewAction as A;
        use ViewPage as P;
        let mut rows = match page {
            P::Root => vec![
                ViewRow::item("view.command_palette", A::Palette, "Ctrl+Shift+P"),
                ViewRow::item("view.open_view", A::OpenView, ""),
                ViewRow::separator(),
                ViewRow::submenu("view.appearance", P::Appearance),
                ViewRow::submenu("view.editor_layout", P::EditorLayout),
                ViewRow::separator(),
                ViewRow::item("activity.explorer", A::Explorer, "Ctrl+Shift+E"),
                ViewRow::item("activity.search", A::Search, "Ctrl+Shift+F"),
                ViewRow::item("activity.source_control", A::SourceControl, "Ctrl+Shift+G"),
                ViewRow::item("view.run", A::Run, "Ctrl+Shift+D"),
                ViewRow::item("activity.plugins", A::Extensions, "Ctrl+Shift+X"),
                ViewRow::separator(),
                ViewRow::item("view.chat", A::Chat, "Ctrl+Alt+I"),
                ViewRow::disabled("view.browser"),
                ViewRow::separator(),
                ViewRow::item("view.problems", A::Problems, "Ctrl+Shift+M"),
                ViewRow::item("view.output", A::Output, "Ctrl+Shift+U"),
                ViewRow::item("view.debug_console", A::DebugConsole, "Ctrl+Shift+Y"),
                ViewRow::item("view.terminal", A::Terminal, "Ctrl+`"),
                ViewRow::separator(),
                ViewRow::item("view.word_wrap", A::WordWrap, "Alt+Z"),
            ],
            P::Appearance => vec![
                ViewRow::item("view.full_screen", A::FullScreen, "F11"),
                ViewRow::item("view.zen_mode", A::Zen, "Ctrl+K Z"),
                ViewRow::item("view.centered_layout", A::Centered, ""),
                ViewRow::separator(),
                ViewRow::item("view.menu_bar", A::MenuBar, ""),
                ViewRow::item("view.primary_sidebar", A::PrimarySidebar, "Ctrl+B"),
                ViewRow::item("view.secondary_sidebar", A::SecondarySidebar, "Ctrl+Alt+B"),
                ViewRow::item("view.status_bar", A::StatusBar, ""),
                ViewRow::item("view.panel", A::Panel, "Ctrl+J"),
                ViewRow::separator(),
                ViewRow::item("activity.move_sidebar_right", A::MoveSidebar, ""),
                ViewRow::submenu("activity.position", P::ActivityPosition),
                ViewRow::submenu("activity.size", P::ActivitySize),
                ViewRow::submenu("view.panel_position", P::PanelPosition),
                ViewRow::submenu("view.panel_alignment", P::PanelAlignment),
                ViewRow::submenu("view.tab_bar", P::TabBar),
                ViewRow::submenu("view.editor_actions", P::EditorActions),
                ViewRow::separator(),
                ViewRow::item("view.minimap", A::Minimap, ""),
                ViewRow::item("view.breadcrumbs", A::Breadcrumbs, ""),
                ViewRow::item("view.sticky_scroll", A::StickyScroll, ""),
                ViewRow::submenu("view.render_whitespace", P::Whitespace),
                ViewRow::item("view.control_characters", A::ControlCharacters, ""),
                ViewRow::separator(),
                ViewRow::item("view.zoom_in", A::ZoomIn, "Ctrl++"),
                ViewRow::item("view.zoom_out", A::ZoomOut, "Ctrl+-"),
                ViewRow::item("view.reset_zoom", A::ResetZoom, "Ctrl+Numpad0"),
            ],
            P::EditorLayout => vec![
                ViewRow::item("view.split_up", A::SplitUp, "Ctrl+K Ctrl+↑"),
                ViewRow::item("view.split_down", A::SplitDown, ""),
                ViewRow::item("view.split_left", A::SplitLeft, ""),
                ViewRow::item("view.split_right", A::SplitRight, ""),
                ViewRow::separator(),
                ViewRow::item("view.move_editor_window", A::MoveEditorNewWindow, ""),
                ViewRow::item(
                    "view.copy_editor_window",
                    A::CopyEditorNewWindow,
                    "Ctrl+K O",
                ),
                ViewRow::separator(),
                ViewRow::item("view.layout.single", A::Single, ""),
                ViewRow::item("view.layout.two_columns", A::TwoColumns, ""),
                ViewRow::item("view.layout.three_columns", A::ThreeColumns, ""),
                ViewRow::item("view.layout.two_rows", A::TwoRows, ""),
                ViewRow::item("view.layout.three_rows", A::ThreeRows, ""),
                ViewRow::item("view.layout.grid", A::Grid, ""),
                ViewRow::item("view.layout.two_rows_right", A::TwoRowsRight, ""),
                ViewRow::item("view.layout.two_columns_bottom", A::TwoColumnsBottom, ""),
                ViewRow::separator(),
                ViewRow::item("view.layout.flip", A::FlipLayout, "Shift+Alt+0"),
            ],
            P::ActivityPosition => vec![
                ViewRow::item("activity.position.default", A::ActivityDefault, ""),
                ViewRow::item("activity.position.top", A::ActivityTop, ""),
                ViewRow::item("activity.position.bottom", A::ActivityBottom, ""),
                ViewRow::item("activity.position.hidden", A::ActivityHidden, ""),
            ],
            P::ActivitySize => vec![
                ViewRow::item("activity.size.default", A::ActivitySizeDefault, ""),
                ViewRow::item("activity.size.compact", A::ActivitySizeCompact, ""),
            ],
            P::PanelPosition => vec![
                ViewRow::item("view.position.bottom", A::PanelBottom, ""),
                ViewRow::item("view.position.right", A::PanelRight, ""),
            ],
            P::PanelAlignment => vec![
                ViewRow::item("view.align.left", A::PanelAlignLeft, ""),
                ViewRow::item("view.align.center", A::PanelAlignCenter, ""),
                ViewRow::item("view.align.right", A::PanelAlignRight, ""),
            ],
            P::TabBar => vec![
                ViewRow::item("view.tabbar.default", A::TabsDefault, ""),
                ViewRow::item("view.tabbar.single", A::TabsSingle, ""),
                ViewRow::item("view.tabbar.hidden", A::TabsNone, ""),
            ],
            P::EditorActions => vec![
                ViewRow::item("view.actions.right", A::EditorActionsRight, ""),
                ViewRow::item("view.actions.left", A::EditorActionsLeft, ""),
            ],
            P::Whitespace => vec![
                ViewRow::item("view.whitespace.none", A::WhitespaceNone, ""),
                ViewRow::item("view.whitespace.boundary", A::WhitespaceBoundary, ""),
                ViewRow::item("view.whitespace.selection", A::WhitespaceSelection, ""),
                ViewRow::item("view.whitespace.all", A::WhitespaceAll, ""),
            ],
        };
        if page == P::Root {
            let extension_rows = app
                .plugin_activity_entries()
                .into_iter()
                .filter(|entry| {
                    !app.activity_bar_preferences
                        .hidden_items
                        .contains(&entry.key)
                })
                .enumerate()
                .map(|(index, _)| ViewRow {
                    label: "activity.plugin_view",
                    shortcut: "",
                    action: Some(A::PluginActivity),
                    submenu: None,
                    separator: false,
                    enabled: true,
                    checked: app
                        .plugin_activity_entries()
                        .into_iter()
                        .filter(|entry| {
                            !app.activity_bar_preferences
                                .hidden_items
                                .contains(&entry.key)
                        })
                        .nth(index)
                        .is_some_and(|entry| {
                            app.active_plugin_activity.as_deref() == Some(&entry.key)
                        }),
                    extension_index: Some(index),
                })
                .collect::<Vec<_>>();
            rows.splice(11..11, extension_rows);
        }
        for row in &mut rows {
            let Some(action) = row.action else { continue };
            row.checked = match action {
                A::WordWrap => app.word_wrap(),
                A::FullScreen => app
                    .vitral_window
                    .as_ref()
                    .is_some_and(vitral::view::WindowHandle::is_fullscreen),
                A::Zen => app.zen_mode,
                A::Centered => app.centered_editor,
                A::MenuBar => app.view_preferences.menu_bar_visible,
                A::PrimarySidebar => app.view_preferences.primary_sidebar_visible,
                A::SecondarySidebar => app.view_preferences.secondary_sidebar_visible,
                A::StatusBar => app.view_preferences.status_bar_visible,
                A::Panel => app.view_preferences.panel_visible,
                A::ActivityDefault => {
                    app.activity_bar_preferences.position == config::ActivityBarPosition::Default
                }
                A::ActivityTop => {
                    app.activity_bar_preferences.position == config::ActivityBarPosition::Top
                }
                A::ActivityBottom => {
                    app.activity_bar_preferences.position == config::ActivityBarPosition::Bottom
                }
                A::ActivityHidden => {
                    app.activity_bar_preferences.position == config::ActivityBarPosition::Hidden
                }
                A::ActivitySizeDefault => {
                    app.activity_bar_preferences.size == config::ActivityBarSize::Default
                }
                A::ActivitySizeCompact => {
                    app.activity_bar_preferences.size == config::ActivityBarSize::Compact
                }
                A::PanelBottom => {
                    app.view_preferences.panel_position == config::PanelPosition::Bottom
                }
                A::PanelRight => {
                    app.view_preferences.panel_position == config::PanelPosition::Right
                }
                A::PanelAlignLeft => {
                    !app.view_preferences.panel_align_center
                        && !app.view_preferences.panel_align_right
                }
                A::PanelAlignCenter => app.view_preferences.panel_align_center,
                A::PanelAlignRight => app.view_preferences.panel_align_right,
                A::TabsDefault => app.view_preferences.tabs_visible,
                A::TabsSingle => app.view_preferences.tabs_visible,
                A::TabsNone => !app.view_preferences.tabs_visible,
                A::EditorActionsRight => app.view_preferences.editor_actions_right,
                A::EditorActionsLeft => !app.view_preferences.editor_actions_right,
                A::Minimap => app.view_preferences.minimap_visible,
                A::Breadcrumbs => app.view_preferences.breadcrumbs_visible,
                A::StickyScroll => app.view_preferences.sticky_scroll,
                A::ControlCharacters => app.view_preferences.control_characters,
                A::WhitespaceNone => {
                    app.view_preferences.whitespace == config::WhitespaceRendering::None
                }
                A::WhitespaceBoundary => {
                    app.view_preferences.whitespace == config::WhitespaceRendering::Boundary
                }
                A::WhitespaceSelection => {
                    app.view_preferences.whitespace == config::WhitespaceRendering::Selection
                }
                A::WhitespaceAll => {
                    app.view_preferences.whitespace == config::WhitespaceRendering::All
                }
                A::PluginActivity => row.checked,
                _ => false,
            };
        }
        rows
    }
}

impl App {
    pub(crate) fn visible_extension_activities(&self) -> Vec<activity_bar::PluginActivityEntry> {
        self.plugin_activity_entries()
            .into_iter()
            .filter(|entry| {
                !self
                    .activity_bar_preferences
                    .hidden_items
                    .contains(&entry.key)
            })
            .collect()
    }

    fn save_view_preferences(&mut self) {
        if let Err(error) =
            config::save_view_layout_preferences(&self.profile_root, &self.view_preferences)
        {
            self.status = error;
        }
    }

    pub(crate) fn save_view_preferences_for_command(&mut self) {
        self.save_view_preferences();
    }

    pub(crate) fn toggle_full_screen(&mut self) {
        self.execute_view_action(ViewAction::FullScreen, None);
    }

    pub(crate) fn toggle_sticky_scroll(&mut self) {
        self.execute_view_action(ViewAction::StickyScroll, None);
    }

    /// Zooms the editor text in (1), out (-1) or back to 100% (0).
    pub(crate) fn run_font_zoom(&mut self, step: i8) {
        let action = match step {
            1.. => ViewAction::ZoomIn,
            0 => ViewAction::ResetZoom,
            _ => ViewAction::ZoomOut,
        };
        self.execute_view_action(action, None);
    }

    pub(crate) fn execute_view_action(
        &mut self,
        action: ViewAction,
        extension_index: Option<usize>,
    ) {
        use ViewAction as A;
        if self.ai_mode.is_some()
            && matches!(
                action,
                A::SplitUp
                    | A::SplitDown
                    | A::SplitLeft
                    | A::SplitRight
                    | A::TwoColumns
                    | A::ThreeColumns
                    | A::TwoRows
                    | A::ThreeRows
                    | A::Grid
                    | A::TwoRowsRight
                    | A::TwoColumnsBottom
                    | A::Single
                    | A::FlipLayout
                    | A::MoveEditorNewWindow
                    | A::CopyEditorNewWindow
            )
        {
            return;
        }
        match action {
            A::Palette => self.open_command_palette(),
            A::OpenView => self.open_command_palette(),
            A::Explorer => self.activate_activity(activity_bar::Activity::Explorer),
            A::Search => self.activate_activity(activity_bar::Activity::Search),
            A::SourceControl => self.activate_activity(activity_bar::Activity::SourceControl),
            A::Run => {
                self.debug_panel_visible = !self.debug_panel_visible;
            }
            A::Extensions => self.activate_activity(activity_bar::Activity::Plugins),
            A::Chat => self.toggle_chat_sidebar(),
            A::PluginActivity => {
                if let Some(entry) = extension_index
                    .and_then(|index| self.visible_extension_activities().get(index).cloned())
                {
                    self.activate_plugin_activity(entry);
                }
            }
            A::Problems => self.run_ui_command("workbench.actions.view.problems"),
            A::Output => {
                self.task_output.clear();
                self.terminal_visible = true;
                self.terminal_problems = false;
            }
            A::DebugConsole => {
                self.debug_panel_visible = true;
            }
            A::Terminal => self.toggle_terminal(),
            A::WordWrap => self.toggle_word_wrap(),
            A::FullScreen => {
                if let Some(window) = &self.vitral_window {
                    window.toggle_fullscreen();
                }
            }
            A::Zen => self.toggle_zen_mode(),
            A::Centered => self.toggle_centered_editor(),
            A::MenuBar => {
                self.view_preferences.menu_bar_visible = !self.view_preferences.menu_bar_visible
            }
            A::PrimarySidebar => {
                self.view_preferences.primary_sidebar_visible =
                    !self.view_preferences.primary_sidebar_visible
            }
            A::SecondarySidebar => {
                self.set_secondary_sidebar_visible(!self.view_preferences.secondary_sidebar_visible)
            }
            A::StatusBar => {
                self.view_preferences.status_bar_visible = !self.view_preferences.status_bar_visible
            }
            A::Panel => self.view_preferences.panel_visible = !self.view_preferences.panel_visible,
            A::MoveSidebar => self.toggle_primary_sidebar_side(),
            A::ActivityDefault => {
                self.set_activity_bar_position(config::ActivityBarPosition::Default)
            }
            A::ActivityTop => self.set_activity_bar_position(config::ActivityBarPosition::Top),
            A::ActivityBottom => {
                self.set_activity_bar_position(config::ActivityBarPosition::Bottom)
            }
            A::ActivityHidden => {
                self.set_activity_bar_position(config::ActivityBarPosition::Hidden)
            }
            A::ActivitySizeDefault => self.set_activity_bar_size(config::ActivityBarSize::Default),
            A::ActivitySizeCompact => self.set_activity_bar_size(config::ActivityBarSize::Compact),
            A::PanelBottom => self.view_preferences.panel_position = config::PanelPosition::Bottom,
            A::PanelRight => self.view_preferences.panel_position = config::PanelPosition::Right,
            A::PanelAlignLeft => {
                self.view_preferences.panel_align_center = false;
                self.view_preferences.panel_align_right = false;
            }
            A::PanelAlignCenter => {
                self.view_preferences.panel_align_center = true;
                self.view_preferences.panel_align_right = false;
            }
            A::PanelAlignRight => {
                self.view_preferences.panel_align_center = false;
                self.view_preferences.panel_align_right = true;
            }
            A::TabsDefault | A::TabsSingle => self.view_preferences.tabs_visible = true,
            A::TabsNone => self.view_preferences.tabs_visible = false,
            A::EditorActionsRight => self.view_preferences.editor_actions_right = true,
            A::EditorActionsLeft => self.view_preferences.editor_actions_right = false,
            A::Minimap => {
                self.view_preferences.minimap_visible = !self.view_preferences.minimap_visible
            }
            A::Breadcrumbs => {
                self.view_preferences.breadcrumbs_visible =
                    !self.view_preferences.breadcrumbs_visible
            }
            A::StickyScroll => {
                self.view_preferences.sticky_scroll = !self.view_preferences.sticky_scroll
            }
            A::WhitespaceNone => {
                self.view_preferences.whitespace = config::WhitespaceRendering::None
            }
            A::WhitespaceBoundary => {
                self.view_preferences.whitespace = config::WhitespaceRendering::Boundary
            }
            A::WhitespaceSelection => {
                self.view_preferences.whitespace = config::WhitespaceRendering::Selection
            }
            A::WhitespaceAll => self.view_preferences.whitespace = config::WhitespaceRendering::All,
            A::ControlCharacters => {
                self.view_preferences.control_characters = !self.view_preferences.control_characters
            }
            A::ZoomIn => {
                self.view_preferences.zoom_percent = self
                    .view_preferences
                    .zoom_percent
                    .saturating_add(10)
                    .min(200)
            }
            A::ZoomOut => {
                self.view_preferences.zoom_percent = self
                    .view_preferences
                    .zoom_percent
                    .saturating_sub(10)
                    .max(50)
            }
            A::ResetZoom => self.view_preferences.zoom_percent = 100,
            A::SplitUp => {
                self.split_editor_group_before(super::editor_groups::SplitDirection::Horizontal);
            }
            A::SplitDown => {
                self.editor_groups
                    .split(super::editor_groups::SplitDirection::Horizontal);
            }
            A::SplitLeft => {
                self.split_editor_group_before(super::editor_groups::SplitDirection::Vertical);
            }
            A::SplitRight => {
                self.editor_groups
                    .split(super::editor_groups::SplitDirection::Vertical);
            }
            A::TwoColumns => self.editor_groups.arrange_layout_grid(2, 1),
            A::ThreeColumns => self.editor_groups.arrange_layout_grid(3, 1),
            A::TwoRows => self.editor_groups.arrange_layout_grid(1, 2),
            A::ThreeRows => self.editor_groups.arrange_layout_grid(1, 3),
            A::Grid => self.editor_groups.arrange_layout_grid(2, 2),
            A::TwoRowsRight => self.editor_groups.arrange_two_rows_right(),
            A::TwoColumnsBottom => self.editor_groups.arrange_two_columns_bottom(),
            A::Single => self.editor_groups.collapse_to_single_group(),
            A::MoveEditorNewWindow => self.open_editor_in_new_window(true),
            A::CopyEditorNewWindow => self.open_editor_in_new_window(false),
            A::FlipLayout => self.editor_groups.flip_layout(),
        }
        if !matches!(
            action,
            A::Palette
                | A::OpenView
                | A::Explorer
                | A::Search
                | A::SourceControl
                | A::Run
                | A::Extensions
                | A::Problems
                | A::Output
                | A::DebugConsole
                | A::Terminal
                | A::ActivityDefault
                | A::ActivityTop
                | A::ActivityBottom
                | A::ActivityHidden
                | A::ActivitySizeDefault
                | A::ActivitySizeCompact
                | A::MoveSidebar
                | A::SplitUp
                | A::SplitDown
                | A::SplitLeft
                | A::SplitRight
                | A::TwoRows
                | A::TwoColumns
                | A::TwoRowsRight
                | A::TwoColumnsBottom
                | A::ThreeRows
                | A::ThreeColumns
                | A::Grid
                | A::Single
                | A::FlipLayout
                | A::MoveEditorNewWindow
                | A::CopyEditorNewWindow
        ) {
            self.save_view_preferences();
        }
        if matches!(
            action,
            A::PanelBottom
                | A::PanelRight
                | A::PanelAlignLeft
                | A::PanelAlignCenter
                | A::PanelAlignRight
        ) {
            self.save_view_preferences();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appearance_toggle_is_saved_to_the_active_profile() {
        let profile = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(profile.path().to_path_buf(), None, true);
        app.profile_root = profile.path().to_path_buf();
        let rows = ViewMenuRows::rows_for(ViewPage::Appearance, &app);
        let minimap = rows[18];
        assert_eq!(minimap.label, "view.minimap");
        assert!(minimap.enabled && !minimap.checked);
        app.execute_view_action(minimap.action.unwrap(), minimap.extension_index);
        assert!(app.view_preferences.minimap_visible);
        assert!(config::load_view_layout_preferences(profile.path()).minimap_visible);
    }

    #[test]
    fn root_menu_disables_unimplemented_views() {
        let temp = crate::test_support::TempDir::new();
        let app = App::new_with_options(temp.path().to_path_buf(), None, true);
        let root = ViewMenuRows::rows_for(ViewPage::Root, &app);
        assert_eq!(root[12].label, "view.chat");
        assert!(root[12].enabled);
        assert_eq!(root[13].label, "view.browser");
        assert!(!root[13].enabled);
    }
}
