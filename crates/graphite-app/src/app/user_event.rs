//! The events background threads send to the event loop through
//! [`crate::app::event_proxy::EventProxy`].

#[derive(Debug)]
pub(crate) enum UserEvent {
    /// The workspace file index finished building; see `app::file_index`.
    FileIndexReady {
        generation: u64,
        index: std::sync::Arc<graphite_workspace::FileIndex>,
    },
    /// Files were created or removed in the workspace.
    FileIndexStale,
    ExtensionHostWake,
    CommandCompleted {
        execution: u64,
        event: Option<Box<UserEvent>>,
        result: crate::app::command_execution::CommandResult,
    },
    SettingsImported(Box<crate::app::command_handlers::configuration::ImportedSettings>),
    SnippetsLoaded {
        snippets: Vec<crate::config::Snippet>,
        warnings: Vec<String>,
    },
    LspCommandEvent(Box<crate::lsp::LspUiEvent>),
    LspWake,
    TerminalWake,
    TaskOutput(String),
    TaskProcessStarted(u32),
    TaskFinished {
        result: Result<i32, String>,
        diagnostics: Vec<crate::app::phase5::TaskDiagnostic>,
    },
    ScmRefresh,
    /// Workspace file changes, for the file watchers of extensions.
    FileEvents(Vec<(crate::app::plugins::FileChange, std::path::PathBuf)>),
    /// Result of loading the Git history for the history view.
    ScmHistory(Result<String, String>),
    /// Progress of a GitHub sign-in running on a background thread.
    GitHubAuth(crate::app::github_auth::GitHubAuthEvent),
    /// Streaming and tool-approval events from background chat/agent turns.
    Chat(crate::app::chat::ChatUiEvent),
    /// User Data Sync completion / reset notifications.
    Sync(crate::app::user_data_sync::SyncUiEvent),
    /// Application update check and download notifications.
    Update(crate::app::updates::UpdateUiEvent),
    /// Re-checks open documents against disk after recently written files settle.
    ExternalChangeCheck,
    /// A notebook kernel has events to collect.
    KernelWake,
    /// The files of a multi-file diff were read on a background thread.
    MultiDiffReady {
        set: crate::scm_changes::ChangeSet,
        result: Result<Vec<crate::multi_diff::FileInput>, String>,
    },
    /// A refreshed snapshot and the folder it was read from; one for another folder is stale.
    ScmSnapshot(std::path::PathBuf, crate::scm::Snapshot),
    ScmGraph(
        std::path::PathBuf,
        Result<Vec<crate::vcs::scm_graph::GraphRow>, String>,
    ),
    ScmOperationCompleted {
        message: String,
        snapshot: Option<crate::scm::Snapshot>,
    },
    /// A clone finished: the new folder, or why it failed.
    CloneCompleted(Result<std::path::PathBuf, String>),
    BranchCheckoutCompleted {
        message: String,
        snapshot: crate::scm::Snapshot,
        documents: Vec<(
            std::path::PathBuf,
            Result<crate::file_format::DecodedFile, String>,
        )>,
    },
    DiffReady(crate::app::scm_ui::DiffView),
    ConflictReady(crate::app::scm_ui::ConflictView),
    CliRequest {
        request: crate::cli::CliRequest,
        acknowledge: std::sync::mpsc::Sender<()>,
    },
    ProcessSnapshot(Vec<crate::process_explorer::ProcessMetric>),
    ScreencastTick,
    ProjectSearch {
        query: String,
        generation: u64,
        results: Vec<graphite_workspace::SearchResult>,
    },
    QuickOpen {
        query: String,
        generation: u64,
        paths: Vec<std::path::PathBuf>,
    },
    GoSymbolsReady {
        generation: u64,
        items: Vec<crate::app::go_menu::GoSymbolItem>,
    },
}
