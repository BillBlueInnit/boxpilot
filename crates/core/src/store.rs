//! On-disk persistence: settings, subscriptions and converted nodes.

use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::model::{Node, Settings, Subscription};

pub const APP_NAME: &str = "BoxPilot";

/// `%APPDATA%` on Windows, `~/Library/Application Support` on macOS and
/// `$XDG_CONFIG_HOME` (or `~/.config`) on Linux.
fn config_home() -> PathBuf {
    let home = || std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(home)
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
        let portable = exe_dir.as_ref().map(|d| d.join("data")).filter(|d| d.is_dir());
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
    fn restrict_existing_credentials(&self) -> Result<()> {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

        fn restrict(path: &Path) -> Result<()> {
            let meta = match std::fs::symlink_metadata(path) {
                Ok(meta) => meta,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                Err(e) => return Err(e.into()),
            };
            if meta.is_file() && meta.permissions().mode() & 0o077 != 0 {
                let file = std::fs::OpenOptions::new().read(true)
                    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(path)?;
                file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
            }
            Ok(())
        }

        for path in [
            self.settings_file(), self.subs_file(), self.rules_file(), self.config_file(),
            self.root.join("settings.broken.json"), self.root.join("boxpilot.log"),
        ] {
            restrict(&path).with_context(|| format!("protect {}", path.display()))?;
        }
        for entry in std::fs::read_dir(&self.subs_dir)? {
            let path = entry?.path();
            if matches!(path.extension().and_then(|e| e.to_str()), Some("raw" | "json" | "cache" | "tmp")) {
                restrict(&path).with_context(|| format!("protect {}", path.display()))?;
            }
        }
        Ok(())
    }

    pub fn default_core_path(&self) -> PathBuf {
        self.core_dir.join(if cfg!(windows) { "sing-box.exe" } else { "sing-box" })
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
    tmp.write_all(bytes).with_context(|| format!("write {}", path.display()))?;
    let tmp = tmp.into_temp_path();
    // Windows can deny simultaneous replacements of the same destination.
    #[cfg(windows)]
    let _guard = {
        static REPLACE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        REPLACE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    };
    tmp.persist(path)
        .map_err(|err| err.error)
        .with_context(|| format!("replace {}", path.display()))?;
    Ok(())
}

fn write_json<T: Serialize + ?Sized>(path: &Path, value: &T) -> Result<()> {
    write_atomic(path, &serde_json::to_vec_pretty(value)?)
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(
            serde_json::from_slice(&bytes).with_context(|| format!("parse {}", path.display()))?,
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("read {}", path.display())),
    }
}

#[derive(Clone)]
pub struct Store {
    pub paths: Paths,
    /// Set by a reset: nothing may write the deleted files back.
    frozen: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl Store {
    pub fn new(paths: Paths) -> Result<Self> {
        paths.ensure()?;
        #[cfg(unix)]
        paths.restrict_existing_credentials()?;
        Ok(Self { paths, frozen: Default::default() })
    }

    /// Stops all further saves (the app is about to restart after a reset).
    pub fn freeze(&self) {
        self.frozen.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    fn frozen(&self) -> bool {
        self.frozen.load(std::sync::atomic::Ordering::SeqCst)
    }

    pub fn load_settings(&self) -> Settings {
        match read_json::<Settings>(&self.paths.settings_file()) {
            Ok(Some(s)) => s,
            Ok(None) => Settings::default(),
            Err(e) => {
                log::error!("settings unreadable, using defaults: {e:#}");
                if let Ok(bytes) = std::fs::read(self.paths.settings_file()) {
                    let _ = write_atomic(&self.paths.root.join("settings.broken.json"), &bytes);
                }
                Settings::default()
            }
        }
    }

    pub fn save_settings(&self, s: &Settings) -> Result<()> {
        if self.frozen() {
            return Ok(());
        }
        write_json(&self.paths.settings_file(), s)
    }

    pub fn load_rule_providers(&self) -> Vec<crate::rules::RuleProvider> {
        read_json(&self.paths.rules_file())
            .unwrap_or_else(|e| {
                log::error!("rule providers unreadable: {e:#}");
                None
            })
            .unwrap_or_default()
    }

    pub fn save_rule_providers(&self, providers: &[crate::rules::RuleProvider]) -> Result<()> {
        if self.frozen() {
            return Ok(());
        }
        write_json(&self.paths.rules_file(), providers)
    }

    pub fn load_custom_rule_groups(&self) -> Vec<crate::rules::CustomRuleGroup> {
        read_json(&self.paths.custom_rule_groups_file())
            .unwrap_or_else(|e| {
                log::error!("custom rule groups unreadable: {e:#}");
                None
            })
            .unwrap_or_default()
    }

    pub fn save_custom_rule_groups(&self, groups: &[crate::rules::CustomRuleGroup]) -> Result<()> {
        if self.frozen() {
            return Ok(());
        }
        write_json(&self.paths.custom_rule_groups_file(), groups)
    }

    pub fn load_subscriptions(&self) -> Vec<Subscription> {
        read_json(&self.paths.subs_file())
            .unwrap_or_else(|e| {
                log::error!("subscriptions unreadable: {e:#}");
                None
            })
            .unwrap_or_default()
    }

    pub fn save_subscriptions(&self, subs: &[Subscription]) -> Result<()> {
        if self.frozen() {
            return Ok(());
        }
        write_json(&self.paths.subs_file(), subs)
    }

    pub fn load_nodes(&self, id: &str) -> Vec<Node> {
        #[derive(Deserialize)]
        struct Cached { nodes: Vec<Node> }
        read_json::<Cached>(&self.paths.cache_file(id))
            .and_then(|cache| match cache {
                Some(c) => Ok(Some(c.nodes)),
                None => read_json(&self.paths.nodes_file(id)),
            })
            .unwrap_or_else(|e| {
                log::error!("nodes for {id} unreadable: {e:#}");
                None
            })
            .unwrap_or_default()
    }

    pub fn save_nodes(&self, id: &str, nodes: &[Node]) -> Result<()> {
        if self.frozen() {
            return Ok(());
        }
        if self.paths.cache_file(id).exists() {
            let raw = self.read_raw(id)?.context("missing subscription body")?;
            return self.save_content(id, &raw, nodes);
        }
        write_json(&self.paths.nodes_file(id), nodes)
    }

    pub fn delete_nodes(&self, id: &str) {
        let _ = std::fs::remove_file(self.paths.cache_file(id));
        let _ = std::fs::remove_file(self.paths.nodes_file(id));
        let _ = std::fs::remove_file(self.paths.raw_file(id));
    }

    /// The last downloaded subscription body, kept so filters can be re-applied offline.
    pub fn save_raw(&self, id: &str, content: &str) -> Result<()> {
        if self.frozen() {
            return Ok(());
        }
        #[derive(Deserialize)]
        struct Cached { nodes: Vec<Node> }
        if let Some(cache) = read_json::<Cached>(&self.paths.cache_file(id))? {
            return self.save_content(id, content, &cache.nodes);
        }
        write_atomic(&self.paths.raw_file(id), content.as_bytes())
    }

    pub fn load_raw(&self, id: &str) -> Option<String> {
        self.read_raw(id).ok().flatten()
    }

    pub(crate) fn read_raw(&self, id: &str) -> Result<Option<String>> {
        #[derive(Deserialize)]
        struct Cached { raw: String }
        if let Some(cache) = read_json::<Cached>(&self.paths.cache_file(id))? {
            return Ok(Some(cache.raw));
        }
        match std::fs::read_to_string(self.paths.raw_file(id)) {
            Ok(raw) => Ok(Some(raw)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// A single rename commits the body and the nodes derived from it together.
    pub(crate) fn save_content(&self, id: &str, raw: &str, nodes: &[Node]) -> Result<()> {
        #[derive(Serialize)]
        struct Cached<'a> { raw: &'a str, nodes: &'a [Node] }
        if self.frozen() {
            return Ok(());
        }
        write_atomic(&self.paths.cache_file(id), &serde_json::to_vec(&Cached { raw, nodes })?)?;
        // Older versions kept these in separate files. Migrate only after commit.
        let _ = std::fs::remove_file(self.paths.raw_file(id));
        let _ = std::fs::remove_file(self.paths.nodes_file(id));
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
        assert_eq!(other.metadata().unwrap().permissions().mode() & 0o777, 0o644);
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
