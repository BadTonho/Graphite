//! UI-thread plugin ownership. Blocking package/network/runtime work stays on workers.
use super::*;
use graphite_plugins::{
    catalog::{Asset, Repository, RepositoryDetails},
    manifest::Metadata,
    open_vsx::Extension,
    store::{Installed, Store},
    Result,
};
use std::{collections::BTreeMap, sync::mpsc, time::Instant};
mod accessibility;
mod actions;
mod bisect;
pub(crate) mod context_menu;
mod detail_tab;
pub(crate) mod drawing;
mod layout;
pub(crate) mod native_view;
mod panel;
mod picker;
mod runtime;
#[cfg(test)]
mod tests;
mod toolbar;
mod updates;
pub(crate) mod vsix;
pub(crate) use detail_tab::InstalledPluginDetailTab;
use layout::PluginsTab;
pub(crate) use vsix::eligible as vsix_extension_runnable;
pub(crate) use vsix::HierarchyKind as VsixHierarchyKind;
pub(crate) use vsix::{file_changes, DecorationMark, FileChange, VsixLanguageFeature};

// Outcomes are short-lived messages from a worker thread; boxing the runtime would only add a hop.
#[allow(clippy::large_enum_variant)]
enum Outcome {
    Refreshed(Vec<Installed>),
    Installed(String, Result<Vec<Installed>>),
    BulkChanged(Vec<Installed>, usize),
    SidebarReload(Vec<Installed>, Option<Result<updates::SearchResults>>),
    UpdatesChecked(updates::CheckResult),
    UpdatePreview(updates::DownloadedUpdate),
    LocalPreview(PathBuf, Metadata),
    VsixPicked(Option<PathBuf>),
    OpenVsx(Vec<Extension>),
    Graphite(Vec<Repository>),
    /// Handled when received; the sidebar does not request the asset list yet.
    #[cfg_attr(not(test), allow(dead_code))]
    GraphiteAssets(Repository, Vec<Asset>),
    GraphiteDetails(String, RepositoryDetails),
    Preview(tempfile::TempDir, PathBuf, Metadata),
    Notice(String),
    Started(String, u64, super::extension_host::ExtensionRuntime),
}
#[derive(Default)]
pub(crate) struct Plugins {
    pub hosts: BTreeMap<String, super::extension_host::ExtensionRuntime>,
    pub visible: bool,
    pub focused: bool,
    pub(in crate::app) installed: Vec<Installed>,
    open_vsx: Vec<Extension>,
    graphite: Vec<Repository>,
    graphite_assets: Option<(Repository, Vec<Asset>)>,
    pub(super) graphite_details: Vec<GraphiteDetailTab>,
    pub(super) active_graphite_detail: Option<(u64, String)>,
    graphite_details_loading: Option<String>,
    pub(super) installed_details: Vec<InstalledPluginDetailTab>,
    pub(super) active_installed_detail: Option<(u64, String)>,
    preview: Option<(PathBuf, Metadata)>,
    vsix_picker_directory: Option<PathBuf>,
    trust: Option<String>,
    tab: PluginsTab,
    /// Whether the list of each tab is folded under its header bar.
    section_collapsed: [bool; 3],
    query: String,
    path_input: bool,
    editing: bool,
    index: usize,
    scroll: usize,
    message: String,
    worker: Option<mpsc::Receiver<Result<Outcome>>>,
    pub(in crate::app) store: Option<Store>,
    next_session: u64,
    startup: Vec<String>,
    starting: Option<String>,
    trust_generation: u64,
    errors: BTreeMap<String, String>,
    temporary: Option<tempfile::TempDir>,
    downloaded_update: Option<updates::DownloadedUpdate>,
    update_state: updates::UpdateState,
    toolbar_menu: Option<toolbar::Menu>,
    toolbar_focus: Option<usize>,
    pub(crate) context_menu: Option<context_menu::PluginContextMenu>,
    bisect: Option<bisect::Bisect>,
    running_scroll: Option<usize>,
    trust_queue: std::collections::VecDeque<String>,
    pub(crate) vsix: Option<vsix::Runtime>,
    vsix_generation: u64,
    /// Set while the extension host's messages are being handled (its runtime is taken out).
    pub(crate) vsix_polling: bool,
    pub(crate) native_tree_views: BTreeMap<String, super::extension_host::NativeTreeView>,
    pub(crate) native_webview: Option<super::extension_host::NativeWebviewPanel>,
    pub(crate) pending_commands: Vec<super::extension_host::PendingActivationCommand>,
    pub(crate) activity_bar_icons: crate::app::window::activity_bar_icons::PluginIconCache,
}

#[derive(Clone)]
pub(crate) struct GraphiteDetailTab {
    pub repository: String,
    pub group: u64,
    pub details: Option<RepositoryDetails>,
    pub loading: bool,
    pub error: Option<String>,
    pub scroll_line: usize,
    pub choosing_asset: bool,
    pub selected_asset: usize,
}
impl Plugins {
    pub(crate) fn installed_plugins(&self) -> &[Installed] {
        &self.installed
    }

    #[cfg(test)]
    pub(crate) fn installed_plugins_mut(&mut self) -> &mut Vec<Installed> {
        &mut self.installed
    }

    pub fn pending(&self) -> bool {
        self.worker.is_some()
            || self.vsix.as_ref().is_some_and(vsix::Runtime::pending)
            || self.hosts.values().any(|h| {
                h.activation_deadline.is_some()
                    || h.supervisor.as_ref().is_some_and(|s| {
                        s.state == graphite_extension_host::HostState::Starting
                            || !s.pending.is_empty()
                    })
                    || !h.incoming.is_empty()
            })
    }
}
impl Drop for Plugins {
    fn drop(&mut self) {
        for host in self.hosts.values_mut() {
            if let Some(supervisor) = host.supervisor.as_mut() {
                supervisor.shutdown();
            }
        }
    }
}
impl App {
    pub(crate) fn refresh_plugins_for_profile(&mut self) {
        self.secondary_plugin = None;
        self.stop_workspace_plugins();
        // Discard any in-flight UI result from the previous profile. Its worker
        // owns a clone of the old profile's store and may safely finish there.
        self.plugins.worker = None;
        self.plugins.store = None;
        self.plugins.installed.clear();
        self.plugins.activity_bar_icons.clear();
        self.plugins.installed_details.clear();
        self.plugins.active_installed_detail = None;
        self.plugins.vsix_picker_directory = None;
        self.leave_plugin_details();
        self.plugins.update_state = Default::default();
        self.plugins.bisect = None;
        self.plugins.running_scroll = None;
        self.plugins.trust_queue.clear();
        self.initialize_plugins();
    }

    pub(crate) fn start_workspace_trusted_plugins(&mut self) {
        self.activate_secondary_plugin();
        let mut startup = std::mem::take(&mut self.plugins.startup);
        if let Some(starting) = &self.plugins.starting {
            if !startup.contains(starting) {
                startup.push(starting.clone());
            }
        }
        let approved = self
            .plugins
            .installed
            .iter()
            .filter(|record| {
                matches!(record.metadata, Metadata::Native(_))
                    && record.enabled
                    && record.trusted_version.as_deref() == Some(record.metadata.version())
            })
            .map(|record| record.metadata.id().to_owned())
            .collect::<Vec<_>>();
        for id in approved {
            if !startup.contains(&id) {
                startup.push(id);
            }
        }
        self.plugins.startup = startup;
    }

    pub(crate) fn stop_workspace_plugins(&mut self) {
        self.stop_vsix();
        self.plugins.trust_generation = self.plugins.trust_generation.wrapping_add(1);
        self.plugins.startup.clear();
        self.plugins.starting = None;
        let ids = self.plugins.hosts.keys().cloned().collect::<Vec<_>>();
        for id in ids {
            self.stop_plugin(&id);
        }
    }

    pub(crate) fn initialize_plugins(&mut self) {
        self.plugins.store = Some(Store::new(self.profile_root.join("plugins")));
        self.load_plugin_auto_updates();
        self.plugin_job(|store| Ok(Outcome::Refreshed(store.list()?)));
    }
    #[cfg(test)]
    pub(crate) fn use_plugin_store(&mut self, path: PathBuf) {
        self.plugins.store = Some(Store::new(path));
    }
    #[cfg(test)]
    pub(crate) fn plugin_store_root(&self) -> Option<&std::path::Path> {
        self.plugins
            .store
            .as_ref()
            .map(|store| store.root.as_path())
    }
    /// Focuses the sidebar and dismisses editor popups that would steal typing.
    pub(crate) fn focus_plugins(&mut self) {
        self.plugins.focused = true;
        self.completion_items.clear();
        self.quick_fix_visible = false;
        self.snippet_query = None;
    }
    pub(crate) fn open_plugins(&mut self) {
        self.scm.visible = false;
        self.close_project_search();
        self.plugins.visible = true;
        self.focus_plugins();
        if self.plugins.store.is_none() {
            self.initialize_plugins();
        }
    }
    pub(crate) fn close_plugins(&mut self) {
        self.leave_plugin_details();
        self.plugins.running_scroll = None;
        self.plugins.visible = false;
        self.plugins.focused = false;
    }
    fn plugin_job(&mut self, job: impl FnOnce(Store) -> Result<Outcome> + Send + 'static) {
        if self.plugins.worker.is_some() {
            return;
        }
        let Some(store) = self.plugins.store.clone() else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        let proxy = self.event_proxy.clone();
        self.plugins.message = self.t("plugins.loading").into();
        self.plugins.worker = Some(rx);
        std::thread::spawn(move || {
            let result = job(store);
            let _ = tx.send(result);
            if let Some(proxy) = proxy {
                let _ = proxy.send_event(UserEvent::ExtensionHostWake);
            }
        });
    }
    pub(crate) fn search_plugins(&mut self) {
        let query = self.plugins.query.clone();
        let tab = self.plugins.tab;
        self.plugins.graphite_assets = None;
        self.plugins.index = 0;
        self.plugins.scroll = 0;
        match tab {
            PluginsTab::OpenVsx => {
                self.plugins.open_vsx.clear();
                self.plugin_job(move |_| {
                    let registry = graphite_plugins::open_vsx::Registry::new()?;
                    Ok(Outcome::OpenVsx(registry.search(&query, 30)?))
                });
            }
            PluginsTab::Graphite => {
                self.plugins.graphite.clear();
                self.plugin_job(move |_| {
                    let mut catalog = graphite_plugins::catalog::Catalog::new()?;
                    Ok(Outcome::Graphite(catalog.search(&query, 1)?))
                });
            }
            PluginsTab::Installed => {}
        }
    }
}

fn new_plugin_download(root: &Path) -> Result<tempfile::TempDir> {
    std::fs::create_dir_all(root).map_err(|error| error.to_string())?;
    tempfile::Builder::new()
        .prefix(".plugin-download-")
        .tempdir_in(root)
        .map_err(|error| error.to_string())
}
