//! Native test: use separate test processes, never the user's Internet Settings.
//! cargo test -p boxpilot-core --locked --lib sys::proxy::windows_tests::proxy_reboot -- --exact --nocapture

use super::{reconcile, restore_at_startup};
use crate::model::Settings;
use anyhow::{Result, ensure};
use std::process::Command;
use windows_sys::Win32::System::Registry::RegOverridePredefKey;
use winreg::{RegKey, enums::*};

const PHASE: &str = "BOXPILOT_PROXY_TEST_PHASE";
const ID: &str = "BOXPILOT_PROXY_TEST_ID";
const SETTINGS: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";

fn sandbox(id: u128) -> String {
    format!(r"Software\BoxPilot-ProxyTest-{id:032x}")
}

struct Cleanup(String);
impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(&self.0);
    }
}

#[test]
fn proxy_reboot() -> Result<()> {
    if let Ok(phase) = std::env::var(PHASE) {
        let id = std::env::var(ID)?.parse::<u128>()?;
        return child(id, &phase);
    }
    let id = rand::random::<u128>();
    let path = sandbox(id);
    let (root, disposition) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(&path)?;
    ensure!(disposition == REG_CREATED_NEW_KEY);
    let _cleanup = Cleanup(path);
    let (key, _) = root.create_subkey(SETTINGS)?;
    key.set_value("TestId", &id.to_string())?;
    key.set_value("ProxyEnable", &0u32)?;
    key.set_value("ProxyServer", &"before:8000")?;
    key.set_value("ProxyOverride", &"before.local")?;
    key.set_value("AutoConfigURL", &"https://example.invalid/proxy.pac")?;
    let dir = tempfile::tempdir()?;
    let run = |phase: &str| -> Result<()> {
        let status = Command::new(std::env::current_exe()?)
            .args([
                "--exact",
                "sys::proxy::windows_tests::proxy_reboot",
                "--nocapture",
            ])
            .current_dir(dir.path())
            .env(ID, id.to_string())
            .env(PHASE, phase)
            .status()?;
        ensure!(status.success(), "proxy test child failed: {phase}");
        ensure!(root.get_value::<String, _>("Completed")? == phase);
        Ok(())
    };
    run("start")?;
    assert_eq!(key.get_value::<u32, _>("ProxyEnable")?, 1);
    // The process died without cleanup; simulate a missing portable run folder.
    std::fs::remove_file(dir.path().join("sysproxy.applied"))?;
    run("restart")?;
    assert_eq!(key.get_value::<u32, _>("ProxyEnable")?, 0);
    assert_eq!(key.get_value::<String, _>("ProxyServer")?, "before:8000");
    assert_eq!(key.get_value::<String, _>("ProxyOverride")?, "before.local");
    assert_eq!(
        key.get_value::<String, _>("AutoConfigURL")?,
        "https://example.invalid/proxy.pac"
    );
    Ok(())
}

fn child(id: u128, phase: &str) -> Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let root = hkcu.open_subkey_with_flags(sandbox(id), KEY_ALL_ACCESS)?;
    // SAFETY: isolated child process running exactly one test. Keep the backing
    // key open until the override has been removed. No WinINet broadcasts in tests.
    ensure!(unsafe { RegOverridePredefKey(HKEY_CURRENT_USER, root.raw_handle()) } == 0);
    let result = (|| -> Result<()> {
        // Fail closed before *any* proxy operation unless redirection took effect.
        let redirected = hkcu.open_subkey(SETTINGS)?;
        ensure!(redirected.get_value::<String, _>("TestId")? == id.to_string());
        let marker = &std::env::current_dir()?.join("sysproxy.applied");
        let enable = || Some(("127.0.0.1:7890".to_owned(), "localhost".to_owned()));
        match phase {
            "start" => reconcile(marker, enable)?,
            "restart" => {
                restore_at_startup(marker, false, &Settings::default())?;
                let key = hkcu.open_subkey(SETTINGS)?;
                assert_eq!(key.get_value::<u32, _>("ProxyEnable")?, 0);
                reconcile(marker, enable)?;
                assert_eq!(key.get_value::<u32, _>("ProxyEnable")?, 1);
                reconcile(marker, || None)?;
                assert!(!marker.exists());
                assert!(super::super::imp::registry_journal()?.is_none());
            }
            _ => anyhow::bail!("unexpected phase"),
        }
        root.set_value("Completed", &phase)?;
        Ok(())
    })();
    // SAFETY: restore the process mapping before closing the temporary key.
    ensure!(unsafe { RegOverridePredefKey(HKEY_CURRENT_USER, std::ptr::null_mut()) } == 0);
    result
}
