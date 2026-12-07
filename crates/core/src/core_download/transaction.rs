//! The recovery directory is published before replacing any installed files.
//! Its presence on the next launch means an installation did not commit.
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

const PENDING: &str = ".boxpilot-core-rollback";
pub(crate) const BINARY: &str = if cfg!(windows) {
    "sing-box.exe"
} else {
    "sing-box"
};

fn files() -> &'static [&'static str] {
    if cfg!(windows) {
        &[BINARY, "wintun.dll"]
    } else {
        &[BINARY]
    }
}

// Hard links preserve the previous inode (including Linux file capabilities).
fn backup(source: &Path, dest: &Path) -> Result<()> {
    #[cfg(unix)]
    fs::hard_link(source, dest)?;
    #[cfg(not(unix))]
    fs::hard_link(source, dest).or_else(|_| fs::copy(source, dest).map(|_| ()))?;
    Ok(())
}

pub(crate) struct Transaction {
    dest: PathBuf,
}

impl Transaction {
    pub(crate) fn prepare(dest: &Path, staged: &Path, original_core_path: &str) -> Result<Self> {
        anyhow::ensure!(staged.join(BINARY).is_file(), "missing staged {BINARY}");
        let saved = tempfile::tempdir_in(dest)?;
        fs::write(
            saved.path().join("core-path.json"),
            serde_json::to_vec(original_core_path)?,
        )?;
        for &name in files() {
            if !staged.join(name).try_exists()? {
                continue;
            }
            let target = dest.join(name);
            if target.try_exists()? {
                anyhow::ensure!(target.is_file(), "invalid existing core file {name}");
                backup(&target, &saved.path().join(name))
                    .with_context(|| format!("back up {}", target.display()))?;
            } else {
                fs::write(saved.path().join(format!("{name}.absent")), b"")?;
            }
        }
        let pending = dest.join(PENDING);
        anyhow::ensure!(
            !pending.try_exists()?,
            "unfinished core installation requires recovery"
        );
        fs::rename(saved.path(), &pending).context("publish core rollback information")?;
        Ok(Self { dest: dest.into() })
    }

    pub(crate) fn replace(&self, staged: &Path) -> Result<()> {
        for &name in files() {
            let source = staged.join(name);
            if source.try_exists()? {
                fs::rename(source, self.dest.join(name))
                    .with_context(|| format!("install {name}"))?;
            }
        }
        Ok(())
    }

    pub(crate) fn commit(&self) -> Result<()> {
        // Retire the entire journal before cleaning its members.
        let cleanup = tempfile::tempdir_in(&self.dest)?;
        fs::rename(self.dest.join(PENDING), cleanup.path().join("retired"))?;
        Ok(())
    }

    pub(crate) fn rollback(
        &self,
        restore_selection: impl FnOnce(&str) -> Result<()>,
    ) -> Result<()> {
        let pending = self.dest.join(PENDING);
        let scratch = tempfile::tempdir_in(&self.dest)?;
        for &name in files() {
            let old = pending.join(name);
            let target = self.dest.join(name);
            if old.try_exists()? {
                let replacement = scratch.path().join(name);
                backup(&old, &replacement)?;
                fs::rename(replacement, &target)
                    .with_context(|| format!("restore {}", target.display()))?;
            } else if pending.join(format!("{name}.absent")).try_exists()? {
                match fs::remove_file(&target) {
                    Err(e) if e.kind() == ErrorKind::NotFound => {}
                    result => result?,
                }
            }
        }
        let selection: String = serde_json::from_slice(&fs::read(pending.join("core-path.json"))?)?;
        restore_selection(&selection)?;
        self.commit()
    }
}

pub(crate) fn recover(
    dest: &Path,
    restore_selection: impl FnOnce(&str) -> Result<()>,
) -> Result<()> {
    if dest.join(PENDING).try_exists()? {
        Transaction { dest: dest.into() }.rollback(restore_selection)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_install_recovers_previous_binary_and_removes_new_files() {
        for existing in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let staged = tempfile::tempdir_in(dir.path()).unwrap();
            if existing {
                fs::write(dir.path().join(BINARY), b"previous").unwrap();
            }
            for &name in files() {
                fs::write(staged.path().join(name), b"candidate").unwrap();
            }
            let tx = Transaction::prepare(dir.path(), staged.path(), "custom").unwrap();
            tx.replace(staged.path()).unwrap();
            recover(dir.path(), |s| {
                assert_eq!(s, "custom");
                Ok(())
            })
            .unwrap();
            recover(dir.path(), |_| panic!("already recovered")).unwrap();
            if existing {
                assert_eq!(fs::read(dir.path().join(BINARY)).unwrap(), b"previous");
            } else {
                assert!(!dir.path().join(BINARY).exists());
            }
            if cfg!(windows) {
                assert!(!dir.path().join("wintun.dll").exists());
            }
        }
    }

    #[test]
    fn commit_keeps_new_binary_on_next_start() {
        let dir = tempfile::tempdir().unwrap();
        let staged = tempfile::tempdir_in(dir.path()).unwrap();
        fs::write(staged.path().join(BINARY), b"candidate").unwrap();
        let tx = Transaction::prepare(dir.path(), staged.path(), "").unwrap();
        tx.replace(staged.path()).unwrap();
        tx.commit().unwrap();
        recover(dir.path(), |_| panic!("committed")).unwrap();
        assert_eq!(fs::read(dir.path().join(BINARY)).unwrap(), b"candidate");
    }
}
