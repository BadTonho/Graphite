use super::*;

// Feature areas. Each group re-exports the modules other code reaches via `app::<name>`.
pub(crate) mod user_event;
mod window;
pub(crate) use window::{
    activity_bar, bar_drag, clipboard, context_keys, focus_regions, layout, paint, sashes, theme,
    titlebar_layout_controls, workbench_mode, AppKeyEvent,
};
mod menus;
pub(crate) use menus::{
    file_menu, go_menu, help_menu, menu_bar, run_menu, selection_menu, settings_editor,
};
mod command_system;
pub(crate) use command_system::{
    cli_ui, command_center, command_execution, command_handlers, command_palette, command_registry,
};
mod editing;
pub(crate) use editing::{
    change_navigation, drawing_helpers, editor_groups, emmet, folding, group_drawing,
    local_history, outline, sticky_scroll, textmate, visual_lines,
};
mod navigation;
pub(crate) use navigation::{
    explorer_context_menu, explorer_files, explorer_nav, file_index, local_search,
    project_search_filters, quick_open,
};
mod source_control;
pub(crate) use source_control::state::ScmState;
pub(crate) use source_control::{
    github_auth, github_dialog, merge_editor, scm_branch_ui, scm_confirm, scm_graph_menu,
    scm_graph_ui, scm_more_menu, scm_progress, scm_publish, scm_remote_ui, scm_tooltips, scm_tree,
    scm_ui, scm_workspace,
};
mod debug_ui;
pub(crate) use debug_ui::{debug_adapters, debug_inline, debug_panel, debugging};
mod notebooks;
pub(crate) mod terminal_panel;
pub(crate) use notebooks::{notebook_kernel, notebook_pages, notebook_ui};
mod language_ui;
pub(crate) use language_ui::lsp_features;
mod utilities;
pub(crate) use utilities::{phase4_tools, phase5, phase6_drawing};

pub(crate) mod chat;
pub(crate) mod credentials;
pub(crate) mod error_log;
pub(crate) mod error_notification;
pub(crate) mod event_proxy;
pub(crate) mod file_dialog;
pub(crate) mod issue_reporter;
pub(crate) mod plugins;
pub(crate) mod redaction;
pub(crate) mod remote;
pub(crate) mod updates;
pub(crate) mod user_data_sync;
pub(crate) mod vitral_bridge;
pub(crate) mod vitral_chrome;
pub(crate) mod vitral_host;
pub(crate) mod vitral_icons;
pub(crate) mod vitral_theme_adapter;
pub(crate) mod wake;
#[cfg(test)]
pub(crate) mod workbench_harness;
#[cfg(test)]
mod workbench_tests;

pub(crate) mod extension_host;
pub(crate) mod services;

pub(crate) mod draft_recovery;
pub(crate) mod saving;
