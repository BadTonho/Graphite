//! One model for the menus Graphite opens itself after finding what is under the pointer:
//! the Explorer, Extensions, Source Control and terminal toolbar menus. The native chrome
//! shows it as a real menu; the rows keep their indices in the menu they come from, so a
//! choice runs exactly what the same row does there.

use crate::app::explorer_context_menu::ExplorerContextMenu;
use crate::app::plugins::context_menu::PluginContextMenu;
use crate::app::scm_graph_menu::GraphContextMenu;
use crate::app::scm_more_menu::MoreMenu;
use crate::app::terminal_panel::terminal_toolbar_menu::TerminalToolbarMenu;
use crate::App;

/// The menu a [`ContextMenuView`] comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ContextMenuSource {
    Explorer,
    Plugin,
    ScmGraph,
    ScmMore,
    Terminal,
}

/// A row of a context menu. Its index among its siblings, separators included, is the
/// index of the same row in the menu it comes from.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ContextEntry {
    Separator,
    Item {
        label: String,
        shortcut: String,
        enabled: bool,
        checked: bool,
        /// The rows of the submenu this row opens; empty for a command.
        children: Vec<ContextEntry>,
    },
}

impl ContextEntry {
    pub(crate) fn item(label: impl Into<String>, shortcut: &str, enabled: bool) -> Self {
        Self::Item {
            label: label.into(),
            shortcut: shortcut.to_owned(),
            enabled,
            checked: false,
            children: Vec::new(),
        }
    }
}

/// The open context menu. `x` and `y` are where it was asked for, in logical pixels of the
/// window: the native menu moves itself to fit, as Graphite's menu did.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ContextMenuView {
    pub x: f32,
    pub y: f32,
    pub entries: Vec<ContextEntry>,
    /// The menu's state when it was shown, so that a choice runs on that menu even after the
    /// native menu has closed.
    pub snapshot: ContextMenuSnapshot,
}

/// The state of an open menu.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ContextMenuSnapshot {
    Explorer(ExplorerContextMenu),
    Plugin(PluginContextMenu),
    ScmGraph(GraphContextMenu),
    ScmMore(MoreMenu),
    Terminal(TerminalToolbarMenu),
}

impl ContextMenuSnapshot {
    pub(crate) fn source(&self) -> ContextMenuSource {
        match self {
            Self::Explorer(_) => ContextMenuSource::Explorer,
            Self::Plugin(_) => ContextMenuSource::Plugin,
            Self::ScmGraph(_) => ContextMenuSource::ScmGraph,
            Self::ScmMore(_) => ContextMenuSource::ScmMore,
            Self::Terminal(_) => ContextMenuSource::Terminal,
        }
    }
}

impl App {
    /// The open context menu's state, if one is open.
    pub(crate) fn context_menu_snapshot(&self) -> Option<ContextMenuSnapshot> {
        if let Some(menu) = &self.explorer_context_menu {
            return Some(ContextMenuSnapshot::Explorer(menu.clone()));
        }
        if let Some(menu) = &self.plugins.context_menu {
            return Some(ContextMenuSnapshot::Plugin(menu.clone()));
        }
        if let Some(menu) = &self.scm.graph_menu {
            return Some(ContextMenuSnapshot::ScmGraph(menu.clone()));
        }
        if let Some(menu) = &self.scm.more_menu {
            return Some(ContextMenuSnapshot::ScmMore(menu.clone()));
        }
        self.terminal_toolbar_menu
            .as_ref()
            .map(|menu| ContextMenuSnapshot::Terminal(menu.clone()))
    }

    /// What the native chrome shows for the open context menu.
    pub(crate) fn context_menu_view(&self) -> Option<ContextMenuView> {
        let snapshot = self.context_menu_snapshot()?;
        let ((x, y), entries) = match &snapshot {
            ContextMenuSnapshot::Explorer(menu) => {
                (menu.anchor, self.explorer_context_entries(menu))
            }
            ContextMenuSnapshot::Plugin(menu) => (menu.anchor, self.plugin_context_entries(menu)),
            ContextMenuSnapshot::ScmGraph(menu) => (menu.anchor, self.scm_graph_menu_entries(menu)),
            ContextMenuSnapshot::ScmMore(menu) => self.scm_more_menu_entries(menu),
            // Placed under or over its toolbar button, not at a point.
            ContextMenuSnapshot::Terminal(menu) => {
                ((menu.x, menu.y), self.terminal_toolbar_menu_entries(menu))
            }
        };
        // Graphite's coordinates are physical pixels of the embedded surface.
        let scale = self.sidebar_scale_factor.max(0.5);
        let (left, top) = self.vitral_surface_origin;
        Some(ContextMenuView {
            x: left + x / scale,
            y: top + y / scale,
            entries,
            snapshot,
        })
    }

    /// Runs the row at `path` (its index at each level) of the menu `snapshot` was taken
    /// from, and closes that menu.
    pub(crate) fn run_context_menu(&mut self, snapshot: &ContextMenuSnapshot, path: &[usize]) {
        let Some((&index, _)) = path.split_last() else {
            return;
        };
        match snapshot.clone() {
            ContextMenuSnapshot::Explorer(menu) => {
                self.explorer_context_menu = Some(menu);
                self.explorer_context_menu_activate(index);
            }
            ContextMenuSnapshot::Plugin(menu) => {
                self.plugins.context_menu = Some(menu);
                self.plugin_context_menu_activate(index);
            }
            ContextMenuSnapshot::ScmGraph(menu) => {
                self.scm.graph_menu = Some(menu);
                self.scm_graph_menu_activate(index);
            }
            ContextMenuSnapshot::ScmMore(menu) => {
                self.scm.more_menu = Some(menu);
                self.scm_more_menu_activate(path);
            }
            ContextMenuSnapshot::Terminal(menu) => {
                self.terminal_toolbar_menu = Some(menu);
                self.terminal_toolbar_menu_activate(index);
            }
        }
    }

    /// Closes the menu `snapshot` was taken from without running anything, unless another
    /// menu has opened since.
    pub(crate) fn dismiss_context_menu(&mut self, snapshot: &ContextMenuSnapshot) {
        if self.context_menu_snapshot().as_ref() != Some(snapshot) {
            return;
        }
        match snapshot.source() {
            ContextMenuSource::Explorer => self.explorer_context_menu = None,
            ContextMenuSource::Plugin => self.plugins.context_menu = None,
            ContextMenuSource::ScmGraph => self.scm.graph_menu = None,
            ContextMenuSource::ScmMore => self.scm.more_menu = None,
            ContextMenuSource::Terminal => self.terminal_toolbar_menu = None,
        }
    }
}
