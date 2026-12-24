//! On-disk persistence: settings, subscriptions and converted nodes.

mod group_edit;
mod recovery;

use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::model::{Node, Settings, Subscription};

pub const APP_NAME: &str = "BoxPilot";

/// `%APPDATA%` on Windows, `~/Library/Application Support` on macOS and
/// `$XDG_CONFIG_HOME` (or `~/.config`) on Linux.
fn config_home() -> PathBuf {
    let home = || {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
    };
    if cfg!(windows) {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(home)
    } else if cfg!(target_os = "macos") {
        home().join("Library").join("Application Support")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home().join(".config"))
    }
}

#[derive(Debug, Clone)]
pub struct Paths {
    pub root: PathBuf,
    pub core_dir: PathBuf,
    pub run_dir: PathBuf,
    pub subs_dir: PathBuf,
}

impl Paths {
    /// Portable mode when a `data` folder sits next to the executable,
    /// otherwise `%APPDATA%\BoxPilot`.
    pub fn detect() -> Self {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        let portable = exe_dir
            .as_ref()
            .map(|d| d.join("data"))
            .filter(|d| d.is_dir());
        let root = portable.unwrap_or_else(|| config_home().join(APP_NAME));
        Self::at(root)
    }

    pub fn at(root: PathBuf) -> Self {
        // sing-box changes its working directory to run_dir before opening the config.
        let root = std::path::absolute(&root).unwrap_or(root);
        Self {
            core_dir: root.join("core"),
            run_dir: root.join("run"),
            subs_dir: root.join("subs"),
            root,
        }
    }

    pub fn ensure(&self) -> Result<()> {
        for d in [&self.root, &self.core_dir, &self.run_dir, &self.subs_dir] {
            std::fs::create_dir_all(d).with_context(|| format!("create {}", d.display()))?;
        }
        Ok(())
    }

    #[cfg(unix)]
    fn restrict_existing_credentials(&self, recovery: &recovery::Recovery) -> Result<()> {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

        fn restrict(path: &Path) -> Result<()> {
            let meta = match std::fs::symlink_metadata(path) {
                Ok(meta) => meta,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                Err(e) => return Err(e.into()),
            };
            if meta.is_file() && meta.permissions().mode() & 0o077 != 0 {
                let file = std::fs::OpenOptions::new()
                    .read(true)
                    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                    .open(path)?;
                file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
            }
            Ok(())
        }

        let protect = |path: &Path| {
            if let Err(error) = restrict(path) {
                let _ = recovery.block(path, format!("could not protect private file: {error:#}"));
            }
        };
        for path in [
            self.settings_file(),
            self.subs_file(),
            self.rules_file(),
            self.config_file(),
            self.root.join("settings.broken.json"),
            self.root.join("boxpilot.log"),
        ] {
            protect(&path);
        }
        for entry in std::fs::read_dir(&self.subs_dir)? {
            let path = entry?.path();
            if matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("raw" | "json" | "cache" | "tmp")
            ) {
                protect(&path);
            }
        }
        Ok(())
    }

    pub fn default_core_path(&self) -> PathBuf {
        self.core_dir.join(if cfg!(windows) {
            "sing-box.exe"
        } else {
            "sing-box"
        })
    }

    pub fn config_file(&self) -> PathBuf {
        self.run_dir.join("config.json")
    }

    pub fn settings_file(&self) -> PathBuf {
        self.root.join("settings.json")
    }

    pub fn rules_file(&self) -> PathBuf {
        self.root.join("rule_providers.json")
    }

    pub fn custom_rule_groups_file(&self) -> PathBuf {
        self.root.join("custom_rule_groups.json")
    }

    /// The custom rules, one `TYPE,VALUE,TARGET` per line.
    pub fn custom_rules_file(&self) -> PathBuf {
        self.root.join("CustomRule.list")
    }

    /// Converted rule-sets and the cached geosite / geoip files.
    pub fn rules_dir(&self) -> PathBuf {
        self.run_dir.join("rules")
    }

    pub fn subs_file(&self) -> PathBuf {
        self.root.join("subscriptions.json")
    }

    fn cache_file(&self, id: &str) -> PathBuf {
        self.subs_dir.join(format!("{id}.cache"))
    }

    fn nodes_file(&self, id: &str) -> PathBuf {
        self.subs_dir.join(format!("{id}.json"))
    }

    fn raw_file(&self, id: &str) -> PathBuf {
        self.subs_dir.join(format!("{id}.raw"))
    }
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let dir = path.parent().context("missing destination directory")?;
    let mut tmp = tempfile::Builder::new()
        .prefix(".boxpilot-")
        .tempfile_in(dir)
        .with_context(|| format!("create temporary file for {}", path.display()))?;
    tmp.write_all(bytes)
        .with_context(|| format!("write {}", path.display()))?;
    let tmp = tmp.into_temp_path();
    // Windows can deny simultaneous replacements of the same destination.
    #[cfg(windows)]
    let _guard = {
        static REPLACE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        crate::lock(&REPLACE)
    };
    tmp.persist(path)
        .map_err(|err| err.error)
        .with_context(|| format!("replace {}", path.display()))?;
    Ok(())
}

fn write_json<T: Serialize + ?Sized>(path: &Path, value: &T) -> Result<()> {
    write_atomic(path, &serde_json::to_vec_pretty(value)?)
}

#[derive(Deserialize)]
#[serde(try_from = "Vec<Subscription>")]
struct SubscriptionIndex(Vec<Subscription>);

impl TryFrom<Vec<Subscription>> for SubscriptionIndex {
    type Error = String;

    fn try_from(subs: Vec<Subscription>) -> std::result::Result<Self, Self::Error> {
        let mut ids = HashSet::new();
        let mut generations = HashSet::new();
        for sub in &subs {
            if !safe_id(&sub.id)
                || !ids.insert(sub.id.to_ascii_lowercase())
                || sub.cache_generation.is_some_and(|g| !generations.insert(g))
            {
                return Err("invalid or duplicate subscription id or cache reference".into());
            }
        }
        Ok(Self(subs))
    }
}

fn safe_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

#[derive(Deserialize, Serialize)]
struct Cached {
    raw: String,
    nodes: Vec<Node>,
}

#[derive(Clone)]
pub struct Store {
    pub paths: Paths,
    recovery: std::sync::Arc<recovery::Recovery>,
    #[cfg(test)]
    pub(crate) index_write_hook: std::sync::Arc<std::sync::Mutex<Option<Box<dyn Fn(bool) + Send>>>>,
    state_poisoned: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// Set by a reset: nothing may write the deleted files back.
    frozen: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl Store {
    pub fn new(paths: Paths) -> Result<Self> {
        paths.ensure()?;
        let recovery = std::sync::Arc::new(recovery::Recovery::default());
        #[cfg(unix)]
        paths.restrict_existing_credentials(&recovery)?;
        Ok(Self {
            paths,
            frozen: Default::default(),
            recovery,
            state_poisoned: Default::default(),
            #[cfg(test)]
            index_write_hook: Default::default(),
        })
    }

    /// Stops all further saves (the app is about to restart after a reset).
    pub fn freeze(&self) {
        self.frozen.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    fn frozen(&self) -> bool {
        self.frozen.load(std::sync::atomic::Ordering::SeqCst)
    }

    pub(crate) fn require_write(&self, path: &Path) -> Result<()> {
        anyhow::ensure!(!self.frozen(), "store is closed for reset");
        anyhow::ensure!(
            !self
                .state_poisoned
                .load(std::sync::atomic::Ordering::Acquire),
            "state recovery required; restart BoxPilot before saving"
        );
        self.recovery.check(path)
    }

    pub(crate) fn block_subscription_writes(&self) {
        let _ = self.recovery.block(
            &self.paths.subs_file(),
            "subscription writer interrupted; restart to reload the committed index".into(),
        );
    }

    pub(crate) fn block_state_writes(&self) {
        self.state_poisoned
            .store(true, std::sync::atomic::Ordering::Release);
    }

    pub(crate) fn recovery_messages(&self) -> Vec<String> {
        self.recovery.messages()
    }

    pub(crate) fn protected(&self, path: &Path) -> bool {
        self.recovery.check(path).is_err()
    }

    fn load<T: DeserializeOwned + Default>(&self, path: &Path) -> T {
        self.recovery.read(path).ok().flatten().unwrap_or_default()
    }

    fn save<T: Serialize + ?Sized>(&self, path: &Path, data: &T) -> Result<()> {
        self.require_write(path)?;
        write_json(path, data)
    }

    /// Migrate only an absent list. An unreadable file may contain newer edits.
    pub(crate) fn load_custom_rules(&self, legacy: &str) -> Result<String> {
        let path = self.paths.custom_rules_file();
        match std::fs::read_to_string(&path) {
            Ok(text) => Ok(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if !legacy.trim().is_empty() {
                    self.save_custom_rules(legacy)?;
                }
                Ok(legacy.to_owned())
            }
            Err(e) => {
                let _ = self
                    .recovery
                    .block(&path, format!("cannot read custom rules: {e}"));
                Ok(String::new())
            }
        }
    }

    pub(crate) fn save_custom_rules(&self, text: &str) -> Result<()> {
        let path = self.paths.custom_rules_file();
        self.require_write(&path)?;
        write_atomic(&path, text.as_bytes())
    }

    pub fn load_settings(&self) -> Settings {
        self.load(&self.paths.settings_file())
    }

    pub fn save_settings(&self, s: &Settings) -> Result<()> {
        self.save(&self.paths.settings_file(), s)
    }

    pub fn load_rule_providers(&self) -> Vec<crate::rules::RuleProvider> {
        self.load(&self.paths.rules_file())
    }

    pub fn save_rule_providers(&self, providers: &[crate::rules::RuleProvider]) -> Result<()> {
        self.save(&self.paths.rules_file(), providers)
    }

    pub fn load_custom_rule_groups(&self) -> Vec<crate::rules::CustomRuleGroup> {
        self.load(&self.paths.custom_rule_groups_file())
    }

    pub fn save_custom_rule_groups(&self, groups: &[crate::rules::CustomRuleGroup]) -> Result<()> {
        self.save(&self.paths.custom_rule_groups_file(), groups)
    }

    pub fn load_subscriptions(&self) -> Vec<Subscription> {
        self.recovery
            .read::<SubscriptionIndex>(&self.paths.subs_file())
            .ok()
            .flatten()
            .map(|index| index.0)
            .unwrap_or_default()
    }

    pub fn save_subscriptions(&self, subs: &[Subscription]) -> Result<()> {
        #[cfg(test)]
        if let Some(hook) = crate::lock(&self.index_write_hook).as_ref() {
            hook(false);
        }
        self.save(&self.paths.subs_file(), subs)?;
        #[cfg(test)]
        if let Some(hook) = crate::lock(&self.index_write_hook).as_ref() {
            hook(true);
        }
        Ok(())
    }

    pub(crate) fn generation_path(&self, generation: u64) -> PathBuf {
        self.paths
            .subs_dir
            .join(format!(".bp-{generation:016x}.cache"))
    }

    pub(crate) fn check_subscription(&self, sub: &Subscription) -> Result<()> {
        self.require_write(&self.paths.subs_file())?;
        anyhow::ensure!(safe_id(&sub.id), "invalid subscription id");
        if let Some(generation) = sub.cache_generation {
            return self.recovery.check(&self.generation_path(generation));
        }
        self.recovery.check(&self.paths.cache_file(&sub.id))?;
        self.recovery.check(&self.paths.nodes_file(&sub.id))?;
        self.recovery.check(&self.paths.raw_file(&sub.id))
    }

    fn cached(&self, sub: &Subscription) -> Result<Option<Cached>> {
        anyhow::ensure!(safe_id(&sub.id), "invalid subscription id");
        if let Some(generation) = sub.cache_generation {
            let path = self.generation_path(generation);
            let cache = self.recovery.read(&path)?.ok_or_else(|| {
                self.recovery
                    .block(&path, "referenced cache is missing".into())
            })?;
            return Ok(Some(cache));
        }
        self.recovery.read(&self.paths.cache_file(&sub.id))
    }

    pub(crate) fn subscription_nodes(&self, sub: &Subscription) -> Result<Vec<Node>> {
        self.check_subscription(sub)?;
        if let Some(cache) = self.cached(sub)? {
            return Ok(cache.nodes);
        }
        let path = self.paths.nodes_file(&sub.id);
        match self.recovery.read(&path)? {
            Some(nodes) => Ok(nodes),
            None if sub.node_count == 0 => Ok(Vec::new()),
            None => Err(self
                .recovery
                .block(&path, "referenced nodes are missing".into())),
        }
    }

    fn indexed(&self, id: &str) -> Result<Subscription> {
        anyhow::ensure!(safe_id(id), "invalid subscription id");
        let subs: Option<SubscriptionIndex> = self.recovery.read(&self.paths.subs_file())?;
        Ok(subs
            .and_then(|s| s.0.into_iter().find(|s| s.id == id))
            .unwrap_or_else(|| Subscription {
                id: id.into(),
                ..Default::default()
            }))
    }

    pub fn load_nodes(&self, id: &str) -> Vec<Node> {
        self.indexed(id)
            .and_then(|s| self.subscription_nodes(&s))
            .unwrap_or_default()
    }

    pub fn load_raw(&self, id: &str) -> Option<String> {
        self.indexed(id)
            .and_then(|s| self.read_body(&s))
            .ok()
            .flatten()
    }

    pub(crate) fn read_body(&self, sub: &Subscription) -> Result<Option<String>> {
        self.check_subscription(sub)?;
        if let Some(cache) = self.cached(sub)? {
            return Ok(Some(cache.raw));
        }
        let path = self.paths.raw_file(&sub.id);
        match std::fs::read_to_string(&path) {
            Ok(raw) => Ok(Some(raw)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(self.recovery.block(&path, e.to_string())),
        }
    }

    /// A staged generation is invisible until the index names it.
    pub(crate) fn stage_content(
        &self,
        sub: &Subscription,
        raw: &str,
        nodes: &[Node],
    ) -> Result<u64> {
        self.check_subscription(sub)?;
        #[derive(Serialize)]
        struct Content<'a> {
            raw: &'a str,
            nodes: &'a [Node],
        }
        let mut tmp = tempfile::NamedTempFile::new_in(&self.paths.subs_dir)?;
        let mut writer = std::io::BufWriter::new(tmp.as_file_mut());
        serde_json::to_writer(&mut writer, &Content { raw, nodes })?;
        writer.flush()?;
        drop(writer);
        let generation = rand::random();
        tmp.persist_noclobber(self.generation_path(generation))?;
        Ok(generation)
    }

    pub(crate) fn discard_generation(&self, generation: u64) {
        self.remove_cache_file(&self.generation_path(generation));
    }

    pub(crate) fn retire(&self, sub: &Subscription) {
        if let Some(generation) = sub.cache_generation {
            self.remove_cache_file(&self.generation_path(generation));
        } else if safe_id(&sub.id) {
            for path in [
                self.paths.cache_file(&sub.id),
                self.paths.nodes_file(&sub.id),
                self.paths.raw_file(&sub.id),
            ] {
                self.remove_cache_file(&path);
            }
        }
    }

    fn remove_cache_file(&self, path: &Path) {
        if let Err(e) = std::fs::remove_file(path)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            log::warn!("could not retire cache {}: {e}", path.display());
        }
    }

    // Reclaim only our generation files, after loading a healthy index.
    pub(crate) fn collect_generations(&self, subs: &[Subscription]) {
        if !self.paths.subs_file().is_file() || self.protected(&self.paths.subs_file()) {
            return;
        }
        let live: HashSet<_> = subs.iter().filter_map(|s| s.cache_generation).collect();
        if let Ok(files) = std::fs::read_dir(&self.paths.subs_dir) {
            for file in files.flatten() {
                let name = file.file_name();
                let Some(hex) = name
                    .to_str()
                    .and_then(|s| s.strip_prefix(".bp-"))
                    .and_then(|s| s.strip_suffix(".cache"))
                else {
                    continue;
                };
                if hex.len() == 16 && u64::from_str_radix(hex, 16).is_ok_and(|g| !live.contains(&g))
                {
                    self.remove_cache_file(&file.path());
                }
            }
        }
    }

    // Legacy standalone cache writers. An indexed generation can only be replaced
    // together with its index through Engine.
    fn legacy_writer(&self, id: &str) -> Result<Subscription> {
        let sub = self.indexed(id)?;
        self.check_subscription(&sub)?;
        anyhow::ensure!(
            sub.cache_generation.is_none(),
            "use a subscription transaction to update this cache"
        );
        Ok(sub)
    }

    pub fn save_nodes(&self, id: &str, nodes: &[Node]) -> Result<()> {
        let sub = self.legacy_writer(id)?;
        if let Some(cache) = self.cached(&sub)? {
            return self.save_content(id, &cache.raw, nodes);
        }
        self.save(&self.paths.nodes_file(id), nodes)
    }

    pub fn save_raw(&self, id: &str, raw: &str) -> Result<()> {
        let sub = self.legacy_writer(id)?;
        if let Some(cache) = self.cached(&sub)? {
            return self.save_content(id, raw, &cache.nodes);
        }
        write_atomic(&self.paths.raw_file(id), raw.as_bytes())
    }

    pub fn delete_nodes(&self, id: &str) {
        if let Ok(sub) = self.legacy_writer(id) {
            self.retire(&sub);
        }
    }

    fn save_content(&self, id: &str, raw: &str, nodes: &[Node]) -> Result<()> {
        self.legacy_writer(id)?;
        let cache = Cached {
            raw: raw.into(),
            nodes: nodes.to_vec(),
        };
        self.save(&self.paths.cache_file(id), &cache)?;
        self.remove_cache_file(&self.paths.raw_file(id));
        self.remove_cache_file(&self.paths.nodes_file(id));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Barrier;

    #[test]
    fn cache_replaces_legacy_pair_only_after_commit() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(Paths::at(dir.path().into())).unwrap();
        store.save_raw("sub", "old").unwrap();
        store.save_nodes("sub", &[]).unwrap();
        let cache = store.paths.cache_file("sub");
        std::fs::create_dir(&cache).unwrap();
        assert!(store.save_content("sub", "new", &[]).is_err());
        std::fs::remove_dir(&cache).unwrap();
        assert_eq!(store.load_raw("sub").as_deref(), Some("old"));
        store.save_content("sub", "new", &[]).unwrap();
        assert_eq!(store.load_raw("sub").as_deref(), Some("new"));
        assert!(!store.paths.raw_file("sub").exists());
        assert!(!store.paths.nodes_file("sub").exists());
        store.delete_nodes("sub");
        assert!(!cache.exists());
    }

    #[cfg(unix)]
    #[test]
    fn credentials_are_private_on_write_and_after_upgrade() {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::at(dir.path().into());
        paths.ensure().unwrap();
        let old = paths.raw_file("legacy");
        let other = dir.path().join("other");
        for path in [&old, &other] {
            std::fs::write(path, "legacy").unwrap();
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o644)).unwrap();
        }
        symlink(&other, paths.raw_file("link")).unwrap();
        let store = Store::new(paths).unwrap();
        store.save_content("fresh", "raw", &[]).unwrap();
        for path in [old, store.paths.cache_file("fresh")] {
            assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o600);
        }
        assert_eq!(
            other.metadata().unwrap().permissions().mode() & 0o777,
            0o644
        );
    }

    #[test]
    fn concurrent_writes_publish_complete_files() {
        let dir = tempfile::tempdir().unwrap();
        let start = Barrier::new(4);
        let nodes = dir.path().join("sub.json");
        let raw = dir.path().join("sub.raw");
        std::thread::scope(|scope| {
            for (path, byte) in [(&nodes, 1), (&nodes, 2), (&raw, 3), (&raw, 4)] {
                let start = &start;
                scope.spawn(move || {
                    let payload = vec![byte; 64 * 1024];
                    start.wait();
                    for _ in 0..8 {
                        write_atomic(path, &payload).unwrap();
                    }
                });
            }
        });
        for (path, allowed) in [(nodes, [1, 2]), (raw, [3, 4])] {
            let bytes = std::fs::read(path).unwrap();
            assert_eq!(bytes.len(), 64 * 1024);
            assert!(allowed.contains(&bytes[0]));
            assert!(bytes.iter().all(|&b| b == bytes[0]));
        }
    }

    #[test]
    fn failed_replace_cleans_up_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("occupied");
        std::fs::create_dir(&target).unwrap();
        assert!(write_atomic(&target, b"new data").is_err());
        assert!(target.is_dir());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
