use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{Context, Result, bail};
use serde::de::DeserializeOwned;

/// An unreadable document stays read-only until the user repairs it and restarts.
#[derive(Default)]
pub(super) struct Recovery(Mutex<BTreeMap<PathBuf, String>>);

impl Recovery {
    pub(super) fn messages(&self) -> Vec<String> {
        crate::lock(&self.0).values().cloned().collect()
    }

    pub(super) fn check(&self, path: &Path) -> Result<()> {
        if let Some(reason) = crate::lock(&self.0).get(path) {
            bail!("{reason}");
        }
        Ok(())
    }

    pub(super) fn block(&self, path: &Path, reason: String) -> anyhow::Error {
        let message = format!("{}: {reason}", path.display());
        log::error!("{message}");
        crate::lock(&self.0).insert(path.to_owned(), message.clone());
        anyhow::anyhow!(message)
    }

    pub(super) fn read<T: DeserializeOwned>(&self, path: &Path) -> Result<Option<T>> {
        self.check(path)?;
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(self.block(path, e.to_string())),
        };
        serde_json::from_slice(&bytes).map(Some).map_err(|e| {
            let backup = match preserve(path, &bytes) {
                Ok(copy) => format!("original bytes backed up to {}", copy.display()),
                Err(err) => format!("backup failed ({err:#}); original retained"),
            };
            // A serde type diagnostic can echo a credential from the document.
            self.block(
                path,
                format!(
                    "invalid document at line {}, column {}; {backup}",
                    e.line(),
                    e.column()
                ),
            )
        })
    }
}

fn preserve(path: &Path, bytes: &[u8]) -> Result<PathBuf> {
    let parent = path.parent().context("missing document directory")?;
    for number in 0u64.. {
        let suffix = if number == 0 {
            "broken.json".into()
        } else {
            format!("broken.{number}.json")
        };
        let copy = path.with_extension(suffix);
        match std::fs::read(&copy) {
            Ok(existing) if existing == bytes => return Ok(copy),
            Ok(_) => continue,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
        tmp.write_all(bytes)?;
        match tmp.persist_noclobber(&copy) {
            Ok(_) => return Ok(copy),
            Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.error.into()),
        }
    }
    unreachable!()
}
