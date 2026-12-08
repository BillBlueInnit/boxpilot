//! Downloads the sing-box core from the official GitHub releases.

pub(crate) mod transaction;

use std::fs::File;
use std::io::{Cursor, Read};
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::Deserialize;

const REPO: &str = "SagerNet/sing-box";

#[derive(Debug, Clone)]
pub struct Release {
    pub version: String,
    pub prerelease: bool,
    pub asset_name: String,
    pub download_url: String,
    pub size: u64,
    pub digest: Option<String>,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    prerelease: bool,
    draft: bool,
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    size: u64,
    digest: Option<String>,
}

fn platform_suffix() -> Result<String> {
    let os = match std::env::consts::OS {
        "windows" => "windows",
        "linux" => "linux",
        "macos" => "darwin",
        other => bail!("unsupported OS {other}"),
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        "x86" => "386",
        other => bail!("unsupported architecture {other}"),
    };
    let ext = if os == "windows" { "zip" } else { "tar.gz" };
    Ok(format!("{os}-{arch}.{ext}"))
}

/// Finds the highest-version release (optionally including pre-releases) with a build for this platform.
pub async fn latest_release(client: &reqwest::Client, include_prerelease: bool) -> Result<Release> {
    let suffix = platform_suffix()?;
    let releases: Vec<GhRelease> = client
        .get(format!(
            "https://api.github.com/repos/{REPO}/releases?per_page=30"
        ))
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .context("query GitHub releases")?
        .error_for_status()
        .context("query GitHub releases")?
        .json()
        .await?;
    let mut best: Option<Release> = None;
    for r in releases {
        if r.draft || (r.prerelease && !include_prerelease) {
            continue;
        }
        let version = r.tag_name.trim_start_matches(['v', 'V']).to_string();
        let wanted = format!("sing-box-{version}-{suffix}");
        let Some(a) = r.assets.into_iter().find(|a| a.name == wanted) else {
            continue;
        };
        let candidate = Release {
            version,
            prerelease: r.prerelease,
            asset_name: a.name,
            download_url: a.browser_download_url,
            size: a.size,
            digest: a.digest,
        };
        let replace = match &best {
            None => true,
            Some(cur) => {
                crate::config::CoreVersion::compare_semver(&candidate.version, &cur.version)
                    == Some(std::cmp::Ordering::Greater)
            }
        };
        if replace {
            best = Some(candidate);
        }
    }
    best.ok_or_else(|| anyhow::anyhow!("no sing-box release found for {suffix}"))
}

/// Downloads `release` and reports `(downloaded, total)` while doing so.
pub async fn download(
    client: &reqwest::Client,
    release: &Release,
    mirror_prefix: &str,
    progress: impl FnMut(u64, u64),
) -> Result<Vec<u8>> {
    let mut file = download_to_file(client, release, mirror_prefix, progress).await?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

pub(crate) async fn download_to_file(
    client: &reqwest::Client,
    release: &Release,
    mirror_prefix: &str,
    progress: impl FnMut(u64, u64),
) -> Result<File> {
    let url = if mirror_prefix.trim().is_empty() {
        release.download_url.clone()
    } else {
        format!("{}{}", mirror_prefix.trim(), release.download_url)
    };
    let resp = client
        .get(&url)
        .timeout(std::time::Duration::from_secs(600))
        .send()
        .await
        .map_err(reqwest::Error::without_url)?
        .error_for_status()
        .map_err(reqwest::Error::without_url)?;
    crate::archive::download(resp, release.size, release.digest.as_deref(), progress).await
}

pub(crate) fn stage_archive(
    name: &str,
    file: impl Read + std::io::Seek,
    parent: &Path,
) -> Result<tempfile::TempDir> {
    std::fs::create_dir_all(parent)?;
    let stage = tempfile::Builder::new()
        .prefix(".core-stage-")
        .tempdir_in(parent)?;
    let wanted: &[&str] = if cfg!(windows) {
        &["sing-box.exe", "wintun.dll"]
    } else {
        &["sing-box"]
    };
    crate::archive::extract(file, name, stage.path(), wanted)?;
    Ok(stage)
}

/// Installs a caller-supplied local archive after all selected files have been extracted.
pub fn install_archive(name: &str, archive: &[u8], dest: &Path) -> Result<()> {
    let stage = stage_archive(name, Cursor::new(archive), dest)?;
    let tx = transaction::Transaction::prepare(dest, stage.path(), "")?;
    if let Err(err) = tx.replace(stage.path()).and_then(|_| tx.commit()) {
        tx.rollback(|_| Ok(()))
            .with_context(|| format!("rollback after {err:#}"))?;
        return Err(err);
    }
    Ok(())
}
