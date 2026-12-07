//! Size and integrity checks shared by the desktop update paths.
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncSeekExt, AsyncWriteExt};

const MAX_DOWNLOAD: u64 = 256 * 1024 * 1024;
const MAX_EXPANDED: u64 = 512 * 1024 * 1024;

pub(crate) async fn download(
    mut response: reqwest::Response,
    size: u64,
    digest: Option<&str>,
    mut progress: impl FnMut(u64, u64),
) -> Result<File> {
    let digest = digest
        .and_then(|s| s.strip_prefix("sha256:"))
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .context("release asset has no valid official SHA-256 digest")?;
    ensure!(
        size > 0 && size <= MAX_DOWNLOAD,
        "invalid release asset size: {size}"
    );
    if let Some(length) = response.content_length() {
        ensure!(length == size, "release asset size mismatch");
    }
    let mut file = tokio::fs::File::from_std(tempfile::tempfile()?);
    let mut hash = Sha256::new();
    let mut received = 0;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(reqwest::Error::without_url)?
    {
        ensure!(
            chunk.len() as u64 <= size - received,
            "download exceeds release asset size"
        );
        received += chunk.len() as u64;
        hash.update(&chunk);
        file.write_all(&chunk).await?;
        progress(received, size);
    }
    ensure!(
        received == size,
        "incomplete release asset ({received}/{size} bytes)"
    );
    ensure!(
        format!("{:x}", hash.finalize()).eq_ignore_ascii_case(digest),
        "release asset SHA-256 mismatch"
    );
    file.flush().await?;
    file.seek(SeekFrom::Start(0)).await?;
    Ok(file.into_std().await)
}

/// Extracts selected basenames only, keeping their aggregate uncompressed size bounded.
pub(crate) fn extract<R: Read + Seek>(
    reader: R,
    archive_name: &str,
    dir: &Path,
    wanted: &[&str],
) -> Result<()> {
    let mut remaining = MAX_EXPANDED;
    let mut copy = |path: &Path, size: u64, entry: &mut dyn Read| -> Result<()> {
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            return Ok(());
        };
        if !wanted.contains(&name) {
            return Ok(());
        }
        ensure!(
            size > 0 && size <= remaining,
            "invalid expanded size for {name}"
        );
        let path = dir.join(name);
        let mut out = File::create_new(&path).with_context(|| format!("create staged {name}"))?;
        let copied = std::io::copy(&mut entry.take(size + 1), &mut out)?;
        ensure!(copied == size, "invalid archive entry length for {name}");
        remaining -= copied;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            out.set_permissions(std::fs::Permissions::from_mode(0o755))?;
        }
        Ok(())
    };
    if archive_name.ends_with(".zip") {
        let mut zip = zip::ZipArchive::new(reader)?;
        ensure!(zip.len() <= 8192, "too many archive entries");
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i)?;
            if entry.is_file() {
                let path = entry.enclosed_name().context("invalid zip entry path")?;
                copy(&path, entry.size(), &mut entry)?;
            }
        }
    } else if archive_name.ends_with(".tar.gz") {
        let decoder = flate2::read::GzDecoder::new(reader);
        let limit = MAX_EXPANDED + 8 * 1024 * 1024;
        let mut tar = tar::Archive::new(decoder.take(limit));
        for (i, entry) in tar.entries()?.enumerate() {
            ensure!(i < 8192, "too many archive entries");
            let mut entry = entry?;
            if entry.header().entry_type().is_file() {
                let path = entry.path()?.into_owned();
                copy(&path, entry.size(), &mut entry)?;
            }
        }
        ensure!(
            tar.into_inner().limit() > 0,
            "tar archive exceeds expanded size limit"
        );
    } else {
        bail!("unsupported release archive format");
    }
    ensure!(
        dir.join(wanted[0]).is_file(),
        "archive does not contain {}",
        wanted[0]
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response(bytes: &'static [u8]) -> reqwest::Response {
        reqwest::Response::from(http::Response::new(reqwest::Body::from(bytes)))
    }

    #[tokio::test]
    async fn verifies_the_download_before_installation() {
        let digest = format!("sha256:{:x}", Sha256::digest(b"archive"));
        let mut file = download(response(b"archive"), 7, Some(&digest), |_, _| {})
            .await
            .unwrap();
        let mut result = Vec::new();
        file.read_to_end(&mut result).unwrap();
        assert_eq!(result, b"archive");
        for (bytes, size) in [(b"changed".as_slice(), 7), (b"short", 7), (b"oversize", 7)] {
            assert!(
                download(response(bytes), size, Some(&digest), |_, _| {})
                    .await
                    .is_err()
            );
        }
        assert!(
            download(response(b"archive"), 7, None, |_, _| {})
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn counts_chunks_even_without_a_content_length() {
        let body = reqwest::Body::wrap_stream(futures_util::stream::iter([
            Ok::<_, std::io::Error>("first"),
            Ok("second"),
        ]));
        let response = reqwest::Response::from(http::Response::new(body));
        assert!(crate::fetch::bounded_body(response, 8).await.is_err());
    }

    #[test]
    fn requires_exact_executable_and_rejects_duplicates() {
        use std::io::{Cursor, Write};
        fn archive(names: &[&str]) -> Cursor<Vec<u8>> {
            let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
            for name in names {
                zip.start_file(*name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                zip.write_all(b"test").unwrap();
            }
            zip.finish().unwrap()
        }
        for names in [&["bin/sing-box.txt"][..], &["a/sing-box", "b/sing-box"][..]] {
            let dir = tempfile::tempdir().unwrap();
            assert!(extract(archive(names), "test.zip", dir.path(), &["sing-box"]).is_err());
        }
    }
}
