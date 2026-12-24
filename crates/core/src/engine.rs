//! The engine owns network state and runs its jobs on Tokio. Clients read
//! snapshots and react to [`Event`]s. Desktop preferences and app updates
//! belong to the desktop crate.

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
    BuildInput, BuiltConfig, CoreVersion, NodeGroup, RuleSetSpec, build_config_with_countries,
    rule_set_file,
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

mod auto;
mod configuration;
mod core_install;
mod countries;
mod custom_rules;
mod downloads;
mod lifecycle;
mod platform;
#[cfg(windows)]
pub mod privacy;
mod probes;
mod proxies;
mod routing;
mod rule_providers;
mod settings;
mod subscriptions;

/// Status carries a machine-readable reason. Localized UI actions must not depend on log text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreFailure {
    Missing,
    TunPermission,
    Other(String),
}

impl CoreFailure {
    fn from_error(error: &anyhow::Error) -> Self {
        error
            .downcast_ref::<Self>()
            .cloned()
            .unwrap_or_else(|| Self::Other(format!("{error:#}")))
    }
}

impl std::fmt::Display for CoreFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Missing => "sing-box core is not installed",
            Self::TunPermission => "TUN mode requires administrator rights",
            Self::Other(message) => message,
        })
    }
}

impl std::error::Error for CoreFailure {}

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
    Failed(CoreFailure),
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

/// A group BoxPilot picks the node for.
#[derive(PartialEq, Eq)]
struct Picker {
    tag: String,
    key: String,
    strategy: AutoStrategy,
    region: String,
    excluded: BTreeSet<String>,
    allowed: Option<Vec<String>>,
}

impl State {
    fn picker(&self, tag: &str) -> Option<Picker> {
        let (key, strategy, region) = if tag == crate::config::TAG_AUTO {
            (
                "auto".into(),
                self.settings.auto_strategy,
                &self.settings.auto_region,
            )
        } else if let Some(id) = self.meta.priority_groups.get(tag) {
            let route = self.settings.routing.rules.iter().find(|r| r.id == *id)?;
            (route.key(), route.strategy, &String::new())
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
            allowed: self.meta.restricted_members.get(tag).cloned(),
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
    priority_groups: HashMap<String, String>,
    restricted_members: HashMap<String, Vec<String>>,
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
    isolated: bool,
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
        Self::build(rt, paths, None, false)
    }

    /// An engine whose core runs inside the platform (see [`CoreHost`]).
    pub fn with_host(
        rt: Handle,
        paths: Paths,
        host: Arc<dyn CoreHost>,
    ) -> Result<(Arc<Self>, mpsc::UnboundedReceiver<Event>)> {
        Self::build(rt, paths, Some(host), false)
    }

    /// A local-only instance that never owns the machine's proxy, TUN or login settings.
    pub fn isolated(
        rt: Handle,
        paths: Paths,
    ) -> Result<(Arc<Self>, mpsc::UnboundedReceiver<Event>)> {
        Self::build(rt, paths, None, true)
    }

    pub fn is_isolated(&self) -> bool {
        self.isolated
    }

    fn build(
        rt: Handle,
        paths: Paths,
        host: Option<Arc<dyn CoreHost>>,
        isolated: bool,
    ) -> Result<(Arc<Self>, mpsc::UnboundedReceiver<Event>)> {
        let store = Store::new(paths)?;
        let mut settings = store.load_settings();
        if isolated {
            // Bind all three together to guarantee distinct loopback ports.
            let bind = |port| {
                std::net::TcpListener::bind(("127.0.0.1", port))
                    .or_else(|_| std::net::TcpListener::bind(("127.0.0.1", 0)))
            };
            // Keep earlier preview ranges available for side-by-side tests.
            let mixed = bind(57892)?;
            let controller = bind(59290)?;
            let probe = bind(59291)?;
            settings.mixed_port = mixed.local_addr()?.port();
            settings.clash_api_port = controller.local_addr()?.port();
            settings.probe_port = probe.local_addr()?.port();
            settings.system_proxy = false;
            settings.tun_enabled = false;
            settings.run_as_admin = false;
            settings.launch_at_login = false;
            settings.clear_proxy_at_login = false;
            settings.allow_lan = false;
            settings.core_path.clear();
        }
        store.recover_group_edit();
        settings.custom_rules = store.load_custom_rules(&settings.custom_rules)?;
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
        let mut providers = store.load_rule_providers();
        providers.sort_by_key(RuleProvider::priority_class);
        let custom_groups = store.load_custom_rule_groups();
        let (tx, rx) = mpsc::unbounded_channel();
        let engine = Arc::new(Self {
            #[cfg(windows)]
            app_guards: Default::default(),
            rt,
            store,
            isolated,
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
            bail!(CoreFailure::Missing);
        }
        let result = tokio::task::spawn_blocking(move || sys::grant_tun_privilege(&core)).await?;
        self.granted(result)
    }

    /// Linux, after [`sys::GrantError::PasswordRequired`]: the same grant through `sudo`
    /// with the password the user typed.
    #[cfg(all(unix, not(target_os = "macos")))]
    pub async fn grant_tun_privilege_with_password(&self, password: String) -> Result<()> {
        let core = self.core_path();
        if !core.is_file() {
            bail!(CoreFailure::Missing);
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
            Err(e)
                if e.downcast_ref::<sys::GrantError>()
                    == Some(&sys::GrantError::PasswordRequired) =>
            {
                self.log_app(
                    LogLevel::Info,
                    "no polkit agent answered; asking for the password for sudo",
                )
            }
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

    pub fn log_app(&self, level: LogLevel, msg: impl Into<String>) {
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
mod persistence_tests;
#[cfg(test)]
mod tests;
