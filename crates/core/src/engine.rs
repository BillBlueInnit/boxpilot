//! The engine owns all application state and runs every background job on a
//! Tokio runtime. The UI reads state through getters and is told about changes
//! through [`Event`]s.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use futures_util::StreamExt;
use futures_util::future::BoxFuture;
use serde_json::Value;
use tokio::process::Child;
use tokio::runtime::Handle;
use tokio::sync::{Notify, OwnedSemaphorePermit, Semaphore, mpsc, oneshot};

use crate::clash_api::{ClashApi, Traffic};
use crate::config::{
    BuildInput, BuiltConfig, CoreVersion, NodeGroup, RuleSetSpec, build_config, rule_set_file,
};
use crate::convert::{filter_nodes, parse_subscription};
use crate::core_download::{self, Release};
use crate::fetch::{self, Route};
use crate::geo;
use crate::model::*;
use crate::process::{self, LogLevel, LogLine};
use crate::rules::{self, CustomRuleGroup, RuleProvider};
use crate::speed;
use crate::store::{APP_NAME, Paths, Store};
use crate::sys;
use crate::update;

#[cfg(windows)]
pub mod privacy;

pub const TUN_NEEDS_ADMIN: &str = "TUN mode requires administrator rights";
const MAX_LOGS: usize = 2000;
/// Config changes arriving within this window share one core reload.
const RELOAD_DEBOUNCE: Duration = Duration::from_millis(1200);
const DELAY_TIMEOUT_MS: u32 = 5000;
/// Exit checks are slow-ish; each node's answer is reused this long.
const EXIT_REUSE: Duration = Duration::from_secs(6 * 3600);

/// The node traffic leaves through: Proxy's choice, followed through any
/// groups. `None` for direct, reject or an unresolved group.
fn current_node(groups: &[ProxyGroup]) -> Option<String> {
    let mut now = groups
        .iter()
        .find(|g| g.name == crate::config::TAG_PROXY)?
        .now
        .clone();
    for _ in 0..8 {
        match groups.iter().find(|g| g.name == now) {
            Some(g) if !g.now.is_empty() => now = g.now.clone(),
            Some(_) => return None,
            None => break,
        }
    }
    // Still a group after that many hops: a loop.
    if groups.iter().any(|g| g.name == now) {
        return None;
    }
    let builtin =
        now.is_empty() || now == crate::config::TAG_DIRECT || now == "block" || now == "reject";
    (!builtin).then_some(now)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreStatus {
    Stopped,
    Starting,
    Running,
    Stopping,
    Failed(String),
}

impl CoreStatus {
    pub fn is_running(&self) -> bool {
        matches!(self, CoreStatus::Running)
    }

    pub fn is_busy(&self) -> bool {
        matches!(self, CoreStatus::Starting | CoreStatus::Stopping)
    }

    pub fn label(&self) -> &'static str {
        match self {
            CoreStatus::Stopped => "Stopped",
            CoreStatus::Starting => "Starting…",
            CoreStatus::Running => "Running",
            CoreStatus::Stopping => "Stopping…",
            CoreStatus::Failed(_) => "Error",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CoreDownloadState {
    Idle,
    Checking,
    Available(String),
    UpToDate(String),
    Downloading { done: u64, total: u64 },
    Installing,
    Failed(String),
}

#[derive(Debug, Clone)]
pub struct ProxyMember {
    pub name: String,
    pub protocol: String,
    pub is_group: bool,
}

#[derive(Debug, Clone)]
pub struct ProxyGroup {
    pub name: String,
    /// `Selector` or `URLTest`.
    pub kind: String,
    pub now: String,
    pub members: Vec<ProxyMember>,
}

impl ProxyGroup {
    pub fn selectable(&self) -> bool {
        self.kind.eq_ignore_ascii_case("selector")
    }
}

#[derive(Debug, Clone)]
pub enum Event {
    Status,
    /// New lines in [`Engine::logs`].
    Log,
    Traffic(Traffic),
    Subscriptions,
    Settings,
    CoreInfo,
    CoreDownload,
    /// [`Engine::update_info`] changed.
    Update,
    Proxies,
    Delays,
    Notice(NoticeKind, Msg),
    RuleProviders,
}

/// A user-facing message: a translation key with positional arguments
/// (`{0}`, `{1}`, …). The UI owns the translations.
#[derive(Debug, Clone, PartialEq)]
pub struct Msg {
    pub key: &'static str,
    pub args: Vec<String>,
}

impl Msg {
    pub fn new(key: &'static str) -> Self {
        Self {
            key,
            args: Vec::new(),
        }
    }

    pub fn arg(mut self, a: impl ToString) -> Self {
        self.args.push(a.to_string());
        self
    }
}

/// Prefix of the error returned when no core is installed.
pub const CORE_MISSING: &str = "sing-box core is not installed";

struct Running {
    kill: oneshot::Sender<oneshot::Sender<()>>,
    generation: u64,
}

/// Runs sing-box somewhere other than a child process. The mobile apps embed
/// libbox in their VPN service: the engine hands over the generated config and
/// still drives the core only through the Clash API, as on desktop.
pub trait CoreHost: Send + Sync + 'static {
    /// Version of the embedded core.
    fn version(&self) -> CoreVersion;
    /// Starts the core with this configuration (JSON text). Resolves once the
    /// platform accepted it; readiness is then checked through the Clash API.
    fn start(&self, config: String) -> BoxFuture<'static, Result<()>>;
    fn stop(&self) -> BoxFuture<'static, ()>;
    /// Whether the embedded core was built with this outbound type. Mobile builds
    /// leave out the heaviest ones (naive brings a whole browser network stack).
    fn supports(&self, _protocol: &str) -> bool {
        true
    }
    /// Whether the core may start without the user asking, i.e. the platform's
    /// VPN permission is already granted. Asking for it is the user's call, so
    /// "connect on launch" never brings up a permission prompt.
    fn can_autostart(&self) -> bool {
        true
    }
}

/// What a reset clears. The downloaded sing-box core is always kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResetScope {
    /// Settings (and the login start they set up).
    pub settings: bool,
    /// Subscriptions with their nodes.
    pub subscriptions: bool,
    /// Imported rule-sets.
    pub rule_sets: bool,
    /// Generated config, core cache (selections, fake-IP), downloaded rule-sets, GeoIP data.
    pub caches: bool,
}

impl ResetScope {
    pub const ALL: ResetScope = ResetScope {
        settings: true,
        subscriptions: true,
        rule_sets: true,
        caches: true,
    };

    pub fn is_empty(&self) -> bool {
        !(self.settings || self.subscriptions || self.rule_sets || self.caches)
    }
}

/// The app-update state shown in Settings.
#[derive(Debug, Clone, Default)]
pub struct UpdateInfo {
    pub checking: bool,
    pub installing: bool,
    /// A newer release, once found.
    pub latest: Option<update::Release>,
    /// Version swapped in, waiting for a restart.
    pub installed: Option<String>,
    pub error: Option<String>,
}

/// A group BoxPilot picks the node for.
#[derive(PartialEq, Eq)]
struct Picker {
    tag: String,
    key: String,
    strategy: AutoStrategy,
    region: String,
    excluded: BTreeSet<String>,
}

impl State {
    fn picker(&self, tag: &str) -> Option<Picker> {
        let (key, strategy, region) = if tag == crate::config::TAG_AUTO {
            (
                "auto".into(),
                self.settings.auto_strategy,
                &self.settings.auto_region,
            )
        } else if let Some(id) = self.meta.custom_rule_groups.get(tag) {
            let group = self.custom_groups.iter().find(|g| g.id == *id)?;
            (format!("custom:{id}"), group.pick?, &group.region)
        } else {
            let id = self.meta.rule_groups.get(tag)?;
            let group = self.providers.iter().find(|g| g.id == *id)?;
            (format!("rule:{id}"), group.pick?, &group.region)
        };
        Some(Picker {
            tag: tag.to_owned(),
            excluded: self
                .settings
                .auto_excluded
                .get(&key)
                .cloned()
                .unwrap_or_default(),
            key,
            strategy,
            region: region.clone(),
        })
    }
}

#[derive(Default, Clone)]
struct BuildMeta {
    groups: Vec<String>,
    types: HashMap<String, String>,
    /// Nodes left out because the embedded core lacks their protocol.
    unsupported: usize,
    /// Rule-set groups: group tag -> provider id.
    rule_groups: HashMap<String, String>,
    /// Custom rule groups: group tag -> custom group id.
    custom_rule_groups: HashMap<String, String>,
}

struct State {
    settings: Settings,
    subs: Vec<Subscription>,
    retry_after: HashMap<String, i64>,
    nodes: HashMap<String, Vec<Node>>,
    status: CoreStatus,
    core_version: Option<CoreVersion>,
    core_version_full: Option<String>,
    latest_release: Option<Release>,
    download: CoreDownloadState,
    updating: HashSet<String>,
    delays: HashMap<String, Option<u32>>,
    testing: HashSet<String>,
    groups: Vec<ProxyGroup>,
    meta: BuildMeta,
    logs: VecDeque<LogLine>,
    /// The core's latest error line, kept even while recording is off.
    last_error: Option<Arc<str>>,
    traffic: Traffic,
    providers: Vec<RuleProvider>,
    custom_groups: Vec<CustomRuleGroup>,
    /// Country of each proxy outbound, by tag.
    countries: HashMap<String, geo::Country>,
    /// Exit checks are slow-ish; each node's answer is reused for a while.
    exit_checked: HashMap<String, (geo::Country, Instant)>,
    update: UpdateInfo,
    speeds: HashMap<String, speed::SpeedResult>,
    /// Latest real-connection latency per node (`None` = failed).
    real_delays: HashMap<String, Option<u32>>,
    real_testing: HashSet<String>,
    speed_testing: HashSet<String>,
    /// Recent unexpected core exits, for the automatic restart's limit.
    crashes: Vec<Instant>,
    /// The node traffic currently leaves through, once its exit was checked.
    exit_watched: Option<String>,
    /// Rule-sets open in a text editor, watched for saves.
    editing: HashSet<String>,
}

/// Manages the concurrent hidden probe selectors (`BoxPilot-probe-0..N`).
struct ProbePool {
    sem: Arc<Semaphore>,
    free: Arc<Mutex<Vec<usize>>>,
}

struct ProbeLease {
    slot: usize,
    _permit: OwnedSemaphorePermit,
    sem: Arc<Semaphore>,
    free: Arc<Mutex<Vec<usize>>>,
}

impl ProbePool {
    fn new(slots: usize) -> Self {
        Self {
            sem: Arc::new(Semaphore::new(slots)),
            free: Arc::new(Mutex::new((0..slots).rev().collect())),
        }
    }

    async fn acquire(&self) -> Option<ProbeLease> {
        let permit = self.sem.clone().acquire_owned().await.ok()?;
        let mut free = match self.free.lock() {
            Ok(guard) => guard,
            Err(_) => {
                log::error!("probe slots poisoned; disabling probes until restart");
                self.sem.close();
                return None;
            }
        };
        let Some(slot) = free.pop() else {
            log::error!("probe pool has a permit but no free slot; closing pool");
            self.sem.close();
            return None;
        };
        Some(ProbeLease {
            slot,
            _permit: permit,
            sem: self.sem.clone(),
            free: self.free.clone(),
        })
    }
}

impl ProbeLease {
    fn tag(&self) -> String {
        crate::config::probe_tag(self.slot)
    }

    fn proxy_url(&self, port: u16) -> String {
        format!(
            "http://{}:{}@127.0.0.1:{port}",
            crate::config::probe_user(self.slot),
            crate::config::PROBE_PASS
        )
    }
}

impl Drop for ProbeLease {
    fn drop(&mut self) {
        if let Ok(mut free) = self.free.lock() {
            free.push(self.slot);
        } else {
            log::error!("could not return a probe slot; disabling probes until restart");
            self.sem.close();
        }
    }
}

pub struct Engine {
    #[cfg(windows)]
    app_guards: privacy::AppGuards,
    rt: Handle,
    store: Store,
    state: Mutex<State>,
    /// Serializes subscription edits/deletes with the commit of a completed download.
    subscription_commit: Mutex<()>,
    /// Snapshots are taken in disk commit order, without holding state during filesystem I/O.
    list_save: Mutex<()>,
    tx: mpsc::UnboundedSender<Event>,
    proc: tokio::sync::Mutex<Option<Running>>,
    core_install: tokio::sync::Mutex<()>,
    settings_commit: Mutex<()>,
    generation: AtomicU64,
    /// Generation of the currently running core, 0 when stopped.
    active: AtomicU64,
    #[allow(dead_code)]
    job: Option<sys::KillOnCloseJob>,
    wake_scheduler: Notify,
    /// Wakes the Auto-group driver (core started, strategy changed).
    wake_auto: Notify,
    /// One country refresh at a time.
    geo_lock: tokio::sync::Mutex<()>,
    /// Concurrent probe slots sharing `probe-in` via `auth_user`.
    probe_pool: ProbePool,
    /// Cancels an active batch speed test when set.
    speed_cancel: Arc<AtomicBool>,
    /// Latest reload request; an older pending one gives way to it.
    reload_ticket: AtomicU64,
    /// Embedded core (mobile); `None` runs the sing-box executable.
    host: Option<Arc<dyn CoreHost>>,
    /// Told by the host when the embedded core stops on its own.
    host_exit: Mutex<Option<oneshot::Sender<String>>>,
}

impl Engine {
    pub fn new(rt: Handle) -> Result<(Arc<Self>, mpsc::UnboundedReceiver<Event>)> {
        Self::with_paths(rt, Paths::detect())
    }

    pub fn with_paths(
        rt: Handle,
        paths: Paths,
    ) -> Result<(Arc<Self>, mpsc::UnboundedReceiver<Event>)> {
        Self::build(rt, paths, None)
    }

    /// An engine whose core runs inside the platform (see [`CoreHost`]).
    pub fn with_host(
        rt: Handle,
        paths: Paths,
        host: Arc<dyn CoreHost>,
    ) -> Result<(Arc<Self>, mpsc::UnboundedReceiver<Event>)> {
        Self::build(rt, paths, Some(host))
    }

    fn build(
        rt: Handle,
        paths: Paths,
        host: Option<Arc<dyn CoreHost>>,
    ) -> Result<(Arc<Self>, mpsc::UnboundedReceiver<Event>)> {
        let store = Store::new(paths)?;
        let mut settings = store.load_settings();
        // Custom rules live in CustomRule.list; older versions kept them in the settings.
        let custom_file = store.paths.custom_rules_file();
        match std::fs::read_to_string(&custom_file) {
            Ok(text) => settings.custom_rules = text,
            Err(_) if !settings.custom_rules.trim().is_empty() => {
                crate::store::write_atomic(&custom_file, settings.custom_rules.as_bytes())?;
            }
            Err(_) => {}
        }
        if settings.clash_api_secret.is_empty() {
            settings.clash_api_secret = random_secret();
            if !store.protected(&store.paths.settings_file()) {
                store.save_settings(&settings)?;
            }
        }
        if settings.probe_port == 0 {
            // Any free port, kept from then on so the config stays stable.
            if let Ok(port) = std::net::TcpListener::bind("127.0.0.1:0")
                .and_then(|l| l.local_addr())
                .map(|a| a.port())
            {
                settings.probe_port = port;
                if !store.protected(&store.paths.settings_file()) {
                    store.save_settings(&settings)?;
                }
            }
        }
        let subs = store.load_subscriptions();
        let nodes = subs
            .iter()
            .filter_map(|sub| {
                store
                    .subscription_nodes(sub)
                    .ok()
                    .map(|nodes| (sub.id.clone(), nodes))
            })
            .collect();
        if store.recovery_messages().is_empty() {
            store.collect_generations(&subs);
        }
        let providers = store.load_rule_providers();
        let custom_groups = store.load_custom_rule_groups();
        let (tx, rx) = mpsc::unbounded_channel();
        let engine = Arc::new(Self {
            #[cfg(windows)]
            app_guards: Default::default(),
            rt,
            store,
            subscription_commit: Mutex::new(()),
            list_save: Mutex::new(()),
            state: Mutex::new(State {
                settings,
                subs,
                retry_after: HashMap::new(),
                nodes,
                status: CoreStatus::Stopped,
                core_version: None,
                core_version_full: None,
                latest_release: None,
                download: CoreDownloadState::Idle,
                updating: HashSet::new(),
                delays: HashMap::new(),
                testing: HashSet::new(),
                groups: Vec::new(),
                meta: BuildMeta::default(),
                logs: VecDeque::new(),
                last_error: None,
                traffic: Traffic::default(),
                providers,
                custom_groups,
                countries: HashMap::new(),
                exit_checked: HashMap::new(),
                update: UpdateInfo::default(),
                speeds: HashMap::new(),
                real_delays: HashMap::new(),
                real_testing: HashSet::new(),
                speed_testing: HashSet::new(),
                crashes: Vec::new(),
                exit_watched: None,
                editing: HashSet::new(),
            }),
            tx,
            proc: tokio::sync::Mutex::new(None),
            core_install: tokio::sync::Mutex::new(()),
            settings_commit: Mutex::new(()),
            geo_lock: tokio::sync::Mutex::new(()),
            probe_pool: ProbePool::new(crate::config::PROBE_SLOTS),
            speed_cancel: Arc::new(AtomicBool::new(false)),
            reload_ticket: AtomicU64::new(0),
            generation: AtomicU64::new(0),
            active: AtomicU64::new(0),
            job: if host.is_none() {
                sys::KillOnCloseJob::new()
            } else {
                None
            },
            host,
            host_exit: Mutex::new(None),
            wake_scheduler: Notify::new(),
            wake_auto: Notify::new(),
        });
        for message in engine.recovery_messages() {
            engine.notice(
                NoticeKind::Error,
                Msg::new("notice.storage_recovery").arg(message),
            );
        }
        Ok((engine, rx))
    }

    // ---------------------------------------------------------------- state

    fn with<R>(&self, f: impl FnOnce(&mut State) -> R) -> R {
        let mut state = self.state.lock().unwrap_or_else(|poison| {
            // The interrupted mutation may have left related collections inconsistent.
            // Keep getters and shutdown available, but protect durable user data.
            self.store.block_state_writes();
            self.state.clear_poison();
            log::error!("engine state poisoned; restart required before saving");
            self.notice(NoticeKind::Error, Msg::new("notice.state_recovery"));
            poison.into_inner()
        });
        f(&mut state)
    }

    fn subscription_writer(&self) -> std::sync::MutexGuard<'_, ()> {
        self.subscription_commit.lock().unwrap_or_else(|poison| {
            // A writer may have installed the index without publishing it in State.
            self.store.block_subscription_writes();
            self.subscription_commit.clear_poison();
            self.notice(NoticeKind::Error, Msg::new("notice.state_recovery"));
            poison.into_inner()
        })
    }

    pub fn subscriptions_read_only(&self) -> bool {
        self.store
            .require_write(&self.store.paths.subs_file())
            .is_err()
    }

    pub fn subscription_body(&self, id: &str) -> Result<Option<String>> {
        let _writer = self.subscription_writer();
        let sub = self.subscription(id).context("subscription not found")?;
        self.store.read_body(&sub)
    }

    pub fn subscription_read_only(&self, sub: &Subscription) -> bool {
        self.store.check_subscription(sub).is_err()
    }

    pub fn recovery_messages(&self) -> Vec<String> {
        self.store.recovery_messages()
    }

    fn emit(&self, e: Event) {
        let _ = self.tx.send(e);
    }

    fn notice(&self, kind: NoticeKind, msg: Msg) {
        self.emit(Event::Notice(kind, msg));
    }

    pub fn runtime(&self) -> &Handle {
        &self.rt
    }

    pub fn paths(&self) -> &Paths {
        &self.store.paths
    }

    pub fn settings(&self) -> Settings {
        self.with(|s| s.settings.clone())
    }

    /// The subscriptions, without the Local nodes group.
    pub fn subscriptions(&self) -> Vec<Subscription> {
        self.with(|s| {
            s.subs
                .iter()
                .filter(|x| !x.is_local_nodes())
                .cloned()
                .collect()
        })
    }

    /// The Local nodes group, once a node was added.
    pub fn local_group(&self) -> Option<Subscription> {
        self.subscription(LOCAL_NODES_ID)
    }

    pub fn subscription(&self, id: &str) -> Option<Subscription> {
        self.with(|s| s.subs.iter().find(|x| x.id == id).cloned())
    }

    pub fn nodes(&self, id: &str) -> Vec<Node> {
        self.with(|s| s.nodes.get(id).cloned().unwrap_or_default())
    }

    pub fn status(&self) -> CoreStatus {
        self.with(|s| s.status.clone())
    }

    pub fn core_version(&self) -> Option<CoreVersion> {
        self.with(|s| s.core_version)
    }

    /// Full core version string including any prerelease suffix (e.g. `1.15.0-alpha.17`).
    pub fn core_version_display(&self) -> Option<String> {
        self.with(|s| {
            s.core_version_full
                .clone()
                .or_else(|| s.core_version.map(|v| v.to_string()))
        })
    }

    pub fn core_path(&self) -> PathBuf {
        let custom = self.with(|s| s.settings.core_path.trim().to_string());
        if custom.is_empty() {
            self.store.paths.default_core_path()
        } else {
            PathBuf::from(custom)
        }
    }

    pub fn core_installed(&self) -> bool {
        self.host.is_some() || self.core_path().is_file()
    }

    /// Whether sing-box is embedded (mobile) rather than a downloaded executable.
    pub fn embedded_core(&self) -> bool {
        self.host.is_some()
    }

    /// The embedded core stopped by itself (VPN revoked, service killed).
    pub fn core_exited(&self, reason: impl Into<String>) {
        if let Some(tx) = crate::lock(&self.host_exit).take() {
            let _ = tx.send(reason.into());
        }
    }

    /// A log line written by the embedded core.
    pub fn push_core_log(&self, raw: &str) {
        self.push_log(process::parse_log_line(raw));
    }

    fn push_core_line(&self, line: LogLine) {
        self.push_log(line);
    }

    /// Whether TUN can be used: an elevated app on Windows; on macOS / Linux
    /// either root or a core binary granted the privilege. The platform's VPN
    /// consent covers an embedded core.
    pub fn tun_permitted(&self) -> bool {
        self.host.is_some() || sys::is_elevated() || sys::core_tun_privileged(&self.core_path())
    }

    /// macOS / Linux: asks for an administrator password and grants the core
    /// binary the right to create TUN interfaces (needed again after a core update).
    pub async fn grant_tun_privilege(&self) -> Result<()> {
        let core = self.core_path();
        if !core.is_file() {
            bail!("{CORE_MISSING}");
        }
        let result = tokio::task::spawn_blocking(move || sys::grant_tun_privilege(&core)).await?;
        self.granted(result)
    }

    /// Linux, after [`sys::NEEDS_PASSWORD`]: the same grant through `sudo`
    /// with the password the user typed.
    #[cfg(all(unix, not(target_os = "macos")))]
    pub async fn grant_tun_privilege_with_password(&self, password: String) -> Result<()> {
        let core = self.core_path();
        if !core.is_file() {
            bail!("{CORE_MISSING}");
        }
        let result =
            tokio::task::spawn_blocking(move || sys::grant_tun_privilege_sudo(&core, &password))
                .await?;
        self.granted(result)
    }

    /// Linux: the grant as a command to run in a terminal instead.
    #[cfg(all(unix, not(target_os = "macos")))]
    pub fn tun_privilege_hint(&self) -> String {
        sys::grant_tun_privilege_hint(&self.core_path())
    }

    fn granted(&self, result: Result<()>) -> Result<()> {
        match &result {
            Ok(()) => self.log_app(LogLevel::Info, "granted TUN permission to the core"),
            // Not a failure yet: the app asks for the password next.
            Err(e) if e.to_string() == sys::NEEDS_PASSWORD => self.log_app(
                LogLevel::Info,
                "no polkit agent answered; asking for the password for sudo",
            ),
            Err(e) => self.log_app(LogLevel::Warn, format!("TUN permission: {e:#}")),
        }
        result
    }

    fn pid_file(&self) -> PathBuf {
        self.store.paths.run_dir.join("core.pid")
    }

    pub fn download_state(&self) -> CoreDownloadState {
        self.with(|s| s.download.clone())
    }

    pub fn is_updating(&self, id: &str) -> bool {
        self.with(|s| s.updating.contains(id))
    }

    pub fn any_updating(&self) -> bool {
        self.with(|s| !s.updating.is_empty())
    }

    pub fn logs(&self) -> Vec<LogLine> {
        self.with(|s| s.logs.iter().cloned().collect())
    }

    pub fn clear_logs(&self) {
        self.with(|s| s.logs.clear());
    }

    /// Selector names for routing menus, without cloning the nodes in each group.
    pub fn proxy_group_names(&self) -> Vec<String> {
        self.with(|s| s.groups.iter().map(|g| g.name.clone()).collect())
    }

    pub fn groups(&self) -> Vec<ProxyGroup> {
        self.with(|s| s.groups.clone())
    }

    pub fn delay(&self, name: &str) -> Option<Option<u32>> {
        self.with(|s| s.delays.get(name).copied())
    }

    pub fn is_testing(&self, name: &str) -> bool {
        self.with(|s| s.testing.contains(name))
    }

    pub fn any_testing(&self) -> bool {
        self.with(|s| !s.testing.is_empty())
    }

    pub fn traffic(&self) -> Traffic {
        self.with(|s| s.traffic)
    }

    pub fn total_nodes(&self) -> usize {
        self.with(|s| {
            s.subs
                .iter()
                .filter(|x| x.enabled)
                .map(|x| s.nodes.get(&x.id).map_or(0, Vec::len))
                .sum()
        })
    }

    pub fn api(&self) -> ClashApi {
        self.with(|s| ClashApi::new(s.settings.clash_api_port, &s.settings.clash_api_secret))
    }

    fn set_status(&self, status: CoreStatus) {
        self.with(|s| {
            if !status.is_running() {
                s.traffic = Traffic::default();
            }
            s.status = status;
        });
        self.emit(Event::Status);
    }

    fn push_log(&self, line: LogLine) {
        #[cfg(windows)]
        let line = match privacy::redact_log(&line.message) {
            std::borrow::Cow::Borrowed(_) => line,
            std::borrow::Cow::Owned(message) => LogLine::new(line.time, line.level, &message),
        };
        let kept = self.with(|s| {
            if line.level >= LogLevel::Error && !line.message.starts_with("[app]") {
                s.last_error = Some(line.message.clone());
            }
            if !s.settings.record_logs {
                return false;
            }
            if s.logs.len() >= MAX_LOGS {
                s.logs.pop_front();
            }
            s.logs.push_back(line);
            true
        });
        if kept {
            self.emit(Event::Log);
        }
    }

    fn log_app(&self, level: LogLevel, msg: impl Into<String>) {
        let msg = msg.into();
        let msg = crate::model::redact_urls(&msg);
        match level {
            LogLevel::Error => log::error!("{msg}"),
            LogLevel::Warn => log::warn!("{msg}"),
            _ => log::info!("{msg}"),
        }
        self.push_log(LogLine::app(level, format!("[app] {msg}")));
    }

    fn last_core_error(&self) -> String {
        self.with(|s| s.last_error.as_deref().unwrap_or_default().to_string())
    }

    fn mixed_proxy_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.with(|s| s.settings.mixed_port))
    }

    // ------------------------------------------------------------ lifecycle

    /// Runs once after the UI is up: cleans stale state, auto-starts the core,
    /// refreshes subscriptions flagged "update on start" and starts the scheduler.
    pub fn startup(self: &Arc<Self>) {
        self.startup_with_login(false);
    }

    /// The desktop app passes true only for its registered --autostart invocation.
    pub fn startup_with_login(self: &Arc<Self>, from_login: bool) {
        // App self-updates replace the executable; the mobile apps update through their stores.
        if self.host.is_none() {
            self.rt.spawn(self.clone().update_loop());
            self.rt.spawn(self.clone().custom_rules_loop());
        }
        self.rt.spawn(self.clone().auto_loop());
        let this = self.clone();
        self.rt.spawn(async move {
            let s = this.settings();
            if this.host.is_none() {
                this.clean_up_after_crash(from_login, &s);
            }
            if this.host.is_none() && s.launch_at_login {
                this.apply_launch_at_login(true);
            }
            this.refresh_core_version().await;

            let had_nodes = this.total_nodes() > 0;
            let autostart =
                s.auto_start_core && this.host.as_ref().is_none_or(|h| h.can_autostart());
            if autostart && had_nodes && this.core_installed() {
                let _ = this.start_async().await;
            }
            let ids: Vec<String> = this.with(|st| {
                st.subs
                    .iter()
                    .filter(|x| {
                        x.enabled && x.is_remote() && (x.update_on_start || x.last_update.is_none())
                    })
                    .map(|x| x.id.clone())
                    .collect()
            });
            if !ids.is_empty() {
                this.log_app(
                    LogLevel::Info,
                    format!("updating {} subscription(s) on startup", ids.len()),
                );
                this.update_many(ids, true).await;
            }
            if autostart
                && !this.status().is_running()
                && !had_nodes
                && this.total_nodes() > 0
                && this.core_installed()
            {
                let _ = this.start_async().await;
            }
            if !this.status().is_running() {
                // Otherwise the core start already did it.
                this.refresh_countries();
            }
            this.scheduler().await;
        });
    }

    /// Desktop: what a crashed session left behind.
    fn clean_up_after_crash(&self, from_login: bool, settings: &Settings) {
        // A core from a crashed session would hold the ports; stop it.
        if let Some(pid) = std::fs::read_to_string(self.pid_file())
            .ok()
            .and_then(|p| p.trim().parse().ok())
        {
            sys::kill_stale_core(pid);
            let _ = std::fs::remove_file(self.pid_file());
        }
        if let Err(err) = core_download::transaction::recover(&self.paths().core_dir, |old| {
            self.restore_core_selection(old)
        }) {
            self.log_app(
                LogLevel::Error,
                format!("could not recover previous core: {err:#}"),
            );
        }
        // Restore any owned changes first; only the explicit Windows login
        // preference may then disable a proxy we did not install.
        if let Err(e) =
            sys::proxy::restore_at_startup(&self.sysproxy_marker(), from_login, settings)
        {
            self.notice(
                NoticeKind::Error,
                Msg::new("notice.sysproxy_failed").arg(format!("{e:#}")),
            );
        }
        // Likewise the DNS settings TUN took over on macOS.
        self.restore_dns();
    }

    /// Stops the core and restores the system proxy. Blocks; call on quit.
    pub fn shutdown_blocking(&self) {
        let fut = async {
            let mut slot = self.proc.lock().await;
            self.stop_locked(&mut slot, false).await;
        };
        if Handle::try_current().is_ok() {
            tokio::task::block_in_place(|| self.rt.block_on(fut));
        } else {
            self.rt.block_on(fut);
        }
    }

    pub fn start(self: &Arc<Self>) {
        let this = self.clone();
        self.rt.spawn(async move {
            let _ = this.start_async().await;
        });
    }

    /// Back to a fresh install for the chosen parts: stops the core (restoring
    /// the system proxy), removes login start when settings go, and deletes
    /// the files. Nothing is saved afterwards; the caller restarts the app.
    pub fn reset_blocking(&self, scope: ResetScope) {
        {
            let _writer = self.subscription_writer();
            self.store.freeze();
        }
        self.shutdown_blocking();
        let paths = &self.store.paths;
        let remove = |path: PathBuf| {
            let result = if path.is_dir() {
                std::fs::remove_dir_all(&path)
            } else {
                std::fs::remove_file(&path)
            };
            if let Err(e) = result.or_else(|e| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    Ok(())
                } else {
                    Err(e)
                }
            }) {
                log::warn!("reset: could not remove {}: {e}", path.display());
            }
        };
        if scope.settings && self.host.is_none() {
            if let Err(e) = sys::set_launch_at_login(APP_NAME, None) {
                log::warn!("reset: could not remove login start: {e:#}");
            }
            if sys::elevated_login_task_exists(APP_NAME)
                && let Err(e) = sys::set_elevated_login_task(APP_NAME, None)
            {
                log::warn!("reset: could not remove the elevated login task: {e:#}");
            }
        }
        if scope.settings {
            remove(paths.settings_file());
            remove(paths.root.join("settings.broken.json"));
            remove(paths.custom_rules_file());
            remove(paths.custom_rule_groups_file());
        }
        if scope.subscriptions {
            remove(paths.subs_file());
            remove(paths.subs_dir.clone());
        }
        if scope.rule_sets {
            remove(paths.rules_file());
            remove(paths.custom_rule_groups_file());
            remove(paths.rules_dir());
        }
        if scope.caches {
            if self.sysproxy_marker().exists() || self.dns_marker().exists() {
                // Keep outstanding recovery records across a cache reset.
                if let Ok(entries) = std::fs::read_dir(&paths.run_dir) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path != self.sysproxy_marker() && path != self.dns_marker() {
                            remove(path);
                        }
                    }
                }
            } else {
                remove(paths.run_dir.clone());
            }
            remove(paths.root.join("geoip"));
        }
        log::info!("reset: {scope:?}");
    }

    pub fn stop(self: &Arc<Self>) {
        let this = self.clone();
        self.rt.spawn(async move {
            let mut slot = this.proc.lock().await;
            this.stop_locked(&mut slot, false).await;
        });
    }

    pub fn restart(self: &Arc<Self>) {
        let this = self.clone();
        self.rt.spawn(async move {
            let _ = this.restart_async().await;
        });
    }

    pub async fn start_async(self: &Arc<Self>) -> Result<()> {
        let mut slot = self.proc.lock().await;
        self.start_locked(&mut slot).await
    }

    pub async fn restart_async(self: &Arc<Self>) -> Result<()> {
        let mut slot = self.proc.lock().await;
        if slot.is_some() {
            self.log_app(LogLevel::Info, "reloading core");
            self.stop_locked(&mut slot, true).await;
        }
        self.start_locked(&mut slot).await
    }

    async fn start_locked(self: &Arc<Self>, slot: &mut Option<Running>) -> Result<()> {
        self.start_with_core(slot, None).await
    }

    async fn start_with_core(
        self: &Arc<Self>,
        slot: &mut Option<Running>,
        candidate: Option<(&Path, CoreVersion)>,
    ) -> Result<()> {
        if slot.is_some() {
            return Ok(());
        }
        self.set_status(CoreStatus::Starting);
        match self.launch(slot, candidate).await {
            Ok(()) => Ok(()),
            Err(e) => {
                let msg = format!("{e:#}");
                self.log_app(LogLevel::Error, format!("start failed: {msg}"));
                self.clear_sysproxy();
                self.restore_dns();
                self.set_status(CoreStatus::Failed(msg.clone()));
                Err(anyhow!(msg))
            }
        }
    }

    async fn launch(
        self: &Arc<Self>,
        slot: &mut Option<Running>,
        candidate: Option<(&Path, CoreVersion)>,
    ) -> Result<()> {
        let settings = self.settings();
        let (version, built, generation) = match self.host.clone() {
            Some(host) => {
                let version = host.version();
                self.with(|s| {
                    s.core_version = Some(version);
                    s.core_version_full = Some(version.to_string());
                });
                let built = self.prepare_config(&settings, version).await?;
                // Errors from an earlier run must not explain this one.
                self.with(|s| s.last_error = None);
                let (exit_tx, mut exit_rx) = oneshot::channel();
                *crate::lock(&self.host_exit) = Some(exit_tx);
                host.start(serde_json::to_string(&built.config)?)
                    .await
                    .context("could not start the core")?;
                let ready = self.wait_ready(|| exit_rx.try_recv().ok()).await;
                if let Err(e) = ready {
                    host.stop().await;
                    return Err(e);
                }
                let (generation, kill_rx) = self.next_run(slot);
                self.rt.spawn(
                    self.clone()
                        .watch_hosted(host, exit_rx, kill_rx, generation),
                );
                (version, built, generation)
            }
            None => {
                let core = candidate
                    .map(|(path, _)| path.to_owned())
                    .unwrap_or_else(|| self.core_path());
                if !core.is_file() {
                    bail!("{CORE_MISSING}");
                }
                let version = match candidate.map(|(_, v)| v).or_else(|| self.core_version()) {
                    Some(v) => v,
                    None => {
                        let (v, full) = process::detect_version_full(&core).await?;
                        self.with(|s| {
                            s.core_version = Some(v);
                            s.core_version_full = Some(full);
                        });
                        self.emit(Event::CoreInfo);
                        v
                    }
                };
                if version < CoreVersion::MIN_SUPPORTED {
                    bail!(
                        "sing-box {version} is too old; {} or newer is required",
                        CoreVersion::MIN_SUPPORTED
                    );
                }
                if settings.tun_enabled && !(sys::is_elevated() || sys::core_tun_privileged(&core))
                {
                    bail!(TUN_NEEDS_ADMIN);
                }
                let built = self.prepare_config(&settings, version).await?;
                let run_dir = self.store.paths.run_dir.clone();
                let cfg_path = self.store.paths.config_file();
                process::check_config(&core, &cfg_path, &run_dir)
                    .await
                    .context("invalid configuration")?;

                let mut child = process::spawn_core(&core, &cfg_path, &run_dir)?;
                if let Some(pid) = child.id() {
                    let _ = std::fs::write(self.pid_file(), pid.to_string());
                }
                #[cfg(windows)]
                if let (Some(job), Some(h)) = (&self.job, child.raw_handle()) {
                    job.assign(h);
                }
                // Errors from an earlier run must not explain this one.
                self.with(|s| s.last_error = None);
                for pipe in [
                    child
                        .stdout
                        .take()
                        .map(|p| Box::new(p) as Box<dyn tokio::io::AsyncRead + Unpin + Send>),
                    child
                        .stderr
                        .take()
                        .map(|p| Box::new(p) as Box<dyn tokio::io::AsyncRead + Unpin + Send>),
                ]
                .into_iter()
                .flatten()
                {
                    let this = Arc::downgrade(self);
                    process::pipe_lines(pipe, move |line| {
                        if let Some(e) = this.upgrade() {
                            e.push_log(line);
                        }
                    });
                }

                let ready = self
                    .wait_ready(|| match child.try_wait() {
                        Ok(Some(status)) => Some(status.to_string()),
                        Ok(None) => None,
                        Err(e) => Some(e.to_string()),
                    })
                    .await;
                if let Err(e) = ready {
                    process::terminate(&mut child).await;
                    return Err(e);
                }
                let (generation, kill_rx) = self.next_run(slot);
                self.rt
                    .spawn(self.clone().watch(child, kill_rx, generation));
                (version, built, generation)
            }
        };

        if let Err(e) = self.api().set_mode(settings.mode.as_str()).await {
            self.log_app(LogLevel::Warn, format!("could not set mode: {e:#}"));
        }
        self.set_status(CoreStatus::Running);
        self.log_app(
            LogLevel::Info,
            format!("sing-box {version} running with {} nodes", built.node_count),
        );
        self.apply_sysproxy();
        self.sync_tun_dns();
        self.spawn_traffic(generation);
        if self.host.is_some() {
            self.spawn_core_logs(generation);
        }
        self.wake_auto.notify_one();
        self.spawn_rule_set_maintenance(
            generation,
            built.rule_sets,
            !built.missing_rule_sets.is_empty(),
        );
        let _ = self.refresh_proxies_async().await;
        // Exit checks go through the core, so they run once it is up.
        self.refresh_countries();
        Ok(())
    }

    /// Renders the configuration (fetching missing rule-sets first) and writes it to disk.
    async fn prepare_config(
        &self,
        settings: &Settings,
        version: CoreVersion,
    ) -> Result<BuiltConfig> {
        let mut built = self.render_config(settings, version);
        if !built.missing_rule_sets.is_empty() {
            let n = self
                .download_rule_sets(&built.missing_rule_sets, &[Route::Direct])
                .await;
            if n > 0 {
                built = self.render_config(settings, version);
            }
            if !built.missing_rule_sets.is_empty() {
                let tags: Vec<&str> = built
                    .missing_rule_sets
                    .iter()
                    .map(|r| r.tag.as_str())
                    .collect();
                self.log_app(
                    LogLevel::Warn,
                    format!(
                        "starting without rule-sets {} (will retry through the proxy)",
                        tags.join(", ")
                    ),
                );
            }
        }
        for w in &built.warnings {
            self.log_app(LogLevel::Warn, format!("custom rules: {w}"));
        }
        let unsupported = self.with(|s| s.meta.unsupported);
        if unsupported > 0 {
            self.log_app(
                LogLevel::Warn,
                format!(
                    "left out {unsupported} node(s) whose protocol this core build does not include"
                ),
            );
        }
        let cfg_path = self.store.paths.config_file();
        crate::store::write_atomic(&cfg_path, &serde_json::to_vec_pretty(&built.config)?)?;
        Ok(built)
    }

    /// Waits for the Clash API to answer; `exited` reports a core that died meanwhile.
    async fn wait_ready(&self, mut exited: impl FnMut() -> Option<String>) -> Result<()> {
        let api = self.api();
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(status) = exited() {
                tokio::time::sleep(Duration::from_millis(200)).await;
                bail!("sing-box exited ({status}) {}", self.last_core_error());
            }
            if api.version().await.is_ok() {
                return Ok(());
            }
            if Instant::now() > deadline {
                bail!(
                    "sing-box did not become ready in time. {}",
                    self.last_core_error()
                );
            }
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
    }

    /// Records a newly running core in `slot`: its generation and stop channel.
    fn next_run(
        &self,
        slot: &mut Option<Running>,
    ) -> (u64, oneshot::Receiver<oneshot::Sender<()>>) {
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let (kill_tx, kill_rx) = oneshot::channel();
        *slot = Some(Running {
            kill: kill_tx,
            generation,
        });
        self.active.store(generation, Ordering::SeqCst);
        (generation, kill_rx)
    }

    fn rules_dir(&self) -> PathBuf {
        self.store.paths.rules_dir()
    }

    /// Downloads rule-sets into the local cache, trying each route in order.
    /// Returns how many were saved.
    async fn download_rule_sets(&self, specs: &[RuleSetSpec], routes: &[Route]) -> usize {
        let dir = self.rules_dir();
        let _ = std::fs::create_dir_all(&dir);
        let mirror = self.settings().github_mirror.trim().to_string();
        let results: Vec<bool> = futures_util::stream::iter(specs.iter().cloned())
            .map(|spec| {
                let dir = dir.clone();
                let mirror = mirror.clone();
                async move {
                    let url = if !mirror.is_empty()
                        && (spec.url.starts_with("https://raw.githubusercontent.com/")
                            || spec.url.starts_with("https://github.com/"))
                    {
                        format!("{mirror}{}", spec.url)
                    } else {
                        spec.url.clone()
                    };
                    for route in routes {
                        let Ok(client) = fetch::client(route, Duration::from_secs(20), "BoxPilot")
                        else {
                            continue;
                        };
                        let resp = match client
                            .get(&url)
                            .send()
                            .await
                            .and_then(|r| r.error_for_status())
                        {
                            Ok(r) => r,
                            Err(e) => {
                                log::warn!(
                                    "rule-set {} via {}: {}",
                                    spec.tag,
                                    route.label(),
                                    e.without_url()
                                );
                                continue;
                            }
                        };
                        match fetch::bounded_body(resp, 64 * 1024 * 1024).await {
                            Ok(b) if !b.is_empty() => {
                                let path = rule_set_file(&dir, &spec.tag);
                                if crate::store::write_atomic(&path, &b).is_ok() {
                                    return true;
                                }
                            }
                            _ => {}
                        }
                    }
                    false
                }
            })
            .buffer_unordered(4)
            .collect()
            .await;
        let n = results.iter().filter(|ok| **ok).count();
        if n > 0 {
            self.log_app(LogLevel::Info, format!("downloaded {n} rule-set(s)"));
        }
        n
    }

    /// While the core runs: fetch rule-sets that were missing at start (through the
    /// proxy, then reload) and refresh cached ones older than three days. sing-box
    /// reloads local rule-set files by itself when they change.
    fn spawn_rule_set_maintenance(
        self: &Arc<Self>,
        generation: u64,
        wanted: Vec<RuleSetSpec>,
        had_missing: bool,
    ) {
        let this = self.clone();
        self.rt.spawn(async move {
            tokio::time::sleep(Duration::from_secs(3)).await;
            let alive = |this: &Arc<Self>| this.active.load(Ordering::SeqCst) == generation;
            if !alive(&this) {
                return;
            }
            let dir = this.rules_dir();
            let proxy = Route::Proxy(this.mixed_proxy_url());
            let routes = if this.settings().ruleset_via_proxy {
                vec![proxy, Route::Direct]
            } else {
                vec![Route::Direct, proxy]
            };
            if had_missing {
                let missing: Vec<RuleSetSpec> = wanted
                    .iter()
                    .filter(|r| !rule_set_file(&dir, &r.tag).is_file())
                    .cloned()
                    .collect();
                if this.download_rule_sets(&missing, &routes).await > 0 && alive(&this) {
                    this.request_reload();
                    return;
                }
            }
            let stale_after = Duration::from_secs(3 * 86400);
            let stale: Vec<RuleSetSpec> = wanted
                .into_iter()
                .filter(|r| {
                    std::fs::metadata(rule_set_file(&dir, &r.tag))
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| t.elapsed().ok())
                        .is_some_and(|age| age > stale_after)
                })
                .collect();
            if !stale.is_empty() && alive(&this) {
                this.download_rule_sets(&stale, &routes).await;
            }
        });
    }

    async fn watch(
        self: Arc<Self>,
        mut child: Child,
        mut kill_rx: oneshot::Receiver<oneshot::Sender<()>>,
        generation: u64,
    ) {
        tokio::select! {
            status = child.wait() => {
                // Release a pending stop request before taking the lock.
                drop(kill_rx);
                let code = status.map(|s| s.to_string()).unwrap_or_else(|e| e.to_string());
                self.exited_unexpectedly(generation, code).await;
            }
            req = &mut kill_rx => {
                process::terminate(&mut child).await;
                let _ = std::fs::remove_file(self.pid_file());
                if let Ok(done) = req {
                    let _ = done.send(());
                }
            }
        }
    }

    async fn watch_hosted(
        self: Arc<Self>,
        host: Arc<dyn CoreHost>,
        mut exit_rx: oneshot::Receiver<String>,
        mut kill_rx: oneshot::Receiver<oneshot::Sender<()>>,
        generation: u64,
    ) {
        tokio::select! {
            reason = &mut exit_rx => {
                drop(kill_rx);
                let reason = reason.unwrap_or_else(|_| "stopped".into());
                self.exited_unexpectedly(generation, reason).await;
            }
            req = &mut kill_rx => {
                // Our own stop: the host's exit report is expected, not a crash.
                crate::lock(&self.host_exit).take();
                host.stop().await;
                if let Ok(done) = req {
                    let _ = done.send(());
                }
            }
        }
    }

    async fn exited_unexpectedly(self: &Arc<Self>, generation: u64, code: String) {
        let mut slot = self.proc.lock().await;
        if slot.as_ref().map(|r| r.generation) != Some(generation) {
            return;
        }
        *slot = None;
        self.active.store(0, Ordering::SeqCst);
        self.clear_sysproxy();
        self.restore_dns();
        tokio::time::sleep(Duration::from_millis(200)).await;
        let msg = format!(
            "sing-box exited unexpectedly ({code}). {}",
            self.last_core_error()
        );
        self.log_app(LogLevel::Error, &msg);
        self.set_status(CoreStatus::Failed(msg.clone()));
        self.notice(NoticeKind::Error, Msg::new("notice.core_exited").arg(msg));
        // Bring it back, but at most 3 times in 10 minutes. A revoked VPN is the
        // user's (or another VPN app's) decision, so an embedded core stays down.
        if self.host.is_some() {
            return;
        }
        let recent = self.with(|s| {
            s.crashes.retain(|t| t.elapsed() < Duration::from_secs(600));
            s.crashes.push(Instant::now());
            s.crashes.len()
        });
        if recent <= 3 {
            let this = self.clone();
            self.rt.spawn(async move {
                tokio::time::sleep(Duration::from_secs(3)).await;
                if matches!(this.status(), CoreStatus::Failed(_)) {
                    this.log_app(LogLevel::Info, "restarting the core after it exited");
                    // Not awaited here: the start future spawns this watcher.
                    this.start();
                }
            });
        }
    }

    async fn stop_locked(&self, slot: &mut Option<Running>, keep_sysproxy: bool) {
        if slot.is_some() {
            self.set_status(CoreStatus::Stopping);
        }
        if !keep_sysproxy {
            self.clear_sysproxy();
            self.restore_dns();
        }
        if let Some(r) = slot.take() {
            self.active.store(0, Ordering::SeqCst);
            let (tx, rx) = oneshot::channel();
            if r.kill.send(tx).is_ok() {
                let _ = tokio::time::timeout(Duration::from_secs(5), rx).await;
            }
            self.with(|s| s.groups.clear());
            self.emit(Event::Proxies);
        }
        self.set_status(CoreStatus::Stopped);
    }

    fn spawn_traffic(self: &Arc<Self>, generation: u64) {
        let this = self.clone();
        self.rt.spawn(async move {
            let api = this.api();
            while this.active.load(Ordering::SeqCst) == generation {
                let _ = api
                    .stream_traffic(|t| {
                        if this.active.load(Ordering::SeqCst) != generation {
                            return false;
                        }
                        this.with(|s| s.traffic = t);
                        this.emit(Event::Traffic(t));
                        true
                    })
                    .await;
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        });
    }

    /// The embedded core's log, read through the Clash API. With recording off only
    /// errors are read, so a failure can still be explained.
    fn spawn_core_logs(self: &Arc<Self>, generation: u64) {
        let this = self.clone();
        self.rt.spawn(async move {
            let api = this.api();
            while this.active.load(Ordering::SeqCst) == generation {
                let s = this.settings();
                let level = if !s.record_logs {
                    "error"
                } else {
                    match s.log_level.as_str() {
                        "trace" | "debug" => "debug",
                        "warn" | "warning" => "warning",
                        "error" | "fatal" | "panic" => "error",
                        _ => "info",
                    }
                };
                let _ = api
                    .stream_logs(level, |entry| {
                        if this.active.load(Ordering::SeqCst) != generation {
                            return false;
                        }
                        let level = match entry.level.as_str() {
                            "debug" => LogLevel::Debug,
                            "warning" => LogLevel::Warn,
                            "error" => LogLevel::Error,
                            _ => LogLevel::Info,
                        };
                        // Drop the "[connection-id duration]" prefix, as for the desktop's stdout.
                        let mut msg = entry.payload.trim();
                        if msg.starts_with('[')
                            && let Some(end) = msg.find(']')
                        {
                            msg = msg[end + 1..].trim_start();
                        }
                        this.push_core_line(LogLine::app(level, msg));
                        // A changed level or recording switch takes effect on the next stream.
                        this.settings().record_logs == s.record_logs
                            && this.settings().log_level == s.log_level
                    })
                    .await;
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        });
    }

    fn render_config(&self, settings: &Settings, version: CoreVersion) -> BuiltConfig {
        // An embedded core always runs as the platform's VPN.
        let mobile;
        let settings = if self.host.is_some() {
            mobile = Settings {
                tun_enabled: true,
                ..settings.clone()
            };
            &mobile
        } else {
            settings
        };
        let rules_dir = self.rules_dir();
        let mut skipped = 0usize;
        let built = self.with(|st| {
            let supported: HashMap<&str, Vec<Node>> = match &self.host {
                Some(host) => st
                    .nodes
                    .iter()
                    .map(|(id, nodes)| {
                        let kept: Vec<Node> = nodes
                            .iter()
                            .filter(|n| host.supports(&n.protocol))
                            .cloned()
                            .collect();
                        skipped += nodes.len() - kept.len();
                        (id.as_str(), kept)
                    })
                    .collect(),
                None => HashMap::new(),
            };
            let groups = st
                .subs
                .iter()
                .filter(|s| s.enabled)
                .map(|s| NodeGroup {
                    name: if s.name.is_empty() {
                        "Subscription"
                    } else {
                        &s.name
                    },
                    nodes: match &self.host {
                        Some(_) => supported
                            .get(s.id.as_str())
                            .map(Vec::as_slice)
                            .unwrap_or(&[]),
                        None => st.nodes.get(&s.id).map(Vec::as_slice).unwrap_or(&[]),
                    },
                })
                .collect();
            build_config(&BuildInput {
                settings,
                groups,
                version,
                rule_set_dir: Some(&rules_dir),
                providers: &st.providers,
                custom_groups: &st.custom_groups,
            })
        });
        // With TUN, macOS asks the core for DNS (see `sync_tun_dns`); the
        // core's own system-resolver lookups go to the network's DNS server.
        #[cfg(target_os = "macos")]
        let built = {
            let mut built = built;
            if self.host.is_none()
                && settings.tun_enabled
                && let Some(upstream) = self.upstream_dns()
            {
                crate::config::use_upstream_for_local_dns(&mut built.config, upstream);
            }
            built
        };
        let mut meta = BuildMeta {
            unsupported: skipped,
            rule_groups: built
                .provider_groups
                .iter()
                .map(|(id, tag)| (tag.clone(), id.clone()))
                .collect(),
            custom_rule_groups: built
                .custom_rule_groups
                .iter()
                .map(|(id, tag)| (tag.clone(), id.clone()))
                .collect(),
            ..BuildMeta::default()
        };
        for ob in built
            .config
            .get("outbounds")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .chain(
                built
                    .config
                    .get("endpoints")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten(),
            )
        {
            let tag = ob["tag"].as_str().unwrap_or_default().to_string();
            let ty = ob["type"].as_str().unwrap_or_default().to_string();
            if (ty == "selector" || ty == "urltest") && !crate::config::is_probe_tag(&tag) {
                meta.groups.push(tag.clone());
            }
            meta.types.insert(tag, ty);
        }
        self.with(|s| s.meta = meta);
        built
    }

    /// The configuration that would be used right now (for "export config").
    pub fn preview_config(&self) -> Value {
        let settings = self.settings();
        let version = self.core_version().unwrap_or(CoreVersion {
            major: 1,
            minor: 14,
            patch: 0,
        });
        self.render_config(&settings, version).config
    }

    // --------------------------------------------------------- system proxy

    fn apply_sysproxy(&self) {
        // Mobile routes traffic through its VPN; there is no system proxy to set.
        if self.host.is_some() {
            return;
        }
        if let Err(e) = sys::proxy::reconcile(&self.sysproxy_marker(), || {
            self.with(|s| {
                (s.settings.system_proxy
                    && s.status.is_running()
                    && self.active.load(Ordering::SeqCst) != 0)
                    .then(|| {
                        (
                            format!("127.0.0.1:{}", s.settings.mixed_port),
                            s.settings.sysproxy_bypass.clone(),
                        )
                    })
            })
        }) {
            self.notice(
                NoticeKind::Error,
                Msg::new("notice.sysproxy_failed").arg(format!("{e:#}")),
            );
        }
    }

    fn clear_sysproxy(&self) {
        if self.host.is_none()
            && let Err(e) = sys::proxy::restore(&self.sysproxy_marker())
        {
            self.notice(
                NoticeKind::Error,
                Msg::new("notice.sysproxy_failed").arg(format!("{e:#}")),
            );
        }
    }

    fn sysproxy_marker(&self) -> PathBuf {
        self.store.paths.run_dir.join("sysproxy.applied")
    }

    /// Where the DNS settings TUN replaced are kept until they go back, so a
    /// crash or power loss can still restore them at the next start.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    fn dns_marker(&self) -> PathBuf {
        self.store.paths.run_dir.join("dns.saved")
    }

    /// macOS with TUN: point every network service's DNS at TUN, so queries
    /// reach the core even when the DNS server is on the local network (a
    /// home router), whose route is more specific than TUN's. Other systems
    /// route those queries into TUN by themselves.
    fn sync_tun_dns(&self) {
        #[cfg(target_os = "macos")]
        {
            let want = self.host.is_none()
                && self.with(|s| s.settings.tun_enabled && s.status.is_running());
            let marker = self.dns_marker();
            if !want {
                self.restore_dns();
                return;
            }
            if marker.is_file() {
                return;
            }
            let previous = match sys::dns_settings() {
                Ok(p) if !p.is_empty() => p,
                Ok(_) => return,
                Err(e) => {
                    self.log_app(LogLevel::Warn, format!("TUN DNS: {e:#}"));
                    return;
                }
            };
            let upstream: Vec<String> = sys::system_dns_servers()
                .into_iter()
                .map(|ip| ip.to_string())
                .filter(|ip| ip != crate::config::TUN_DNS)
                .collect();
            let saved = serde_json::json!({ "services": previous, "upstream": upstream });
            // Saved before the change, so it can always be undone.
            if let Err(e) = crate::store::write_atomic(&marker, saved.to_string().as_bytes()) {
                self.log_app(LogLevel::Warn, format!("TUN DNS: {e:#}"));
                return;
            }
            let tun: Vec<(String, Vec<String>)> = previous
                .iter()
                .map(|(svc, _)| (svc.clone(), vec![crate::config::TUN_DNS.to_string()]))
                .collect();
            match sys::set_dns_settings(&tun) {
                Ok(()) => self.log_app(LogLevel::Info, "DNS goes through TUN"),
                Err(e) => {
                    self.restore_dns();
                    self.notice(
                        NoticeKind::Error,
                        Msg::new("notice.tun_dns_failed").arg(format!("{e:#}")),
                    );
                }
            }
        }
    }

    /// Puts back the DNS settings TUN replaced, if it replaced any.
    fn restore_dns(&self) {
        #[cfg(target_os = "macos")]
        {
            let marker = self.dns_marker();
            let result = (|| -> Result<()> {
                let bytes = match std::fs::read(&marker) {
                    Ok(bytes) => bytes,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                    Err(e) => return Err(e.into()),
                };
                let saved: Value = serde_json::from_slice(&bytes)?;
                let previous = serde_json::from_value::<Vec<(String, Vec<String>)>>(
                    saved["services"].clone(),
                )?;
                let now = sys::dns_settings()?;
                let (restore, missing) = sys::dns_restore_plan(&previous, &now);
                if !restore.is_empty() {
                    sys::set_dns_settings(&restore)?;
                }
                anyhow::ensure!(
                    missing.is_empty(),
                    "DNS restoration pending for {}",
                    missing.join(", ")
                );
                std::fs::remove_file(&marker)?;
                self.log_app(LogLevel::Info, "DNS settings restored");
                Ok(())
            })();
            match result {
                Ok(()) => {}
                Err(e) => self.notice(
                    NoticeKind::Error,
                    Msg::new("notice.tun_dns_failed").arg(format!("{e:#}")),
                ),
            }
        }
    }

    /// The network's own DNS server: the one saved when TUN took DNS over,
    /// else what the system uses now.
    #[cfg(target_os = "macos")]
    fn upstream_dns(&self) -> Option<IpAddr> {
        let saved = std::fs::read(self.dns_marker())
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        let from_saved = saved
            .as_ref()
            .and_then(|v| v["upstream"].as_array())
            .into_iter()
            .flatten()
            .filter_map(|x| x.as_str()?.parse::<IpAddr>().ok());
        let tun_dns: IpAddr = crate::config::TUN_DNS.parse().unwrap();
        let mut candidates: Vec<IpAddr> = from_saved
            .chain(sys::system_dns_servers())
            .filter(|ip| *ip != tun_dns)
            .collect();
        candidates.sort_by_key(|ip| !ip.is_ipv4());
        candidates.into_iter().next()
    }

    /// Registers the login item. With "run as administrator" and an elevated
    /// process, a highest-privilege scheduled task avoids a UAC prompt at login;
    /// otherwise the Run key is used (the app then asks for elevation itself).
    fn apply_launch_at_login(&self, enabled: bool) {
        if self.host.is_some() {
            return;
        }
        let exe = std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let use_task = enabled && self.settings().run_as_admin && sys::is_elevated();
        let result = (|| -> Result<()> {
            if use_task {
                sys::set_elevated_login_task(APP_NAME, Some((&exe, "--autostart")))?;
                sys::set_launch_at_login(APP_NAME, None)?;
            } else {
                let cmd = format!("\"{exe}\" --autostart");
                sys::set_launch_at_login(APP_NAME, enabled.then_some(cmd.as_str()))?;
                if sys::elevated_login_task_exists(APP_NAME)
                    && let Err(e) = sys::set_elevated_login_task(APP_NAME, None)
                {
                    log::warn!("could not remove the elevated login task: {e:#}");
                }
            }
            Ok(())
        })();
        if let Err(e) = result {
            self.notice(
                NoticeKind::Error,
                Msg::new("notice.login_failed").arg(format!("{e:#}")),
            );
        }
    }

    // ------------------------------------------------------------- settings

    /// Applies a settings change, persisting it and reloading only what is needed.
    pub fn update_settings(self: &Arc<Self>, f: impl FnOnce(&mut Settings)) {
        let commit = crate::lock(&self.settings_commit);
        let old = self.settings();
        let mut new = old.clone();
        f(&mut new);
        if old == new {
            return;
        }
        if let Err(e) = self.store.save_settings(&new) {
            self.notice(
                NoticeKind::Error,
                Msg::new("notice.save_failed").arg(format!("{e:#}")),
            );
            return;
        }
        self.with(|s| s.settings = new.clone());
        drop(commit);
        self.emit(Event::Settings);
        if old.auto_strategy != new.auto_strategy
            || old.auto_region != new.auto_region
            || old.auto_excluded != new.auto_excluded
            || old.auto_test_nodes != new.auto_test_nodes
            || old.urltest_interval_min != new.urltest_interval_min
        {
            // Applied through the Clash API right away; the core keeps running.
            self.wake_auto.notify_one();
        }
        let this = self.clone();
        self.rt.spawn(async move {
            if old.launch_at_login != new.launch_at_login || old.run_as_admin != new.run_as_admin {
                this.apply_launch_at_login(new.launch_at_login);
            }
            if old.core_path != new.core_path {
                this.with(|s| {
                    s.core_version = None;
                    s.core_version_full = None;
                });
                this.refresh_core_version().await;
            }
            if !this.status().is_running() {
                // A previous cleanup may have failed while Windows was shutting down.
                if old.system_proxy && !new.system_proxy {
                    this.apply_sysproxy();
                }
                return;
            }
            if old.mode != new.mode
                && let Err(e) = this.api().set_mode(new.mode.as_str()).await
            {
                this.notice(
                    NoticeKind::Error,
                    Msg::new("notice.mode_failed").arg(format!("{e:#}")),
                );
            }
            let version = this.core_version().unwrap_or(CoreVersion::MIN_SUPPORTED);
            let mut old_cmp = old.clone();
            old_cmp.mode = new.mode;
            let config_changed = this.render_config(&old_cmp, version).config
                != this.render_config(&new, version).config;
            if config_changed {
                this.request_reload();
            } else if old.system_proxy != new.system_proxy
                || old.sysproxy_bypass != new.sysproxy_bypass
            {
                this.apply_sysproxy();
            }
        });
    }

    pub fn set_mode(self: &Arc<Self>, mode: ProxyMode) {
        self.update_settings(|s| s.mode = mode);
    }

    // -------------------------------------------------------- subscriptions

    /// Adds a subscription. `local_content` makes it a local (pasted) one.
    pub fn add_subscription(
        self: &Arc<Self>,
        mut sub: Subscription,
        local_content: Option<String>,
    ) -> Result<String> {
        sub.id = new_id();
        let content = local_content
            .map(|raw| -> Result<_> {
                let nodes = self.process_content(&sub, &raw)?;
                sub.node_count = nodes.len();
                sub.last_update = Some(now_unix());
                Ok((raw, nodes))
            })
            .transpose()?;
        let id = sub.id.clone();
        let remote = sub.is_remote();
        sub.cache_generation = None;
        {
            let _writer = self.subscription_writer();
            self.commit_subscription(sub, content)?;
        }
        if remote {
            self.update_subscription(&id);
        } else {
            let this = self.clone();
            self.rt
                .spawn(async move { this.after_nodes_changed().await });
        }
        self.wake_scheduler.notify_one();
        Ok(id)
    }

    /// Adds nodes from share links (or any subscription format) to the Local
    /// nodes group. Returns how many were added and the entries skipped.
    pub fn add_local_nodes(self: &Arc<Self>, text: &str) -> Result<(usize, Vec<String>)> {
        let parsed = parse_subscription(text).map_err(|e| anyhow!(e))?;
        if parsed.nodes.is_empty() {
            bail!(
                "{}",
                parsed
                    .skipped
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "no supported nodes found".into())
            );
        }
        let added = parsed.nodes.len();
        let _writer = self.subscription_writer();
        let mut nodes = self.nodes(LOCAL_NODES_ID);
        nodes.extend(parsed.nodes);
        self.save_local_nodes(nodes)?;
        Ok((added, parsed.skipped))
    }

    pub fn remove_local_node(self: &Arc<Self>, index: usize) -> Result<()> {
        let _writer = self.subscription_writer();
        let mut nodes = self.nodes(LOCAL_NODES_ID);
        if index >= nodes.len() {
            return Ok(());
        }
        nodes.remove(index);
        if nodes.is_empty() {
            self.remove_subscriptions_locked(&[LOCAL_NODES_ID.to_owned()])?;
        } else {
            self.save_local_nodes(nodes)?;
        }
        Ok(())
    }

    fn save_local_nodes(self: &Arc<Self>, nodes: Vec<Node>) -> Result<()> {
        let mut sub = self.local_group().unwrap_or_else(|| Subscription {
            id: LOCAL_NODES_ID.into(),
            name: LOCAL_NODES_NAME.into(),
            auto_update: false,
            update_on_start: false,
            ..Default::default()
        });
        sub.node_count = nodes.len();
        sub.last_update = Some(now_unix());
        self.commit_subscription(sub, Some((String::new(), nodes)))?;
        let this = self.clone();
        self.rt
            .spawn(async move { this.after_nodes_changed().await });
        Ok(())
    }

    /// The share link of the node behind an outbound tag of the running config.
    pub fn share_link_for(&self, tag: &str) -> Result<String> {
        let config = self.preview_config();
        let ob = config
            .get("outbounds")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .chain(
                config
                    .get("endpoints")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten(),
            )
            .find(|o| o.get("tag").and_then(Value::as_str) == Some(tag))
            .ok_or_else(|| anyhow!("node not found"))?;
        crate::convert::outbound_share_link(tag, ob).map_err(|e| anyhow!(e))
    }

    /// Saves edits to an existing subscription.
    pub fn save_subscription(
        self: &Arc<Self>,
        sub: Subscription,
        local_content: Option<String>,
    ) -> Result<()> {
        let _commit = self.subscription_writer();
        self.save_subscription_locked(sub, local_content)
    }

    fn save_subscription_locked(
        self: &Arc<Self>,
        sub: Subscription,
        local_content: Option<String>,
    ) -> Result<()> {
        let old = self
            .subscription(&sub.id)
            .ok_or_else(|| anyhow!("subscription not found"))?;
        let mut sub = sub;
        sub.cache_generation = old.cache_generation;
        sub.node_count = old.node_count;
        sub.last_update = old.last_update;
        sub.last_attempt = old.last_attempt;
        sub.last_error = old.last_error.clone();
        sub.info = old.info.clone();
        sub.web_page = old.web_page.clone();
        let mut refetch = sub.is_remote()
            && (old.url != sub.url
                || old.user_agent != sub.user_agent
                || old.update_via != sub.update_via
                || old.last_update.is_none());
        let refilter = !refetch && (old.include != sub.include || old.exclude != sub.exclude);
        let content = match local_content {
            Some(content) => Some(content),
            None if refilter => {
                let cached = self.store.read_body(&old)?;
                refetch = cached.is_none() && sub.is_remote();
                cached
            }
            None => None,
        };
        let nodes_changed = content.is_some();
        let content = content
            .map(|raw| -> Result<_> {
                let nodes = self.process_content(&sub, &raw)?;
                sub.node_count = nodes.len();
                if !refilter {
                    sub.last_update = Some(now_unix());
                }
                Ok((raw, nodes))
            })
            .transpose()?;
        let reload = nodes_changed || old.enabled != sub.enabled || old.name != sub.name;
        self.commit_subscription(sub, content)?;
        self.wake_scheduler.notify_one();
        if refetch {
            self.update_subscription(&old.id);
        } else if reload {
            let this = self.clone();
            self.rt
                .spawn(async move { this.after_nodes_changed().await });
        }
        Ok(())
    }

    /// All callers hold subscription_commit. Only the index rename publishes a generation.
    fn commit_subscription(
        &self,
        mut sub: Subscription,
        content: Option<(String, Vec<Node>)>,
    ) -> Result<bool> {
        let id = sub.id.clone();
        let mut next = self.with(|s| s.subs.clone());
        let old = next.iter().position(|x| x.id == id);
        self.store.check_subscription(&sub)?;
        let staged = if let Some((raw, nodes)) = &content {
            let generation = self.store.stage_content(&sub, raw, nodes)?;
            sub.cache_generation = Some(generation);
            Some(generation)
        } else {
            None
        };
        let previous = if let Some(i) = old {
            Some(std::mem::replace(&mut next[i], sub))
        } else {
            let at = next
                .iter()
                .position(Subscription::is_local_nodes)
                .unwrap_or(next.len());
            next.insert(at, sub);
            None
        };
        if let Err(error) = self.store.save_subscriptions(&next) {
            if let Some(generation) = staged {
                self.store.discard_generation(generation);
            }
            return Err(error);
        }
        let content_changed = content.is_some();
        let changed = self.with(|s| {
            s.subs = next;
            s.retry_after.remove(&id);
            content.is_some_and(|(_, nodes)| {
                let changed = s.nodes.get(&id) != Some(&nodes);
                s.nodes.insert(id, nodes);
                changed
            })
        });
        if let Some(old) = previous.filter(|_| content_changed) {
            self.store.retire(&old);
        }
        self.emit(Event::Subscriptions);
        Ok(changed)
    }

    fn report_subscription_save(&self, result: Result<()>) {
        if let Err(e) = result {
            self.notice(
                NoticeKind::Error,
                Msg::new("notice.save_failed").arg(format!("{e:#}")),
            );
        }
    }

    pub fn set_subscription_enabled(self: &Arc<Self>, id: &str, enabled: bool) {
        let _writer = self.subscription_writer();
        if let Some(mut sub) = self.subscription(id) {
            sub.enabled = enabled;
            self.report_subscription_save(self.save_subscription_locked(sub, None));
        }
    }

    pub fn remove_subscription(self: &Arc<Self>, id: &str) {
        self.remove_subscriptions(&[id.into()]);
    }

    pub fn remove_subscriptions(self: &Arc<Self>, ids: &[String]) {
        let _writer = self.subscription_writer();
        self.report_subscription_save(self.remove_subscriptions_locked(ids));
    }

    fn remove_subscriptions_locked(self: &Arc<Self>, ids: &[String]) -> Result<()> {
        self.store.require_write(&self.store.paths.subs_file())?;
        let (removed, kept): (Vec<_>, Vec<_>) = self
            .with(|s| s.subs.clone())
            .into_iter()
            .partition(|s| ids.contains(&s.id));
        if removed.is_empty() {
            return Ok(());
        }
        for sub in &removed {
            self.store.check_subscription(sub)?;
        }
        self.store.save_subscriptions(&kept)?;
        self.with(|s| {
            s.subs = kept;
            for sub in &removed {
                s.nodes.remove(&sub.id);
                s.retry_after.remove(&sub.id);
            }
        });
        for sub in removed {
            self.store.retire(&sub);
        }
        self.emit(Event::Subscriptions);
        let this = self.clone();
        self.rt
            .spawn(async move { this.after_nodes_changed().await });
        Ok(())
    }

    pub fn set_subscriptions_enabled(self: &Arc<Self>, ids: &[String], enabled: bool) {
        let _writer = self.subscription_writer();
        let result = (|| -> Result<()> {
            self.store.require_write(&self.store.paths.subs_file())?;
            let mut next = self.with(|s| s.subs.clone());
            let mut changed = false;
            for sub in next
                .iter_mut()
                .filter(|s| ids.contains(&s.id) && s.enabled != enabled)
            {
                self.store.check_subscription(sub)?;
                sub.enabled = enabled;
                changed = true;
            }
            if changed {
                self.store.save_subscriptions(&next)?;
                self.with(|s| s.subs = next);
                self.emit(Event::Subscriptions);
                self.wake_scheduler.notify_one();
                let this = self.clone();
                self.rt
                    .spawn(async move { this.after_nodes_changed().await });
            }
            Ok(())
        })();
        self.report_subscription_save(result);
    }

    /// Refreshes the given remote subscriptions together (one reload at the end).
    pub fn update_subscriptions(self: &Arc<Self>, ids: &[String]) {
        let ids: Vec<String> = self.with(|s| {
            s.subs
                .iter()
                .filter(|x| ids.contains(&x.id) && x.is_remote())
                .map(|x| x.id.clone())
                .collect()
        });
        if ids.is_empty() {
            return;
        }
        let this = self.clone();
        self.rt
            .spawn(async move { this.update_many(ids, false).await });
    }

    pub fn move_subscription(&self, id: &str, delta: isize) {
        let _writer = self.subscription_writer();
        let result = (|| -> Result<()> {
            self.store.require_write(&self.store.paths.subs_file())?;
            let mut next = self.with(|s| s.subs.clone());
            if let Some(i) = next.iter().position(|s| s.id == id) {
                self.store.check_subscription(&next[i])?;
                let j = i.saturating_add_signed(delta).min(next.len() - 1);
                if i != j {
                    let item = next.remove(i);
                    next.insert(j, item);
                    self.store.save_subscriptions(&next)?;
                    self.with(|s| s.subs = next);
                    self.emit(Event::Subscriptions);
                }
            }
            Ok(())
        })();
        self.report_subscription_save(result);
    }

    async fn after_nodes_changed(self: &Arc<Self>) {
        if self.status().is_running() {
            // The reload refreshes countries once the core is back.
            self.request_reload();
            return;
        }
        self.refresh_countries();
        if self.settings().auto_start_core
            && self.host.as_ref().is_none_or(|h| h.can_autostart())
            && self.total_nodes() > 0
            && self.core_installed()
            && matches!(self.status(), CoreStatus::Stopped)
            && self.with(|s| s.subs.len() == 1)
        {
            // First subscription added: get the user online right away.
            let _ = self.start_async().await;
        }
    }

    fn process_content(&self, sub: &Subscription, content: &str) -> Result<Vec<Node>> {
        let parsed = parse_subscription(content).map_err(|e| anyhow!(e))?;
        if !parsed.skipped.is_empty() {
            self.log_app(
                LogLevel::Warn,
                format!(
                    "{}: skipped {} unsupported entries",
                    sub.display_name(),
                    parsed.skipped.len()
                ),
            );
        }
        let total = parsed.nodes.len();
        let nodes =
            filter_nodes(parsed.nodes, &sub.include, &sub.exclude).map_err(|e| anyhow!(e))?;
        if nodes.is_empty() {
            if total > 0 {
                bail!("all {total} nodes were removed by the filters");
            }
            bail!(
                "no supported nodes found ({} format{})",
                parsed.format.label(),
                if parsed.skipped.is_empty() {
                    String::new()
                } else {
                    format!(", {} skipped", parsed.skipped.len())
                }
            );
        }
        Ok(nodes)
    }

    pub fn update_subscription(self: &Arc<Self>, id: &str) {
        let this = self.clone();
        let id = id.to_string();
        self.rt.spawn(async move {
            this.update_many(vec![id], false).await;
        });
    }

    pub fn update_all(self: &Arc<Self>) {
        let ids: Vec<String> = self.with(|s| {
            s.subs
                .iter()
                .filter(|x| x.enabled && x.is_remote())
                .map(|x| x.id.clone())
                .collect()
        });
        if ids.is_empty() {
            self.notice(NoticeKind::Info, Msg::new("notice.no_remote_subs"));
            return;
        }
        let this = self.clone();
        self.rt.spawn(async move {
            this.update_many(ids, false).await;
        });
    }

    /// Updates several subscriptions concurrently, then reloads the core once.
    async fn update_many(self: &Arc<Self>, ids: Vec<String>, quiet: bool) {
        let results: Vec<bool> = futures_util::stream::iter(ids)
            .map(|id| {
                let this = self.clone();
                async move { this.update_one(&id, quiet).await }
            })
            .buffer_unordered(4)
            .collect()
            .await;
        if results.iter().any(|c| *c) && self.settings().sub_reload_after_update {
            self.after_nodes_changed().await;
        }
    }

    /// Returns whether the node list changed.
    async fn update_one(self: &Arc<Self>, id: &str, quiet: bool) -> bool {
        if !self.with(|s| s.updating.insert(id.to_string())) {
            return false;
        }
        self.emit(Event::Subscriptions);
        loop {
            let Some(sub) = self.subscription(id).filter(Subscription::is_remote) else {
                self.with(|s| s.updating.remove(id));
                self.emit(Event::Subscriptions);
                return false;
            };
            if let Err(e) = self.store.check_subscription(&sub) {
                self.with(|s| {
                    s.updating.remove(id);
                    s.retry_after.insert(id.into(), now_unix() + 600);
                });
                self.report_subscription_save(Err(e));
                self.emit(Event::Subscriptions);
                return false;
            }
            let result = self.fetch_nodes(&sub).await;
            let _commit = self.subscription_writer();
            let current = self.subscription(id);
            if current
                .as_ref()
                .is_none_or(|now| !same_subscription_request(now, &sub))
            {
                // A user edit may have requested a refresh while this ID was busy.
                // Retry with the latest parameters; deletion exits at the top.
                continue;
            }
            let changed = self.finish_subscription_update(&current.unwrap(), result, quiet);
            self.with(|s| s.updating.remove(id));
            self.emit(Event::Subscriptions);
            return changed;
        }
    }

    async fn fetch_nodes(&self, sub: &Subscription) -> Result<(fetch::Fetched, Vec<Node>)> {
        let settings = self.settings();
        let running = self.status().is_running();
        let proxy = Route::Proxy(self.mixed_proxy_url());
        let routes = subscription_routes(sub.update_via, running, proxy)?;
        let ua = if sub.user_agent.trim().is_empty() {
            settings.sub_user_agent.clone()
        } else {
            sub.user_agent.clone()
        };
        let timeout = Duration::from_secs(settings.sub_timeout_secs.max(5));
        let fetched = fetch::fetch_subscription(&sub.url, &ua, timeout, &routes, 2).await?;
        let nodes = self.process_content(sub, &fetched.body)?;
        Ok((fetched, nodes))
    }

    fn finish_subscription_update(
        &self,
        sub: &Subscription,
        result: Result<(fetch::Fetched, Vec<Node>)>,
        quiet: bool,
    ) -> bool {
        let id = sub.id.as_str();
        let now = now_unix();
        let name = sub.display_name();
        let committed = result.and_then(|(fetched, nodes)| {
            let count = nodes.len();
            let mut next = sub.clone();
            next.last_update = Some(now);
            next.last_attempt = Some(now);
            next.last_error = None;
            next.node_count = count;
            next.info = fetched.info.or(next.info);
            next.web_page = fetched.web_page.or(next.web_page);
            if next.name.trim().is_empty() {
                next.name = fetched.title.unwrap_or_else(|| next.source_host());
            }
            if let Some(hours) = fetched.update_interval_hours.filter(|h| *h > 0)
                && next.interval_min == self.with(|s| s.settings.sub_default_interval_min)
            {
                next.interval_min = hours.saturating_mul(60);
            }
            let changed = self.commit_subscription(next, Some((fetched.body, nodes)))?;
            Ok((changed, count, fetched.route))
        });
        match committed {
            Ok((changed, count, route)) => {
                self.log_app(
                    LogLevel::Info,
                    format!("updated {name} via {route}: {count} nodes"),
                );
                if !quiet {
                    self.notice(
                        NoticeKind::Success,
                        Msg::new("notice.sub_updated").arg(&name).arg(count),
                    );
                }
                changed
            }
            Err(e) => {
                let msg = crate::model::redact_urls(&format!("{e:#}")).into_owned();
                let mut failed = sub.clone();
                failed.last_attempt = Some(now);
                failed.last_error = Some(msg.clone());
                if let Err(err) = self.commit_subscription(failed, None) {
                    self.with(|s| s.retry_after.insert(id.into(), now + 600));
                    self.report_subscription_save(Err(err));
                }
                self.log_app(LogLevel::Error, format!("update {name} failed: {msg}"));
                self.notice(
                    NoticeKind::Error,
                    Msg::new("notice.sub_failed").arg(&name).arg(&msg),
                );
                false
            }
        }
    }

    async fn scheduler(self: &Arc<Self>) {
        loop {
            let now = now_unix();
            let (due, next): (Vec<String>, Option<i64>) = self.with(|s| {
                let mut due = Vec::new();
                let mut next: Option<i64> = None;
                for sub in &s.subs {
                    let Some(at) = sub.next_due() else { continue };
                    if self.store.check_subscription(sub).is_err() {
                        continue;
                    }
                    let at = at.max(s.retry_after.get(&sub.id).copied().unwrap_or_default());
                    if at <= now {
                        if !s.updating.contains(&sub.id) {
                            due.push(sub.id.clone());
                        }
                    } else {
                        next = Some(next.map_or(at, |n| n.min(at)));
                    }
                }
                (due, next)
            });
            let (due_rules, next_rules): (Vec<String>, Option<i64>) = self.with(|s| {
                let mut due = Vec::new();
                let mut next: Option<i64> = None;
                for p in &s.providers {
                    let Some(at) = p.next_due() else { continue };
                    if at <= now {
                        if !s.updating.contains(&p.id) {
                            due.push(p.id.clone());
                        }
                    } else {
                        next = Some(next.map_or(at, |n| n.min(at)));
                    }
                }
                (due, next)
            });
            if !due.is_empty() {
                self.log_app(
                    LogLevel::Info,
                    format!("scheduled update of {} subscription(s)", due.len()),
                );
                self.update_many(due, true).await;
                continue;
            }
            if !due_rules.is_empty() {
                self.update_providers(due_rules, true).await;
                continue;
            }
            let next = match (next, next_rules) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            let wait = next.map_or(300, |n| (n - now).clamp(5, 300)) as u64;
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(wait)) => {}
                _ = self.wake_scheduler.notified() => {}
            }
        }
    }

    // --------------------------------------------------------- rule providers

    pub fn rule_providers(&self) -> Vec<RuleProvider> {
        self.with(|s| s.providers.clone())
    }

    fn save_providers(&self) {
        let _save = crate::lock(&self.list_save);
        let providers = self.rule_providers();
        if let Err(e) = self.store.save_rule_providers(&providers) {
            self.notice(
                NoticeKind::Error,
                Msg::new("notice.save_failed").arg(format!("{e:#}")),
            );
        }
        self.emit(Event::RuleProviders);
    }

    /// Adds or replaces a rule provider and fetches it.
    pub fn save_rule_provider(self: &Arc<Self>, mut p: RuleProvider) -> String {
        if p.id.is_empty() {
            p.id = new_id();
        }
        let id = p.id.clone();
        if let Err(e) = self.try_save_rule_provider(p) {
            self.notice(
                NoticeKind::Error,
                Msg::new("notice.save_failed").arg(format!("{e:#}")),
            );
        }
        id
    }

    pub fn try_save_rule_provider(self: &Arc<Self>, mut p: RuleProvider) -> Result<String> {
        if p.id.is_empty() {
            p.id = new_id();
        }
        let id = p.id.clone();
        let refetch = {
            let _save = crate::lock(&self.list_save);
            self.with(|s| -> Result<bool> {
                let mut next = s.providers.clone();
                let refetch = match next.iter_mut().find(|x| x.id == id) {
                    Some(slot) => {
                        let changed = slot.source != p.source
                            || slot.format != p.format
                            || slot.stored.is_none();
                        *slot = p;
                        changed
                    }
                    None => {
                        next.push(p);
                        true
                    }
                };
                self.store.save_rule_providers(&next)?;
                s.providers = next;
                Ok(refetch)
            })?
        };
        self.emit(Event::RuleProviders);
        let this = self.clone();
        let id2 = id.clone();
        self.rt.spawn(async move {
            if refetch {
                this.update_providers(vec![id2], false).await;
            } else {
                this.request_reload();
            }
        });
        self.wake_scheduler.notify_one();
        Ok(id)
    }

    /// `CustomRule.list`, created if it isn't there yet (to open it in an editor).
    pub fn custom_rules_file(&self) -> Result<PathBuf> {
        let path = self.store.paths.custom_rules_file();
        if !path.is_file() {
            crate::store::write_atomic(&path, self.settings().custom_rules.as_bytes())?;
        }
        Ok(path)
    }

    /// Replaces the custom rules: saved to `CustomRule.list`, applied at once.
    pub fn set_custom_rules(self: &Arc<Self>, text: String) -> Result<()> {
        crate::store::write_atomic(&self.store.paths.custom_rules_file(), text.as_bytes())?;
        self.update_settings(move |s| s.custom_rules = text);
        Ok(())
    }

    /// Adds one `TYPE,VALUE,TARGET` rule (see [`rules::merge_custom_rule`]).
    /// Returns false if it was already there.
    pub fn add_custom_rule(self: &Arc<Self>, rule: &str) -> Result<bool> {
        match rules::merge_custom_rule(&self.settings().custom_rules, rule) {
            Some(text) => self.set_custom_rules(text).map(|()| true),
            None => Ok(false),
        }
    }

    /// Parses `CustomRule.list` into structured rules for visual editing.
    pub fn custom_rules_parsed(&self) -> Vec<rules::CustomRule> {
        rules::parse_custom_rule_list(&self.settings().custom_rules)
    }

    /// Normalizes, validates and adds a structured custom rule.
    pub fn add_structured_custom_rule(
        self: &Arc<Self>,
        kind: rules::CustomRuleKind,
        raw_value: &str,
        target: &str,
    ) -> Result<bool> {
        let value = rules::normalize_custom_value(kind, raw_value);
        if let Err(e) = rules::validate_custom_value(kind, &value) {
            bail!("{e}");
        }
        let target = target.trim();
        if target.is_empty() {
            bail!("missing target");
        }
        let line = rules::format_custom_rule_line(kind, &value, target, true);
        self.add_custom_rule(&line)
    }

    /// Updates one structured custom rule in place, preserving comments & surrounding lines.
    pub fn update_custom_rule(
        self: &Arc<Self>,
        line_index: usize,
        kind: rules::CustomRuleKind,
        raw_value: &str,
        target: &str,
        enabled: bool,
    ) -> Result<()> {
        let value = rules::normalize_custom_value(kind, raw_value);
        if let Err(e) = rules::validate_custom_value(kind, &value) {
            bail!("{e}");
        }
        let target = target.trim();
        if target.is_empty() {
            bail!("missing target");
        }
        let current = self.settings().custom_rules;
        if let Some(next) =
            rules::update_custom_rule_line(&current, line_index, kind, &value, target, enabled)
        {
            self.set_custom_rules(next)?;
        }
        Ok(())
    }

    /// Enables or disables one custom rule line without deleting it.
    pub fn set_custom_rule_enabled(
        self: &Arc<Self>,
        line_index: usize,
        enabled: bool,
    ) -> Result<()> {
        let current = self.settings().custom_rules;
        if let Some(next) = rules::set_custom_rule_enabled(&current, line_index, enabled) {
            self.set_custom_rules(next)?;
        }
        Ok(())
    }

    /// Removes one custom rule line from `CustomRule.list`.
    pub fn remove_custom_rule(self: &Arc<Self>, line_index: usize) -> Result<()> {
        let current = self.settings().custom_rules;
        if let Some(next) = rules::remove_custom_rule_line(&current, line_index) {
            self.set_custom_rules(next)?;
        }
        Ok(())
    }

    /// Moves one custom rule up (`delta < 0`) or down (`delta > 0`) among rule lines.
    pub fn move_custom_rule(self: &Arc<Self>, line_index: usize, delta: isize) -> Result<()> {
        let current = self.settings().custom_rules;
        if let Some(next) = rules::move_custom_rule_line(&current, line_index, delta) {
            self.set_custom_rules(next)?;
        }
        Ok(())
    }

    // --------------------------------------------------- custom rule groups

    pub fn custom_rule_groups(&self) -> Vec<CustomRuleGroup> {
        self.with(|s| s.custom_groups.clone())
    }

    fn save_custom_groups(&self) {
        let _save = crate::lock(&self.list_save);
        let groups = self.custom_rule_groups();
        if let Err(e) = self.store.save_custom_rule_groups(&groups) {
            self.notice(
                NoticeKind::Error,
                Msg::new("notice.save_failed").arg(format!("{e:#}")),
            );
        }
        self.emit(Event::RuleProviders);
    }

    /// Creates a new custom rule group. Defaults to `own_group` when target is not reject.
    pub fn create_custom_rule_group(
        self: &Arc<Self>,
        name: String,
        target: String,
        own_group: bool,
    ) -> Result<String> {
        let name = name.trim().to_string();
        if name.is_empty() {
            bail!("group name cannot be empty");
        }
        let dup = self.with(|s| {
            s.custom_groups
                .iter()
                .any(|g| g.name.eq_ignore_ascii_case(&name))
        });
        if dup {
            bail!("group `{name}` already exists");
        }
        let target = if target.trim().is_empty() {
            "proxy".to_string()
        } else {
            target.trim().to_string()
        };
        let mut g = CustomRuleGroup {
            id: new_id(),
            name,
            target,
            enabled: true,
            own_group,
            pick: None,
            region: String::new(),
        };
        g.own_group = g.own_group && g.can_own_group();
        let id = g.id.clone();
        self.with(|s| s.custom_groups.push(g));
        self.save_custom_groups();
        self.request_reload();
        Ok(id)
    }

    /// Renames a custom rule group and updates its `#!group` header in `CustomRule.list`.
    pub fn rename_custom_rule_group(self: &Arc<Self>, id: &str, new_name: String) -> Result<()> {
        let new_name = new_name.trim().to_string();
        if new_name.is_empty() {
            bail!("group name cannot be empty");
        }
        let (old_name, new_display_target) = self.with(|s| -> Result<(String, String)> {
            if s.custom_groups
                .iter()
                .any(|g| g.id != id && g.name.eq_ignore_ascii_case(&new_name))
            {
                bail!("group `{new_name}` already exists");
            }
            let Some(g) = s.custom_groups.iter_mut().find(|g| g.id == id) else {
                bail!("group not found");
            };
            let old = std::mem::replace(&mut g.name, new_name.clone());
            Ok((old, g.display_target().to_string()))
        })?;
        self.save_custom_groups();
        let current = self.settings().custom_rules;
        let next = rules::rename_custom_rule_group_in_text(
            &current,
            &old_name,
            &new_name,
            Some(&new_display_target),
        );
        if next != current {
            let _ = self.set_custom_rules(next);
        } else {
            self.request_reload();
        }
        Ok(())
    }

    /// Updates a custom rule group's routing target and whether it exposes its own Proxies group.
    pub fn set_custom_rule_group_target(
        self: &Arc<Self>,
        id: &str,
        target: String,
        own_group: bool,
    ) {
        let updated = self.with(|s| {
            let g = s.custom_groups.iter_mut().find(|x| x.id == id)?;
            g.target = target;
            g.own_group = own_group && g.can_own_group();
            Some((g.name.clone(), g.display_target().to_string()))
        });
        if let Some((name, display_target)) = updated {
            self.save_custom_groups();
            let current = self.settings().custom_rules;
            let next = rules::sync_custom_group_target_in_text(&current, &name, &display_target);
            if next != current {
                let _ = self.set_custom_rules(next);
            } else {
                self.request_reload();
            }
        }
    }

    pub fn set_custom_rule_group_enabled(self: &Arc<Self>, id: &str, enabled: bool) {
        let changed = self.with(|s| {
            let g = s.custom_groups.iter_mut().find(|x| x.id == id)?;
            if g.enabled == enabled {
                return Some(false);
            }
            g.enabled = enabled;
            Some(true)
        });
        if changed == Some(true) {
            self.save_custom_groups();
            self.request_reload();
        }
    }

    pub fn move_custom_rule_group(self: &Arc<Self>, id: &str, delta: isize) {
        self.with(|s| {
            if let Some(i) = s.custom_groups.iter().position(|x| x.id == id) {
                let j = (i as isize + delta).clamp(0, s.custom_groups.len() as isize - 1) as usize;
                let item = s.custom_groups.remove(i);
                s.custom_groups.insert(j, item);
            }
        });
        self.save_custom_groups();
        self.request_reload();
    }

    /// Deletes a custom rule group and safely moves its member rules back to Ungrouped.
    pub fn remove_custom_rule_group(self: &Arc<Self>, id: &str) {
        let removed = self.with(|s| {
            let i = s.custom_groups.iter().position(|x| x.id == id)?;
            Some(s.custom_groups.remove(i))
        });
        if let Some(g) = removed {
            self.save_custom_groups();
            let current = self.settings().custom_rules;
            // If member rules pointed to the deleted group's own selector, fall back to its base target.
            let fallback = if g.own_group {
                Some(g.target.as_str())
            } else {
                None
            };
            let next = rules::ungroup_custom_rule_group_in_text(&current, &g.name, fallback);
            if next != current {
                let _ = self.set_custom_rules(next);
            } else {
                self.request_reload();
            }
        }
    }

    /// The custom rule group behind a group tag on the Proxies page, if it is one.
    pub fn custom_rule_group_for_tag(&self, tag: &str) -> Option<CustomRuleGroup> {
        self.with(|s| {
            let id = s.meta.custom_rule_groups.get(tag)?;
            s.custom_groups.iter().find(|g| g.id == *id).cloned()
        })
    }

    /// The Proxies-page group tag currently allocated to a custom rule group, if it has one.
    pub fn custom_rule_group_tag_for(&self, group_id: &str) -> Option<String> {
        self.with(|s| {
            s.meta
                .custom_rule_groups
                .iter()
                .find(|(_, id)| id.as_str() == group_id)
                .map(|(tag, _)| tag.clone())
        })
    }

    /// How a custom rule group's node group picks its node (Manual / Auto strategy + Region).
    /// Applied live through the Clash API without restarting sing-box.
    pub fn set_custom_rule_group_pick(
        self: &Arc<Self>,
        id: &str,
        pick: Option<AutoStrategy>,
        region: &str,
    ) {
        let changed = self.with(|s| {
            let g = s.custom_groups.iter_mut().find(|x| x.id == id)?;
            let changed = g.pick != pick || g.region != region;
            g.pick = pick;
            g.region = region.to_string();
            Some(changed)
        });
        if changed == Some(true) {
            self.save_custom_groups();
            self.wake_auto.notify_one();
            let this = self.clone();
            self.rt.spawn(async move {
                let _ = this.refresh_proxies_async().await;
            });
        }
    }

    /// Normalizes, validates and adds a structured custom rule into Ungrouped (`None`)
    /// or the specified custom rule group (`Some(group_id)`).
    pub fn add_structured_custom_rule_in_group(
        self: &Arc<Self>,
        kind: rules::CustomRuleKind,
        raw_value: &str,
        target: &str,
        group_id: Option<&str>,
    ) -> Result<bool> {
        let value = rules::normalize_custom_value(kind, raw_value);
        if let Err(e) = rules::validate_custom_value(kind, &value) {
            bail!("{e}");
        }
        let group = group_id
            .and_then(|gid| self.with(|s| s.custom_groups.iter().find(|g| g.id == gid).cloned()));
        let effective_target = match &group {
            Some(g) => g.display_target().to_string(),
            None => {
                let t = target.trim();
                if t.is_empty() {
                    bail!("missing target");
                }
                t.to_string()
            }
        };
        let line = rules::format_custom_rule_line(kind, &value, &effective_target, true);
        let group_name = group.as_ref().map(|g| g.name.as_str());
        match rules::add_custom_rule_in_group(&self.settings().custom_rules, &line, group_name) {
            Some(text) => self.set_custom_rules(text).map(|()| true),
            None => Ok(false),
        }
    }

    /// Moves a custom rule into a custom rule group (`Some(group_id)`) or back to
    /// Ungrouped (`None`). When moved into a group, its target follows the group.
    pub fn move_custom_rule_to_group(
        self: &Arc<Self>,
        line_index: usize,
        group_id: Option<&str>,
    ) -> Result<()> {
        let dest = group_id
            .and_then(|gid| self.with(|s| s.custom_groups.iter().find(|g| g.id == gid).cloned()));
        if group_id.is_some() && dest.is_none() {
            bail!("group not found");
        }
        let current = self.settings().custom_rules;
        // If moving back to Ungrouped from an own_group custom group, keep a valid target.
        let (group_name, new_target): (Option<&str>, Option<String>) = match &dest {
            Some(g) => (Some(g.name.as_str()), Some(g.display_target().to_string())),
            None => (None, None),
        };
        if let Some(next) = rules::move_custom_rule_to_group(
            &current,
            line_index,
            group_name,
            new_target.as_deref(),
        ) {
            self.set_custom_rules(next)?;
        }
        Ok(())
    }

    /// Updates a rule-set's routing target and whether it uses an independent node group
    /// in a single save + debounced reload.
    pub fn set_rule_provider_target(self: &Arc<Self>, id: &str, target: String, own_group: bool) {
        if let Some(mut p) = self.with(|s| s.providers.iter().find(|x| x.id == id).cloned()) {
            p.target = target;
            p.own_group = own_group && p.can_own_group();
            self.save_rule_provider(p);
        }
    }

    /// The Proxies-page group tag currently allocated to a rule-set, if it has one.
    pub fn rule_group_tag_for(&self, provider_id: &str) -> Option<String> {
        self.with(|s| {
            s.meta
                .rule_groups
                .iter()
                .find(|(_, id)| id.as_str() == provider_id)
                .map(|(tag, _)| tag.clone())
        })
    }

    /// Whether a curated service preset is currently present in rule providers.
    pub fn has_service_preset(&self, preset_id: &str) -> bool {
        self.with(|s| {
            s.providers
                .iter()
                .any(|p| p.preset.as_deref() == Some(preset_id))
        })
    }

    /// Adds a curated service from [`rules::SERVICE_PRESETS`] if not already present.
    pub fn add_service_preset(self: &Arc<Self>, preset_id: &str) -> Option<String> {
        let preset = rules::service_preset(preset_id)?;
        if let Some(existing) = self.with(|s| {
            s.providers
                .iter()
                .find(|p| p.preset.as_deref() == Some(preset_id))
                .map(|p| p.id.clone())
        }) {
            return Some(existing);
        }
        let geosite_url = self.settings().geosite_url;
        let p = preset.to_provider(&geosite_url, None);
        Some(self.save_rule_provider(p))
    }

    /// Removes a curated service preset from rule providers.
    pub fn remove_service_preset(self: &Arc<Self>, preset_id: &str) {
        let ids: Vec<String> = self.with(|s| {
            s.providers
                .iter()
                .filter(|p| p.preset.as_deref() == Some(preset_id))
                .map(|p| p.id.clone())
                .collect()
        });
        if !ids.is_empty() {
            self.remove_rule_providers(&ids);
        }
    }

    /// Applies a one-click routing profile: replaces only preset-managed rule-sets
    /// and fallback switches, preserving all custom rules and manually added rule-sets.
    pub fn apply_rule_profile(self: &Arc<Self>, profile: rules::RuleProfile) {
        let spec = profile.spec();
        let geosite_url = self.settings().geosite_url;
        let (to_remove, to_fetch): (Vec<RuleProvider>, Vec<String>) = self.with(|s| {
            let (old_presets, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut s.providers)
                .into_iter()
                .partition(|p| p.preset.is_some());
            // Keep cached files & ids for presets that remain in the new profile.
            let mut reused_by_preset: HashMap<String, RuleProvider> = old_presets
                .into_iter()
                .filter_map(|p| p.preset.clone().map(|k| (k, p)))
                .collect();
            let mut next_presets = Vec::new();
            let mut fetch = Vec::new();
            for &(pid, own_group) in spec.services {
                let Some(sp) = rules::service_preset(pid) else {
                    continue;
                };
                if let Some(mut existing) = reused_by_preset.remove(pid) {
                    existing.enabled = true;
                    existing.target = sp.default_target.to_string();
                    existing.own_group = own_group && existing.can_own_group();
                    if existing.stored.is_none() {
                        fetch.push(existing.id.clone());
                    }
                    next_presets.push(existing);
                } else {
                    let p = sp.to_provider(&geosite_url, Some(own_group));
                    fetch.push(p.id.clone());
                    next_presets.push(p);
                }
            }
            let removed: Vec<RuleProvider> = reused_by_preset.into_values().collect();
            next_presets.extend(kept);
            s.providers = next_presets;
            (removed, fetch)
        });
        for p in &to_remove {
            if let Some(f) = crate::config::provider_file(&self.rules_dir(), p) {
                let _ = std::fs::remove_file(f);
            }
        }
        self.save_providers();
        self.update_settings(move |s| {
            s.bypass_cn = spec.bypass_cn;
            s.block_ads = spec.block_ads;
            s.final_direct = spec.final_direct;
        });
        if !to_fetch.is_empty() {
            let this = self.clone();
            self.rt.spawn(async move {
                this.update_providers(to_fetch, true).await;
                this.request_reload();
            });
        }
    }

    /// Which one-click profile currently matches settings and enabled preset rule-sets.
    pub fn active_rule_profile(&self) -> Option<rules::RuleProfile> {
        let s = self.settings();
        let active_presets: Vec<String> = self.with(|st| {
            st.providers
                .iter()
                .filter(|p| p.enabled)
                .filter_map(|p| p.preset.clone())
                .collect()
        });
        rules::RuleProfile::ALL.into_iter().find(|&profile| {
            let spec = profile.spec();
            if s.bypass_cn != spec.bypass_cn
                || s.block_ads != spec.block_ads
                || s.final_direct != spec.final_direct
            {
                return false;
            }
            if active_presets.len() != spec.services.len() {
                return false;
            }
            spec.services
                .iter()
                .all(|(id, _)| active_presets.iter().any(|a| a == id))
        })
    }

    /// Simulates which rule layer and target a domain, URL, IP or process name hits.
    pub fn test_rule_match(&self, query: &str) -> Option<rules::RuleMatchResult> {
        let settings = self.settings();
        let custom_groups = self.custom_rule_groups();
        let providers = self.rule_providers();
        let rules_dir = self.rules_dir();
        let geo_path = self.geoip_file();
        rules::match_rule_query(
            query,
            &settings,
            &custom_groups,
            &providers,
            &rules_dir,
            |ip| {
                geo::lookup(&geo_path, &[ip])
                    .ok()
                    .and_then(|m| m.get(&ip).cloned())
                    .is_some_and(|c| c == "CN")
            },
        )
    }

    /// Applies saves of `CustomRule.list` made outside the app, by any editor.
    async fn custom_rules_loop(self: Arc<Self>) {
        let path = self.store.paths.custom_rules_file();
        loop {
            tokio::time::sleep(Duration::from_secs(2)).await;
            // A file being replaced may be missing or half-written for a moment.
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            if text != self.settings().custom_rules {
                self.log_app(LogLevel::Info, "CustomRule.list changed; applying it");
                self.update_settings(move |s| s.custom_rules = text);
            }
        }
    }

    /// The rule-set behind a group tag on the Proxies page, if it is one.
    pub fn rule_group(&self, tag: &str) -> Option<RuleProvider> {
        self.with(|s| {
            let id = s.meta.rule_groups.get(tag)?;
            s.providers.iter().find(|p| p.id == *id).cloned()
        })
    }

    /// The text file to edit for a rule-set: a local source as itself, a
    /// downloaded one as the stored copy. `None` for binary (.srs) rule-sets
    /// and ones not downloaded yet. The flag tells a local source.
    pub fn rule_provider_text_file(&self, id: &str) -> Option<(PathBuf, bool)> {
        let p = self.with(|s| s.providers.iter().find(|x| x.id == id).cloned())?;
        if !p.is_remote() {
            let path = PathBuf::from(p.source.trim());
            let binary = p.format == rules::RuleFormat::SingBoxBinary
                || path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("srs"));
            return (!binary && path.is_file()).then_some((path, true));
        }
        if p.stored != Some(rules::RuleFormat::SingBoxSource) {
            return None;
        }
        crate::config::provider_file(&self.rules_dir(), &p)
            .filter(|f| f.is_file())
            .map(|f| (f, false))
    }

    /// Applies each save of a rule-set file open in an editor, for a couple of
    /// hours. A local source is converted again; the core reloads a stored
    /// copy by itself.
    pub fn watch_rule_provider_edits(
        self: &Arc<Self>,
        id: &str,
        path: PathBuf,
        local_source: bool,
    ) {
        if !self.with(|s| s.editing.insert(id.to_string())) {
            return;
        }
        let (this, id) = (self.clone(), id.to_string());
        self.rt.spawn(async move {
            let modified = || std::fs::metadata(&path).and_then(|m| m.modified()).ok();
            let mut last = modified();
            let until = Instant::now() + Duration::from_secs(2 * 3600);
            while Instant::now() < until && this.with(|s| s.providers.iter().any(|p| p.id == id)) {
                tokio::time::sleep(Duration::from_secs(1)).await;
                let now = modified();
                if now == last {
                    continue;
                }
                last = now;
                if local_source {
                    this.update_providers(vec![id.clone()], false).await;
                } else {
                    // A broken save shows on the rule-set's row.
                    let checked = std::fs::read(&path)
                        .map_err(|e| e.to_string())
                        .and_then(|b| {
                            rules::convert_rules("", rules::RuleFormat::SingBoxSource, &b)
                        });
                    this.with(|s| {
                        if let Some(p) = s.providers.iter_mut().find(|p| p.id == id) {
                            match &checked {
                                Ok(c) => {
                                    p.rule_count = c.rule_count;
                                    p.last_error = None;
                                }
                                Err(e) => p.last_error = Some(e.clone()),
                            }
                            p.last_update = Some(now_unix());
                        }
                    });
                    this.save_providers();
                }
                this.log_app(
                    LogLevel::Info,
                    format!("rule-set file saved: {}", path.display()),
                );
            }
            this.with(|s| s.editing.remove(&id));
        });
    }

    /// Gives a rule-set's matches a node group of their own (a config change).
    pub fn set_rule_provider_group(self: &Arc<Self>, id: &str, own: bool) {
        if let Some(mut p) = self.with(|s| s.providers.iter().find(|x| x.id == id).cloned()) {
            p.own_group = own;
            self.save_rule_provider(p);
        }
    }

    /// How a rule-set's group picks its node. Applied through the Clash API,
    /// like Auto, so the core keeps running.
    pub fn set_rule_group_pick(
        self: &Arc<Self>,
        id: &str,
        pick: Option<AutoStrategy>,
        region: &str,
    ) {
        let changed = self.with(|s| {
            let p = s.providers.iter_mut().find(|x| x.id == id)?;
            let changed = p.pick != pick || p.region != region;
            p.pick = pick;
            p.region = region.to_string();
            Some(changed)
        });
        if changed == Some(true) {
            self.save_providers();
            self.wake_auto.notify_one();
            let this = self.clone();
            self.rt.spawn(async move {
                let _ = this.refresh_proxies_async().await;
            });
        }
    }

    pub fn set_rule_provider_enabled(self: &Arc<Self>, id: &str, enabled: bool) {
        if let Some(mut p) = self.with(|s| s.providers.iter().find(|x| x.id == id).cloned()) {
            p.enabled = enabled;
            self.save_rule_provider(p);
        }
    }

    pub fn remove_rule_provider(self: &Arc<Self>, id: &str) {
        let removed = self.with(|s| {
            let i = s.providers.iter().position(|x| x.id == id)?;
            Some(s.providers.remove(i))
        });
        if let Some(p) = removed
            && let Some(f) = crate::config::provider_file(&self.rules_dir(), &p)
        {
            let _ = std::fs::remove_file(f);
        }
        self.save_providers();
        self.request_reload();
    }

    /// Removes several rule-sets with a single core reload.
    pub fn remove_rule_providers(self: &Arc<Self>, ids: &[String]) {
        let removed: Vec<RuleProvider> = self.with(|s| {
            let (gone, kept) = std::mem::take(&mut s.providers)
                .into_iter()
                .partition(|p| ids.contains(&p.id));
            s.providers = kept;
            gone
        });
        for p in &removed {
            if let Some(f) = crate::config::provider_file(&self.rules_dir(), p) {
                let _ = std::fs::remove_file(f);
            }
        }
        self.save_providers();
        self.request_reload();
    }

    /// Enables or disables several rule-sets with a single core reload.
    pub fn set_rule_providers_enabled(self: &Arc<Self>, ids: &[String], enabled: bool) {
        // Turning on a rule-set that was never downloaded fetches it first.
        let missing: Vec<String> = self.with(|s| {
            let mut missing = Vec::new();
            for p in s.providers.iter_mut().filter(|p| ids.contains(&p.id)) {
                p.enabled = enabled;
                if enabled && p.stored.is_none() {
                    missing.push(p.id.clone());
                }
            }
            missing
        });
        self.save_providers();
        self.wake_scheduler.notify_one();
        if missing.is_empty() {
            self.request_reload();
        } else {
            let this = self.clone();
            self.rt.spawn(async move {
                this.update_providers(missing, true).await;
                this.request_reload();
            });
        }
    }

    /// Refreshes the given rule-sets and reports one summary.
    pub fn update_rule_providers(self: &Arc<Self>, ids: &[String]) {
        let ids = ids.to_vec();
        let this = self.clone();
        self.rt.spawn(async move {
            let total = ids.len();
            let ok = this.update_providers(ids, true).await;
            let kind = if ok == total {
                NoticeKind::Success
            } else {
                NoticeKind::Warning
            };
            this.notice(kind, Msg::new("notice.rules_batch").arg(ok).arg(total - ok));
        });
    }

    /// Moves a provider up (negative) or down; earlier providers take priority.
    pub fn move_rule_provider(self: &Arc<Self>, id: &str, delta: isize) {
        self.with(|s| {
            if let Some(i) = s.providers.iter().position(|x| x.id == id) {
                let j = (i as isize + delta).clamp(0, s.providers.len() as isize - 1) as usize;
                let item = s.providers.remove(i);
                s.providers.insert(j, item);
            }
        });
        self.save_providers();
        self.request_reload();
    }

    pub fn update_rule_provider(self: &Arc<Self>, id: &str) {
        let this = self.clone();
        let id = id.to_string();
        self.rt.spawn(async move {
            this.update_providers(vec![id], false).await;
        });
    }

    pub fn update_all_rule_providers(self: &Arc<Self>) {
        let ids: Vec<String> = self.with(|s| {
            s.providers
                .iter()
                .filter(|p| p.enabled)
                .map(|p| p.id.clone())
                .collect()
        });
        let this = self.clone();
        self.rt.spawn(async move {
            let total = ids.len();
            let ok = this.update_providers(ids, true).await;
            let kind = if ok == total {
                NoticeKind::Success
            } else {
                NoticeKind::Warning
            };
            this.notice(kind, Msg::new("notice.rules_batch").arg(ok).arg(total - ok));
        });
    }

    /// Imports the `ruleset=` lines of an ACL4SSR / subconverter `.ini` (from a
    /// URL or pasted text). Returns how many rule-sets were added.
    pub async fn import_acl_ini(self: &Arc<Self>, source: &str) -> Result<usize> {
        let source = source.trim();
        let text = if source.starts_with("http://") || source.starts_with("https://") {
            let data = self.download(source).await?;
            String::from_utf8_lossy(&data).into_owned()
        } else {
            source.to_string()
        };
        let settings = self.settings();
        let sets = rules::parse_acl_ini(&text, &settings.geosite_url, &settings.geoip_url);
        if sets.is_empty() {
            bail!("no `ruleset=` lines found");
        }
        let ids: Vec<String> = self.with(|s| {
            let mut ids = Vec::new();
            for r in &sets {
                // Already imported: its action may have been changed since.
                if s.providers.iter().any(|p| p.source == r.source) {
                    continue;
                }
                // A template brings dozens of rule-sets; the user turns on the ones they want.
                let p = RuleProvider {
                    id: new_id(),
                    name: r.name.clone(),
                    source: r.source.clone(),
                    format: r.format,
                    target: r.target.clone(),
                    enabled: false,
                    ..Default::default()
                };
                ids.push(p.id.clone());
                s.providers.push(p);
            }
            ids
        });
        self.save_providers();
        let n = ids.len();
        let this = self.clone();
        self.rt.spawn(async move {
            let ok = this.update_providers(ids.clone(), true).await;
            let failed = ids.len() - ok;
            let kind = if failed == 0 {
                NoticeKind::Success
            } else {
                NoticeKind::Warning
            };
            this.notice(kind, Msg::new("notice.rules_batch").arg(ok).arg(failed));
        });
        Ok(n)
    }

    /// Downloads a URL through the proxy when running, falling back to direct.
    async fn download(&self, url: &str) -> Result<Vec<u8>> {
        self.download_with(url, Duration::from_secs(30)).await
    }

    /// Proxy first while the core runs, then direct.
    fn routes(&self) -> Vec<Route> {
        if self.status().is_running() {
            vec![Route::Proxy(self.mixed_proxy_url()), Route::Direct]
        } else {
            vec![Route::Direct]
        }
    }

    async fn download_with(&self, url: &str, timeout: Duration) -> Result<Vec<u8>> {
        fetch::bounded_body(
            self.download_response(url, timeout).await?,
            64 * 1024 * 1024,
        )
        .await
    }

    async fn download_response(&self, url: &str, timeout: Duration) -> Result<reqwest::Response> {
        let routes = self.routes();
        let mirror = self.settings().github_mirror.trim().to_string();
        let url = if !mirror.is_empty()
            && (url.starts_with("https://raw.githubusercontent.com/")
                || url.starts_with("https://github.com/"))
        {
            format!("{mirror}{url}")
        } else {
            url.to_string()
        };
        let mut last = anyhow!("no route");
        for route in &routes {
            let client = fetch::client(route, timeout, "BoxPilot")?;
            match client
                .get(&url)
                .send()
                .await
                .and_then(|r| r.error_for_status())
            {
                Ok(resp) => return Ok(resp),
                Err(e) => last = e.without_url().into(),
            }
        }
        Err(last)
    }

    // -------------------------------------------------------------- speed test

    pub fn speed(&self, tag: &str) -> Option<speed::SpeedResult> {
        self.with(|s| s.speeds.get(tag).copied())
    }

    pub fn is_speed_testing(&self, tag: &str) -> bool {
        self.with(|s| s.speed_testing.contains(tag))
    }

    pub fn real_delay(&self, tag: &str) -> Option<Option<u32>> {
        self.with(|s| s.real_delays.get(tag).copied())
    }

    pub fn is_real_testing(&self, tag: &str) -> bool {
        self.with(|s| s.real_testing.contains(tag))
    }

    pub fn any_real_testing(&self) -> bool {
        self.with(|s| !s.real_testing.is_empty())
    }

    /// Real-connection latency through each node: concurrent HTTPS requests via
    /// the multi-slot probe pool (no data beyond the handshake).
    pub fn test_real_latency(self: &Arc<Self>, tags: Vec<String>) {
        if !self.status().is_running() {
            self.notice(NoticeKind::Warning, Msg::new("notice.start_core_first"));
            return;
        }
        let queued: Vec<String> = self.with(|s| {
            tags.into_iter()
                .filter(|t| s.real_testing.insert(t.clone()))
                .collect()
        });
        if queued.is_empty() {
            return;
        }
        self.emit(Event::Proxies);
        let this = self.clone();
        self.rt.spawn(async move {
            let port = this.with(|s| s.settings.probe_port);
            futures_util::stream::iter(queued)
                .for_each_concurrent(crate::config::PROBE_SLOTS, |tag| {
                    let this = this.clone();
                    async move {
                        let d = if port == 0 || !this.status().is_running() {
                            None
                        } else if let Some(lease) = this.probe_pool.acquire().await {
                            match this.api().select(&lease.tag(), &tag).await {
                                Ok(()) => speed::latency(&lease.proxy_url(port)).await,
                                Err(_) => None,
                            }
                        } else {
                            None
                        };
                        this.with(|s| {
                            s.real_testing.remove(&tag);
                            s.real_delays.insert(tag.clone(), d);
                        });
                        this.emit(Event::Proxies);
                    }
                })
                .await;
        });
    }

    pub fn any_speed_testing(&self) -> bool {
        self.with(|s| !s.speed_testing.is_empty())
    }

    /// Cancels any running speed test immediately.
    pub fn cancel_speed_test(&self) {
        self.speed_cancel.store(true, Ordering::Relaxed);
        let cleared = self.with(|s| {
            let had = !s.speed_testing.is_empty();
            s.speed_testing.clear();
            had
        });
        if cleared {
            self.emit(Event::Proxies);
        }
    }

    /// Download speed and real-connection latency through each node.
    ///
    /// For batches (> 1 node), runs a fast parallel liveness check first so dead
    /// nodes fail in ~2 s instead of blocking the queue, then measures alive nodes
    /// fastest-first (one at a time so local bandwidth isn't split).
    pub fn speed_test(self: &Arc<Self>, tags: Vec<String>) {
        if !self.status().is_running() {
            self.notice(NoticeKind::Warning, Msg::new("notice.start_core_first"));
            return;
        }
        let queued: Vec<String> = self.with(|s| {
            tags.into_iter()
                .filter(|t| s.speed_testing.insert(t.clone()))
                .collect()
        });
        if queued.is_empty() {
            return;
        }
        self.speed_cancel.store(false, Ordering::Relaxed);
        self.emit(Event::Proxies);
        let this = self.clone();
        self.rt.spawn(async move {
            let mut order = queued;
            if order.len() > 1 {
                // Phase 1: fast parallel liveness pre-check via Clash API delay (3 s timeout).
                let api = this.api();
                let url = this.settings().urltest_url;
                let checked: Vec<(String, Option<u32>)> = futures_util::stream::iter(order)
                    .map(|tag| {
                        let (api, url, cancel) =
                            (api.clone(), url.clone(), this.speed_cancel.clone());
                        async move {
                            if cancel.load(Ordering::Relaxed) {
                                return (tag, None);
                            }
                            let d = api.delay(&tag, &url, 3000).await.ok();
                            (tag, d)
                        }
                    })
                    .buffer_unordered(16)
                    .collect()
                    .await;
                let mut alive: Vec<(String, u32)> = Vec::new();
                for (tag, delay) in checked {
                    if this.speed_cancel.load(Ordering::Relaxed) {
                        this.with(|s| s.speed_testing.remove(&tag));
                        continue;
                    }
                    match delay {
                        Some(ms) => {
                            this.with(|s| s.delays.insert(tag.clone(), Some(ms)));
                            alive.push((tag, ms));
                        }
                        None => {
                            // Dead node: mark failed immediately without wasting download time.
                            this.with(|s| {
                                s.speed_testing.remove(&tag);
                                s.delays.insert(tag.clone(), None);
                                s.speeds.insert(tag.clone(), speed::SpeedResult::default());
                                s.real_delays.insert(tag.clone(), None);
                            });
                        }
                    }
                }
                this.emit(Event::Proxies);
                alive.sort_by_key(|(_, ms)| *ms);
                order = alive.into_iter().map(|(tag, _)| tag).collect();
            }

            // Phase 2: measure alive nodes sequentially for accurate unsplit throughput.
            for tag in order {
                if this.speed_cancel.load(Ordering::Relaxed) || !this.status().is_running() {
                    this.with(|s| s.speed_testing.remove(&tag));
                    continue;
                }
                let result = this
                    .speed_test_one_cancellable(&tag, speed::DOWNLOAD_BYTES)
                    .await;
                let cancelled = this.speed_cancel.load(Ordering::Relaxed);
                this.with(|s| {
                    s.speed_testing.remove(&tag);
                    if !cancelled {
                        s.speeds.insert(tag.clone(), result);
                        s.real_delays.insert(tag.clone(), result.latency_ms);
                    }
                });
                this.emit(Event::Proxies);
            }
        });
    }

    async fn speed_test_one(&self, tag: &str, bytes: u64) -> speed::SpeedResult {
        let port = self.with(|s| s.settings.probe_port);
        if port == 0 || !self.status().is_running() {
            return speed::SpeedResult::default();
        }
        let Some(lease) = self.probe_pool.acquire().await else {
            return speed::SpeedResult::default();
        };
        if self.api().select(&lease.tag(), tag).await.is_err() {
            return speed::SpeedResult::default();
        }
        speed::measure(&lease.proxy_url(port), bytes).await
    }

    async fn speed_test_one_cancellable(&self, tag: &str, bytes: u64) -> speed::SpeedResult {
        let port = self.with(|s| s.settings.probe_port);
        if port == 0 || !self.status().is_running() || self.speed_cancel.load(Ordering::Relaxed) {
            return speed::SpeedResult::default();
        }
        let Some(lease) = self.probe_pool.acquire().await else {
            return speed::SpeedResult::default();
        };
        if self.speed_cancel.load(Ordering::Relaxed)
            || self.api().select(&lease.tag(), tag).await.is_err()
        {
            return speed::SpeedResult::default();
        }
        speed::measure_cancellable(&lease.proxy_url(port), bytes, &self.speed_cancel).await
    }

    // -------------------------------------------------------------- auto group

    /// None for manual selectors. Excluding a node leaves it available to
    /// every other group and to explicit manual selection.
    pub fn auto_exclusions(&self, tag: &str) -> Option<BTreeSet<String>> {
        self.with(|st| st.picker(tag).map(|p| p.excluded))
    }

    /// Refuse to exclude the last leaf, even when the UI is filtering cards.
    pub fn set_auto_excluded(self: &Arc<Self>, tag: &str, node: &str, exclude: bool) -> bool {
        let mut allowed = false;
        self.update_settings(|s| {
            let key = self.with(|st| {
                let picker = st.picker(tag)?;
                let group = st.groups.iter().find(|g| g.name == tag)?;
                let mut leaves = group
                    .members
                    .iter()
                    .filter(|m| !m.is_group && m.name != "direct");
                if !leaves.clone().any(|m| m.name == node)
                    || (exclude
                        && !leaves.any(|m| m.name != node && !picker.excluded.contains(&m.name)))
                {
                    return None;
                }
                Some(picker.key)
            });
            let Some(key) = key else { return };
            allowed = true;
            if exclude {
                s.auto_excluded
                    .entry(key)
                    .or_default()
                    .insert(node.to_owned());
            } else if let Some(nodes) = s.auto_excluded.get_mut(&key) {
                nodes.remove(node);
                if nodes.is_empty() {
                    s.auto_excluded.remove(&key);
                }
            }
        });
        allowed
    }

    /// Countries among the nodes, most nodes first, for the region filter.
    pub fn country_counts(&self) -> Vec<(String, usize)> {
        self.country_counts_for("")
    }

    pub fn country_counts_for(&self, tag: &str) -> Vec<(String, usize)> {
        let mut counts: Vec<(String, usize)> = self.with(|s| {
            let excluded = s.picker(tag).map(|p| p.excluded).unwrap_or_default();
            let mut m: HashMap<String, usize> = HashMap::new();
            for (node, c) in &s.countries {
                if excluded.contains(node) {
                    continue;
                }
                *m.entry(c.code.clone()).or_default() += 1;
            }
            m.into_iter().collect()
        });
        counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        counts
    }

    /// Keeps Auto, and every rule-set group set to pick, on a good node. On
    /// the test interval it measures every node (or only the candidates when
    /// automatic tests are off); between rounds it checks the nodes in use
    /// every two minutes; and it re-picks at once when a mode or region
    /// changes or the core starts. Picks go through the Clash API, so none of
    /// this restarts the core.
    async fn auto_loop(self: Arc<Self>) {
        let mut last_test: Option<Instant> = None;
        let mut last_bandwidth: HashMap<String, Instant> = HashMap::new();
        loop {
            let s = self.settings();
            let mut wait = Duration::from_secs(600);
            if self.status().is_running() {
                let proxies = self.api().proxies().await.unwrap_or_default();
                let members = proxies
                    .get(crate::config::TAG_AUTO)
                    .and_then(|p| p.all.clone())
                    .unwrap_or_default();
                if !members.is_empty() {
                    let pickers = self.pickers();
                    // Don't keep using an excluded node during a long speed
                    // test or when every latency probe times out.
                    for p in &pickers {
                        let current = proxies.get(&p.tag).and_then(|g| g.now.as_ref());
                        if current.is_some_and(|n| p.excluded.contains(n)) {
                            last_bandwidth.remove(&p.tag);
                            if let Some(next) = self.auto_candidates(&members, p).first()
                                && self.picker_current(p)
                            {
                                if let Err(e) = self.api().select(&p.tag, next).await {
                                    self.notice(
                                        NoticeKind::Error,
                                        Msg::new("notice.select_failed")
                                            .arg(next)
                                            .arg(format!("{e:#}")),
                                    );
                                } else {
                                    let _ = self.refresh_proxies_async().await;
                                }
                            }
                        }
                    }
                    drop(proxies);
                    let candidates = || {
                        let mut all: Vec<String> = Vec::new();
                        for p in &pickers {
                            for c in self.auto_candidates(&members, p) {
                                if !all.contains(&c) {
                                    all.push(c);
                                }
                            }
                        }
                        all
                    };
                    let every = Duration::from_secs(u64::from(s.urltest_interval_min.max(1)) * 60);
                    if last_test.is_none_or(|t| t.elapsed() >= every) {
                        let names = if s.auto_test_nodes {
                            members.clone()
                        } else {
                            candidates()
                        };
                        self.measure_delays(names).await;
                        last_test = Some(Instant::now());
                    } else {
                        let mut alive = true;
                        for p in &pickers {
                            alive &= self
                                .auto_current_alive(&p.tag, &self.auto_candidates(&members, p))
                                .await;
                        }
                        if !alive {
                            self.measure_delays(candidates()).await;
                        }
                    }
                    for p in &pickers {
                        let last = last_bandwidth.get(&p.tag).copied();
                        if let Some(at) = self.pick_auto(p, &members, last).await {
                            last_bandwidth.insert(p.tag.clone(), at);
                        }
                    }
                    let _ = self.refresh_proxies_async().await;
                    let left =
                        every.saturating_sub(last_test.map_or(Duration::ZERO, |t| t.elapsed()));
                    wait = left.clamp(Duration::from_secs(5), Duration::from_secs(120));
                }
            } else {
                last_test = None;
            }
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = self.wake_auto.notified() => {}
            }
        }
    }

    /// The groups BoxPilot picks for: Auto, then each custom rule group and rule-set group set to pick.
    fn pickers(&self) -> Vec<Picker> {
        self.with(|st| {
            std::iter::once(crate::config::TAG_AUTO)
                .chain(st.meta.custom_rule_groups.keys().map(String::as_str))
                .chain(st.meta.rule_groups.keys().map(String::as_str))
                .filter_map(|tag| st.picker(tag))
                .collect()
        })
    }

    fn picker_current(&self, picker: &Picker) -> bool {
        self.with(|st| st.picker(&picker.tag).as_ref() == Some(picker))
    }

    /// The regional fallback must never bring excluded nodes back.
    fn auto_candidates(&self, members: &[String], picker: &Picker) -> Vec<String> {
        let region = picker.region.trim();
        let allowed = members.iter().filter(|n| !picker.excluded.contains(*n));
        if region.is_empty() {
            return allowed.cloned().collect();
        }
        let picked: Vec<String> = self.with(|st| {
            allowed
                .clone()
                .filter(|m| {
                    st.countries
                        .get(*m)
                        .is_some_and(|c| c.code.eq_ignore_ascii_case(region))
                })
                .cloned()
                .collect()
        });
        if picked.is_empty() {
            allowed.cloned().collect()
        } else {
            picked
        }
    }

    /// Whether the group's node still answers. A group on something other
    /// than a node (a rule-set group starting on Proxy) needs a pick.
    async fn auto_current_alive(&self, tag: &str, members: &[String]) -> bool {
        let api = self.api();
        let Some(now) = api
            .proxies()
            .await
            .ok()
            .and_then(|p| p.get(tag).and_then(|g| g.now.clone()))
        else {
            return false;
        };
        if !members.contains(&now) {
            return false;
        }
        let d = api
            .delay(&now, &self.settings().urltest_url, DELAY_TIMEOUT_MS)
            .await
            .ok();
        self.with(|s| s.delays.insert(now, d));
        self.emit(Event::Delays);
        d.is_some()
    }

    /// Chooses a group's node from the latest measurements, per mode.
    /// Returns when it ran speed tests (the bandwidth mode's clock).
    async fn pick_auto(
        self: &Arc<Self>,
        picker: &Picker,
        members: &[String],
        last_bandwidth: Option<Instant>,
    ) -> Option<Instant> {
        let api = self.api();
        let candidates = self.auto_candidates(members, picker);
        let now = api
            .proxies()
            .await
            .ok()
            .and_then(|p| p.get(&picker.tag).and_then(|g| g.now.clone()));
        let delay = |name: &str| self.with(|st| st.delays.get(name).copied().flatten());
        // Reachable candidates, in list order.
        let alive: Vec<(String, u32)> = candidates
            .iter()
            .filter_map(|m| delay(m).map(|d| (m.clone(), d)))
            .collect();
        let Some(best) = alive.iter().min_by_key(|(_, d)| *d).cloned() else {
            // Nothing answered: leave the current node rather than guess.
            return None;
        };
        let mut tested = None;
        let current = now
            .clone()
            .filter(|n| candidates.contains(n))
            .and_then(|n| delay(&n).map(|d| (n, d)));
        // Moving costs nothing for open connections (they stay), but only a
        // clear gain is worth reshuffling new ones.
        let keep_within = |tolerance: u32| {
            current
                .clone()
                .filter(|(_, d)| *d <= best.1 + tolerance)
                .map(|(n, _)| n)
        };
        let pick = match picker.strategy {
            AutoStrategy::Quickest => keep_within(50).unwrap_or_else(|| best.0.clone()),
            AutoStrategy::Steady => keep_within(300).unwrap_or_else(|| best.0.clone()),
            AutoStrategy::Ordered => alive[0].0.clone(),
            AutoStrategy::Bandwidth => {
                // Speed tests cost data (about 25 MB a round): every 6 hours,
                // or when the node in use is gone or outside the region.
                let stale =
                    last_bandwidth.is_none_or(|t| t.elapsed() >= Duration::from_secs(6 * 3600));
                match current.clone() {
                    Some((n, _)) if !stale => n,
                    _ => {
                        let mut ranked = alive.clone();
                        ranked.sort_by_key(|(_, d)| *d);
                        let mut fastest: Option<(String, u64)> = None;
                        for (m, _) in ranked.iter().take(3) {
                            if !self.picker_current(picker) {
                                return None;
                            }
                            let r = self.speed_test_one(m, speed::AUTO_BYTES).await;
                            self.with(|st| {
                                st.speeds.insert(m.clone(), r);
                                st.real_delays.insert(m.clone(), r.latency_ms);
                            });
                            self.emit(Event::Proxies);
                            if let Some(bps) = r
                                .bytes_per_sec
                                .filter(|b| fastest.as_ref().is_none_or(|(_, top)| b > top))
                            {
                                fastest = Some((m.clone(), bps));
                            }
                        }
                        tested = Some(Instant::now());
                        fastest.map(|(m, _)| m).unwrap_or_else(|| best.0.clone())
                    }
                }
            }
        };
        // A test may have been in flight when the user changed this group.
        if !self.picker_current(picker) {
            return None;
        }
        if now.as_deref() != Some(pick.as_str()) && api.select(&picker.tag, &pick).await.is_ok() {
            self.log_app(
                LogLevel::Info,
                format!("{} ({:?}) → {pick}", picker.tag, picker.strategy),
            );
        }
        tested
    }

    // -------------------------------------------------------------- updates

    pub fn update_info(&self) -> UpdateInfo {
        self.with(|s| s.update.clone())
    }

    /// Asks GitHub for the latest release. A manual check also reports
    /// "up to date" and failures.
    pub fn check_for_update(self: &Arc<Self>, manual: bool) {
        let this = self.clone();
        self.rt
            .spawn(async move { this.check_update_async(manual).await });
    }

    async fn check_update_async(self: &Arc<Self>, manual: bool) {
        if self.with(|s| std::mem::replace(&mut s.update.checking, true)) {
            return;
        }
        self.emit(Event::Update);
        let mut result = Err(anyhow!("no route"));
        for route in self.routes() {
            let Ok(client) = fetch::client(&route, Duration::from_secs(20), "BoxPilot") else {
                continue;
            };
            result = update::latest(&client).await;
            if result.is_ok() {
                break;
            }
        }
        let latest = match result {
            Ok(latest) => latest,
            Err(e) => {
                self.with(|s| {
                    s.update.checking = false;
                    s.update.error = Some(format!("{e:#}"));
                });
                self.emit(Event::Update);
                if manual {
                    self.notice(
                        NoticeKind::Warning,
                        Msg::new("notice.update_failed").arg(format!("{e:#}")),
                    );
                }
                return;
            }
        };
        self.update_settings(|s| s.last_update_check = now_unix());
        let newer = latest.filter(update::Release::is_newer);
        self.with(|s| {
            s.update.checking = false;
            s.update.error = None;
            s.update.latest = newer.clone();
        });
        self.emit(Event::Update);
        let Some(release) = newer else {
            if manual {
                self.notice(NoticeKind::Success, Msg::new("notice.update_latest"));
            }
            return;
        };
        if self.with(|s| s.update.installed.as_deref() == Some(release.version.as_str())) {
            return;
        }
        if !manual && release.asset.is_some() && self.settings().update_mode == UpdateMode::Auto {
            self.install_update_async().await;
        } else {
            self.notice(
                NoticeKind::Info,
                Msg::new("notice.update_available").arg(&release.version),
            );
        }
    }

    /// Downloads the latest release for this platform and swaps it in.
    pub fn install_update(self: &Arc<Self>) {
        let this = self.clone();
        self.rt
            .spawn(async move { this.install_update_async().await });
    }

    async fn install_update_async(self: &Arc<Self>) {
        let Some(release) = self.with(|s| s.update.latest.clone()) else {
            return;
        };
        let Some(asset) = release.asset.clone() else {
            return;
        };
        if self.with(|s| std::mem::replace(&mut s.update.installing, true)) {
            return;
        }
        self.emit(Event::Update);
        self.log_app(
            LogLevel::Info,
            format!("downloading BoxPilot {}", release.version),
        );
        let result: Result<PathBuf> = async {
            let response = self
                .download_response(&asset.url, Duration::from_secs(600))
                .await?;
            let file =
                crate::archive::download(response, asset.size, asset.digest.as_deref(), |_, _| {})
                    .await?;
            let version = release.version.clone();
            tokio::task::spawn_blocking(move || {
                update::install_archive(file, &asset.name, &version)
            })
            .await?
        }
        .await;
        self.with(|s| {
            s.update.installing = false;
            match &result {
                Ok(_) => {
                    s.update.installed = Some(release.version.clone());
                    s.update.error = None;
                }
                Err(e) => s.update.error = Some(format!("{e:#}")),
            }
        });
        self.emit(Event::Update);
        match result {
            Ok(path) => {
                self.log_app(
                    LogLevel::Info,
                    format!(
                        "BoxPilot {} installed at {}",
                        release.version,
                        path.display()
                    ),
                );
                self.notice(
                    NoticeKind::Success,
                    Msg::new("notice.update_installed").arg(&release.version),
                );
            }
            Err(e) => {
                self.log_app(LogLevel::Warn, format!("update failed: {e:#}"));
                self.notice(
                    NoticeKind::Error,
                    Msg::new("notice.update_failed").arg(format!("{e:#}")),
                );
            }
        }
    }

    /// Checks once a day unless updates are off.
    async fn update_loop(self: Arc<Self>) {
        update::cleanup();
        tokio::time::sleep(Duration::from_secs(15)).await;
        loop {
            let s = self.settings();
            if s.update_mode != UpdateMode::Off && now_unix() - s.last_update_check >= 86400 {
                self.check_update_async(false).await;
            }
            tokio::time::sleep(Duration::from_secs(3600)).await;
        }
    }

    // -------------------------------------------------------------- countries

    /// Where a proxy (by outbound tag) is, when known.
    pub fn country(&self, tag: &str) -> Option<geo::Country> {
        self.with(|s| s.countries.get(tag).cloned())
    }

    fn geoip_file(&self) -> PathBuf {
        self.store.paths.root.join("geoip").join("country.mmdb")
    }

    /// Works out every node's country: hints in the name right away, then a
    /// GeoIP lookup of the server address for the rest.
    pub fn refresh_countries(self: &Arc<Self>) {
        let this = self.clone();
        self.rt
            .spawn(async move { this.refresh_countries_async().await });
    }

    async fn refresh_countries_async(self: &Arc<Self>) {
        let _one_at_a_time = self.geo_lock.lock().await;
        let mut named = HashMap::new();
        let mut pending = Vec::new();
        for (tag, host) in geo::servers(&self.current_config_json()) {
            match geo::from_name(&tag) {
                Some(code) => {
                    named.insert(
                        tag,
                        geo::Country {
                            code: code.to_string(),
                            origin: geo::Origin::Name,
                        },
                    );
                }
                None => pending.push((tag, host)),
            }
        }
        // Earlier GeoIP answers stay visible while new ones load. A measured exit
        // outranks both the name and the server's GeoIP: relays and transit nodes
        // are entered in one country and leave from another.
        self.with(|s| {
            let old = std::mem::replace(&mut s.countries, named);
            for (tag, _) in &pending {
                if let Some(c) = old.get(tag) {
                    s.countries.insert(tag.clone(), c.clone());
                }
            }
            for (tag, (c, at)) in &s.exit_checked {
                if at.elapsed() < EXIT_REUSE {
                    s.countries.insert(tag.clone(), c.clone());
                }
            }
        });
        self.emit(Event::Proxies);
        if pending.is_empty() {
            return;
        }

        let db = self.geoip_file();
        if let Err(e) = self.ensure_geoip_db(&db).await {
            self.log_app(LogLevel::Warn, format!("GeoIP database unavailable: {e:#}"));
            return;
        }
        let routes = self.routes();
        let hosts: HashSet<String> = pending.iter().map(|(_, h)| h.clone()).collect();
        let resolved: HashMap<String, IpAddr> = futures_util::stream::iter(hosts)
            .map(|host| {
                let routes = routes.clone();
                async move {
                    let ip = geo::resolve(&host, &routes).await;
                    (host, ip)
                }
            })
            .buffer_unordered(8)
            .filter_map(|(host, ip)| async move { ip.map(|ip| (host, ip)) })
            .collect()
            .await;
        let ips: Vec<IpAddr> = resolved
            .values()
            .copied()
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let codes = match tokio::task::spawn_blocking(move || geo::lookup(&db, &ips)).await {
            Ok(Ok(codes)) => codes,
            Ok(Err(e)) => {
                self.log_app(LogLevel::Warn, format!("GeoIP lookup failed: {e:#}"));
                return;
            }
            Err(_) => return,
        };
        // Nodes whose server address can't place them get an exit check instead.
        let unsure: Vec<String> = self.with(|s| {
            let mut unsure = Vec::new();
            for (tag, host) in &pending {
                let ip = resolved.get(host);
                match (ip, ip.and_then(|ip| codes.get(ip))) {
                    _ if s
                        .exit_checked
                        .get(tag)
                        .is_some_and(|(_, at)| at.elapsed() < EXIT_REUSE) => {}
                    (Some(ip), Some(code)) if !geo::needs_exit_check(ip) => {
                        s.countries.insert(
                            tag.clone(),
                            geo::Country {
                                code: code.clone(),
                                origin: geo::Origin::Ip(*ip),
                            },
                        );
                    }
                    _ => unsure.push(tag.clone()),
                }
            }
            unsure
        });
        self.emit(Event::Proxies);
        self.check_exits(unsure).await;
        // A region filter may now match different nodes.
        let regional = !self.settings().auto_region.is_empty()
            || self.with(|s| {
                s.providers
                    .iter()
                    .any(|p| p.own_group && p.pick.is_some() && !p.region.is_empty())
                    || s.custom_groups
                        .iter()
                        .any(|g| g.own_group && g.pick.is_some() && !g.region.is_empty())
            });
        if regional {
            self.wake_auto.notify_one();
        }
    }

    /// Asks an IP service through each node (via the hidden probe pool)
    /// where its traffic leaves. Needs the core running; answers are reused for 6 h.
    async fn check_exits(self: &Arc<Self>, tags: Vec<String>) {
        let port = self.with(|s| s.settings.probe_port);
        if tags.is_empty() || port == 0 || !self.status().is_running() {
            return;
        }
        let api = self.api();
        futures_util::stream::iter(tags)
            .for_each_concurrent(4, |tag| {
                let (this, api) = (self.clone(), api.clone());
                async move {
                    let cached = this.with(|s| {
                        s.exit_checked
                            .get(&tag)
                            .filter(|(_, at)| at.elapsed() < EXIT_REUSE)
                            .map(|(c, _)| c.clone())
                    });
                    let country = match cached {
                        Some(c) => Some(c),
                        None => {
                            if !this.status().is_running() {
                                return;
                            }
                            let Some(lease) = this.probe_pool.acquire().await else {
                                return;
                            };
                            if api.select(&lease.tag(), &tag).await.is_err() {
                                return;
                            }
                            geo::exit_country(&lease.proxy_url(port))
                                .await
                                .map(|(ip, code)| geo::Country {
                                    code,
                                    origin: geo::Origin::Exit(ip),
                                })
                        }
                    };
                    if let Some(c) = country {
                        this.with(|s| {
                            s.exit_checked
                                .insert(tag.clone(), (c.clone(), Instant::now()));
                            s.countries.insert(tag, c);
                        });
                        this.emit(Event::Proxies);
                    }
                }
            })
            .await;
    }

    /// Downloads the GeoIP database when missing or older than 30 days; a
    /// stale copy is still used when the download fails.
    async fn ensure_geoip_db(&self, path: &Path) -> Result<()> {
        let age = std::fs::metadata(path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok());
        if age.is_some_and(|a| a < Duration::from_secs(30 * 86400)) {
            return Ok(());
        }
        let mut last = anyhow!("no source");
        for url in geo::DB_URLS {
            match self.download_with(url, Duration::from_secs(300)).await {
                Ok(bytes) if geo::is_database(&bytes) => {
                    if let Some(dir) = path.parent() {
                        std::fs::create_dir_all(dir)?;
                    }
                    let tmp = path.with_extension("tmp");
                    std::fs::write(&tmp, &bytes)?;
                    std::fs::rename(&tmp, path)?;
                    self.log_app(LogLevel::Info, "GeoIP database updated");
                    return Ok(());
                }
                Ok(_) => last = anyhow!("{url}: not a GeoIP database"),
                Err(e) => last = e.context(url.to_string()),
            }
        }
        if age.is_some() { Ok(()) } else { Err(last) }
    }

    async fn fetch_provider(&self, p: &RuleProvider) -> Result<rules::Converted> {
        let data = if p.is_remote() {
            self.download(p.source.trim()).await?
        } else {
            std::fs::read(p.source.trim()).with_context(|| format!("read {}", p.source.trim()))?
        };
        rules::convert_rules(&p.source, p.format, &data).map_err(|e| anyhow!(e))
    }

    /// Returns how many providers were updated successfully.
    async fn update_providers(self: &Arc<Self>, ids: Vec<String>, quiet: bool) -> usize {
        let mut ok = 0;
        let before = self.current_config_json();
        let dir = self.rules_dir();
        let _ = std::fs::create_dir_all(&dir);
        for id in ids {
            let Some(p) = self.with(|s| s.providers.iter().find(|x| x.id == id).cloned()) else {
                continue;
            };
            if !self.with(|s| s.updating.insert(id.clone())) {
                continue;
            }
            self.emit(Event::RuleProviders);
            let now = now_unix();
            let result = self.fetch_provider(&p).await.and_then(|conv| {
                let _save = crate::lock(&self.list_save);
                self.with(|s| -> Result<()> {
                    let mut next = s.providers.clone();
                    let x = next
                        .iter_mut()
                        .find(|x| x.id == id)
                        .context("rule provider removed")?;
                    anyhow::ensure!(
                        x.source == p.source && x.format == p.format,
                        "rule provider changed during download"
                    );
                    let old = crate::config::provider_file(&dir, x);
                    x.last_attempt = Some(now);
                    x.stored = Some(conv.format);
                    x.last_update = Some(now);
                    x.last_error = None;
                    x.rule_count = conv.rule_count;
                    let path =
                        crate::config::provider_file(&dir, x).context("missing rule-set format")?;
                    self.store.save_rule_providers(&next)?;
                    if let Err(e) = crate::store::write_atomic(&path, &conv.bytes) {
                        self.store
                            .save_rule_providers(&s.providers)
                            .with_context(|| format!("restore rule provider index after {e:#}"))?;
                        return Err(e);
                    }
                    s.providers = next;
                    if let Some(old) = old.filter(|old| *old != path) {
                        let _ = std::fs::remove_file(old);
                    }
                    Ok(())
                })?;
                Ok(conv)
            });
            let name = p.name.clone();
            match result {
                Ok(conv) => {
                    if conv.skipped > 0 {
                        self.log_app(
                            LogLevel::Warn,
                            format!("{name}: skipped {} rules sing-box cannot use", conv.skipped),
                        );
                    }
                    self.log_app(
                        LogLevel::Info,
                        format!("rule-set {name}: {} rules", conv.rule_count),
                    );
                    ok += 1;
                    if !quiet {
                        self.notice(
                            NoticeKind::Success,
                            Msg::new("notice.rules_updated")
                                .arg(&name)
                                .arg(conv.rule_count),
                        );
                    }
                }
                Err(e) => {
                    let msg = format!("{e:#}");
                    self.with(|s| {
                        if let Some(x) = s.providers.iter_mut().find(|x| x.id == id) {
                            x.last_attempt = Some(now);
                            x.last_error = Some(msg.clone());
                        }
                    });
                    self.save_providers();
                    self.log_app(LogLevel::Error, format!("rule-set {name}: {msg}"));
                    if !quiet {
                        self.notice(
                            NoticeKind::Error,
                            Msg::new("notice.rules_failed").arg(&name).arg(&msg),
                        );
                    }
                }
            }
            self.with(|s| s.updating.remove(&id));
            self.emit(Event::RuleProviders);
        }
        // A changed file of an existing local rule-set is picked up by sing-box
        // itself; only a different configuration needs a reload.
        if self.current_config_json() != before {
            self.request_reload();
        }
        ok
    }

    fn current_config_json(&self) -> Value {
        let settings = self.settings();
        let version = self.core_version().unwrap_or(CoreVersion::MIN_SUPPORTED);
        self.render_config(&settings, version).config
    }

    /// Reloads the core once changes settle: a burst (toggling several
    /// subscriptions, updates finishing together) costs one reload, and none
    /// when the config ends up as it was. Every reload drops all connections.
    fn request_reload(self: &Arc<Self>) {
        let ticket = self.reload_ticket.fetch_add(1, Ordering::SeqCst) + 1;
        let this = self.clone();
        self.rt.spawn(async move {
            tokio::time::sleep(RELOAD_DEBOUNCE).await;
            if this.reload_ticket.load(Ordering::SeqCst) == ticket {
                this.reload_if_config_changed().await;
            }
        });
    }

    async fn reload_if_config_changed(self: &Arc<Self>) {
        // The mode is switched live through the API, so the start-up default
        // in the file may differ without the core needing a reload.
        let comparable = |mut v: Value| {
            if let Some(api) = v
                .pointer_mut("/experimental/clash_api")
                .and_then(Value::as_object_mut)
            {
                api.remove("default_mode");
            }
            v
        };
        // Rendering is cheap; compare against the config the core runs with.
        let running = std::fs::read(self.store.paths.config_file())
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .map(comparable);
        if running != Some(comparable(self.current_config_json())) {
            self.reload_if_running().await;
        }
    }

    async fn reload_if_running(self: &Arc<Self>) {
        if self.status().is_running() {
            let _ = self.restart_async().await;
        }
    }

    // -------------------------------------------------------------- proxies

    pub fn refresh_proxies(self: &Arc<Self>) {
        let this = self.clone();
        self.rt.spawn(async move {
            let _ = this.refresh_proxies_async().await;
        });
    }

    async fn refresh_proxies_async(self: &Arc<Self>) -> Result<()> {
        if !self.status().is_running() {
            return Ok(());
        }
        let proxies = self.api().proxies().await?;
        self.with(|s| {
            let meta = &s.meta;
            let groups = meta
                .groups
                .iter()
                .filter_map(|g| proxies.get(g))
                .map(|p| ProxyGroup {
                    name: p.name.clone(),
                    // Auto (and a rule-set group set to pick) is a selector for
                    // sing-box, but BoxPilot picks for it.
                    kind: if p.name == crate::config::TAG_AUTO
                        || meta.rule_groups.get(&p.name).is_some_and(|id| {
                            s.providers.iter().any(|x| x.id == *id && x.pick.is_some())
                        })
                        || meta.custom_rule_groups.get(&p.name).is_some_and(|id| {
                            s.custom_groups
                                .iter()
                                .any(|x| x.id == *id && x.pick.is_some())
                        }) {
                        "URLTest".to_string()
                    } else {
                        p.kind.clone()
                    },
                    now: p.now.clone().unwrap_or_default(),
                    members: p
                        .all
                        .iter()
                        .flatten()
                        .map(|m| ProxyMember {
                            name: m.clone(),
                            protocol: meta
                                .types
                                .get(m)
                                .cloned()
                                .or_else(|| proxies.get(m).map(|x| x.kind.to_ascii_lowercase()))
                                .unwrap_or_default(),
                            is_group: meta.groups.contains(m),
                        })
                        .collect(),
                })
                .collect();
            s.groups = groups;
            for (name, p) in &proxies {
                if let Some(d) = p.last_delay().filter(|d| *d > 0) {
                    s.delays.entry(name.clone()).or_insert(Some(d));
                }
            }
        });
        self.emit(Event::Proxies);
        self.watch_current_exit();
        Ok(())
    }

    /// Checks where the node in use really leaves, once per node it switches to
    /// (cached for hours), so the country shown for it is the measured one.
    fn watch_current_exit(self: &Arc<Self>) {
        let tag = self.with(|s| {
            let leaf = current_node(&s.groups)?;
            if s.exit_watched.as_deref() == Some(leaf.as_str()) {
                return None;
            }
            s.exit_watched = Some(leaf.clone());
            Some(leaf)
        });
        if let Some(tag) = tag {
            let this = self.clone();
            self.rt
                .spawn(async move { this.check_exits(vec![tag]).await });
        }
    }

    pub fn select_proxy(self: &Arc<Self>, group: &str, name: &str) {
        let this = self.clone();
        let (group, name) = (group.to_string(), name.to_string());
        // Optimistic update so the UI reacts instantly.
        self.with(|s| {
            if let Some(g) = s.groups.iter_mut().find(|g| g.name == group) {
                g.now = name.clone();
            }
        });
        self.emit(Event::Proxies);
        self.rt.spawn(async move {
            if let Err(e) = this.api().select(&group, &name).await {
                this.notice(
                    NoticeKind::Error,
                    Msg::new("notice.select_failed")
                        .arg(&name)
                        .arg(format!("{e:#}")),
                );
            }
            let _ = this.refresh_proxies_async().await;
        });
    }

    /// Measures latency of the given outbounds concurrently.
    pub fn test_delays(self: &Arc<Self>, names: Vec<String>) {
        if !self.status().is_running() {
            self.notice(NoticeKind::Warning, Msg::new("notice.start_core_first"));
            return;
        }
        let this = self.clone();
        self.rt.spawn(async move {
            this.measure_delays(names).await;
            let _ = this.refresh_proxies_async().await;
        });
    }

    /// URL-test latency through the core, 32 at a time; the badges show
    /// "testing" and fill in as results arrive.
    async fn measure_delays(&self, names: Vec<String>) {
        let names: Vec<String> = self.with(|s| {
            names
                .into_iter()
                .filter(|n| s.testing.insert(n.clone()))
                .collect()
        });
        if names.is_empty() {
            return;
        }
        self.emit(Event::Delays);
        let api = self.api();
        let url = self.settings().urltest_url;
        futures_util::stream::iter(names)
            .for_each_concurrent(32, |name| {
                let (api, url) = (api.clone(), url.clone());
                async move {
                    let d = api.delay(&name, &url, DELAY_TIMEOUT_MS).await.ok();
                    self.with(|s| {
                        s.testing.remove(&name);
                        s.delays.insert(name, d);
                    });
                    self.emit(Event::Delays);
                }
            })
            .await;
    }

    // ----------------------------------------------------------------- core

    pub async fn refresh_core_version(&self) {
        let core = self.core_path();
        let detected = if let Some(host) = &self.host {
            let v = host.version();
            Some((v, v.to_string()))
        } else if core.is_file() {
            process::detect_version_full(&core).await.ok()
        } else {
            None
        };
        self.with(|s| {
            s.core_version = detected.as_ref().map(|(v, _)| *v);
            s.core_version_full = detected.map(|(_, full)| full);
        });
        self.emit(Event::CoreInfo);
    }

    fn set_download(&self, d: CoreDownloadState) {
        self.with(|s| s.download = d);
        self.emit(Event::CoreDownload);
    }

    fn download_routes(&self) -> Vec<Route> {
        if self.status().is_running() {
            vec![Route::Proxy(self.mixed_proxy_url()), Route::Direct]
        } else {
            vec![Route::Direct]
        }
    }

    async fn find_release(&self) -> Result<(Release, Route)> {
        let prerelease = self.settings().core_prerelease;
        let mut last = anyhow!("no route");
        for route in self.download_routes() {
            let client = fetch::client(&route, Duration::from_secs(20), "BoxPilot")?;
            match core_download::latest_release(&client, prerelease).await {
                Ok(r) => return Ok((r, route)),
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    /// Looks up the newest sing-box release on GitHub.
    pub fn check_core_update(self: &Arc<Self>) {
        let this = self.clone();
        self.rt.spawn(async move {
            let Ok(_guard) = this.core_install.try_lock() else {
                return;
            };
            this.set_download(CoreDownloadState::Checking);
            this.refresh_core_version().await;
            match this.find_release().await {
                Ok((r, _)) => {
                    let installed = this.core_version_display();
                    let state = match installed.as_deref() {
                        Some(inst) => {
                            let up_to_date = match CoreVersion::compare_semver(inst, &r.version) {
                                Some(ord) => ord != std::cmp::Ordering::Less,
                                None => inst.eq_ignore_ascii_case(&r.version),
                            };
                            if up_to_date {
                                CoreDownloadState::UpToDate(inst.to_string())
                            } else {
                                CoreDownloadState::Available(r.version.clone())
                            }
                        }
                        None => CoreDownloadState::Available(r.version.clone()),
                    };
                    this.with(|s| s.latest_release = Some(r));
                    this.set_download(state);
                }
                Err(e) => this.set_download(CoreDownloadState::Failed(format!("{e:#}"))),
            }
        });
    }

    /// Downloads and installs the newest core (restarting the running one).
    pub fn install_core(self: &Arc<Self>) {
        let this = self.clone();
        self.rt.spawn(async move {
            let Ok(_guard) = this.core_install.try_lock() else {
                return;
            };
            if let Err(e) = this.install_core_async().await {
                let msg = format!("{e:#}");
                this.log_app(LogLevel::Error, format!("core download failed: {msg}"));
                this.set_download(CoreDownloadState::Failed(msg.clone()));
                this.notice(
                    NoticeKind::Error,
                    Msg::new("notice.core_download_failed").arg(&msg),
                );
            }
        });
    }

    async fn install_core_async(self: &Arc<Self>) -> Result<()> {
        anyhow::ensure!(self.host.is_none(), "the embedded core cannot be replaced");
        self.set_download(CoreDownloadState::Checking);
        let (release, route) = self.find_release().await?;
        let mirror = self.settings().github_mirror;
        let client = fetch::client(&route, Duration::from_secs(600), "BoxPilot")?;
        self.log_app(
            LogLevel::Info,
            format!("downloading {} via {}", release.asset_name, route.label()),
        );
        let mut last_emit = Instant::now();
        let data = core_download::download_to_file(&client, &release, &mirror, |done, total| {
            if last_emit.elapsed() > Duration::from_millis(100) || done == total {
                last_emit = Instant::now();
                self.set_download(CoreDownloadState::Downloading { done, total });
            }
        })
        .await?;
        self.set_download(CoreDownloadState::Installing);
        let dest = self.paths().core_dir.clone();
        let stage_dir = dest.clone();
        let name = release.asset_name.clone();
        let staged = tokio::task::spawn_blocking(move || {
            core_download::stage_archive(&name, data, &stage_dir)
        })
        .await??;
        let candidate = staged.path().join(core_download::transaction::BINARY);
        let (version, full) = process::detect_version_full(&candidate).await?;
        anyhow::ensure!(
            full == release.version.trim_start_matches('v'),
            "downloaded core reports {full}, expected {}",
            release.version
        );
        anyhow::ensure!(
            version >= CoreVersion::MIN_SUPPORTED,
            "unsupported downloaded core {full}"
        );
        let mut slot = self.proc.lock().await;
        let was_running = slot.is_some();
        let old_path = self.settings().core_path;
        let tx = core_download::transaction::Transaction::prepare(&dest, staged.path(), &old_path)?;
        let start_new = was_running || (self.settings().auto_start_core && self.total_nodes() > 0);
        if was_running {
            self.stop_locked(&mut slot, true).await;
        }
        let result = async {
            tx.replace(staged.path())?;
            if start_new {
                let installed = self.paths().default_core_path();
                self.start_with_core(&mut slot, Some((&installed, version)))
                    .await?;
            }
            let _commit = crate::lock(&self.settings_commit);
            let mut settings = self.settings();
            anyhow::ensure!(
                settings.core_path == old_path,
                "core selection changed during installation"
            );
            if !old_path.is_empty() {
                settings.core_path.clear();
                self.store.save_settings(&settings)?;
                self.with(|s| s.settings.core_path.clear());
            }
            tx.commit()
        }
        .await;
        if let Err(err) = result {
            if slot.is_some() {
                self.stop_locked(&mut slot, false).await;
            }
            tx.rollback(|previous| self.restore_core_selection(previous))
                .with_context(|| {
                    format!("install failed ({err:#}); could not restore previous core")
                })?;
            self.refresh_core_version().await;
            if was_running {
                self.start_locked(&mut slot).await.with_context(|| {
                    format!(
                        "install failed ({err:#}); previous core restored but could not restart"
                    )
                })?;
            }
            return Err(err);
        }
        self.with(|s| {
            s.core_version = Some(version);
            s.core_version_full = Some(full.clone());
        });
        self.emit(Event::CoreInfo);
        self.emit(Event::Settings);
        self.set_download(CoreDownloadState::UpToDate(full.clone()));
        self.notice(
            NoticeKind::Success,
            Msg::new("notice.core_installed").arg(&full),
        );
        Ok(())
    }

    fn restore_core_selection(&self, previous: &str) -> Result<()> {
        if previous.is_empty() {
            return Ok(());
        }
        let _commit = crate::lock(&self.settings_commit);
        let mut settings = self.settings();
        if settings.core_path.is_empty() {
            settings.core_path = previous.into();
            self.store.save_settings(&settings)?;
            self.with(|s| s.settings.core_path = previous.into());
            self.emit(Event::Settings);
        }
        Ok(())
    }
}

fn same_subscription_request(a: &Subscription, b: &Subscription) -> bool {
    a.url == b.url
        && a.user_agent == b.user_agent
        && a.update_via == b.update_via
        && a.include == b.include
        && a.exclude == b.exclude
}

fn subscription_routes(via: UpdateVia, running: bool, proxy: Route) -> Result<Vec<Route>> {
    match (via, running) {
        (UpdateVia::Proxy, false) => {
            bail!("subscription requires the proxy; start the core to refresh")
        }
        (UpdateVia::Proxy, true) => Ok(vec![proxy]),
        (UpdateVia::Auto, true) => Ok(vec![proxy, Route::Direct]),
        _ => Ok(vec![Route::Direct]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(name: &str, now: &str) -> ProxyGroup {
        ProxyGroup {
            name: name.into(),
            kind: "Selector".into(),
            now: now.into(),
            members: Vec::new(),
        }
    }

    #[tokio::test]
    async fn exclusions_are_durable_and_scoped_to_the_automatic_group() {
        let dir = tempfile::tempdir().unwrap();
        let open = || {
            Engine::with_paths(Handle::current(), Paths::at(dir.path().to_owned()))
                .unwrap()
                .0
        };
        let members = vec![
            "US-local".to_string(),
            "US-other".to_string(),
            "JP".to_string(),
        ];
        let install = |engine: &Engine, tag: &str| {
            engine.with(|st| {
                st.meta.rule_groups.insert(tag.into(), "stable-id".into());
                st.providers = vec![RuleProvider {
                    id: "stable-id".into(),
                    region: "US".into(),
                    pick: Some(AutoStrategy::Bandwidth),
                    ..Default::default()
                }];
                let mut g = group(tag, &members[0]);
                for name in &members {
                    g.members.push(ProxyMember {
                        name: name.clone(),
                        protocol: "ss".into(),
                        is_group: false,
                    });
                    st.countries.insert(
                        name.clone(),
                        geo::Country {
                            code: name[..2].into(),
                            origin: geo::Origin::Name,
                        },
                    );
                }
                for (name, is_group) in [("direct", false), ("Proxy", true)] {
                    g.members.push(ProxyMember {
                        name: name.into(),
                        protocol: String::new(),
                        is_group,
                    });
                }
                st.groups = vec![g];
            })
        };
        let engine = open();
        install(&engine, "AI");
        let old = engine.with(|st| st.picker("AI").unwrap());
        assert!(!engine.set_auto_excluded("AI", "Proxy", true));
        assert!(!engine.set_auto_excluded("AI", "direct", true));
        assert!(engine.set_auto_excluded("AI", &members[0], true));
        assert!(!engine.picker_current(&old));
        drop(engine);

        let engine = open();
        install(&engine, "Renamed");
        let pick = || engine.with(|st| st.picker("Renamed").unwrap());
        assert_eq!(engine.auto_candidates(&members, &pick()), ["US-other"]);
        assert_eq!(
            engine.country_counts_for("Renamed"),
            [("JP".to_owned(), 1), ("US".to_owned(), 1)]
        );
        let global = engine.with(|st| st.picker(crate::config::TAG_AUTO).unwrap());
        assert_eq!(engine.auto_candidates(&members, &global), members);
        assert!(engine.set_auto_excluded("Renamed", &members[1], true));
        // The region is now empty. Fallback must still respect both exclusions.
        assert_eq!(engine.auto_candidates(&members, &pick()), ["JP"]);
        assert!(!engine.set_auto_excluded("Renamed", "JP", true));
        assert!(engine.auto_candidates(&members[..2], &pick()).is_empty());
        engine.with(|st| st.providers[0].pick = None);
        assert!(engine.auto_exclusions("Renamed").is_none());
        engine.with(|st| st.providers[0].pick = Some(AutoStrategy::Ordered));
        assert!(engine.set_auto_excluded("Renamed", &members[0], false));
        assert_eq!(engine.auto_candidates(&members, &pick()), ["US-local"]);
        assert!(engine.set_auto_excluded("Renamed", &members[1], false));
        assert!(engine.store.load_settings().auto_excluded.is_empty());
    }

    #[tokio::test]
    async fn bandwidth_picker_leaves_excluded_node_before_any_probes() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let dir = tempfile::tempdir().unwrap();
        let (engine, _rx) =
            Engine::with_paths(Handle::current(), Paths::at(dir.path().into())).unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        engine.with(|s| {
            s.status = CoreStatus::Running;
            s.settings.clash_api_port = listener.local_addr().unwrap().port();
            s.settings
                .auto_excluded
                .insert("rule:test".into(), BTreeSet::from(["local".into()]));
            s.meta.rule_groups.insert("AI".into(), "test".into());
            s.providers = vec![RuleProvider {
                id: "test".into(),
                pick: Some(AutoStrategy::Bandwidth),
                ..Default::default()
            }];
        });
        let task = tokio::spawn(engine.auto_loop());
        tokio::time::timeout(Duration::from_secs(5), async {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = [0; 1024];
            let len = stream.read(&mut request).await.unwrap();
            assert!(request[..len].starts_with(b"GET /proxies "));
            let body = r#"{"proxies":{"Auto":{"type":"Selector","name":"Auto","all":["local","other"]},"AI":{"type":"Selector","name":"AI","now":"local"}}}"#;
            stream.write_all(format!("HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut n = 0;
            while !request[..n].ends_with(b"}") {
                let read = stream.read(&mut request[n..]).await.unwrap();
                assert!(read > 0);
                n += read;
            }
            let (headers, json) = std::str::from_utf8(&request[..n]).unwrap().split_once("\r\n\r\n").unwrap();
            assert!(headers.starts_with("PUT /proxies/AI "));
            assert_eq!(serde_json::from_str::<Value>(json).unwrap()["name"], "other");
            task.abort();
        }).await.unwrap();
    }

    #[test]
    fn proxy_only_subscriptions_never_fall_back_to_direct() {
        let proxy = Route::Proxy("http://localhost:7890".into());
        assert!(subscription_routes(UpdateVia::Proxy, false, proxy.clone()).is_err());
        assert_eq!(
            subscription_routes(UpdateVia::Proxy, true, proxy.clone()).unwrap(),
            [proxy.clone()]
        );
        assert_eq!(
            subscription_routes(UpdateVia::Auto, true, proxy.clone()).unwrap(),
            [proxy.clone(), Route::Direct]
        );
        assert_eq!(
            subscription_routes(UpdateVia::Auto, false, proxy).unwrap(),
            [Route::Direct]
        );
    }

    #[test]
    fn subscription_diagnostics_hide_credentials_and_back_off_after_failure() {
        let mut sub = Subscription {
            url: "https://alice:secret@example.com/sub/token?k=secret".into(),
            ..Default::default()
        };
        assert_eq!(sub.source_host(), "example.com");
        assert_eq!(
            crate::model::redact_urls(
                "failed: GET https://user:pw@example.com/token?k=abc timed out"
            ),
            "failed: GET [URL] timed out"
        );
        sub.name = sub.url.clone();
        assert_eq!(sub.display_name(), "example.com");
        sub.url = "not-a-url-secret".into();
        assert_eq!(sub.source_host(), "subscription");
        let skipped = parse_subscription("vless://sensitive-token@invalid")
            .unwrap()
            .skipped;
        assert!(!skipped.is_empty());
        assert!(!skipped.join(" ").contains("sensitive-token"));
        let sub = Subscription {
            url: "https://example.com".into(),
            last_update: Some(100),
            last_attempt: Some(100_000),
            last_error: Some("proxy unavailable".into()),
            ..Default::default()
        };
        assert!(sub.next_due().unwrap() > 100_000);
    }

    #[tokio::test]
    async fn stale_refresh_cannot_recreate_deleted_or_edited_nodes() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        for delete in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let (engine, _rx) =
                Engine::with_paths(Handle::current(), Paths::at(dir.path().into())).unwrap();
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let sub = Subscription {
                id: "active".into(),
                url: format!("http://{}", listener.local_addr().unwrap()),
                update_via: UpdateVia::Direct,
                ..Default::default()
            };
            engine.with(|s| s.subs.push(sub.clone()));
            let worker = engine.clone();
            let refresh = tokio::spawn(async move { worker.update_one("active", true).await });
            let (mut conn, _) = tokio::time::timeout(Duration::from_secs(10), listener.accept())
                .await
                .unwrap()
                .unwrap();
            let mut request = [0; 512];
            conn.read(&mut request).await.unwrap();
            if delete {
                engine.remove_subscription("active");
            } else {
                engine
                    .save_subscription(
                        Subscription {
                            url: "https://example.com/new".into(),
                            update_via: UpdateVia::Proxy,
                            ..sub
                        },
                        None,
                    )
                    .unwrap();
            }
            let body = "socks5://127.0.0.1:1#stale";
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            conn.write_all(response.as_bytes()).await.unwrap();
            assert!(
                !tokio::time::timeout(Duration::from_secs(10), refresh)
                    .await
                    .unwrap()
                    .unwrap()
            );
            assert!(engine.nodes("active").is_empty());
            assert!(engine.store.load_raw("active").is_none());
            if !delete {
                assert!(
                    engine
                        .subscription("active")
                        .unwrap()
                        .last_error
                        .unwrap()
                        .contains("proxy")
                );
            }
        }
    }

    #[tokio::test]
    async fn failed_subscription_commit_keeps_active_nodes_and_last_update() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let dir = tempfile::tempdir().unwrap();
        let (engine, _rx) =
            Engine::with_paths(Handle::current(), Paths::at(dir.path().into())).unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let old = "socks5://127.0.0.1:1#previous";
        let id = engine
            .add_subscription(Subscription::default(), Some(old.into()))
            .unwrap();
        engine.with(|s| {
            let sub = &mut s.subs[0];
            sub.url = format!("http://{}", listener.local_addr().unwrap());
            sub.last_update = Some(123);
        });
        let subs = &engine.paths().subs_dir;
        let backup = dir.path().join("saved-subs");
        std::fs::rename(subs, &backup).unwrap();
        std::fs::write(subs, b"directory unavailable").unwrap();
        let response = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = [0; 512];
            stream.read(&mut request).await.unwrap();
            let body = "socks5://127.0.0.1:2#new";
            stream
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                )
                .await
                .unwrap();
        });
        assert!(!engine.update_one(&id, false).await);
        response.await.unwrap();
        let sub = engine.subscription(&id).unwrap();
        assert!(sub.last_error.is_some());
        assert_eq!(sub.last_update, Some(123));
        assert_eq!(engine.nodes(&id)[0].name, "previous");
        std::fs::remove_file(subs).unwrap();
        std::fs::rename(backup, subs).unwrap();
        assert_eq!(engine.store.load_raw(&id).as_deref(), Some(old));
    }

    #[tokio::test]
    async fn unwritable_indexes_prevent_subscription_and_rule_commits() {
        let dir = tempfile::tempdir().unwrap();
        let (engine, mut rx) =
            Engine::with_paths(Handle::current(), Paths::at(dir.path().into())).unwrap();
        let old = "socks5://127.0.0.1:1#previous";
        let id = engine
            .add_subscription(Subscription::default(), Some(old.into()))
            .unwrap();
        let mut sub = engine.subscription(&id).unwrap();
        let index = engine.paths().subs_file();
        std::fs::rename(&index, index.with_extension("backup")).unwrap();
        std::fs::create_dir(&index).unwrap();
        let raw = "socks5://127.0.0.1:2#new";
        let fetched = fetch::Fetched {
            body: raw.into(),
            ..Default::default()
        };
        let nodes = engine.process_content(&sub, raw).unwrap();
        assert!(!engine.finish_subscription_update(&sub, Ok((fetched, nodes)), false));
        sub.name = "edited".into();
        assert!(engine.save_subscription(sub, None).is_err());
        std::fs::remove_dir(&index).unwrap();
        std::fs::rename(index.with_extension("backup"), &index).unwrap();
        assert_eq!(engine.store.load_raw(&id).as_deref(), Some(old));
        assert_eq!(engine.nodes(&id)[0].name, "previous");

        let source = dir.path().join("updates.list");
        std::fs::write(&source, "DOMAIN-SUFFIX,example.org").unwrap();
        let p = RuleProvider {
            id: "p".into(),
            source: source.to_str().unwrap().into(),
            ..Default::default()
        };
        engine.with(|s| s.providers.push(p.clone()));
        std::fs::create_dir(engine.paths().rules_file()).unwrap();
        assert_eq!(engine.update_providers(vec![p.id.clone()], false).await, 0);
        assert!(engine.rule_providers()[0].stored.is_none());
        assert!(engine.try_save_rule_provider(p).is_err());
        while let Ok(event) = rx.try_recv() {
            assert!(!matches!(event, Event::Notice(NoticeKind::Success, _)));
        }
    }

    #[tokio::test]
    async fn failed_rule_conversion_write_keeps_previous_rule_file() {
        let dir = tempfile::tempdir().unwrap();
        let (engine, _rx) =
            Engine::with_paths(Handle::current(), Paths::at(dir.path().into())).unwrap();
        let source = dir.path().join("rule.srs");
        std::fs::write(&source, b"SRS body").unwrap();
        let p = RuleProvider {
            id: "provider".into(),
            source: source.to_str().unwrap().into(),
            stored: Some(rules::RuleFormat::SingBoxSource),
            ..Default::default()
        };
        let rules_dir = engine.rules_dir();
        std::fs::create_dir_all(&rules_dir).unwrap();
        let old = crate::config::provider_file(&rules_dir, &p).unwrap();
        std::fs::write(&old, "previous").unwrap();
        std::fs::create_dir(old.with_extension("srs")).unwrap();
        engine.with(|s| s.providers.push(p));
        assert_eq!(
            engine
                .update_providers(vec!["provider".into()], false)
                .await,
            0
        );
        assert_eq!(std::fs::read(old).unwrap(), b"previous");
        assert!(engine.rule_providers()[0].last_error.is_some());
    }

    #[test]
    fn current_node_follows_groups() {
        let groups = [group("Proxy", "Auto"), group("Auto", "HK 01")];
        assert_eq!(current_node(&groups).as_deref(), Some("HK 01"));
        assert_eq!(
            current_node(&[group("Proxy", "JP 02")]).as_deref(),
            Some("JP 02")
        );
    }

    #[test]
    fn current_node_skips_builtins_and_unresolved_groups() {
        assert_eq!(current_node(&[group("Proxy", "direct")]), None);
        assert_eq!(
            current_node(&[group("Proxy", "Auto"), group("Auto", "")]),
            None
        );
        assert_eq!(current_node(&[]), None);
        // A loop stops instead of spinning, and is not a node.
        assert_eq!(
            current_node(&[group("Proxy", "A"), group("A", "Proxy")]),
            None
        );
    }

    #[test]
    fn rule_profiles_preserve_custom_and_manual_rules() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let dir = std::env::temp_dir().join(format!("bp-eng-rules-{}", new_id()));
        let (engine, _rx) =
            Engine::with_paths(rt.handle().clone(), Paths::at(dir.clone())).unwrap();

        // Add a structured custom rule and a manual (non-preset) rule-set.
        assert!(
            engine
                .add_structured_custom_rule(
                    rules::CustomRuleKind::DomainSuffix,
                    "https://sub.corp.test/login",
                    "direct"
                )
                .unwrap()
        );
        engine.save_rule_provider(RuleProvider {
            name: "Manual Corp".into(),
            source: "https://example.com/corp.list".into(),
            target: "direct".into(),
            ..Default::default()
        });

        // Apply Daily profile -> preset providers appear, custom rule & manual provider stay intact.
        engine.apply_rule_profile(rules::RuleProfile::Daily);
        assert_eq!(
            engine.active_rule_profile(),
            Some(rules::RuleProfile::Daily)
        );
        assert!(engine.has_service_preset("ai"));
        assert!(
            engine
                .rule_providers()
                .iter()
                .any(|p| p.name == "Manual Corp")
        );
        let custom = engine.custom_rules_parsed();
        assert_eq!(custom.len(), 1);
        assert_eq!(custom[0].value, "corp.test");
        assert!(custom[0].enabled);

        // Switch to DirectFirst -> old presets swapped, final_direct toggled, custom & manual preserved.
        engine.apply_rule_profile(rules::RuleProfile::DirectFirst);
        assert_eq!(
            engine.active_rule_profile(),
            Some(rules::RuleProfile::DirectFirst)
        );
        assert!(engine.settings().final_direct);
        assert!(!engine.settings().bypass_cn);
        assert!(engine.has_service_preset("overseas"));
        assert!(
            engine
                .rule_providers()
                .iter()
                .any(|p| p.name == "Manual Corp")
        );
        assert_eq!(engine.custom_rules_parsed().len(), 1);

        // Toggle custom rule disabled & back, then remove.
        let line = engine.custom_rules_parsed()[0].line_index;
        engine.set_custom_rule_enabled(line, false).unwrap();
        assert!(!engine.custom_rules_parsed()[0].enabled);
        let disk = std::fs::read_to_string(engine.custom_rules_file().unwrap()).unwrap();
        assert!(disk.contains("#!disabled DOMAIN-SUFFIX,corp.test,direct"));
        engine.remove_custom_rule(line).unwrap();
        assert!(engine.custom_rules_parsed().is_empty());

        // Cancel speed test clears any pending testing flags cleanly.
        engine.with(|s| {
            s.speed_testing.insert("Node-1".into());
        });
        assert!(engine.any_speed_testing());
        engine.cancel_speed_test();
        assert!(!engine.any_speed_testing());

        drop(engine);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn custom_rule_groups_crud_move_and_pick() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let dir = std::env::temp_dir().join(format!("bp-eng-cg-{}", new_id()));
        let (engine, _rx) =
            Engine::with_paths(rt.handle().clone(), Paths::at(dir.clone())).unwrap();

        let gid = engine
            .create_custom_rule_group("My AI".into(), "proxy".into(), true)
            .unwrap();
        assert_eq!(engine.custom_rule_groups().len(), 1);
        assert!(
            engine
                .create_custom_rule_group("my ai".into(), "proxy".into(), true)
                .is_err()
        );

        // Add rule ungrouped and another directly into My AI.
        engine
            .add_structured_custom_rule_in_group(
                rules::CustomRuleKind::DomainSuffix,
                "top.test",
                "direct",
                None,
            )
            .unwrap();
        engine
            .add_structured_custom_rule_in_group(
                rules::CustomRuleKind::DomainSuffix,
                "claude.ai",
                "proxy",
                Some(&gid),
            )
            .unwrap();

        let parsed = engine.custom_rules_parsed();
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].group, None);
        assert_eq!(parsed[1].group.as_deref(), Some("My AI"));

        // Drag/move top.test into My AI -> inherits group target.
        engine
            .move_custom_rule_to_group(parsed[0].line_index, Some(&gid))
            .unwrap();
        let parsed = engine.custom_rules_parsed();
        assert!(parsed.iter().all(|r| r.group.as_deref() == Some("My AI")));

        // Rename My AI -> Work AI, set pick strategy + region.
        engine
            .rename_custom_rule_group(&gid, "Work AI".into())
            .unwrap();
        engine.set_custom_rule_group_pick(&gid, Some(AutoStrategy::Quickest), "JP");
        assert_eq!(engine.custom_rule_groups()[0].name, "Work AI");
        assert_eq!(engine.custom_rule_groups()[0].region, "JP");
        assert!(
            engine
                .custom_rules_parsed()
                .iter()
                .all(|r| r.group.as_deref() == Some("Work AI"))
        );

        // Match tester hits CustomGroup layer.
        let m = engine.test_rule_match("claude.ai").unwrap();
        assert_eq!(
            m.layer,
            rules::RuleMatchLayer::CustomGroup {
                id: gid.clone(),
                name: "Work AI".into()
            }
        );
        assert_eq!(m.target, "Work AI");

        // Deleting the group rescues all rules back to Ungrouped cleanly.
        engine.remove_custom_rule_group(&gid);
        assert!(engine.custom_rule_groups().is_empty());
        let after = engine.custom_rules_parsed();
        assert_eq!(after.len(), 2);
        assert!(
            after
                .iter()
                .all(|r| r.group.is_none() && r.target == "proxy")
        );

        drop(engine);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod persistence_tests;
