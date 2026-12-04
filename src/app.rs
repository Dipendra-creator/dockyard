//! Application state, message handling and Docker actions. Rendering lives in
//! the `ui` modules, which add `impl AppView` blocks.

use crate::docker::*;
use crate::format;
use crate::prefs::Prefs;
use crate::docker::conn::Endpoint;
use crate::engines::{self, Kind, Probe};
use crate::migrate::{self, MigEvent};
use crate::tray::{self, TrayAction, TrayState};
use crate::ui::gordon::{Gordon, GordonEvent};
use crate::ui::logs::{LevelFilter, LogLine};
use crate::updater::{self, Release, Updater};
use crate::ui::terminal::TerminalView;
use crate::ui::text_input::{InputEvent, TextInput};
use crate::worker::{self, notify, send, Tx};
use futures::channel::mpsc::unbounded;
use futures::StreamExt;
use gpui::{
    actions, App, AppContext, ClipboardItem, Context, Entity, FocusHandle, Focusable, Pixels, Point,
    ScrollHandle, SharedString, UniformListScrollHandle, Window,
};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

actions!(
    dockyard,
    [
        Quit,
        FocusSearch,
        FocusPageSearch,
        Refresh,
        CloseOverlay,
        GoContainers,
        GoImages,
        GoVolumes,
        GoBuilds,
        GoHub,
        GoNetworks,
        GoActivity,
        GoDisk,
        OpenSettings,
        CloseWindow,
        Minimize,
    ]
);

pub const HISTORY: usize = 60;
pub const MAX_LOG_LINES: usize = 20_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Gordon,
    Containers,
    Images,
    Volumes,
    Kubernetes,
    Builds,
    Models,
    Toolkit,
    Hub,
    Scout,
    Extensions,
    Settings,
    Networks,
    Activity,
    Disk,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Engine {
    Connecting,
    Running,
    Stopped(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotifyKind {
    Info,
    Success,
    Error,
}

pub struct Notification {
    pub id: u64,
    pub kind: NotifyKind,
    pub text: String,
    pub at: i64,
    pub shown_at: Instant,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct RefreshSet {
    pub containers: bool,
    pub images: bool,
    pub volumes: bool,
    pub df: bool,
    pub info: bool,
    pub networks: bool,
}

impl RefreshSet {
    pub fn all() -> Self {
        Self {
            containers: true,
            images: true,
            volumes: true,
            df: true,
            info: true,
            networks: true,
        }
    }
    fn merge(&mut self, o: RefreshSet) {
        self.networks |= o.networks;
        self.containers |= o.containers;
        self.images |= o.images;
        self.volumes |= o.volumes;
        self.df |= o.df;
        self.info |= o.info;
    }
    fn any(&self) -> bool {
        self.containers || self.images || self.volumes || self.df || self.info || self.networks
    }
}

#[derive(Clone, Default, Debug)]
pub struct StatPoint {
    pub cpu: f32,
    pub mem: f32,
    pub rx: f32,
    pub tx: f32,
    pub read: f32,
    pub write: f32,
}

#[derive(Default)]
pub struct ContainerStats {
    pub latest: StatSample,
    pub history: VecDeque<StatPoint>,
    prev: Option<(Instant, StatSample)>,
    pub rx_rate: f64,
    pub tx_rate: f64,
    pub read_rate: f64,
    pub write_rate: f64,
}

#[derive(Clone, Debug)]
pub struct FileEntry {
    pub name: String,
    pub is_dir: bool,
    pub is_link: bool,
    pub size: String,
    pub perms: String,
    pub modified: String,
}

pub enum Msg {
    Engine(bool, String),
    Info(Info),
    Version(Version),
    Containers(Vec<ContainerSummary>),
    Images(Vec<ImageSummary>),
    Volumes(Vec<Volume>),
    Df(DiskUsage),
    LoadError(String),
    Event(Event),
    Refresh(RefreshSet),
    Stats(String, StatSample),
    StatsEnded(String),
    Notify(NotifyKind, String),
    ActionDone(String),
    Logs { gen: u64, lines: Vec<Arc<LogLine>> },
    LogsEnded { gen: u64, error: Option<String> },
    Inspect {
        id: String,
        json: Result<serde_json::Value, String>,
        image: Option<serde_json::Value>,
    },
    Networks(Vec<Network>),
    Top { id: String, result: Result<TopResult, String> },
    Update(String, UpdateState),
    UpdatesDone,
    RenameDone(Result<String, String>),
    NetworkCreated(Result<String, String>),
    Gordon { gen: u64, ev: GordonEvent },
    ClaudeDetected(Result<std::path::PathBuf, String>),
    UpdateChecked { manual: bool, result: Result<Release, String> },
    UpdateDownloaded(Result<std::path::PathBuf, String>),
    UpdateInstalled(Result<std::path::PathBuf, String>),
    Engines(Vec<(Kind, Probe)>),
    CustomProbe(Result<Probe, String>),
    EngineTaskLine(String),
    EngineTaskDone(Result<(), String>),
    Migrate(MigEvent),
    ImageData {
        id: String,
        inspect: Result<serde_json::Value, String>,
        history: Result<Vec<HistoryItem>, String>,
    },
    Files { container: String, path: String, result: Result<Vec<FileEntry>, String> },
    FileContent { container: String, path: String, result: Result<String, String> },
    PullProgress(String),
    PullDone(Result<String, String>),
    RunDone(Result<String, String>),
    VolumeCreated(Result<String, String>),
    Hub(Result<Vec<HubSearchResult>, String>),
}

// ---- Page UI state ------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
pub enum Col {
    Id,
    Image,
    Ports,
    Cpu,
    Memory,
    MemPct,
    LastStarted,
}

impl Col {
    pub const ALL: [Col; 7] = [
        Col::Id,
        Col::Image,
        Col::Ports,
        Col::Cpu,
        Col::Memory,
        Col::MemPct,
        Col::LastStarted,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Col::Id => "Container ID",
            Col::Image => "Image",
            Col::Ports => "Port(s)",
            Col::Cpu => "CPU (%)",
            Col::Memory => "Memory usage / limit",
            Col::MemPct => "Memory (%)",
            Col::LastStarted => "Last started",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum SortKey {
    Name,
    Id,
    Image,
    Ports,
    Cpu,
    Memory,
    MemPct,
    LastStarted,
    Tag,
    Created,
    Size,
}

pub struct ContainersUi {
    pub search: Entity<TextInput>,
    pub only_running: bool,
    pub sort: (SortKey, bool),
    pub expanded: HashSet<String>,
    pub selected: HashSet<String>,
    pub visible: HashSet<Col>,
    pub show_charts: bool,
    pub scroll: ScrollHandle,
}

pub struct ImagesUi {
    pub search: Entity<TextInput>,
    pub sort: (SortKey, bool),
    pub selected: HashSet<String>,
    pub scroll: ScrollHandle,
    pub last_refresh: i64,
}

pub struct VolumesUi {
    pub search: Entity<TextInput>,
    pub sort: (SortKey, bool),
    pub selected: HashSet<String>,
    pub scroll: ScrollHandle,
}

pub struct HubUi {
    pub search: Entity<TextInput>,
    pub results: Option<Result<Vec<HubSearchResult>, String>>,
    pub loading: bool,
    pub scroll: ScrollHandle,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DetailTab {
    Overview,
    Processes,
    Logs,
    Inspect,
    Mounts,
    Exec,
    Files,
    Stats,
}

#[derive(Clone, Debug, PartialEq)]
pub enum UpdateState {
    Checking,
    UpToDate,
    Available,
    Unknown(String),
}

#[derive(Clone, Debug)]
pub struct ActivityEntry {
    pub time: i64,
    pub kind: String,
    pub action: String,
    pub name: String,
    pub id: String,
    pub detail: String,
}

pub struct EngineTask {
    pub title: String,
    pub kind: Option<Kind>,
    pub lines: Vec<String>,
    pub running: bool,
    pub result: Option<Result<(), String>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MigPhase {
    Plan,
    Running,
    Done,
}

pub struct MigrationUi {
    pub target: Endpoint,
    pub target_name: String,
    pub source_name: String,
    pub source_kind: Kind,
    pub plan: migrate::Plan,
    pub phase: MigPhase,
    pub rows: Vec<migrate::Row>,
    pub summary: Option<(usize, usize, usize)>,
    pub cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub scroll: ScrollHandle,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingsTab {
    About,
    General,
    Appearance,
    Gordon,
    Notifications,
    Updates,
    CleanUp,
    Shortcuts,
}

pub struct NetworksUi {
    pub search: Entity<TextInput>,
    pub scroll: ScrollHandle,
    pub detail: Option<String>,
}

pub struct ActivityUi {
    pub search: Entity<TextInput>,
    pub scroll: ScrollHandle,
    pub paused: bool,
    pub kind: Option<&'static str>,
}

pub struct ContainerDetail {
    pub id: String,
    pub tab: DetailTab,
    pub logs: Vec<Arc<LogLine>>,
    pub logs_gen: u64,
    pub logs_filter: LevelFilter,
    pub logs_cancel: CancelToken,
    pub logs_follow: bool,
    pub logs_ended: bool,
    pub logs_error: Option<String>,
    pub logs_scroll: UniformListScrollHandle,
    pub logs_search: Entity<TextInput>,
    pub inspect: Option<Result<serde_json::Value, String>>,
    pub inspect_lines: Vec<SharedString>,
    pub inspect_scroll: UniformListScrollHandle,
    pub image_inspect: Option<serde_json::Value>,
    pub terminal: Option<Entity<TerminalView>>,
    pub overview_scroll: ScrollHandle,
    pub reveal_env: bool,
    pub top: Option<Result<TopResult, String>>,
    pub top_scroll: ScrollHandle,
    pub files_path: String,
    pub files: Option<Result<Vec<FileEntry>, String>>,
    pub files_loading: bool,
    pub file_view: Option<(String, Result<Vec<SharedString>, String>)>,
    pub files_scroll: ScrollHandle,
    pub file_scroll: UniformListScrollHandle,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ImageTab {
    Layers,
    Inspect,
}

pub struct ImageDetail {
    pub id: String,
    pub name: String,
    pub tag: String,
    pub tab: ImageTab,
    pub history: Option<Result<Vec<HistoryItem>, String>>,
    pub inspect_lines: Vec<SharedString>,
    pub inspect: Option<serde_json::Value>,
    pub inspect_scroll: UniformListScrollHandle,
    pub scroll: ScrollHandle,
}

#[derive(Clone, Debug)]
pub enum DeleteAction {
    Containers(Vec<(String, String)>),
    Images(Vec<(String, String)>),
    Volumes(Vec<String>),
    Networks(Vec<(String, String)>),
    Prune(&'static str),
}

pub enum Modal {
    Confirm {
        title: String,
        body: String,
        confirm: String,
        action: DeleteAction,
    },
    Run {
        image: String,
        name: Entity<TextInput>,
        ports: Entity<TextInput>,
        env: Entity<TextInput>,
        volumes: Entity<TextInput>,
        busy: bool,
        error: Option<String>,
    },
    Pull {
        input: Entity<TextInput>,
        lines: Vec<String>,
        busy: bool,
        error: Option<String>,
    },
    CreateVolume {
        input: Entity<TextInput>,
        busy: bool,
        error: Option<String>,
    },
    Rename {
        id: String,
        input: Entity<TextInput>,
        busy: bool,
        error: Option<String>,
    },
    CreateNetwork {
        input: Entity<TextInput>,
        busy: bool,
        error: Option<String>,
    },
    Migrate,
}

#[derive(Clone, Debug)]
pub enum MenuKind {
    Container(String),
    Group(String),
    Image(String, String),
    Volume(String),
    Network(String),
    Columns,
    Engine,
    Apps,
}

pub struct MenuState {
    pub kind: MenuKind,
    pub pos: Point<Pixels>,
}

// ---- The root view -------------------------------------------------------------

/// Optional startup target from the command line.
#[derive(Clone, Debug, Default)]
pub struct Startup {
    pub page: Option<Page>,
    pub container: Option<String>,
    pub detail_tab: Option<DetailTab>,
    pub settings_tab: Option<SettingsTab>,
    pub update_now: bool,
    /// Launched at login: stay in the menu bar.
    pub background: bool,
}

impl Startup {
    pub fn from_args() -> Self {
        let mut s = Startup::default();
        let args: Vec<String> = std::env::args().collect();
        let mut i = 1;
        while i < args.len() {
            let next = args.get(i + 1).cloned();
            match args[i].as_str() {
                "--page" => {
                    s.page = next.as_deref().and_then(|p| match p {
                        "containers" => Some(Page::Containers),
                        "images" => Some(Page::Images),
                        "volumes" => Some(Page::Volumes),
                        "builds" => Some(Page::Builds),
                        "hub" => Some(Page::Hub),
                        "settings" => Some(Page::Settings),
                        "networks" => Some(Page::Networks),
                        "activity" => Some(Page::Activity),
                        "disk" => Some(Page::Disk),
                        "gordon" => Some(Page::Gordon),
                        _ => None,
                    });
                    i += 1;
                }
                "--container" => {
                    s.container = next;
                    i += 1;
                }
                "--settings" => {
                    s.page = Some(Page::Settings);
                    s.settings_tab = next.as_deref().and_then(|t| match t {
                        "general" | "engine" => Some(SettingsTab::General),
                        "about" => Some(SettingsTab::About),
                        "appearance" => Some(SettingsTab::Appearance),
                        "gordon" => Some(SettingsTab::Gordon),
                        "notifications" => Some(SettingsTab::Notifications),
                        "updates" => Some(SettingsTab::Updates),
                        "cleanup" => Some(SettingsTab::CleanUp),
                        "shortcuts" => Some(SettingsTab::Shortcuts),
                        _ => None,
                    });
                    i += 1;
                }
                "--update" => s.update_now = true,
                "--background" => s.background = true,
                "--tab" => {
                    s.detail_tab = next.as_deref().and_then(|t| match t {
                        "logs" => Some(DetailTab::Logs),
                        "inspect" => Some(DetailTab::Inspect),
                        "mounts" => Some(DetailTab::Mounts),
                        "exec" => Some(DetailTab::Exec),
                        "files" => Some(DetailTab::Files),
                        "stats" => Some(DetailTab::Stats),
                        "overview" => Some(DetailTab::Overview),
                        "processes" => Some(DetailTab::Processes),
                        _ => None,
                    });
                    i += 1;
                }
                _ => {}
            }
            i += 1;
        }
        s
    }
}

pub struct AppView {
    pub startup: Startup,
    pub docker: Docker,
    pub tx: Tx,
    pub focus: FocusHandle,
    pub engine: Engine,
    pub info: Option<Info>,
    pub version: Option<Version>,
    pub containers: Vec<ContainerSummary>,
    pub images: Vec<ImageSummary>,
    pub volumes: Vec<Volume>,
    pub df: Option<DiskUsage>,
    pub loaded: RefreshSet,
    pub stats: HashMap<String, ContainerStats>,
    stat_streams: HashMap<String, CancelToken>,
    pub cpu_history: VecDeque<f32>,
    pub mem_history: VecDeque<f32>,
    pub pending: HashSet<String>,
    pending_refresh: RefreshSet,
    refresh_scheduled: bool,
    next_id: u64,
    ticks: u64,

    pub page: Page,
    pub containers_ui: ContainersUi,
    pub images_ui: ImagesUi,
    pub volumes_ui: VolumesUi,
    pub hub_ui: HubUi,
    pub detail: Option<ContainerDetail>,
    pub image_detail: Option<ImageDetail>,
    pub volume_detail: Option<String>,
    pub header_search: Entity<TextInput>,
    pub header_dropdown: bool,
    pub menu: Option<MenuState>,
    pub modal: Option<Modal>,
    pub notifications: Vec<Notification>,
    pub toasts: Vec<u64>,
    pub unread: usize,
    pub notif_panel: bool,
    pub page_scroll: ScrollHandle,
    pub networks: Vec<Network>,
    pub networks_ui: NetworksUi,
    pub activity: VecDeque<ActivityEntry>,
    pub activity_ui: ActivityUi,
    pub connected_at: i64,
    user_stopping: HashMap<String, Instant>,
    pub image_updates: HashMap<String, UpdateState>,
    pub checking_updates: bool,
    pub palette_index: usize,
    pub prefs: Prefs,
    saved_prefs: Prefs,
    pub settings_tab: SettingsTab,
    pub updater: Updater,
    pub gordon: Gordon,
    /// Channel for app-level work that must survive engine switches.
    pub app_tx: Tx,
    conn_gen: u64,
    supervisor_stop: CancelToken,
    pub engine_probes: Vec<(Kind, Probe)>,
    pub probing: bool,
    pub custom_endpoint: Entity<TextInput>,
    pub custom_probe: Option<Result<Probe, String>>,
    pub engine_task: Option<EngineTask>,
    pub engine_wait: Option<(Kind, Instant)>,
    pub colima_cfg: (u32, u32, u32),
    pub migration: Option<MigrationUi>,
    autostart_done: bool,
    tray_last: Option<TrayState>,
    tray_engines: Vec<Endpoint>,
}

impl AppView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let saved_engine = Prefs::load().engine;
        let docker = match Endpoint::from_docker_host(&saved_engine) {
            Some(e) if !saved_engine.is_empty() => Docker::with_endpoint(e),
            _ => Docker::detect(),
        };
        // Engine messages (replaced on every engine switch) and app messages.
        let (tx, rx) = unbounded::<Msg>();
        Self::spawn_pump(rx, Some(1), cx);
        let (app_tx, app_rx) = unbounded::<Msg>();
        Self::spawn_pump(app_rx, None, cx);

        // 1s ticker for charts, relative times and toast expiry.
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            if this.update(cx, |view, cx| view.tick(cx)).is_err() {
                break;
            }
        })
        .detach();

        let supervisor_stop = CancelToken::new();
        worker::supervisor(docker.clone(), tx.clone(), supervisor_stop.clone());

        let containers_search = Self::make_input("Search", window, cx);
        let images_search = Self::make_input("Search", window, cx);
        let volumes_search = Self::make_input("Search", window, cx);
        let hub_search = Self::make_input("Search Docker Hub (press Enter)", window, cx);
        let header_search = cx.new(|cx| TextInput::new("Search", cx).placeholder_color(0xffffff));

        cx.subscribe_in(&header_search, window, |this, _, ev: &InputEvent, window, cx| {
            match ev {
                InputEvent::Changed(_) => {
                    this.header_dropdown = true;
                    this.palette_index = 0;
                }
                InputEvent::Escape => {
                    this.header_dropdown = false;
                    this.header_search.update(cx, |i, cx| i.clear(cx));
                    window.focus(&this.focus);
                }
                InputEvent::Up => {
                    this.palette_index = this.palette_index.saturating_sub(1);
                }
                InputEvent::Down => {
                    this.palette_index += 1;
                }
                InputEvent::Submit(_) => {
                    this.palette_submit(window, cx);
                }
            }
            cx.notify();
        })
        .detach();

        cx.subscribe_in(&hub_search, window, |this, _, ev: &InputEvent, window, cx| {
            match ev {
                InputEvent::Submit(t) => this.search_hub(t.to_string(), cx),
                InputEvent::Escape => window.focus(&this.focus),
                _ => {}
            }
            cx.notify();
        })
        .detach();

        let prefs = Prefs::load();
        prefs.apply_appearance();
        let visible: HashSet<Col> = prefs.visible_cols.iter().cloned().collect();
        let networks_search = Self::make_input("Search", window, cx);
        let custom_endpoint = Self::make_input("unix:///path/docker.sock, tcp://host:2375 or npipe:////./pipe/name", window, cx);
        let gordon_input = Self::make_input("Ask anything about your containers, images or Docker…", window, cx);
        cx.subscribe_in(&gordon_input, window, |this, _, ev: &InputEvent, _w, cx| {
            if let InputEvent::Submit(t) = ev {
                this.gordon_send(t.to_string(), cx);
            }
        })
        .detach();
        updater::cleanup();
        let activity_search = Self::make_input("Filter events", window, cx);

        let focus = cx.focus_handle();
        window.focus(&focus);
        crate::platform::configure_titlebar(window);

        // Menu bar icon: clicks arrive here as TrayActions.
        let (tray_tx, mut tray_rx) = unbounded::<TrayAction>();
        tray::install(tray_tx);
        cx.spawn(async move |this, cx| {
            while let Some(action) = tray_rx.next().await {
                if this.update(cx, |view, cx| view.handle_tray(action, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        // Closing the window keeps Dockyard in the menu bar (like Docker Desktop).
        let weak = cx.entity().downgrade();
        window.on_window_should_close(cx, move |_window, cx| {
            let keep = weak.upgrade().map(|v| v.read(cx).prefs.keep_in_menu_bar).unwrap_or(false);
            if keep && tray::available() {
                tray::hide_to_menu_bar();
                false
            } else {
                true
            }
        });
        cx.defer_in(window, |_, window, _| crate::platform::refresh_traffic_lights(window));

        let startup = Startup::from_args();
        let startup_settings_tab = startup.settings_tab;
        if startup.background {
            // Wait for the window to be on screen, then tuck it away.
            cx.spawn(async move |_, cx| {
                cx.background_executor().timer(Duration::from_millis(400)).await;
                let _ = cx.update(|_| tray::hide_to_menu_bar());
            })
            .detach();
        }
        let page = startup.page.unwrap_or(Page::Containers);
        Self {
            startup,
            docker,
            tx,
            focus,
            engine: Engine::Connecting,
            info: None,
            version: None,
            containers: Vec::new(),
            images: Vec::new(),
            volumes: Vec::new(),
            df: None,
            loaded: RefreshSet::default(),
            stats: HashMap::new(),
            stat_streams: HashMap::new(),
            cpu_history: VecDeque::new(),
            mem_history: VecDeque::new(),
            pending: HashSet::new(),
            pending_refresh: RefreshSet::default(),
            refresh_scheduled: false,
            next_id: 1,
            ticks: 0,
            page,
            containers_ui: ContainersUi {
                search: containers_search,
                only_running: prefs.only_running,
                sort: prefs.containers_sort,
                expanded: HashSet::new(),
                selected: HashSet::new(),
                visible,
                show_charts: prefs.show_charts,
                scroll: ScrollHandle::new(),
            },
            images_ui: ImagesUi {
                search: images_search,
                sort: prefs.images_sort,
                selected: HashSet::new(),
                scroll: ScrollHandle::new(),
                last_refresh: 0,
            },
            volumes_ui: VolumesUi {
                search: volumes_search,
                sort: (SortKey::Name, true),
                selected: HashSet::new(),
                scroll: ScrollHandle::new(),
            },
            hub_ui: HubUi {
                search: hub_search,
                results: None,
                loading: false,
                scroll: ScrollHandle::new(),
            },
            detail: None,
            image_detail: None,
            volume_detail: None,
            header_search,
            header_dropdown: false,
            menu: None,
            modal: None,
            notifications: Vec::new(),
            toasts: Vec::new(),
            unread: 0,
            notif_panel: false,
            page_scroll: ScrollHandle::new(),
            networks: Vec::new(),
            networks_ui: NetworksUi {
                search: networks_search,
                scroll: ScrollHandle::new(),
                detail: None,
            },
            activity: VecDeque::new(),
            activity_ui: ActivityUi {
                search: activity_search,
                scroll: ScrollHandle::new(),
                paused: false,
                kind: None,
            },
            connected_at: 0,
            user_stopping: HashMap::new(),
            image_updates: HashMap::new(),
            checking_updates: false,
            palette_index: 0,
            saved_prefs: prefs.clone(),
            prefs,
            settings_tab: startup_settings_tab.unwrap_or(SettingsTab::General),
            updater: Updater::new(),
            gordon: Gordon::new(gordon_input),
            app_tx,
            conn_gen: 1,
            supervisor_stop,
            engine_probes: Vec::new(),
            probing: false,
            custom_endpoint,
            custom_probe: None,
            engine_task: None,
            engine_wait: None,
            autostart_done: false,
            tray_last: None,
            tray_engines: Vec::new(),
            colima_cfg: {
                let cpus = std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(4);
                ((cpus / 2).clamp(2, 8), 4, 60)
            },
            migration: None,
        }
    }

    /// Applies queued messages in batches. Engine pumps carry a generation and
    /// stop once the user switches to another engine.
    fn spawn_pump(mut rx: futures::channel::mpsc::UnboundedReceiver<Msg>, gen: Option<u64>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            while let Some(first) = rx.next().await {
                let mut batch = vec![first];
                while let Ok(m) = rx.try_recv() {
                    batch.push(m);
                }
                let res = this.update(cx, |view, cx| {
                    if gen.is_some_and(|g| g != view.conn_gen) {
                        return false;
                    }
                    for m in batch {
                        view.apply(m, cx);
                    }
                    cx.notify();
                    true
                });
                if !matches!(res, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    /// Connects to another engine: tears down streams, clears state and
    /// starts a fresh supervisor.
    pub fn switch_engine(&mut self, endpoint: Endpoint, cx: &mut Context<Self>) {
        self.supervisor_stop.cancel();
        for (_, t) in self.stat_streams.drain() {
            t.cancel();
        }
        self.close_detail();
        self.image_detail = None;
        self.volume_detail = None;
        self.networks_ui.detail = None;
        self.stats.clear();
        self.containers.clear();
        self.images.clear();
        self.volumes.clear();
        self.networks.clear();
        self.df = None;
        self.info = None;
        self.version = None;
        self.loaded = RefreshSet::default();
        self.activity.clear();
        self.image_updates.clear();
        self.pending.clear();
        self.containers_ui.selected.clear();
        self.images_ui.selected.clear();
        self.volumes_ui.selected.clear();
        self.cpu_history.clear();
        self.mem_history.clear();
        self.engine = Engine::Connecting;

        let name = engines::name_of(&endpoint);
        let kind = engines::kind_of(&endpoint);
        self.prefs.engine = endpoint.to_docker_host();
        if self.prefs.switch_cli_context {
            if let Some(ctx) = engines::specs().into_iter().find(|s| s.kind == kind).and_then(|s| s.cli_context) {
                let tx = self.app_tx.clone();
                worker::spawn(move || {
                    if let Some(docker) = crate::platform::find_executable("docker") {
                        let out = crate::platform::command(&docker).args(["context", "use", ctx]).output();
                        if let Ok(o) = out {
                            if !o.status.success() {
                                notify(&tx, NotifyKind::Info, format!("docker CLI context '{ctx}' not found — the CLI still uses its old engine"));
                            }
                        }
                    }
                });
            }
        }

        self.conn_gen += 1;
        let (tx, rx) = unbounded::<Msg>();
        Self::spawn_pump(rx, Some(self.conn_gen), cx);
        self.tx = tx.clone();
        self.docker = Docker::with_endpoint(endpoint);
        self.supervisor_stop = CancelToken::new();
        worker::supervisor(self.docker.clone(), tx, self.supervisor_stop.clone());
        self.push_notification(NotifyKind::Success, format!("Switched to {name}"), cx);
        self.probe_engines();
        cx.notify();
    }

    pub fn probe_engines(&mut self) {
        if self.probing {
            return;
        }
        self.probing = true;
        let tx = self.app_tx.clone();
        worker::spawn(move || {
            let specs = engines::specs();
            let handles: Vec<_> = specs
                .into_iter()
                .map(|s| std::thread::spawn(move || (s.kind, engines::probe(&s))))
                .collect();
            let list = handles.into_iter().filter_map(|h| h.join().ok()).collect();
            send(&tx, Msg::Engines(list));
        });
    }

    pub fn probe_custom(&mut self, cx: &mut Context<Self>) {
        let text = self.custom_endpoint.read(cx).text().trim().to_string();
        let tx = self.app_tx.clone();
        worker::spawn(move || {
            let res = match Endpoint::from_docker_host(&text) {
                Some(e) => Ok(engines::probe_endpoint(&e)),
                None => Err("Use unix://, tcp:// or npipe://".to_string()),
            };
            send(&tx, Msg::CustomProbe(res));
        });
    }

    /// Runs an install/start/stop command, streaming its output into Settings.
    pub fn run_engine_task(&mut self, title: String, kind: Option<Kind>, argv: Vec<String>, cx: &mut Context<Self>) {
        if self.engine_task.as_ref().is_some_and(|t| t.running) || argv.is_empty() {
            return;
        }
        self.engine_task = Some(EngineTask { title, kind, lines: vec![format!("$ {}", argv.join(" "))], running: true, result: None });
        let tx = self.app_tx.clone();
        worker::spawn(move || {
            let program = crate::platform::find_executable(&argv[0]).unwrap_or_else(|| std::path::PathBuf::from(&argv[0]));
            let mut cmd = crate::platform::command(&program);
            cmd.args(&argv[1..])
                .env("HOMEBREW_NO_AUTO_UPDATE", "1")
                .env("NONINTERACTIVE", "1")
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped());
            let mut child = match cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    send(&tx, Msg::EngineTaskDone(Err(format!("couldn't run {}: {e}", argv[0]))));
                    return;
                }
            };
            let mut readers = Vec::new();
            for stream in [child.stdout.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>), child.stderr.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>)].into_iter().flatten() {
                let tx = tx.clone();
                readers.push(std::thread::spawn(move || {
                    use std::io::BufRead;
                    for line in std::io::BufReader::new(stream).lines().map_while(Result::ok) {
                        let line = crate::docker::api::clean_log_line(&line);
                        if !line.trim().is_empty() {
                            send(&tx, Msg::EngineTaskLine(line));
                        }
                    }
                }));
            }
            for r in readers {
                let _ = r.join();
            }
            let res = match child.wait() {
                Ok(s) if s.success() => Ok(()),
                Ok(s) => Err(format!("exited with {s}")),
                Err(e) => Err(e.to_string()),
            };
            send(&tx, Msg::EngineTaskDone(res));
        });
        cx.notify();
    }

    /// The engine spec for what Dockyard is connected to (or would start).
    fn current_spec(&self) -> Option<engines::Spec> {
        engines::start_target(self.docker.endpoint(), !self.prefs.engine.is_empty())
    }

    /// Starts the selected engine. Docker Desktop is started without its
    /// dashboard window; Colima reuses its saved VM settings.
    pub fn start_current_engine(&mut self, cx: &mut Context<Self>) {
        let Some(spec) = self.current_spec() else {
            self.push_notification(NotifyKind::Info, "No engine to start — pick one in Settings → Docker Engine".into(), cx);
            return;
        };
        if spec.kind == Kind::DockerDesktop && cfg!(target_os = "macos") {
            if let Err(e) = engines::dd_set_dashboard_on_startup(!self.prefs.dd_headless) {
                eprintln!("couldn't update Docker Desktop settings: {e}");
            }
        }
        // Auto-detected engine: point Dockyard at the one being started.
        if !engines::same(&spec.endpoint, self.docker.endpoint()) {
            let saved = self.prefs.engine.clone();
            self.switch_engine(spec.endpoint.clone(), cx);
            self.prefs.engine = saved;
        }
        let Some(argv) = engines::start_command(&spec, self.colima_cfg) else { return };
        let suffix = if spec.kind == Kind::DockerDesktop && self.prefs.dd_headless { " (engine only)" } else { "" };
        self.run_engine_task(format!("Starting {}{suffix}", spec.name), Some(spec.kind), argv, cx);
    }

    pub fn stop_current_engine(&mut self, cx: &mut Context<Self>) {
        if let Some(spec) = self.current_spec() {
            if let Some(stop) = spec.stop.clone() {
                self.run_engine_task(format!("Stopping {}", spec.name), None, stop, cx);
            }
        }
    }

    pub fn restart_current_engine(&mut self, cx: &mut Context<Self>) {
        let Some(spec) = self.current_spec() else { return };
        match (spec.restart.clone(), spec.stop.clone()) {
            (Some(r), _) => self.run_engine_task(format!("Restarting {}", spec.name), Some(spec.kind), r, cx),
            (None, Some(stop)) => {
                // Stop, then start once the stop finishes.
                let start = engines::start_command(&spec, self.colima_cfg).unwrap_or_default();
                let mut argv = if cfg!(windows) {
                    vec!["cmd".to_string(), "/C".to_string()]
                } else {
                    vec!["sh".to_string(), "-c".to_string()]
                };
                argv.push(format!("{} && {}", shell_join(&stop), shell_join(&start)));
                self.run_engine_task(format!("Restarting {}", spec.name), Some(spec.kind), argv, cx);
            }
            _ => {}
        }
    }

    /// Quits, optionally stopping the engine first (in the background).
    pub fn quit_app(&mut self, cx: &mut Context<Self>) {
        if self.prefs.stop_engine_on_quit {
            if let Some(stop) = self.current_spec().and_then(|s| s.stop) {
                let program = crate::platform::find_executable(&stop[0]).unwrap_or_else(|| std::path::PathBuf::from(&stop[0]));
                let _ = crate::platform::command(&program).args(&stop[1..]).spawn();
            }
        }
        self.sync_prefs();
        cx.quit();
    }

    pub fn set_launch_at_login(&mut self, on: bool, cx: &mut Context<Self>) {
        match crate::platform::set_launch_at_login(on) {
            Ok(()) => self.prefs.launch_at_login = on,
            Err(e) => self.push_notification(NotifyKind::Error, format!("Couldn't change login item: {e}"), cx),
        }
        cx.notify();
    }

    fn show_and(&mut self, page: Page, cx: &mut Context<Self>) {
        tray::show_app();
        cx.activate(true);
        self.navigate(page, cx);
    }

    pub fn handle_tray(&mut self, action: TrayAction, cx: &mut Context<Self>) {
        match action {
            TrayAction::Open => {
                tray::show_app();
                cx.activate(true);
            }
            TrayAction::Settings => self.show_and(Page::Settings, cx),
            TrayAction::EngineSettings => {
                self.show_and(Page::Settings, cx);
                self.settings_tab = SettingsTab::General;
            }
            TrayAction::About => {
                self.show_and(Page::Settings, cx);
                self.settings_tab = SettingsTab::About;
            }
            TrayAction::DiskUsage => self.show_and(Page::Disk, cx),
            TrayAction::StartEngine => self.start_current_engine(cx),
            TrayAction::StopEngine => self.stop_current_engine(cx),
            TrayAction::RestartEngine => self.restart_current_engine(cx),
            TrayAction::SwitchEngine(ix) => {
                if let Some(ep) = self.tray_engines.get(ix).cloned() {
                    if !engines::same(&ep, self.docker.endpoint()) {
                        self.switch_engine(ep, cx);
                    }
                    if self.engine != Engine::Running {
                        self.start_current_engine(cx);
                    }
                }
            }
            TrayAction::Feedback => cx.open_url(&format!("https://github.com/{}/issues", updater::REPO)),
            TrayAction::DockerHub => cx.open_url("https://hub.docker.com/"),
            TrayAction::Docs => cx.open_url("https://docs.docker.com/"),
            TrayAction::InstallUpdate => {
                self.show_and(Page::Settings, cx);
                self.settings_tab = SettingsTab::Updates;
                self.install_update(cx);
            }
            TrayAction::Quit => self.quit_app(cx),
        }
        cx.notify();
    }

    /// Rebuilds the menu bar menu when the engine state changes.
    fn sync_tray(&mut self) {
        if !tray::available() {
            return;
        }
        let name = engines::name_of(self.docker.endpoint());
        let busy = self.engine_task.as_ref().is_some_and(|t| t.running) || self.engine_wait.is_some();
        let running = self.engine == Engine::Running;
        let status = if running {
            format!("{name} engine is running")
        } else if busy {
            format!("{name} engine is starting…")
        } else if self.engine == Engine::Connecting {
            format!("Connecting to {name}…")
        } else {
            format!("{name} engine is stopped")
        };
        let spec = self.current_spec();
        let mut engines_list = Vec::new();
        let mut endpoints = Vec::new();
        for s in engines::specs() {
            let probe = self.engine_probes.iter().find(|(k, _)| *k == s.kind).map(|(_, p)| p.clone());
            let current = engines::same(&s.endpoint, self.docker.endpoint());
            let available = probe.as_ref().is_some_and(|p| p.installed);
            if available || current {
                engines_list.push((s.name.to_string(), current, available));
                endpoints.push(s.endpoint.clone());
            }
        }
        let state = TrayState {
            status,
            running,
            busy,
            can_start: spec.as_ref().is_some_and(|s| engines::start_command(s, self.colima_cfg).is_some()),
            can_stop: spec.as_ref().is_some_and(|s| s.stop.is_some()),
            engines: engines_list,
            update: self
                .updater
                .update_available()
                .then(|| self.updater.latest.as_ref().map(|r| r.version.clone()))
                .flatten(),
        };
        if self.tray_last.as_ref() != Some(&state) {
            tray::update(&state);
            self.tray_last = Some(state);
            self.tray_engines = endpoints;
        }
        if self.engine_probes.is_empty() && !self.probing && self.ticks % 5 == 1 {
            self.probe_engines();
        }
    }

    /// Opens the "move my data" dialog for copying everything to `target`.
    pub fn open_migration(&mut self, target: Endpoint, cx: &mut Context<Self>) {
        let df_size = |name: &str| self.df.as_ref().and_then(|d| d.volume_size(name)).unwrap_or(0);
        let used: HashSet<&str> = self.containers.iter().map(|c| c.image_id.as_str()).collect();
        let containers = self
            .containers
            .iter()
            .map(|c| migrate::CtItem {
                id: c.id.clone(),
                name: c.name(),
                image: c.image.clone(),
                image_id: c.image_id.clone(),
                running: c.is_running() || c.is_paused(),
                volumes: c.mounts.iter().filter(|m| m.kind == "volume").filter_map(|m| m.name.clone()).collect(),
                selected: true,
            })
            .collect();
        let volumes = self
            .volumes
            .iter()
            .map(|v| migrate::VolItem {
                name: v.name.clone(),
                size: df_size(&v.name),
                users: self.volume_users(&v.name).into_iter().map(|u| u.1).collect(),
                selected: true,
            })
            .collect();
        let images = self
            .images
            .iter()
            .map(|i| {
                let tags: Vec<String> = i.repo_tags.clone().unwrap_or_default().into_iter().filter(|t| t != "<none>:<none>").collect();
                let is_used = used.contains(i.id.as_str());
                migrate::ImgItem { id: i.id.clone(), tags, size: i.size, used: is_used, selected: is_used }
            })
            .collect();
        let source_kind = engines::kind_of(self.docker.endpoint());
        self.migration = Some(MigrationUi {
            target_name: engines::name_of(&target),
            source_name: engines::name_of(self.docker.endpoint()),
            source_kind,
            target,
            plan: migrate::Plan { images, volumes, containers, stop_source: true, start_after: true, switch_after: true },
            phase: MigPhase::Plan,
            rows: Vec::new(),
            summary: None,
            cancel: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            scroll: ScrollHandle::new(),
        });
        self.modal = Some(Modal::Migrate);
        cx.notify();
    }

    pub fn start_migration(&mut self, cx: &mut Context<Self>) {
        let Some(m) = self.migration.as_mut() else { return };
        if m.phase != MigPhase::Plan {
            return;
        }
        m.phase = MigPhase::Running;
        let (source, target, plan, cancel, tx) = (
            self.docker.clone(),
            Docker::with_endpoint(m.target.clone()),
            m.plan.clone(),
            m.cancel.clone(),
            self.app_tx.clone(),
        );
        worker::spawn(move || migrate::run(source, target, plan, cancel, tx));
        cx.notify();
    }

    /// Creates a text input whose changes re-render this view.
    pub fn make_input(
        placeholder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TextInput> {
        let input = cx.new(|cx| TextInput::new(placeholder.to_string(), cx));
        cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, window, cx| {
            if let InputEvent::Escape = ev {
                window.focus(&this.focus);
            }
            cx.notify();
        })
        .detach();
        input
    }

    // ---- Message handling ----------------------------------------------------------

    fn apply(&mut self, msg: Msg, cx: &mut Context<Self>) {
        match msg {
            Msg::Engine(up, err) => {
                if !up && !self.autostart_done && self.engine == Engine::Connecting {
                    self.autostart_done = true;
                    if self.prefs.auto_start_engine {
                        self.start_current_engine(cx);
                    }
                }
                if up {
                    self.autostart_done = true;
                    if self.engine != Engine::Running {
                        self.connected_at = format::now_unix();
                    }
                    self.engine = Engine::Running;
                } else {
                    let was_running = self.engine == Engine::Running;
                    self.engine = Engine::Stopped(err);
                    for (_, t) in self.stat_streams.drain() {
                        t.cancel();
                    }
                    self.stats.clear();
                    if was_running {
                        self.push_notification(NotifyKind::Error, "Lost connection to the Docker engine".into(), cx);
                    }
                }
            }
            Msg::Info(i) => {
                self.info = Some(i);
                self.loaded.info = true;
            }
            Msg::Version(v) => self.version = Some(v),
            Msg::Containers(list) => {
                // Docker Desktop hides containers that have no name (orphans).
                let list: Vec<ContainerSummary> =
                    list.into_iter().filter(|c| !c.names.is_empty()).collect();
                self.containers = list;
                self.loaded.containers = true;
                self.reconcile_stats();
                let ids: HashSet<&str> = self.containers.iter().map(|c| c.id.as_str()).collect();
                self.containers_ui.selected.retain(|id| ids.contains(id.as_str()));
                if let Some(d) = &self.detail {
                    if !ids.contains(d.id.as_str()) {
                        if let Some(d) = self.detail.take() {
                            d.logs_cancel.cancel();
                        }
                    }
                }
            }
            Msg::Images(list) => {
                self.images = list;
                self.loaded.images = true;
                self.images_ui.last_refresh = format::now_unix();
                let ids: HashSet<&str> = self.images.iter().map(|c| c.id.as_str()).collect();
                self.images_ui.selected.retain(|k| {
                    ids.contains(k.split('|').next().unwrap_or_default())
                });
                if let Some(d) = &self.image_detail {
                    if !ids.contains(d.id.as_str()) {
                        self.image_detail = None;
                    }
                }
            }
            Msg::Volumes(list) => {
                self.volumes = list;
                self.loaded.volumes = true;
                let names: HashSet<&str> = self.volumes.iter().map(|v| v.name.as_str()).collect();
                self.volumes_ui.selected.retain(|n| names.contains(n.as_str()));
                if let Some(n) = &self.volume_detail {
                    if !names.contains(n.as_str()) {
                        self.volume_detail = None;
                    }
                }
            }
            Msg::Df(df) => {
                // Fill in volume sizes for an open migration plan.
                if let Some(m) = self.migration.as_mut().filter(|m| m.phase == MigPhase::Plan) {
                    for v in m.plan.volumes.iter_mut() {
                        if let Some(size) = df.volume_size(&v.name) {
                            v.size = size;
                        }
                    }
                }
                self.df = Some(df);
                self.loaded.df = true;
            }
            Msg::LoadError(e) => {
                if self.engine == Engine::Running {
                    eprintln!("load error: {e}");
                }
            }
            Msg::Event(ev) => self.on_event(ev, cx),
            Msg::Refresh(r) => self.schedule_refresh(r, cx),
            Msg::Stats(id, s) => {
                let entry = self.stats.entry(id).or_default();
                let now = Instant::now();
                if let Some((t, prev)) = &entry.prev {
                    let dt = now.duration_since(*t).as_secs_f64().max(0.001);
                    entry.rx_rate = s.net_rx.saturating_sub(prev.net_rx) as f64 / dt;
                    entry.tx_rate = s.net_tx.saturating_sub(prev.net_tx) as f64 / dt;
                    entry.read_rate = s.blk_read.saturating_sub(prev.blk_read) as f64 / dt;
                    entry.write_rate = s.blk_write.saturating_sub(prev.blk_write) as f64 / dt;
                }
                entry.prev = Some((now, s.clone()));
                entry.history.push_back(StatPoint {
                    cpu: s.cpu_percent as f32,
                    mem: s.mem_used as f32,
                    rx: entry.rx_rate as f32,
                    tx: entry.tx_rate as f32,
                    read: entry.read_rate as f32,
                    write: entry.write_rate as f32,
                });
                while entry.history.len() > HISTORY {
                    entry.history.pop_front();
                }
                entry.latest = s;
            }
            Msg::StatsEnded(id) => {
                self.stat_streams.remove(&id);
            }
            Msg::Notify(kind, text) => self.push_notification(kind, text, cx),
            Msg::ActionDone(key) => {
                self.pending.remove(&key);
            }
            Msg::Logs { gen, lines } => {
                if let Some(d) = self.detail.as_mut() {
                    if d.logs_gen == gen {
                        d.logs.extend(lines);
                        if d.logs.len() > MAX_LOG_LINES {
                            let extra = d.logs.len() - MAX_LOG_LINES;
                            d.logs.drain(..extra);
                        }
                        if d.logs_follow && !d.logs.is_empty() {
                            d.logs_scroll
                                .scroll_to_item(d.logs.len() - 1, gpui::ScrollStrategy::Bottom);
                        }
                    }
                }
            }
            Msg::LogsEnded { gen, error } => {
                if let Some(d) = self.detail.as_mut() {
                    if d.logs_gen == gen {
                        d.logs_ended = true;
                        d.logs_error = error;
                    }
                }
            }
            Msg::Inspect { id, json, image } => {
                if let Some(d) = self.detail.as_mut() {
                    if d.id == id {
                        d.inspect_lines = match &json {
                            Ok(v) => json_lines(v),
                            Err(e) => vec![SharedString::from(format!("Error: {e}"))],
                        };
                        d.inspect = Some(json);
                        if image.is_some() {
                            d.image_inspect = image;
                        }
                    }
                }
            }
            Msg::Networks(list) => {
                self.networks = list;
                self.loaded.networks = true;
                if let Some(id) = &self.networks_ui.detail {
                    if !self.networks.iter().any(|n| &n.id == id) {
                        self.networks_ui.detail = None;
                    }
                }
            }
            Msg::Top { id, result } => {
                if let Some(d) = self.detail.as_mut() {
                    if d.id == id {
                        d.top = Some(result);
                    }
                }
            }
            Msg::Update(reference, state) => {
                self.image_updates.insert(reference, state);
            }
            Msg::UpdatesDone => {
                self.checking_updates = false;
                let n = self
                    .image_updates
                    .values()
                    .filter(|s| **s == UpdateState::Available)
                    .count();
                self.push_notification(
                    if n > 0 { NotifyKind::Info } else { NotifyKind::Success },
                    if n > 0 {
                        format!("{n} image update{} available", if n == 1 { "" } else { "s" })
                    } else {
                        "All images are up to date".into()
                    },
                    cx,
                );
            }
            Msg::RenameDone(res) => match res {
                Ok(name) => {
                    self.modal = None;
                    self.push_notification(NotifyKind::Success, format!("Renamed to {name}"), cx);
                }
                Err(e) => {
                    if let Some(Modal::Rename { busy, error, .. }) = self.modal.as_mut() {
                        *busy = false;
                        *error = Some(e);
                    }
                }
            },
            Msg::NetworkCreated(res) => match res {
                Ok(name) => {
                    self.modal = None;
                    self.push_notification(NotifyKind::Success, format!("Network {name} created"), cx);
                }
                Err(e) => {
                    if let Some(Modal::CreateNetwork { busy, error, .. }) = self.modal.as_mut() {
                        *busy = false;
                        *error = Some(e);
                    }
                }
            },
            Msg::ImageData { id, inspect, history } => {
                if let Some(d) = self.image_detail.as_mut() {
                    if d.id == id {
                        d.inspect_lines = match &inspect {
                            Ok(v) => json_lines(v),
                            Err(e) => vec![SharedString::from(format!("Error: {e}"))],
                        };
                        d.inspect = inspect.ok();
                        d.history = Some(history);
                    }
                }
            }
            Msg::Files { container, path, result } => {
                if let Some(d) = self.detail.as_mut() {
                    if d.id == container && d.files_path == path {
                        d.files = Some(result);
                        d.files_loading = false;
                    }
                }
            }
            Msg::FileContent { container, path, result } => {
                if let Some(d) = self.detail.as_mut() {
                    if d.id == container {
                        d.file_view = Some((
                            path,
                            result.map(|s| {
                                s.lines()
                                    .map(|l| SharedString::from(crate::docker::api::clean_log_line(l)))
                                    .collect()
                            }),
                        ));
                    }
                }
            }
            Msg::PullProgress(line) => {
                if let Some(Modal::Pull { lines, .. }) = self.modal.as_mut() {
                    // Collapse progress updates for the same layer id.
                    let key = line.split("  ").next().unwrap_or("").to_string();
                    if let Some(last) = lines.iter_mut().rev().take(12).find(|l| {
                        l.split("  ").next().unwrap_or("") == key && key.len() == 12
                    }) {
                        *last = line;
                    } else {
                        lines.push(line);
                    }
                    if lines.len() > 300 {
                        lines.drain(..lines.len() - 300);
                    }
                }
            }
            Msg::PullDone(res) => {
                match &res {
                    Ok(image) => {
                        self.push_notification(NotifyKind::Success, format!("Pulled {image}"), cx);
                        if matches!(self.modal, Some(Modal::Pull { .. })) {
                            self.modal = None;
                        }
                    }
                    Err(e) => {
                        if let Some(Modal::Pull { busy, error, .. }) = self.modal.as_mut() {
                            *busy = false;
                            *error = Some(e.clone());
                        } else {
                            self.push_notification(NotifyKind::Error, format!("Pull failed: {e}"), cx);
                        }
                    }
                }
                self.schedule_refresh(
                    RefreshSet {
                        images: true,
                        df: true,
                        ..Default::default()
                    },
                    cx,
                );
            }
            Msg::RunDone(res) => match res {
                Ok(id) => {
                    self.modal = None;
                    self.push_notification(NotifyKind::Success, "Container started".into(), cx);
                    self.page = Page::Containers;
                    self.schedule_refresh(
                        RefreshSet {
                            containers: true,
                            ..Default::default()
                        },
                        cx,
                    );
                    let _ = id;
                }
                Err(e) => {
                    if let Some(Modal::Run { busy, error, .. }) = self.modal.as_mut() {
                        *busy = false;
                        *error = Some(e);
                    }
                }
            },
            Msg::VolumeCreated(res) => match res {
                Ok(name) => {
                    self.modal = None;
                    self.push_notification(NotifyKind::Success, format!("Volume {name} created"), cx);
                }
                Err(e) => {
                    if let Some(Modal::CreateVolume { busy, error, .. }) = self.modal.as_mut() {
                        *busy = false;
                        *error = Some(e);
                    }
                }
            },
            Msg::Gordon { gen, ev } => self.apply_gordon_event(gen, ev),
            Msg::Engines(list) => {
                self.probing = false;
                if let Some((kind, started)) = self.engine_wait {
                    let up = list.iter().any(|(k, p)| *k == kind && p.running);
                    if up || started.elapsed() > Duration::from_secs(180) {
                        self.engine_wait = None;
                    }
                }
                self.engine_probes = list;
            }
            Msg::CustomProbe(res) => self.custom_probe = Some(res),
            Msg::EngineTaskLine(line) => {
                if let Some(t) = self.engine_task.as_mut() {
                    t.lines.push(line);
                    if t.lines.len() > 400 {
                        t.lines.drain(..t.lines.len() - 400);
                    }
                }
            }
            Msg::EngineTaskDone(res) => {
                let mut wait = None;
                if let Some(t) = self.engine_task.as_mut() {
                    t.running = false;
                    if let Err(e) = &res {
                        t.lines.push(format!("✗ {e}"));
                    } else {
                        t.lines.push("✓ Done".into());
                        // GUI apps return before their engine is up; keep checking.
                        wait = t.kind;
                    }
                    t.result = Some(res);
                }
                if let Some(k) = wait {
                    self.engine_wait = Some((k, Instant::now()));
                }
                self.probe_engines();
            }
            Msg::Migrate(ev) => {
                let mut switch_to = None;
                if let Some(m) = self.migration.as_mut() {
                    match ev {
                        MigEvent::Rows(rows) => m.rows = rows,
                        MigEvent::Update(ix, st) => {
                            if let Some(r) = m.rows.get_mut(ix) {
                                r.state = st;
                            }
                        }
                        MigEvent::Finished { moved, skipped, failed } => {
                            m.phase = MigPhase::Done;
                            m.summary = Some((moved, skipped, failed));
                            let cancelled = m.cancel.load(std::sync::atomic::Ordering::SeqCst);
                            if m.plan.switch_after && !cancelled {
                                switch_to = Some(m.target.clone());
                            }
                        }
                    }
                }
                if let Some(t) = switch_to {
                    self.switch_engine(t, cx);
                }
            }
            Msg::ClaudeDetected(res) => self.gordon.claude = Some(res),
            Msg::UpdateChecked { manual, result } => {
                self.updater.last_checked = format::now_unix();
                match result {
                    Ok(rel) => {
                        let newer = updater::is_newer(&rel.version, updater::VERSION);
                        let skipped = !manual && self.prefs.skipped_version == rel.version;
                        self.updater.status = if newer && !skipped {
                            updater::Status::Available
                        } else {
                            updater::Status::UpToDate
                        };
                        if newer && self.startup.update_now {
                            self.updater.latest = Some(rel);
                            self.updater.status = updater::Status::Available;
                            self.install_update(cx);
                            return;
                        }
                        if newer && !skipped && !self.updater.notified {
                            self.updater.notified = true;
                            self.push_notification(
                                NotifyKind::Info,
                                format!("Dockyard {} is available — open Settings → Software updates", rel.version),
                                cx,
                            );
                        } else if manual && !newer {
                            self.push_notification(NotifyKind::Success, format!("You're on the latest version ({})", updater::VERSION), cx);
                        }
                        self.updater.latest = Some(rel);
                    }
                    Err(e) => {
                        self.updater.status = if manual { updater::Status::Error(e) } else { updater::Status::Idle };
                    }
                }
            }
            Msg::UpdateDownloaded(res) => match res {
                Ok(path) => {
                    self.updater.status = updater::Status::Installing;
                    let tx = self.app_tx.clone();
                    worker::spawn(move || {
                        let res = updater::install(&path).map_err(|e| e.to_string());
                        let _ = std::fs::remove_file(&path);
                        send(&tx, Msg::UpdateInstalled(res));
                    });
                }
                Err(e) => self.updater.status = updater::Status::Error(e),
            },
            Msg::UpdateInstalled(res) => match res {
                Ok(target) => {
                    updater::relaunch(&target);
                    cx.quit();
                }
                Err(e) => self.updater.status = updater::Status::Error(e),
            },
            Msg::Hub(res) => {
                self.hub_ui.loading = false;
                self.hub_ui.results = Some(res);
            }
        }
    }

    fn on_event(&mut self, ev: Event, cx: &mut Context<Self>) {
        self.record_activity(&ev);
        // Events replayed from before we connected only feed the activity log.
        if ev.time < self.connected_at - 2 {
            return;
        }
        if ev.kind == "container" {
            self.maybe_alert(&ev, cx);
        }
        let action = ev.action.as_str();
        if action.starts_with("health_status") {
            self.schedule_refresh(RefreshSet { containers: true, ..Default::default() }, cx);
            return;
        }
        // Exec events are frequent and don't change the lists.
        if action.starts_with("exec_") || action == "top" {
            return;
        }
        let mut r = RefreshSet::default();
        match ev.kind.as_str() {
            "container" => {
                r.containers = true;
                if matches!(action, "destroy" | "create") {
                    r.df = true;
                }
                // Re-attach the log stream when the open container restarts.
                if action == "start" {
                    let restart = self
                        .detail
                        .as_ref()
                        .map(|d| d.id == ev.actor.id && d.logs_ended)
                        .unwrap_or(false);
                    if restart {
                        self.start_logs(cx);
                    }
                }
            }
            "image" => {
                r.images = true;
                r.df = true;
            }
            "volume" => {
                r.volumes = true;
                r.df = matches!(action, "create" | "destroy");
                r.containers = matches!(action, "mount" | "unmount");
            }
            "network" => {
                r.networks = true;
                r.containers = matches!(action, "connect" | "disconnect");
            }
            _ => {}
        }
        self.schedule_refresh(r, cx);
    }

    fn record_activity(&mut self, ev: &Event) {
        if ev.action.starts_with("exec_") || ev.action == "top" || self.activity_ui.paused {
            return;
        }
        let attrs = &ev.actor.attributes;
        let name = attrs
            .get("name")
            .cloned()
            .unwrap_or_else(|| ev.actor.id.chars().take(24).collect());
        let detail = match (ev.kind.as_str(), ev.action.as_str()) {
            ("container", "die") => format!(
                "exit code {}",
                attrs.get("exitCode").map(|s| s.as_str()).unwrap_or("?")
            ),
            ("container", _) => attrs.get("image").cloned().unwrap_or_default(),
            ("network", "connect" | "disconnect") => attrs
                .get("container")
                .map(|id| self.container_name(id))
                .unwrap_or_default(),
            ("volume", "mount" | "unmount") => attrs
                .get("container")
                .map(|id| self.container_name(id))
                .unwrap_or_default(),
            ("network", _) => attrs.get("type").cloned().unwrap_or_default(),
            _ => String::new(),
        };
        self.activity.push_front(ActivityEntry {
            time: ev.time,
            kind: ev.kind.clone(),
            action: ev.action.clone(),
            name,
            id: ev.actor.id.clone(),
            detail,
        });
        self.activity.truncate(2000);
    }

    /// Raises an alert when a container crashes, is OOM-killed or turns
    /// unhealthy — unless the user just stopped it.
    fn maybe_alert(&mut self, ev: &Event, cx: &mut Context<Self>) {
        if !self.prefs.crash_alerts {
            return;
        }
        let id = ev.actor.id.clone();
        let name = ev
            .actor
            .attributes
            .get("name")
            .cloned()
            .unwrap_or_else(|| id.chars().take(12).collect());
        let by_user = self
            .user_stopping
            .get(&id)
            .map(|t| t.elapsed() < Duration::from_secs(90))
            .unwrap_or(false);
        let message = match ev.action.as_str() {
            "die" if !by_user => {
                let code: i64 = ev
                    .actor
                    .attributes
                    .get("exitCode")
                    .and_then(|c| c.parse().ok())
                    .unwrap_or(0);
                (code != 0 && code != 137 && code != 143)
                    .then(|| format!("{name} exited unexpectedly (exit code {code})"))
            }
            "oom" => Some(format!("{name} ran out of memory and was killed (OOM)")),
            a if a.contains("unhealthy") => Some(format!("{name} is unhealthy")),
            _ => None,
        };
        let Some(message) = message else { return };
        let key = format!("{id}:{}", ev.action);
        if let Some(t) = self.user_stopping.get(&key) {
            if t.elapsed() < Duration::from_secs(30) {
                return; // rate-limit crash loops
            }
        }
        self.user_stopping.insert(key, Instant::now());
        self.push_notification(NotifyKind::Error, message.clone(), cx);
        if self.prefs.system_notifications {
            crate::platform::notify("Dockyard", &message);
        }
    }

    pub fn schedule_refresh(&mut self, r: RefreshSet, cx: &mut Context<Self>) {
        if !r.any() {
            return;
        }
        self.pending_refresh.merge(r);
        if self.refresh_scheduled {
            return;
        }
        self.refresh_scheduled = true;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(200))
                .await;
            let _ = this.update(cx, |view, _cx| {
                view.refresh_scheduled = false;
                let r = std::mem::take(&mut view.pending_refresh);
                worker::refresh(&view.docker, &view.tx, r);
            });
        })
        .detach();
    }

    pub fn refresh_all(&mut self, cx: &mut Context<Self>) {
        self.schedule_refresh(RefreshSet::all(), cx);
    }

    fn reconcile_stats(&mut self) {
        let running: HashSet<String> = self
            .containers
            .iter()
            .filter(|c| c.is_running())
            .map(|c| c.id.clone())
            .collect();
        self.stat_streams.retain(|id, t| {
            if running.contains(id) {
                true
            } else {
                t.cancel();
                false
            }
        });
        self.stats.retain(|id, _| running.contains(id));
        for id in running {
            if self.stat_streams.contains_key(&id) {
                continue;
            }
            let token = CancelToken::new();
            self.stat_streams.insert(id.clone(), token.clone());
            let (d, tx) = (self.docker.clone(), self.tx.clone());
            worker::spawn(move || {
                let _ = d.stream_stats(&id, &token, |s| send(&tx, Msg::Stats(id.clone(), s)));
                send(&tx, Msg::StatsEnded(id));
            });
        }
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        self.ticks += 1;
        if self.ticks == 2 && self.prefs.last_version != updater::VERSION {
            if !self.prefs.last_version.is_empty() {
                self.push_notification(
                    NotifyKind::Success,
                    format!("Dockyard was updated to v{} (from v{})", updater::VERSION, self.prefs.last_version),
                    cx,
                );
            }
            self.prefs.last_version = updater::VERSION.to_string();
        }
        self.sync_prefs();
        // Check for updates shortly after launch, then every 6 hours.
        if self.startup.update_now && self.ticks == 2 {
            self.check_for_updates(true, cx);
        } else if self.prefs.auto_check_updates && (self.ticks == 8 || self.ticks % (6 * 3600) == 0) {
            self.check_for_updates(false, cx);
        }
        if self.updater.status == updater::Status::Downloading {
            cx.notify();
        }
        if self.engine_wait.is_some() && self.ticks % 3 == 0 {
            self.probe_engines();
        }
        self.sync_tray();
        let top_visible = self
            .detail
            .as_ref()
            .map(|d| d.tab == DetailTab::Processes)
            .unwrap_or(false);
        if top_visible && self.ticks % 2 == 0 {
            self.load_top();
        }
        // Don't record a fake zero before the first stats samples arrive.
        let running = self.containers.iter().filter(|c| c.is_running()).count();
        if running == 0 || !self.stats.is_empty() {
            let (cpu, mem) = self.totals();
            self.cpu_history.push_back(cpu as f32);
            self.mem_history.push_back(mem as f32);
        }
        while self.cpu_history.len() > HISTORY {
            self.cpu_history.pop_front();
        }
        while self.mem_history.len() > HISTORY {
            self.mem_history.pop_front();
        }
        let before = self.toasts.len();
        let notes = &self.notifications;
        self.toasts.retain(|id| {
            notes
                .iter()
                .find(|n| n.id == *id)
                .map(|n| n.shown_at.elapsed() < Duration::from_secs(6))
                .unwrap_or(false)
        });
        // Disk usage changes slowly; refresh it every minute.
        if self.ticks % 60 == 0 && self.engine == Engine::Running {
            worker::refresh(
                &self.docker,
                &self.tx,
                RefreshSet {
                    df: true,
                    ..Default::default()
                },
            );
        }
        let charts_visible = top_visible
            || self.page == Page::Activity
            || (self.page == Page::Containers
            && self.detail.is_none()
            && self.containers_ui.show_charts)
            || self
                .detail
                .as_ref()
                .map(|d| d.tab == DetailTab::Stats)
                .unwrap_or(false);
        if charts_visible || before != self.toasts.len() || self.ticks % 10 == 0 {
            cx.notify();
        }
    }

    /// Total container CPU (%) and memory (bytes).
    pub fn totals(&self) -> (f64, u64) {
        self.stats.values().fold((0.0, 0), |(c, m), s| {
            (c + s.latest.cpu_percent, m + s.latest.mem_used)
        })
    }

    pub fn push_notification(&mut self, kind: NotifyKind, text: String, cx: &mut Context<Self>) {
        let id = self.next_id;
        self.next_id += 1;
        self.notifications.insert(
            0,
            Notification {
                id,
                kind,
                text,
                at: format::now_unix(),
                shown_at: Instant::now(),
            },
        );
        self.notifications.truncate(100);
        self.toasts.push(id);
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
        if !self.notif_panel {
            self.unread += 1;
        }
        cx.notify();
    }

    // ---- Navigation ----------------------------------------------------------------

    pub fn navigate(&mut self, page: Page, cx: &mut Context<Self>) {
        self.close_detail();
        self.image_detail = None;
        self.volume_detail = None;
        self.networks_ui.detail = None;
        self.header_dropdown = false;
        self.menu = None;
        self.page = page;
        cx.notify();
    }

    pub fn close_detail(&mut self) {
        if let Some(d) = self.detail.take() {
            d.logs_cancel.cancel();
        }
    }

    pub fn container(&self, id: &str) -> Option<&ContainerSummary> {
        self.containers.iter().find(|c| c.id == id)
    }

    pub fn container_name(&self, id: &str) -> String {
        self.container(id)
            .map(|c| c.name())
            .unwrap_or_else(|| id[..id.len().min(12)].to_string())
    }

    pub fn open_container(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.close_detail();
        self.page = Page::Containers;
        self.menu = None;
        let logs_search = Self::make_input("Search logs", window, cx);
        self.detail = Some(ContainerDetail {
            id,
            tab: DetailTab::Logs,
            logs: Vec::new(),
            logs_gen: 0,
            logs_filter: LevelFilter::All,
            logs_cancel: CancelToken::new(),
            logs_follow: true,
            logs_ended: false,
            logs_error: None,
            logs_scroll: UniformListScrollHandle::new(),
            logs_search,
            inspect: None,
            inspect_lines: Vec::new(),
            inspect_scroll: UniformListScrollHandle::new(),
            image_inspect: None,
            terminal: None,
            overview_scroll: ScrollHandle::new(),
            reveal_env: false,
            top: None,
            top_scroll: ScrollHandle::new(),
            files_path: "/".into(),
            files: None,
            files_loading: false,
            file_view: None,
            files_scroll: ScrollHandle::new(),
            file_scroll: UniformListScrollHandle::new(),
        });
        self.start_logs(cx);
        cx.notify();
    }

    /// (Re)starts the log stream for the open container. Inspect is fetched
    /// first to learn whether the container uses a TTY (affects framing).
    pub fn start_logs(&mut self, cx: &mut Context<Self>) {
        let gen = self.next_id;
        self.next_id += 1;
        let Some(d) = self.detail.as_mut() else { return };
        d.logs_cancel.cancel();
        d.logs_cancel = CancelToken::new();
        d.logs_gen = gen;
        d.logs.clear();
        d.logs_ended = false;
        d.logs_error = None;
        let id = d.id.clone();
        let cancel = d.logs_cancel.clone();
        let (docker, tx) = (self.docker.clone(), self.tx.clone());
        worker::spawn(move || {
            let inspect = docker.inspect_container(&id).map_err(|e| e.to_string());
            let tty = inspect
                .as_ref()
                .ok()
                .and_then(|v| v["Config"]["Tty"].as_bool())
                .unwrap_or(false);
            let image = inspect
                .as_ref()
                .ok()
                .and_then(|v| v["Image"].as_str().map(|s| s.to_string()))
                .and_then(|img| docker.inspect_image(&img).ok());
            send(&tx, Msg::Inspect { id: id.clone(), json: inspect, image });
            let res = docker.stream_logs(&id, tty, 2000, &cancel, |lines| {
                let parsed = lines.iter().map(|l| crate::ui::logs::parse_line(l)).collect();
                send(&tx, Msg::Logs { gen, lines: parsed })
            });
            send(
                &tx,
                Msg::LogsEnded {
                    gen,
                    error: res.err().map(|e| e.to_string()),
                },
            );
        });
        cx.notify();
    }

    pub fn reload_inspect(&mut self) {
        let Some(d) = self.detail.as_ref() else { return };
        let id = d.id.clone();
        let (docker, tx) = (self.docker.clone(), self.tx.clone());
        worker::spawn(move || {
            let json = docker.inspect_container(&id).map_err(|e| e.to_string());
            send(&tx, Msg::Inspect { id, json, image: None });
        });
    }

    pub fn open_image(&mut self, id: String, name: String, tag: String, cx: &mut Context<Self>) {
        self.close_detail();
        self.page = Page::Images;
        self.menu = None;
        self.image_detail = Some(ImageDetail {
            id: id.clone(),
            name,
            tag,
            tab: ImageTab::Layers,
            history: None,
            inspect_lines: Vec::new(),
            inspect: None,
            inspect_scroll: UniformListScrollHandle::new(),
            scroll: ScrollHandle::new(),
        });
        let (docker, tx) = (self.docker.clone(), self.tx.clone());
        worker::spawn(move || {
            let inspect = docker.inspect_image(&id).map_err(|e| e.to_string());
            let history = docker.image_history(&id).map_err(|e| e.to_string());
            send(&tx, Msg::ImageData { id, inspect, history });
        });
        cx.notify();
    }

    pub fn open_volume(&mut self, name: String, cx: &mut Context<Self>) {
        self.close_detail();
        self.page = Page::Volumes;
        self.menu = None;
        self.volume_detail = Some(name);
        cx.notify();
    }

    // ---- Docker actions ------------------------------------------------------------

    pub fn container_action(&mut self, ids: Vec<String>, action: ContainerAction, cx: &mut Context<Self>) {
        for id in ids {
            if self.pending.contains(&id) {
                continue;
            }
            self.pending.insert(id.clone());
            if action != ContainerAction::Start {
                self.user_stopping.insert(id.clone(), Instant::now());
            }
            let name = self.container_name(&id);
            let (docker, tx) = (self.docker.clone(), self.tx.clone());
            worker::spawn(move || {
                if let Err(e) = docker.container_action(&id, action) {
                    notify(&tx, NotifyKind::Error, format!("Couldn't {} {name}: {e}", verb(action)));
                }
                send(&tx, Msg::ActionDone(id));
                send(
                    &tx,
                    Msg::Refresh(RefreshSet {
                        containers: true,
                        ..Default::default()
                    }),
                );
            });
        }
        cx.notify();
    }

    pub fn confirm(&mut self, action: DeleteAction, cx: &mut Context<Self>) {
        self.menu = None;
        let (title, body, confirm) = match &action {
            DeleteAction::Containers(list) if list.len() == 1 => (
                "Delete container?".to_string(),
                format!(
                    "The '{}' container is selected for deletion. Any anonymous volumes associated with this container are also deleted.",
                    list[0].1
                ),
                "Delete forever".to_string(),
            ),
            DeleteAction::Containers(list) => (
                format!("Delete {} containers?", list.len()),
                format!(
                    "{} containers are selected for deletion: {}.",
                    list.len(),
                    list.iter().map(|c| c.1.clone()).collect::<Vec<_>>().join(", ")
                ),
                "Delete forever".to_string(),
            ),
            DeleteAction::Images(list) if list.len() == 1 => (
                "Delete image?".to_string(),
                format!("The '{}' image is selected for deletion.", list[0].1),
                "Delete forever".to_string(),
            ),
            DeleteAction::Images(list) => (
                format!("Delete {} images?", list.len()),
                format!(
                    "These images are selected for deletion: {}.",
                    list.iter().map(|c| c.1.clone()).collect::<Vec<_>>().join(", ")
                ),
                "Delete forever".to_string(),
            ),
            DeleteAction::Volumes(list) if list.len() == 1 => (
                "Delete volume?".to_string(),
                format!(
                    "The '{}' volume and all the data stored in it will be permanently deleted.",
                    list[0]
                ),
                "Delete forever".to_string(),
            ),
            DeleteAction::Volumes(list) => (
                format!("Delete {} volumes?", list.len()),
                format!(
                    "These volumes and all their data will be permanently deleted: {}.",
                    list.join(", ")
                ),
                "Delete forever".to_string(),
            ),
            DeleteAction::Networks(list) => (
                if list.len() == 1 { "Delete network?".to_string() } else { format!("Delete {} networks?", list.len()) },
                format!(
                    "These networks will be removed: {}. Containers must be disconnected first.",
                    list.iter().map(|n| n.1.clone()).collect::<Vec<_>>().join(", ")
                ),
                "Delete".to_string(),
            ),
            DeleteAction::Prune(what) => {
                let desc = match *what {
                    "images-unused" => "every image that isn't used by a container",
                    "volumes-all" => "all unused volumes, including named ones, and their data",
                    "containers" => "all stopped containers",
                    "images" => "all dangling (untagged) images",
                    "volumes" => "all unused anonymous volumes",
                    "build" => "the build cache",
                    "networks" => "all unused networks",
                    _ => "unused data",
                };
                (
                    "Clean up?".to_string(),
                    format!("This removes {desc}. This can't be undone."),
                    "Clean up".to_string(),
                )
            }
        };
        self.modal = Some(Modal::Confirm {
            title,
            body,
            confirm,
            action,
        });
        cx.notify();
    }

    pub fn execute_delete(&mut self, action: DeleteAction, cx: &mut Context<Self>) {
        self.modal = None;
        let (docker, tx) = (self.docker.clone(), self.tx.clone());
        match action {
            DeleteAction::Containers(list) => {
                for (id, _) in &list {
                    self.pending.insert(id.clone());
                    self.user_stopping.insert(id.clone(), Instant::now());
                    self.containers_ui.selected.remove(id);
                }
                if let Some(d) = &self.detail {
                    if list.iter().any(|(id, _)| *id == d.id) {
                        self.close_detail();
                    }
                }
                worker::spawn(move || {
                    let mut ok = 0;
                    for (id, name) in &list {
                        match docker.remove_container(id) {
                            Ok(()) => ok += 1,
                            Err(e) => notify(&tx, NotifyKind::Error, format!("Couldn't delete {name}: {e}")),
                        }
                        send(&tx, Msg::ActionDone(id.clone()));
                    }
                    if ok == 1 && list.len() == 1 {
                        notify(&tx, NotifyKind::Success, format!("Container {} deleted", list[0].1));
                    } else if ok > 0 {
                        notify(&tx, NotifyKind::Success, format!("{ok} containers deleted"));
                    }
                    send(&tx, Msg::Refresh(RefreshSet { containers: true, df: true, ..Default::default() }));
                });
            }
            DeleteAction::Images(list) => {
                self.images_ui.selected.clear();
                worker::spawn(move || {
                    let mut ok = 0;
                    for (id, name) in &list {
                        // Delete by tag when we have one so other tags survive.
                        let target = if name.contains("<none>") { id.as_str() } else { name.as_str() };
                        match docker.remove_image(target, false) {
                            Ok(()) => ok += 1,
                            Err(e) => notify(&tx, NotifyKind::Error, format!("Couldn't delete {name}: {e}")),
                        }
                    }
                    if ok > 0 {
                        notify(
                            &tx,
                            NotifyKind::Success,
                            if ok == 1 { "Image deleted".to_string() } else { format!("{ok} images deleted") },
                        );
                    }
                    send(&tx, Msg::Refresh(RefreshSet { images: true, df: true, ..Default::default() }));
                });
            }
            DeleteAction::Volumes(list) => {
                self.volumes_ui.selected.clear();
                worker::spawn(move || {
                    let mut ok = 0;
                    for name in &list {
                        match docker.remove_volume(name) {
                            Ok(()) => ok += 1,
                            Err(e) => notify(&tx, NotifyKind::Error, format!("Couldn't delete {name}: {e}")),
                        }
                    }
                    if ok > 0 {
                        notify(
                            &tx,
                            NotifyKind::Success,
                            if ok == 1 { "Volume deleted".to_string() } else { format!("{ok} volumes deleted") },
                        );
                    }
                    send(&tx, Msg::Refresh(RefreshSet { volumes: true, df: true, ..Default::default() }));
                });
            }
            DeleteAction::Networks(list) => {
                worker::spawn(move || {
                    for (id, name) in &list {
                        match docker.remove_network(id) {
                            Ok(()) => notify(&tx, NotifyKind::Success, format!("Network {name} deleted")),
                            Err(e) => notify(&tx, NotifyKind::Error, format!("Couldn't delete {name}: {e}")),
                        }
                    }
                    send(&tx, Msg::Refresh(RefreshSet { networks: true, ..Default::default() }));
                });
            }
            DeleteAction::Prune(what) => {
                worker::spawn(move || {
                    match docker.prune(what) {
                        Ok(bytes) => notify(
                            &tx,
                            NotifyKind::Success,
                            format!("Cleanup complete — reclaimed {}", format::size(bytes as i64)),
                        ),
                        Err(e) => notify(&tx, NotifyKind::Error, format!("Cleanup failed: {e}")),
                    }
                    send(&tx, Msg::Refresh(RefreshSet::all()));
                });
            }
        }
        cx.notify();
    }

    pub fn open_run_modal(&mut self, image: String, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        let name = Self::make_input("Assigned randomly if left blank", window, cx);
        let ports = Self::make_input("e.g. 8080:80, 5432:5432", window, cx);
        let env = Self::make_input("e.g. KEY=value, DEBUG=1", window, cx);
        let volumes = Self::make_input("e.g. /host/path:/data, myvol:/var/lib", window, cx);
        window.focus(&name.read(cx).focus_handle(cx));
        self.modal = Some(Modal::Run {
            image,
            name,
            ports,
            env,
            volumes,
            busy: false,
            error: None,
        });
        cx.notify();
    }

    pub fn submit_run(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::Run { image, name, ports, env, volumes, busy, error }) = self.modal.as_mut() else {
            return;
        };
        if *busy {
            return;
        }
        let split = |s: SharedString| -> Vec<String> {
            s.split(',').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()
        };
        let opts = RunOptions {
            image: image.clone(),
            name: name.read(cx).text().to_string(),
            ports: split(ports.read(cx).text()),
            env: split(env.read(cx).text()),
            volumes: split(volumes.read(cx).text()),
        };
        *busy = true;
        *error = None;
        let (docker, tx) = (self.docker.clone(), self.tx.clone());
        worker::spawn(move || {
            let res = docker.run_container(&opts).map_err(|e| e.to_string());
            send(&tx, Msg::RunDone(res));
        });
        cx.notify();
    }

    pub fn open_pull_modal(&mut self, initial: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        let input = Self::make_input("e.g. nginx:latest", window, cx);
        if let Some(i) = initial {
            input.update(cx, |t, cx| t.set_text(i, cx));
        }
        cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, _w, cx| {
            if let InputEvent::Submit(_) = ev {
                this.submit_pull(cx);
            }
        })
        .detach();
        window.focus(&input.read(cx).focus_handle(cx));
        self.modal = Some(Modal::Pull {
            input,
            lines: Vec::new(),
            busy: false,
            error: None,
        });
        cx.notify();
    }

    pub fn submit_pull(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::Pull { input, lines, busy, error }) = self.modal.as_mut() else {
            return;
        };
        let image = input.read(cx).text().trim().to_string();
        if image.is_empty() || *busy {
            return;
        }
        *busy = true;
        *error = None;
        lines.clear();
        self.pull_image(image, cx);
    }

    pub fn pull_image(&mut self, image: String, cx: &mut Context<Self>) {
        let (docker, tx) = (self.docker.clone(), self.tx.clone());
        worker::spawn(move || {
            let ptx = tx.clone();
            let res = docker
                .pull_image(&image, |line| send(&ptx, Msg::PullProgress(line)))
                .map(|_| image.clone())
                .map_err(|e| e.to_string());
            send(&tx, Msg::PullDone(res));
        });
        cx.notify();
    }

    pub fn open_create_volume(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = Self::make_input("Volume name", window, cx);
        cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, _w, cx| {
            if let InputEvent::Submit(_) = ev {
                this.submit_create_volume(cx);
            }
        })
        .detach();
        window.focus(&input.read(cx).focus_handle(cx));
        self.modal = Some(Modal::CreateVolume {
            input,
            busy: false,
            error: None,
        });
        cx.notify();
    }

    pub fn submit_create_volume(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::CreateVolume { input, busy, error }) = self.modal.as_mut() else {
            return;
        };
        let name = input.read(cx).text().trim().to_string();
        if name.is_empty() || *busy {
            return;
        }
        *busy = true;
        *error = None;
        let (docker, tx) = (self.docker.clone(), self.tx.clone());
        worker::spawn(move || {
            let res = docker.create_volume(&name).map(|_| name).map_err(|e| e.to_string());
            send(&tx, Msg::VolumeCreated(res));
        });
        cx.notify();
    }

    pub fn search_hub(&mut self, term: String, cx: &mut Context<Self>) {
        let term = term.trim().to_string();
        if term.is_empty() {
            return;
        }
        self.hub_ui.loading = true;
        let (docker, tx) = (self.docker.clone(), self.tx.clone());
        worker::spawn(move || {
            let res = docker.search_hub(&term).map_err(|e| e.to_string());
            send(&tx, Msg::Hub(res));
        });
        cx.notify();
    }

    pub fn load_files(&mut self, path: String, cx: &mut Context<Self>) {
        let Some(d) = self.detail.as_mut() else { return };
        d.files_path = path.clone();
        d.files_loading = true;
        d.file_view = None;
        let id = d.id.clone();
        let (docker, tx) = (self.docker.clone(), self.tx.clone());
        worker::spawn(move || {
            let result = docker
                .exec(&id, &["ls", "-lA", &path])
                .map_err(|e| e.to_string())
                .and_then(|(out, code)| {
                    if code != 0 {
                        Err(out.trim().to_string())
                    } else {
                        Ok(parse_ls(&out))
                    }
                });
            send(&tx, Msg::Files { container: id, path, result });
        });
        cx.notify();
    }

    pub fn view_file(&mut self, path: String, cx: &mut Context<Self>) {
        let Some(d) = self.detail.as_mut() else { return };
        d.file_view = Some((path.clone(), Ok(vec!["Loading…".into()])));
        let id = d.id.clone();
        let (docker, tx) = (self.docker.clone(), self.tx.clone());
        worker::spawn(move || {
            let result = docker
                .exec(&id, &["head", "-c", "262144", &path])
                .map_err(|e| e.to_string())
                .and_then(|(out, code)| if code != 0 { Err(out) } else { Ok(out) });
            send(&tx, Msg::FileContent { container: id, path, result });
        });
        cx.notify();
    }

    pub fn copy_to_clipboard(&mut self, text: String, label: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.menu = None;
        self.push_notification(NotifyKind::Info, format!("{label} copied to clipboard"), cx);
    }

    pub fn open_in_terminal(&mut self, id: &str, cx: &mut Context<Self>) {
        self.menu = None;
        let host = self.docker.endpoint().to_docker_host();
        let cmd = if cfg!(windows) {
            format!("set DOCKER_HOST={host}&& docker exec -it {id} sh")
        } else {
            format!("DOCKER_HOST={host} docker exec -it {id} sh -c 'command -v bash >/dev/null && exec bash || exec sh'")
        };
        if let Err(e) = crate::platform::open_terminal(Some(&cmd)) {
            self.push_notification(NotifyKind::Error, format!("Couldn't open Terminal: {e}"), cx);
        }
    }

    pub fn open_host_terminal(&mut self, cx: &mut Context<Self>) {
        if let Err(e) = crate::platform::open_terminal(None) {
            self.push_notification(NotifyKind::Error, format!("Couldn't open Terminal: {e}"), cx);
        }
    }

    pub fn open_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let docker = self.docker.clone();
        let Some(d) = self.detail.as_mut() else { return };
        if d.terminal.is_none() {
            let id = d.id.clone();
            d.terminal = Some(cx.new(|cx| TerminalView::new(docker, id, cx)));
        }
        if let Some(t) = &d.terminal {
            let h = t.read(cx).focus_handle();
            window.focus(&h);
        }
        cx.notify();
    }

    pub fn load_top(&mut self) {
        let Some(d) = self.detail.as_ref() else { return };
        let id = d.id.clone();
        let (docker, tx) = (self.docker.clone(), self.tx.clone());
        worker::spawn(move || {
            let result = docker.container_top(&id).map_err(|e| e.to_string());
            send(&tx, Msg::Top { id, result });
        });
    }

    pub fn open_rename(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        let input = Self::make_input("New name", window, cx);
        let current = self.container_name(&id);
        input.update(cx, |i, cx| i.set_text(current, cx));
        cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, _w, cx| {
            if let InputEvent::Submit(_) = ev {
                this.submit_rename(cx);
            }
        })
        .detach();
        window.focus(&input.read(cx).focus_handle(cx));
        self.modal = Some(Modal::Rename { id, input, busy: false, error: None });
        cx.notify();
    }

    pub fn submit_rename(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::Rename { id, input, busy, error }) = self.modal.as_mut() else { return };
        let name = input.read(cx).text().trim().to_string();
        if name.is_empty() || *busy {
            return;
        }
        *busy = true;
        *error = None;
        let id = id.clone();
        let (docker, tx) = (self.docker.clone(), self.tx.clone());
        worker::spawn(move || {
            let res = docker.rename_container(&id, &name).map(|_| name).map_err(|e| e.to_string());
            send(&tx, Msg::RenameDone(res));
            send(&tx, Msg::Refresh(RefreshSet { containers: true, ..Default::default() }));
        });
        cx.notify();
    }

    pub fn open_create_network(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = Self::make_input("Network name", window, cx);
        cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, _w, cx| {
            if let InputEvent::Submit(_) = ev {
                this.submit_create_network(cx);
            }
        })
        .detach();
        window.focus(&input.read(cx).focus_handle(cx));
        self.modal = Some(Modal::CreateNetwork { input, busy: false, error: None });
        cx.notify();
    }

    pub fn submit_create_network(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::CreateNetwork { input, busy, error }) = self.modal.as_mut() else { return };
        let name = input.read(cx).text().trim().to_string();
        if name.is_empty() || *busy {
            return;
        }
        *busy = true;
        *error = None;
        let (docker, tx) = (self.docker.clone(), self.tx.clone());
        worker::spawn(move || {
            let res = docker.create_network(&name, "bridge").map(|_| name).map_err(|e| e.to_string());
            send(&tx, Msg::NetworkCreated(res));
        });
        cx.notify();
    }

    /// Compares each tagged image's local digest with the registry's.
    pub fn check_image_updates(&mut self, cx: &mut Context<Self>) {
        if self.checking_updates {
            return;
        }
        let mut jobs: Vec<(String, Vec<String>)> = Vec::new();
        for img in &self.images {
            let digests: Vec<String> = img
                .repo_digests
                .iter()
                .flatten()
                .filter_map(|d| d.split('@').nth(1).map(|s| s.to_string()))
                .collect();
            for (repo, tag) in img.repo_tag_pairs() {
                if tag == "<none>" || repo == "<none>" {
                    continue;
                }
                let reference = format!("{repo}:{tag}");
                self.image_updates.insert(reference.clone(), UpdateState::Checking);
                jobs.push((reference, digests.clone()));
            }
        }
        if jobs.is_empty() {
            return;
        }
        self.checking_updates = true;
        let jobs = Arc::new(std::sync::Mutex::new(jobs));
        let remaining = Arc::new(std::sync::atomic::AtomicUsize::new(4));
        for _ in 0..4 {
            let (docker, tx, jobs, remaining) =
                (self.docker.clone(), self.tx.clone(), jobs.clone(), remaining.clone());
            worker::spawn(move || {
                loop {
                    let job = jobs.lock().unwrap().pop();
                    let Some((reference, local)) = job else { break };
                    let state = match docker.registry_digest(&reference) {
                        Ok(remote) if local.iter().any(|d| *d == remote) => UpdateState::UpToDate,
                        Ok(_) if local.is_empty() => UpdateState::Unknown("built locally".into()),
                        Ok(_) => UpdateState::Available,
                        Err(e) => UpdateState::Unknown(e.to_string()),
                    };
                    send(&tx, Msg::Update(reference, state));
                }
                if remaining.fetch_sub(1, std::sync::atomic::Ordering::SeqCst) == 1 {
                    send(&tx, Msg::UpdatesDone);
                }
            });
        }
        cx.notify();
    }

    pub fn check_for_updates(&mut self, manual: bool, cx: &mut Context<Self>) {
        if matches!(self.updater.status, updater::Status::Checking | updater::Status::Downloading | updater::Status::Installing) {
            return;
        }
        self.updater.status = updater::Status::Checking;
        let tx = self.app_tx.clone();
        worker::spawn(move || {
            let result = updater::fetch_latest().map_err(|e| e.to_string());
            send(&tx, Msg::UpdateChecked { manual, result });
        });
        cx.notify();
    }

    pub fn install_update(&mut self, cx: &mut Context<Self>) {
        let Some(rel) = self.updater.latest.clone() else { return };
        let Some(asset) = rel.asset.clone() else {
            self.updater.status = updater::Status::Error("This release has no download for your platform".into());
            cx.notify();
            return;
        };
        if let Err(e) = updater::install_target() {
            self.updater.status = updater::Status::Error(e.to_string());
            cx.notify();
            return;
        }
        let dest = std::env::temp_dir().join(&asset.name);
        self.updater.download_path = Some(dest.clone());
        self.updater.status = updater::Status::Downloading;
        let tx = self.app_tx.clone();
        worker::spawn(move || {
            let res = updater::download(&asset, &dest).map(|_| dest).map_err(|e| e.to_string());
            send(&tx, Msg::UpdateDownloaded(res));
        });
        cx.notify();
    }

    /// Persists preferences when they change.
    fn sync_prefs(&mut self) {
        self.prefs.visible_cols = Col::ALL
            .iter()
            .filter(|c| self.containers_ui.visible.contains(c))
            .cloned()
            .collect();
        self.prefs.containers_sort = self.containers_ui.sort;
        self.prefs.images_sort = self.images_ui.sort;
        self.prefs.show_charts = self.containers_ui.show_charts;
        self.prefs.only_running = self.containers_ui.only_running;
        if self.prefs != self.saved_prefs {
            self.prefs.save();
            self.saved_prefs = self.prefs.clone();
        }
    }

    pub fn global_action_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.modal.is_some() {
            let migrating = self.migration.as_ref().is_some_and(|m| m.phase == MigPhase::Running);
            if !matches!(self.modal, Some(Modal::Pull { busy: true, .. })) && !migrating {
                self.modal = None;
            }
        } else if self.menu.is_some() {
            self.menu = None;
        } else if self.notif_panel {
            self.notif_panel = false;
        } else if self.header_dropdown {
            self.header_dropdown = false;
        } else if self.detail.is_some() {
            self.close_detail();
        } else if self.image_detail.is_some() {
            self.image_detail = None;
        } else if self.volume_detail.is_some() {
            self.volume_detail = None;
        } else if self.networks_ui.detail.is_some() {
            self.networks_ui.detail = None;
        }
        window.focus(&self.focus);
        cx.notify();
    }
}

fn shell_join(argv: &[String]) -> String {
    argv.iter()
        .map(|a| if a.chars().all(|c| c.is_ascii_alphanumeric() || "-_./=:".contains(c)) { a.clone() } else { format!("'{}'", a.replace('\'', "'\\''")) })
        .collect::<Vec<_>>()
        .join(" ")
}

fn verb(a: ContainerAction) -> &'static str {
    match a {
        ContainerAction::Start => "start",
        ContainerAction::Stop => "stop",
        ContainerAction::Restart => "restart",
        ContainerAction::Pause => "pause",
        ContainerAction::Unpause => "resume",
        ContainerAction::Kill => "kill",
    }
}

/// Pretty-prints JSON into display lines.
pub fn json_lines(v: &serde_json::Value) -> Vec<SharedString> {
    serde_json::to_string_pretty(v)
        .unwrap_or_default()
        .lines()
        .map(|l| SharedString::from(l.to_string()))
        .collect()
}

/// Parses `ls -lA` output (GNU or BusyBox) into entries.
pub fn parse_ls(out: &str) -> Vec<FileEntry> {
    let mut entries = Vec::new();
    for line in out.lines() {
        if line.starts_with("total ") || line.trim().is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 9 {
            continue;
        }
        let perms = parts[0].to_string();
        // Device files print "major, minor" in the size column.
        let (size, rest) = if parts[4].ends_with(',') && parts.len() >= 10 {
            (format!("{} {}", parts[4], parts[5]), 6)
        } else {
            (parts[4].to_string(), 5)
        };
        if parts.len() < rest + 4 {
            continue;
        }
        let modified = parts[rest..rest + 3].join(" ");
        // Re-find the name in the original line to keep internal spacing.
        let mut name = parts[rest + 3..].join(" ");
        let is_link = perms.starts_with('l');
        if is_link {
            if let Some((n, _)) = name.split_once(" -> ") {
                name = n.to_string();
            }
        }
        let is_dir = perms.starts_with('d');
        let size = if is_dir {
            "-".to_string()
        } else {
            size.parse::<i64>().map(format::size).unwrap_or(size)
        };
        entries.push(FileEntry {
            name,
            is_dir,
            is_link,
            size,
            perms,
            modified,
        });
    }
    entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    entries
}

pub fn quit(_: &Quit, cx: &mut App) {
    cx.quit();
}
