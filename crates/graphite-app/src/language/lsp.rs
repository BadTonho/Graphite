mod defaults;
mod dispatch;
mod protocol;
mod requests;
#[cfg(test)]
mod stdio_tests;
mod worker;
use dispatch::dispatch_server_message;
#[cfg(test)]
use protocol::incremental_text_change;
pub(crate) use protocol::recorded_change;
use protocol::{change_params, hover_to_string, text_sync_kind};
pub use protocol::{diagnostics_are_current, path_to_uri, position_at_char, uri_to_path};
use worker::run_server;

use graphite_i18n::Translator;
use lsp_server::{Message, Notification, Request, RequestId};
use lsp_types::{
    CodeActionOrCommand, CompletionItem, Diagnostic, DidChangeTextDocumentParams, Hover, InlayHint,
    Location, Position, PublishDiagnosticsParams, Range, TextDocumentContentChangeEvent,
    TextDocumentIdentifier, TextDocumentItem, TextDocumentPositionParams,
    VersionedTextDocumentIdentifier,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Deserialize)]
pub struct ServerConfig {
    pub extension: String,
    #[serde(rename = "languageId")]
    pub language_id: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct ServerConfigFile {
    #[serde(default)]
    servers: Vec<ServerConfig>,
}

#[derive(Debug, Clone)]
pub enum LspUiEvent {
    ServiceRequest {
        id: RequestId,
        method: String,
        params: Value,
        reply: Sender<lsp_server::Response>,
        active: std::sync::Arc<std::sync::atomic::AtomicBool>,
    },
    Instance {
        extension: String,
        instance: u64,
        event: Box<LspUiEvent>,
    },
    RequestRejected {
        request_id: u64,
        error: graphite_core_api::ServiceError,
    },
    Status(String),
    ServerStopped {
        extension: String,
    },
    RequestFailed {
        request_id: u64,
        message: String,
    },
    ServerCommandCompleted {
        request_id: u64,
        result: Result<Value, String>,
    },
    ApplyEdit {
        id: RequestId,
        edit: lsp_types::WorkspaceEdit,
        reply: Sender<lsp_server::Response>,
        active: std::sync::Arc<std::sync::atomic::AtomicBool>,
    },
    Diagnostics {
        uri: String,
        version: Option<i32>,
        diagnostics: Vec<Diagnostic>,
    },
    Completion {
        request_id: u64,
        items: Vec<CompletionItem>,
    },
    Definition {
        request_id: u64,
        location: Option<Location>,
    },
    Hover {
        request_id: u64,
        text: Option<String>,
    },
    InlayHints {
        request_id: u64,
        hints: Vec<InlayHint>,
    },
    /// Semantic tokens of a document, decoded against the server's legend.
    SemanticTokens {
        request_id: u64,
        tokens: crate::semantic_tokens::Tokens,
    },
    CodeActions {
        request_id: u64,
        actions: Vec<CodeActionOrCommand>,
        error: Option<String>,
    },
    JsonDiagnostics {
        uri: String,
        revision: u64,
        diagnostics: Vec<Diagnostic>,
    },
    JsonCompletion {
        request_id: u64,
        items: Vec<CompletionItem>,
    },
    Query {
        request_id: u64,
        kind: &'static str,
        result: Value,
    },
}

#[derive(Debug)]
enum LspCommand {
    Open {
        uri: String,
        language_id: String,
        text: String,
        version: i32,
    },
    Change {
        uri: String,
        /// The whole text, cheap to clone; turned into a string only for full-sync servers.
        text: graphite_text::Rope,
        version: i32,
        /// The exact changes since the previous version, when the buffer still knows them.
        edits: Option<Vec<lsp_types::TextDocumentContentChangeEvent>>,
    },
    Close {
        uri: String,
    },
    BeforeSave {
        request_id: u64,
        uri: String,
        reason: u32,
        deadline: std::time::Instant,
        /// `Some(options)` asks for `textDocument/formatting` (format on save)
        /// instead of `textDocument/willSaveWaitUntil`.
        format: Option<Value>,
        reply: Sender<graphite_core_api::ServiceResult<Vec<graphite_core_api::TextEdit>>>,
    },
    Save {
        uri: String,
        text: String,
    },
    Complete {
        request_id: u64,
        uri: String,
        position: Position,
    },
    Definition {
        request_id: u64,
        uri: String,
        position: Position,
    },
    Hover {
        request_id: u64,
        uri: String,
        position: Position,
    },
    InlayHints {
        request_id: u64,
        uri: String,
        start: Position,
        end: Position,
    },
    SemanticTokens {
        request_id: u64,
        uri: String,
    },
    CodeActions {
        request_id: u64,
        uri: String,
        range: Range,
        diagnostics: Vec<Diagnostic>,
        /// Code action kinds requested from the server, e.g. `quickfix` or `refactor`.
        only: Vec<&'static str>,
    },
    Query {
        request_id: u64,
        method: &'static str,
        kind: &'static str,
        params: Value,
    },
    Cancel {
        request_id: u64,
    },
    ExecuteCommand {
        request_id: u64,
        command: String,
        arguments: Vec<Value>,
    },
    Shutdown,
}

impl LspCommand {
    fn request_id(&self) -> Option<u64> {
        match self {
            Self::BeforeSave { request_id, .. }
            | Self::Complete { request_id, .. }
            | Self::Definition { request_id, .. }
            | Self::Hover { request_id, .. }
            | Self::InlayHints { request_id, .. }
            | Self::SemanticTokens { request_id, .. }
            | Self::CodeActions { request_id, .. }
            | Self::Query { request_id, .. }
            | Self::ExecuteCommand { request_id, .. } => Some(*request_id),
            _ => None,
        }
    }
}

#[derive(Debug)]
enum WorkerMessage {
    Command(LspCommand),
    Incoming(Message),
    IoError(String),
}

struct ServerHandle {
    instance: u64,
    sender: Sender<WorkerMessage>,
    worker: Option<thread::JoinHandle<()>>,
}

#[derive(Default)]
pub struct LspManager {
    configs: HashMap<String, ServerConfig>,
    servers: HashMap<String, ServerHandle>,
    documents: HashMap<PathBuf, String>,
}

impl LspManager {
    pub fn server_count(&self) -> usize {
        self.servers.len()
    }
    pub fn load_config(path: &Path, translator: &Translator) -> Result<Vec<ServerConfig>, String> {
        let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let config: ServerConfigFile = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        let mut servers = HashMap::new();
        for mut server in config.servers {
            server.extension = server
                .extension
                .trim_start_matches('.')
                .to_ascii_lowercase();
            if server.extension.is_empty()
                || server.language_id.is_empty()
                || server.command.is_empty()
            {
                return Err(translator.text("lsp.error.server_fields").into());
            }
            if servers.insert(server.extension.clone(), server).is_some() {
                return Err(translator.text("lsp.error.duplicate_extension").into());
            }
        }
        Ok(servers.into_values().collect())
    }

    #[cfg(test)]
    pub fn from_config(configs: Vec<ServerConfig>) -> Self {
        Self {
            configs: configs
                .into_iter()
                .map(|c| (c.extension.to_ascii_lowercase(), c))
                .collect(),
            ..Default::default()
        }
    }

    pub fn from_config_with_defaults(configs: Vec<ServerConfig>) -> Self {
        Self {
            configs: {
                let path = defaults::PathIndex::from_env();
                defaults::resolve_default_configs(configs, |command| path.contains(command))
            },
            ..Default::default()
        }
    }

    pub fn server_instance_for(&self, path: &Path) -> Option<u64> {
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        self.servers.get(&extension).map(|server| server.instance)
    }
    pub fn current_instance(&self, extension: &str, instance: u64) -> bool {
        self.servers
            .get(extension)
            .is_some_and(|server| server.instance == instance)
    }
    pub fn retire_instance(&mut self, extension: &str) {
        self.servers.remove(extension);
    }
    pub fn server_extension_for(&self, path: &Path) -> Option<String> {
        self.config_for(path).map(|config| config.extension.clone())
    }
    pub fn supports_path(&self, path: &Path) -> bool {
        self.config_for(path).is_some()
    }

    fn config_for(&self, path: &Path) -> Option<&ServerConfig> {
        path.extension()
            .and_then(|e| e.to_str())
            .and_then(|e| self.configs.get(&e.to_ascii_lowercase()))
    }

    fn ensure_server(
        &mut self,
        config: &ServerConfig,
        root: &Path,
        event_tx: Sender<LspUiEvent>,
        translator: Translator,
    ) -> Sender<WorkerMessage> {
        if let Some(server) = self.servers.get(&config.extension) {
            return server.sender.clone();
        }
        let (sender, receiver) = mpsc::channel();
        let config = config.clone();
        let extension = config.extension.clone();
        let root = root.to_path_buf();
        static NEXT_INSTANCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let instance = NEXT_INSTANCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let (worker_events, events) = mpsc::channel();
        let event_extension = extension.clone();
        thread::spawn(move || {
            while let Ok(event) = events.recv() {
                if event_tx
                    .send(LspUiEvent::Instance {
                        extension: event_extension.clone(),
                        instance,
                        event: Box::new(event),
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        let worker = thread::Builder::new()
            .name(format!("lsp-{}", config.language_id))
            .spawn(move || run_server(config, root, receiver, worker_events, translator))
            .expect("failed to create LSP worker thread");
        self.servers.insert(
            extension,
            ServerHandle {
                instance,
                sender: sender.clone(),
                worker: Some(worker),
            },
        );
        sender
    }

    pub fn open(
        &mut self,
        path: &Path,
        root: &Path,
        text: String,
        version: i32,
        event_tx: Sender<LspUiEvent>,
        translator: Translator,
    ) {
        let Some(config) = self.config_for(path).cloned() else {
            return;
        };
        let Some(uri) = path_to_uri(path) else {
            let _ = event_tx.send(LspUiEvent::Status(
                translator.format("lsp.error.file_uri", &[("path", &path.display())]),
            ));
            return;
        };
        let sender = self.ensure_server(&config, root, event_tx, translator);
        let _ = sender.send(WorkerMessage::Command(LspCommand::Open {
            uri: uri.clone(),
            language_id: config.language_id,
            text,
            version,
        }));
        self.documents.insert(path.to_path_buf(), uri);
    }

    pub fn change(
        &self,
        path: &Path,
        text: graphite_text::Rope,
        version: i32,
        edits: Option<Vec<lsp_types::TextDocumentContentChangeEvent>>,
    ) {
        self.send(
            path,
            LspCommand::Change {
                uri: String::new(),
                text,
                version,
                edits,
            },
        );
    }

    pub fn close(&mut self, path: &Path) {
        let uri = self.documents.remove(path).unwrap_or_default();
        self.send(path, LspCommand::Close { uri });
    }

    pub fn before_save(
        &self,
        path: &Path,
        request_id: u64,
        reason: u32,
        deadline: std::time::Instant,
        format: Option<Value>,
        reply: Sender<graphite_core_api::ServiceResult<Vec<graphite_core_api::TextEdit>>>,
    ) -> bool {
        self.send(
            path,
            LspCommand::BeforeSave {
                request_id,
                uri: String::new(),
                reason,
                deadline,
                format,
                reply,
            },
        )
    }

    pub fn save(&self, path: &Path, text: String) {
        self.send(
            path,
            LspCommand::Save {
                uri: String::new(),
                text,
            },
        );
    }

    pub fn request_completion(&self, path: &Path, position: Position, request_id: u64) -> bool {
        self.send(
            path,
            LspCommand::Complete {
                request_id,
                uri: String::new(),
                position,
            },
        )
    }

    pub fn request_definition(&self, path: &Path, position: Position, request_id: u64) -> bool {
        self.send(
            path,
            LspCommand::Definition {
                request_id,
                uri: String::new(),
                position,
            },
        )
    }

    /// URI the server knows for an open document.
    pub fn document_uri(&self, path: &Path) -> Option<String> {
        self.documents.get(path).cloned()
    }

    /// `FormattingOptions` for `textDocument/formatting` and `rangeFormatting`.
    pub fn formatting_options(tab_size: usize, insert_spaces: bool) -> Value {
        json!({ "tabSize": tab_size, "insertSpaces": insert_spaces })
    }

    /// Sends a generic LSP request whose result is delivered as `LspUiEvent::Query`.
    pub fn request_query(
        &self,
        path: &Path,
        request_id: u64,
        kind: &'static str,
        method: &'static str,
        params: Value,
    ) -> bool {
        self.send(
            path,
            LspCommand::Query {
                request_id,
                method,
                kind,
                params,
            },
        )
    }

    pub fn request_hover(&self, path: &Path, position: Position, request_id: u64) -> bool {
        self.send(
            path,
            LspCommand::Hover {
                request_id,
                uri: String::new(),
                position,
            },
        )
    }

    pub fn request_inlay_hints(
        &self,
        path: &Path,
        start: Position,
        end: Position,
        request_id: u64,
    ) {
        self.send(
            path,
            LspCommand::InlayHints {
                request_id,
                uri: String::new(),
                start,
                end,
            },
        );
    }

    pub fn request_semantic_tokens(&self, path: &Path, request_id: u64) {
        self.send(
            path,
            LspCommand::SemanticTokens {
                request_id,
                uri: String::new(),
            },
        );
    }

    pub fn request_code_actions(
        &self,
        path: &Path,
        range: Range,
        diagnostics: Vec<Diagnostic>,
        only: Vec<&'static str>,
        request_id: u64,
    ) -> bool {
        self.send(
            path,
            LspCommand::CodeActions {
                request_id,
                uri: String::new(),
                range,
                diagnostics,
                only,
            },
        )
    }

    #[cfg(test)]
    pub fn execute_server_command(
        &self,
        path: &Path,
        command: String,
        arguments: Vec<Value>,
    ) -> bool {
        self.execute_server_command_tracked(path, command, arguments, 0)
    }
    pub fn execute_server_command_tracked(
        &self,
        path: &Path,
        command: String,
        arguments: Vec<Value>,
        request_id: u64,
    ) -> bool {
        if !self.documents.contains_key(path) {
            return false;
        }
        let Some(server) = path
            .extension()
            .and_then(|e| e.to_str())
            .and_then(|extension| self.servers.get(&extension.to_ascii_lowercase()))
        else {
            return false;
        };
        server
            .sender
            .send(WorkerMessage::Command(LspCommand::ExecuteCommand {
                request_id,
                command,
                arguments,
            }))
            .is_ok()
    }

    pub fn cancel_request(&self, path: &Path, request_id: u64) {
        if let Some(server) = path
            .extension()
            .and_then(|e| e.to_str())
            .and_then(|e| self.servers.get(&e.to_ascii_lowercase()))
        {
            let _ = server
                .sender
                .send(WorkerMessage::Command(LspCommand::Cancel { request_id }));
        }
    }
    fn send(&self, path: &Path, mut command: LspCommand) -> bool {
        let Some(uri) = self.documents.get(path) else {
            return false;
        };
        let Some(extension) = path.extension().and_then(|e| e.to_str()) else {
            return false;
        };
        let Some(server) = self.servers.get(&extension.to_ascii_lowercase()) else {
            return false;
        };
        match &mut command {
            LspCommand::Change { uri: target, .. }
            | LspCommand::Close { uri: target }
            | LspCommand::Save { uri: target, .. }
            | LspCommand::BeforeSave { uri: target, .. }
            | LspCommand::Complete { uri: target, .. }
            | LspCommand::Definition { uri: target, .. }
            | LspCommand::Hover { uri: target, .. }
            | LspCommand::InlayHints { uri: target, .. }
            | LspCommand::SemanticTokens { uri: target, .. }
            | LspCommand::CodeActions { uri: target, .. } => *target = uri.clone(),
            LspCommand::Query { .. } => {}
            _ => return false,
        }
        server.sender.send(WorkerMessage::Command(command)).is_ok()
    }

    pub fn shutdown(&mut self) {
        for (path, uri) in &self.documents {
            if let Some(extension) = path.extension().and_then(|e| e.to_str()) {
                if let Some(server) = self.servers.get(&extension.to_ascii_lowercase()) {
                    let _ = server
                        .sender
                        .send(WorkerMessage::Command(LspCommand::Close {
                            uri: uri.clone(),
                        }));
                }
            }
        }
        for server in self.servers.values() {
            let _ = server
                .sender
                .send(WorkerMessage::Command(LspCommand::Shutdown));
        }
        for server in self.servers.values_mut() {
            if let Some(worker) = server.worker.take() {
                let _ = worker.join();
            }
        }
        self.servers.clear();
        self.documents.clear();
    }

    /// Detach old instances immediately; reap their workers away from the event loop.
    pub fn change_workspace(&mut self) {
        let servers = std::mem::take(&mut self.servers);
        self.documents.clear();
        for server in servers.values() {
            let _ = server
                .sender
                .send(WorkerMessage::Command(LspCommand::Shutdown));
        }
        thread::spawn(move || {
            for (_, mut server) in servers {
                if let Some(worker) = server.worker.take() {
                    let _ = worker.join();
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_apply_edit_returns_success_and_failure_from_editor() {
        let dir = crate::test_support::TempDir::new();
        let path = dir.path().join("example.rs");
        std::fs::write(&path, "abc").unwrap();
        let uri = path_to_uri(&path).unwrap();
        let mut app = crate::App::new_with_options(dir.path().to_path_buf(), None, true);
        app.open_file(path);
        let (event_tx, event_rx) = mpsc::channel();
        let mut requests = worker::ServerRequests::default();
        for (index, end, expected) in [(1, 1, true), (2, 100, false)] {
            let request = Request {
                id: RequestId::from(index),
                method: "workspace/applyEdit".into(),
                params: json!({"edit": {"changes": {uri.clone(): [{
                    "range": {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": end}},
                    "newText": "X"
                }]}}}),
            };
            assert!(requests.handle(request, &event_tx).is_none());
            app.lsp_queue.lock().unwrap().push(event_rx.recv().unwrap());
            app.process_lsp_events();
            let mut responses = requests.poll(std::time::Instant::now());
            match responses.pop() {
                Some(response) => {
                    assert_eq!(response.id, RequestId::from(index));
                    let result = response.result.unwrap();
                    assert_eq!(result["applied"], expected);
                    if !expected {
                        assert!(result["failureReason"].is_string());
                    }
                }
                other => panic!("unexpected response: {other:?}"),
            }
        }
        assert_eq!(app.documents[app.active_document()].buffer.text(), "Xbc");
    }

    #[test]
    fn cancelled_and_expired_server_edits_do_not_mutate_the_document() {
        let dir = crate::test_support::TempDir::new();
        let path = dir.path().join("example.rs");
        std::fs::write(&path, "abc").unwrap();
        let uri = path_to_uri(&path).unwrap();
        let mut app = crate::App::new_with_options(dir.path().to_path_buf(), None, true);
        app.open_file(path);
        let (event_tx, event_rx) = mpsc::channel();
        let mut requests = worker::ServerRequests::default();
        for index in 1..=2 {
            let request = Request {
                id: RequestId::from(index),
                method: "workspace/applyEdit".into(),
                params: json!({"edit":{"changes":{uri.clone():[{"range":{"start":{"line":0,"character":0},"end":{"line":0,"character":1}},"newText":"X"}]}}}),
            };
            assert!(requests.handle(request, &event_tx).is_none());
            let event = event_rx.recv().unwrap();
            if index == 1 {
                assert_eq!(
                    requests
                        .cancel(&RequestId::from(index))
                        .unwrap()
                        .error
                        .unwrap()
                        .code,
                    -32800
                );
            } else {
                assert_eq!(
                    requests
                        .poll(std::time::Instant::now() + Duration::from_secs(31))
                        .len(),
                    1
                );
            }
            app.lsp_queue.lock().unwrap().push(event);
            app.process_lsp_events();
            assert_eq!(app.documents[app.active_document()].buffer.text(), "abc");
        }
    }

    #[test]
    fn server_command_routes_to_document_server_and_reports_response() {
        let path = PathBuf::from("test.rs");
        let (sender, receiver) = mpsc::channel();
        let mut manager = LspManager::default();
        manager.servers.insert(
            "rs".into(),
            ServerHandle {
                instance: 0,
                sender,
                worker: None,
            },
        );
        assert!(!manager.execute_server_command(&path, "fix".into(), vec![]));
        manager
            .documents
            .insert(path.clone(), "file:///test.rs".into());
        assert!(manager.execute_server_command(&path, "fix".into(), vec![json!(42)]));
        match receiver.recv().unwrap() {
            WorkerMessage::Command(LspCommand::ExecuteCommand {
                command, arguments, ..
            }) => {
                assert_eq!(command, "fix");
                assert_eq!(arguments, vec![json!(42)]);
            }
            other => panic!("unexpected message: {other:?}"),
        }
        let (event_tx, event_rx) = mpsc::channel();
        let mut pending = HashMap::from([(2, (0, "executeCommand"))]);
        dispatch_server_message(
            Message::Response(lsp_server::Response {
                id: RequestId::from(2),
                result: None,
                error: Some(lsp_server::ResponseError {
                    code: -32603,
                    message: "failure".into(),
                    data: None,
                }),
            }),
            &mut pending,
            &event_tx,
            &Translator::english(),
            &[],
        );
        assert!(
            matches!(event_rx.recv().unwrap(), LspUiEvent::Status(message) if message.contains("failure"))
        );
    }

    #[test]
    fn semantic_tokens_responses_are_decoded_with_the_server_legend() {
        let legend = vec!["keyword".to_owned(), "variable".to_owned()];
        let (event_tx, event_rx) = mpsc::channel();
        let mut pending = HashMap::from([(6, (42, "semanticTokens"))]);
        dispatch_server_message(
            Message::Response(lsp_server::Response::new_ok(
                RequestId::from(6),
                json!({"resultId": "1", "data": [0, 0, 3, 0, 0, 0, 4, 1, 1, 0]}),
            )),
            &mut pending,
            &event_tx,
            &Translator::english(),
            &legend,
        );
        let LspUiEvent::SemanticTokens { request_id, tokens } = event_rx.recv().unwrap() else {
            panic!("expected semantic tokens");
        };
        assert_eq!(request_id, 42);
        assert_eq!(tokens[&0].len(), 2);

        // A server with nothing to say answers null: the document simply has no tokens.
        let mut pending = HashMap::from([(7, (43, "semanticTokens"))]);
        dispatch_server_message(
            Message::Response(lsp_server::Response::new_ok(
                RequestId::from(7),
                Value::Null,
            )),
            &mut pending,
            &event_tx,
            &Translator::english(),
            &legend,
        );
        let LspUiEvent::SemanticTokens { request_id, tokens } = event_rx.recv().unwrap() else {
            panic!("expected an (empty) token set");
        };
        assert_eq!(request_id, 43);
        assert!(tokens.is_empty(), "stale tokens are replaced by nothing");
    }
    #[test]
    fn lsp_positions_count_utf16_units() {
        let p = position_at_char("a🌎b\nx", 2);
        assert_eq!(p, Position::new(0, 3));
        assert_eq!(position_at_char("a🌎b\nx", 5), Position::new(1, 1));
    }

    #[test]
    fn incremental_change_keeps_unicode_boundaries_and_lines() {
        let event = incremental_text_change(&rope("a🌎b\nold"), &rope("a🌎b\nnew!"));
        assert_eq!(
            event.range,
            Some(Range::new(Position::new(1, 0), Position::new(1, 3)))
        );
        assert_eq!(event.text, "new!");
        assert_eq!(event.range_length, Some(3));
    }

    #[test]
    fn incremental_change_replaces_multiline_astral_text_in_utf16() {
        let event =
            incremental_text_change(&rope("prefix 🌎\nold end"), &rope("prefix é\nnew end"));
        assert_eq!(
            event.range,
            Some(Range::new(Position::new(0, 7), Position::new(1, 3)))
        );
        assert_eq!(event.range_length, Some(6));
        assert_eq!(event.text, "é\nnew");
    }

    #[test]
    fn server_config_normalizes_extensions_and_rejects_duplicates() {
        let temp = crate::test_support::TempDir::new();
        let path = temp.path().join("config.json");
        std::fs::write(
            &path,
            r#"{"servers":[{"extension":".rs","languageId":"rust","command":"rust-analyzer"}]}"#,
        )
        .unwrap();
        let translator = Translator::english();
        let config = LspManager::load_config(&path, &translator).unwrap();
        assert_eq!(config[0].extension, "rs");
        std::fs::write(&path, r#"{"servers":[{"extension":"rs","languageId":"rust","command":"rust-analyzer"},{"extension":".rs","languageId":"rust","command":"other"}]}"#).unwrap();
        assert!(LspManager::load_config(&path, &translator).is_err());
    }

    #[test]
    fn file_uri_round_trip_handles_spaces_and_unicode() {
        let temp = crate::test_support::TempDir::new();
        let path = temp.path().join("a file 🌎.rs");
        std::fs::write(&path, "").unwrap();
        let uri = path_to_uri(&path).unwrap();
        assert!(uri.contains("%20"));
        assert_eq!(uri_to_path(&uri), Some(path.clone()));
    }

    #[test]
    fn stale_versioned_diagnostics_are_ignored_but_unversioned_are_accepted() {
        assert!(diagnostics_are_current(Some(4), Some(4)));
        assert!(!diagnostics_are_current(Some(4), Some(3)));
        assert!(diagnostics_are_current(Some(4), None));
    }

    #[test]
    fn change_sync_modes_build_correct_lsp_notifications() {
        let incremental = change_params(
            "file:///workspace/a.rs",
            &rope("a🌎b"),
            &rope("a🌎c"),
            5,
            2,
            None,
        )
        .unwrap();
        assert_eq!(incremental.text_document.version, 5);
        assert_eq!(
            incremental.content_changes[0].range,
            Some(Range::new(Position::new(0, 3), Position::new(0, 4)))
        );
        assert_eq!(incremental.content_changes[0].text, "c");
        let full = change_params(
            "file:///workspace/a.rs",
            &rope("old"),
            &rope("new"),
            6,
            1,
            None,
        )
        .unwrap();
        assert_eq!(full.content_changes[0].range, None);
        assert_eq!(full.content_changes[0].text, "new");
        assert!(change_params(
            "file:///workspace/a.rs",
            &rope("old"),
            &rope("new"),
            6,
            0,
            None
        )
        .is_none());
    }

    fn rope(text: &str) -> graphite_text::Rope {
        graphite_text::Rope::from_str(text)
    }

    #[test]
    fn known_edits_are_sent_as_they_are_to_incremental_servers() {
        let mut document = graphite_text::Buffer::new();
        let mut view = graphite_text::SelectionState::default();
        {
            let mut editor = document.edit(&mut view, graphite_text::ViewId(1));
            editor.insert("fn a() {}\n");
        }
        let before = document.revision();
        let previous = document.rope().clone();
        {
            let mut editor = document.edit(&mut view, graphite_text::ViewId(1));
            editor.set_selection(3, 4);
            editor.insert("🌎");
            editor.set_selection(0, 0);
            editor.insert("// x\n");
        }
        let edits: Vec<_> = document
            .edits_since(before)
            .unwrap()
            .iter()
            .map(recorded_change)
            .collect();
        assert_eq!(edits.len(), 2);
        assert_eq!(
            edits[0].range,
            Some(Range::new(Position::new(0, 3), Position::new(0, 4)))
        );
        assert_eq!(edits[0].text, "🌎");
        assert_eq!(edits[1].text, "// x\n");

        let params = change_params(
            "file:///workspace/a.rs",
            &previous,
            document.rope(),
            7,
            2,
            Some(edits.clone()),
        )
        .unwrap();
        assert_eq!(params.content_changes, edits);
        // Without known edits, the one differing range is computed from the two texts.
        let fallback = change_params(
            "file:///workspace/a.rs",
            &previous,
            document.rope(),
            7,
            2,
            None,
        )
        .unwrap();
        assert_eq!(fallback.content_changes.len(), 1);
        assert_eq!(
            fallback.content_changes[0].range,
            Some(Range::new(Position::new(0, 0), Position::new(0, 4)))
        );
        assert_eq!(fallback.content_changes[0].text, "// x\nfn 🌎");
    }

    #[test]
    fn identical_texts_produce_an_empty_change() {
        let event = incremental_text_change(&rope("same 🌎"), &rope("same 🌎"));
        assert_eq!(
            event.range,
            Some(Range::new(Position::new(0, 7), Position::new(0, 7)))
        );
        assert_eq!(event.text, "");
    }

    #[test]
    fn missing_sync_capability_does_not_send_document_changes() {
        assert_eq!(text_sync_kind(None), 0);
        assert_eq!(text_sync_kind(Some(&json!(2))), 2);
        assert_eq!(
            text_sync_kind(Some(&json!({"openClose": true, "change": 1}))),
            1
        );
        assert_eq!(text_sync_kind(Some(&json!({"openClose": true}))), 0);
    }

    #[test]
    fn publish_diagnostics_notification_is_parsed_for_its_document() {
        let (event_tx, event_rx) = mpsc::channel();
        let mut pending = HashMap::new();
        dispatch_server_message(
            Message::Notification(Notification {
                method: "textDocument/publishDiagnostics".into(),
                params: json!({
                    "uri": "file:///workspace/main.rs",
                    "version": 9,
                    "diagnostics": [{
                        "range": {"start": {"line": 2, "character": 1}, "end": {"line": 2, "character": 4}},
                        "message": "unexpected token",
                        "severity": 1
                    }]
                }),
            }),
            &mut pending,
            &event_tx,
            &Translator::english(),
            &[],
        );
        match event_rx.recv().unwrap() {
            LspUiEvent::Diagnostics {
                uri,
                version,
                diagnostics,
            } => {
                assert_eq!(uri, "file:///workspace/main.rs");
                assert_eq!(version, Some(9));
                assert_eq!(diagnostics[0].message, "unexpected token");
            }
            event => panic!("unexpected LSP event: {event:?}"),
        }
    }

    #[test]
    fn completion_response_is_correlated_to_the_ui_request() {
        let (event_tx, event_rx) = mpsc::channel();
        let mut pending = HashMap::from([(4, (88, "completion"))]);
        dispatch_server_message(
            Message::Response(lsp_server::Response {
                id: RequestId::from(4),
                result: Some(json!([{"label": "println!"}])),
                error: None,
            }),
            &mut pending,
            &event_tx,
            &Translator::english(),
            &[],
        );
        match event_rx.recv().unwrap() {
            LspUiEvent::Completion { request_id, items } => {
                assert_eq!(request_id, 88);
                assert_eq!(items[0].label, "println!");
            }
            event => panic!("unexpected LSP event: {event:?}"),
        }
    }

    #[test]
    fn code_action_response_parses_workspace_edits_for_the_requested_diagnostic() {
        let (event_tx, event_rx) = mpsc::channel();
        let mut pending = HashMap::from([(7, (91, "codeActions"))]);
        dispatch_server_message(
            Message::Response(lsp_server::Response {
                id: RequestId::from(7),
                result: Some(json!([{
                    "title": "Replace token",
                    "kind": "quickfix",
                    "edit": {"changes": {"file:///workspace/main.rs": [{
                        "range": {"start": {"line": 0, "character": 1}, "end": {"line": 0, "character": 2}},
                        "newText": "x"
                    }]}}
                }])),
                error: None,
            }),
            &mut pending,
            &event_tx,
            &Translator::english(),
            &[],
        );
        match event_rx.recv().unwrap() {
            LspUiEvent::CodeActions {
                request_id,
                actions,
                error,
            } => {
                assert_eq!(request_id, 91);
                assert_eq!(actions.len(), 1);
                assert!(error.is_none());
                let CodeActionOrCommand::CodeAction(action) = &actions[0] else {
                    panic!("expected a code action")
                };
                assert_eq!(action.title, "Replace token");
                assert!(action.edit.is_some());
            }
            event => panic!("unexpected LSP event: {event:?}"),
        }
    }

    #[test]
    fn code_action_server_errors_reach_the_ui_instead_of_looking_like_no_fixes() {
        let (event_tx, event_rx) = mpsc::channel();
        let mut pending = HashMap::from([(8, (92, "codeActions"))]);
        dispatch_server_message(
            Message::Response(lsp_server::Response {
                id: RequestId::from(8),
                result: None,
                error: Some(lsp_server::ResponseError {
                    code: -32603,
                    message: "server failed".into(),
                    data: None,
                }),
            }),
            &mut pending,
            &event_tx,
            &Translator::english(),
            &[],
        );
        match event_rx.recv().unwrap() {
            LspUiEvent::CodeActions {
                request_id,
                actions,
                error,
            } => {
                assert_eq!(request_id, 92);
                assert!(actions.is_empty());
                assert_eq!(error.as_deref(), Some("server failed"));
            }
            event => panic!("unexpected LSP event: {event:?}"),
        }
    }

    #[test]
    fn missing_server_executable_reports_status_without_panicking() {
        let config = ServerConfig {
            extension: "none".into(),
            language_id: "test".into(),
            command: "graphite-no-such-lsp-executable-84729".into(),
            args: Vec::new(),
        };
        let (command_tx, command_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        run_server(
            config,
            std::env::temp_dir(),
            command_rx,
            event_tx,
            Translator::english(),
        );
        assert!(command_tx
            .send(WorkerMessage::Command(LspCommand::Shutdown))
            .is_err());
        assert!(
            matches!(event_rx.recv().unwrap(), LspUiEvent::Status(status) if status.contains("Could not start"))
        );
    }
}

#[cfg(test)]
mod command_tests;
