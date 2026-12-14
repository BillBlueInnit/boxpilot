//! Per-executable loopback-only policies. Each policy owns an independent
//! dynamic WFP session so that Windows removes its filters on process exit.
use std::collections::BTreeMap;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::Mutex;

use anyhow::{Result, ensure};
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::NetworkManagement::WindowsFilteringPlatform::*;
use windows_sys::Win32::System::Rpc::RPC_C_AUTHN_WINNT;
use windows_sys::core::GUID;

#[derive(Default)]
pub(crate) struct AppGuards(Mutex<BTreeMap<PathBuf, Session>>);

impl AppGuards {
    pub(super) fn paths(&self) -> Vec<PathBuf> {
        crate::lock(&self.0).keys().cloned().collect()
    }

    pub(super) fn add(&self, path: &Path, core: &Path) -> Result<()> {
        let path = path.canonicalize()?;
        let windows = std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let local_drive = matches!(
            path.components().next(),
            Some(std::path::Component::Prefix(p))
                if matches!(p.kind(), std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_))
        );
        ensure!(
            local_drive
                && path.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
                && path != std::env::current_exe()?.canonicalize()?
                && !path.starts_with(windows.canonicalize()?)
                && !core.canonicalize().is_ok_and(|p| p == path)
                && !path
                    .file_name()
                    .is_some_and(|n| n.eq_ignore_ascii_case("sing-box.exe")),
            "Choose a local application outside the Windows directory"
        );
        if crate::lock(&self.0).contains_key(&path) {
            return Ok(());
        }
        let session = Session::install(&path)?;
        crate::lock(&self.0).insert(path, session);
        Ok(())
    }

    pub(super) fn remove(&self, path: &Path) -> Result<()> {
        let mut guards = crate::lock(&self.0);
        if let Some(session) = guards.get_mut(path) {
            session.close()?;
            guards.remove(path);
        }
        Ok(())
    }
}

fn check(code: u32) -> Result<()> {
    ensure!(code == 0, "Windows Filtering Platform (0x{code:08X})");
    Ok(())
}

// An opaque engine handle, never dereferenced. The owner serializes access.
struct Session(usize);

impl Drop for Session {
    fn drop(&mut self) {
        if let Err(e) = self.close() {
            log::warn!("close dynamic filter session: {e}");
        }
    }
}

struct AppId(*mut FWP_BYTE_BLOB);

impl AppId {
    fn for_path(path: &Path) -> Result<Self> {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut id = null_mut();
        // SAFETY: the terminated UTF-16 buffer outlives the call. WFP owns the
        // returned allocation until AppId releases it using FwpmFreeMemory0.
        check(unsafe { FwpmGetAppIdFromFileName0(wide.as_ptr(), &mut id) })?;
        ensure!(!id.is_null(), "missing Windows application ID");
        Ok(Self(id))
    }
}

impl Drop for AppId {
    fn drop(&mut self) {
        // SAFETY: the successful FwpmGetAppIdFromFileName0 call transferred this allocation.
        unsafe { FwpmFreeMemory0(&mut self.0.cast()) };
    }
}

impl Session {
    fn close(&mut self) -> Result<()> {
        if self.0 != 0 {
            // SAFETY: this is the owned handle returned by FwpmEngineOpen0.
            check(unsafe { FwpmEngineClose0(self.0 as HANDLE) })?;
            self.0 = 0;
        }
        Ok(())
    }

    fn install(path: &Path) -> Result<Self> {
        let app = AppId::for_path(path)?;
        let mut handle = null_mut();
        // SAFETY: all reserved fields are zero. The path is NUL terminated and the
        // session, filter, condition buffers and app ID live through the respective calls.
        unsafe {
            let mut config: FWPM_SESSION0 = std::mem::zeroed();
            config.flags = FWPM_SESSION_FLAG_DYNAMIC;
            config.txnWaitTimeoutInMSec = 3000;
            check(FwpmEngineOpen0(
                null(),
                RPC_C_AUTHN_WINNT,
                null(),
                &config,
                &mut handle,
            ))?;
            let session = Self(handle as usize);
            check(FwpmTransactionBegin0(handle, 0))?;
            // Closing a dynamic session aborts an unfinished transaction, including
            // a successful IPv4 add followed by a failed IPv6 add.
            let mut name: Vec<u16> = "BoxPilot app protection\0".encode_utf16().collect();
            for layer in [
                FWPM_LAYER_ALE_AUTH_CONNECT_V4,
                FWPM_LAYER_ALE_AUTH_CONNECT_V6,
            ] {
                let mut conditions = conditions(&app);
                let filter = block_filter(layer, &mut conditions, &mut name);
                check(FwpmFilterAdd0(handle, &filter, null_mut(), null_mut()))?;
            }
            check(FwpmTransactionCommit0(handle))?;
            Ok(session)
        }
    }
}

fn conditions(app: &AppId) -> [FWPM_FILTER_CONDITION0; 2] {
    [
        FWPM_FILTER_CONDITION0 {
            fieldKey: FWPM_CONDITION_ALE_APP_ID,
            matchType: FWP_MATCH_EQUAL,
            conditionValue: FWP_CONDITION_VALUE0 {
                r#type: FWP_BYTE_BLOB_TYPE,
                Anonymous: FWP_CONDITION_VALUE0_0 { byteBlob: app.0 },
            },
        },
        FWPM_FILTER_CONDITION0 {
            fieldKey: FWPM_CONDITION_FLAGS,
            matchType: FWP_MATCH_FLAGS_NONE_SET,
            conditionValue: FWP_CONDITION_VALUE0 {
                r#type: FWP_UINT32,
                Anonymous: FWP_CONDITION_VALUE0_0 {
                    uint32: FWP_CONDITION_FLAG_IS_LOOPBACK,
                },
            },
        },
    ]
}

fn block_filter(
    layer: GUID,
    conditions: &mut [FWPM_FILTER_CONDITION0; 2],
    name: &mut [u16],
) -> FWPM_FILTER0 {
    // SAFETY: FWPM_FILTER0 is a C descriptor. Zero initializes optional pointers,
    // automatic weight (FWP_EMPTY), flags, and unused union members.
    let mut filter: FWPM_FILTER0 = unsafe { std::mem::zeroed() };
    filter.layerKey = layer;
    filter.subLayerKey = FWPM_SUBLAYER_UNIVERSAL;
    filter.displayData.name = name.as_mut_ptr();
    filter.action.r#type = FWP_ACTION_BLOCK;
    filter.numFilterConditions = conditions.len() as u32;
    filter.filterCondition = conditions.as_mut_ptr();
    filter
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_require_a_specific_application_and_exclude_loopback() {
        // Resolve a real Windows app ID, but never open an engine or install a policy.
        let path = std::env::current_exe().unwrap().canonicalize().unwrap();
        let app = AppId::for_path(&path).unwrap();
        let mut name: Vec<u16> = "Test\0".encode_utf16().collect();
        for layer in [
            FWPM_LAYER_ALE_AUTH_CONNECT_V4,
            FWPM_LAYER_ALE_AUTH_CONNECT_V6,
        ] {
            let mut rules = conditions(&app);
            let filter = block_filter(layer, &mut rules, &mut name);
            assert_eq!(filter.layerKey.data1, layer.data1);
            assert_eq!(filter.action.r#type, FWP_ACTION_BLOCK);
            assert_eq!(filter.numFilterConditions, 2);
            assert_eq!(rules[0].matchType, FWP_MATCH_EQUAL);
            assert_eq!(rules[1].matchType, FWP_MATCH_FLAGS_NONE_SET);
            // SAFETY: conditions() initializes these exact union members.
            unsafe {
                assert_eq!(rules[0].conditionValue.Anonymous.byteBlob, app.0);
                assert_eq!(
                    rules[1].conditionValue.Anonymous.uint32,
                    FWP_CONDITION_FLAG_IS_LOOPBACK
                );
            }
        }
    }
}
