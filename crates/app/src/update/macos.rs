//! Stage and verify the complete signed application before swapping it into place.

use std::ffi::CString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path};
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};

const MAX_EXPANDED: u64 = 512 * 1024 * 1024;
const MAX_ENTRIES: usize = 8192;
const BUNDLE: &str = "BoxPilot.app";

pub(super) fn install(mut archive: &File, bundle: &Path, version: &str) -> Result<()> {
    ensure!(
        bundle.symlink_metadata()?.is_dir(),
        "installed application is not a directory"
    );
    // Portable mode stores the user's settings beside the executable inside the bundle.
    // Replacing that bundle would also replace its data directory.
    ensure!(
        !bundle.join("Contents/MacOS/data").try_exists()?,
        "move portable data out of BoxPilot.app before replacing the application bundle"
    );
    let parent = bundle.parent().context("locate application directory")?;
    let stage = tempfile::Builder::new()
        .prefix(".boxpilot-update-")
        .tempdir_in(parent)
        .context("stage update beside the installed application")?;
    archive.rewind()?;
    extract_bundle(archive, stage.path())?;
    let candidate = stage.path().join(BUNDLE);
    verify_bundle(&candidate, version)?;

    // Both directories stay on this volume. On failure the old bundle stays at its
    // original path; on success the temporary directory now owns the old bundle.
    let from = CString::new(candidate.as_os_str().as_bytes())?;
    let to = CString::new(bundle.as_os_str().as_bytes())?;
    // SAFETY: both strings are NUL-terminated and live across this syscall.
    if unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_SWAP) } != 0 {
        return Err(io::Error::last_os_error()).context("swap verified application into place");
    }
    Ok(())
}

fn extract_bundle(archive: &File, stage: &Path) -> Result<()> {
    let decoder = flate2::read::GzDecoder::new(archive);
    let mut tar = tar::Archive::new(decoder.take(MAX_EXPANDED + 1));
    for (index, entry) in tar.entries()?.enumerate() {
        ensure!(index < MAX_ENTRIES, "too many files in application archive");
        let mut entry = entry?;
        let name = entry.path()?;
        let mut components = name.components().filter(|c| *c != Component::CurDir);
        ensure!(
            components
                .clone()
                .all(|c| matches!(c, Component::Normal(_))),
            "invalid archive path"
        );
        let kind = entry.header().entry_type();
        ensure!(
            kind.is_file() || kind.is_dir(),
            "unsupported application archive entry"
        );
        if components.next() != Some(Component::Normal(BUNDLE.as_ref())) {
            continue; // Release archives also carry the license and README.
        }
        let path = stage.join(name.as_ref());
        if kind.is_dir() {
            fs::create_dir_all(path)?;
            continue;
        }
        ensure!(entry.size() <= MAX_EXPANDED, "application file too large");
        fs::create_dir_all(path.parent().context("archive file has no parent")?)?;
        let mode = if entry.header().mode()? & 0o111 == 0 {
            0o644
        } else {
            0o755
        };
        let mut out = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        let copied = io::copy(&mut entry, &mut out)?;
        ensure!(copied == entry.size(), "incomplete application file");
        out.set_permissions(fs::Permissions::from_mode(mode))?;
    }
    // Consume the gzip trailer as well, so a truncated download cannot be installed.
    let mut remaining = tar.into_inner();
    io::copy(&mut remaining, &mut io::sink())?;
    ensure!(
        remaining.limit() > 0,
        "expanded application archive exceeds 512 MiB"
    );
    Ok(())
}

fn plist_value(bundle: &Path, key: &str) -> Result<String> {
    let output = Command::new("/usr/libexec/PlistBuddy")
        .args(["-c", &format!("Print :{key}")])
        .arg(bundle.join("Contents/Info.plist"))
        .output()?;
    ensure!(output.status.success(), "missing bundle property {key}");
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}

fn verify_bundle(bundle: &Path, version: &str) -> Result<()> {
    ensure!(
        plist_value(bundle, "CFBundleIdentifier")? == "io.github.billblueinnit.boxpilot",
        "unexpected application identifier"
    );
    ensure!(
        plist_value(bundle, "CFBundleExecutable")? == "boxpilot",
        "unexpected application executable"
    );
    for key in ["CFBundleShortVersionString", "CFBundleVersion"] {
        ensure!(
            plist_value(bundle, key)? == version,
            "{key} does not match release {version}"
        );
    }
    let executable = fs::metadata(bundle.join("Contents/MacOS/boxpilot"))?;
    ensure!(
        executable.is_file() && executable.permissions().mode() & 0o111 != 0,
        "missing executable"
    );
    let status = Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(bundle)
        .status()
        .context("verify application signature")?;
    if !status.success() {
        bail!("application signature verification failed");
    }
    Ok(())
}

#[cfg(test)]
pub(super) fn test_packaged_bundle() {
    let source = std::path::PathBuf::from(std::env::var_os("BOXPILOT_TEST_BUNDLE").unwrap());
    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(
        plist_value(&source, "CFBundleShortVersionString").unwrap(),
        version
    );
    let temp = tempfile::tempdir().unwrap();
    let archive_path = temp.path().join("release.tar.gz");
    let pack = |app: &Path| {
        assert!(
            Command::new("/usr/bin/tar")
                .arg("-czf")
                .arg(&archive_path)
                .arg("-C")
                .arg(app.parent().unwrap())
                .arg(app.file_name().unwrap())
                .status()
                .unwrap()
                .success()
        );
        File::open(&archive_path).unwrap()
    };
    let archive = pack(&source);
    let bundle = temp.path().join(BUNDLE);
    fs::create_dir(&bundle).unwrap();
    let old = bundle.join("old-resource");
    fs::write(&old, b"old").unwrap();
    assert!(install(&archive, &bundle, "wrong-version").is_err());
    assert_eq!(fs::read(&old).unwrap(), b"old");
    let portable = bundle.join("Contents/MacOS/data");
    fs::create_dir_all(&portable).unwrap();
    fs::write(portable.join("settings.json"), b"private settings").unwrap();
    assert!(install(&archive, &bundle, version).is_err());
    assert_eq!(
        fs::read(portable.join("settings.json")).unwrap(),
        b"private settings"
    );
    fs::remove_file(portable.join("settings.json")).unwrap();
    fs::remove_dir(portable).unwrap();
    install(&archive, &bundle, version).unwrap();
    assert!(!old.exists());
    verify_bundle(&bundle, version).unwrap();
    assert!(bundle.join("Contents/Resources/BoxPilot.icns").is_file());
    let home = temp.path().join("home");
    let settings = home.join("Library/Application Support/BoxPilot");
    fs::create_dir_all(&settings).unwrap();
    fs::write(
        settings.join("settings.json"),
        br#"{"auto_start_core":false,"update_mode":"off"}"#,
    )
    .unwrap();
    assert!(
        Command::new(bundle.join("Contents/MacOS/boxpilot"))
            .env("HOME", home)
            .arg("--smoke-test")
            .status()
            .unwrap()
            .success()
    );

    // A changed sealed resource must fail validation before the installed copy changes.
    let stage = tempfile::tempdir().unwrap();
    let damaged = stage.path().join(BUNDLE);
    assert!(
        Command::new("/usr/bin/ditto")
            .arg(&bundle)
            .arg(&damaged)
            .status()
            .unwrap()
            .success()
    );
    fs::write(
        damaged.join("Contents/Resources/BoxPilot.icns"),
        b"damaged icon",
    )
    .unwrap();
    assert!(install(&pack(&damaged), &bundle, version).is_err());
    verify_bundle(&bundle, version).unwrap();
}
