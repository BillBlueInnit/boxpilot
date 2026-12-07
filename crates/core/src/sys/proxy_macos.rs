// Use the service preference dictionary directly: networksetup cannot round-trip
// unset endpoints or the settings of an authenticated proxy.
mod preferences {
    use super::*;
    use std::ffi::{CString, c_void};
    use std::ptr::{null, null_mut};

    type Ref = *const c_void;

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(obj: Ref);
        fn CFStringCreateWithCString(alloc: Ref, s: *const std::ffi::c_char, encoding: u32) -> Ref;
        fn CFStringGetCString(s: Ref, buf: *mut std::ffi::c_char, len: isize, encoding: u32) -> u8;
        fn CFArrayGetCount(a: Ref) -> isize;
        fn CFArrayGetValueAtIndex(a: Ref, i: isize) -> Ref;
        fn CFDictionaryGetValue(d: Ref, key: Ref) -> Ref;
        fn CFDictionaryCreateMutableCopy(alloc: Ref, cap: isize, d: Ref) -> Ref;
        fn CFDictionarySetValue(d: Ref, k: Ref, v: Ref);
        fn CFDictionaryRemoveValue(d: Ref, k: Ref);
        fn CFDataCreate(alloc: Ref, bytes: *const u8, len: isize) -> Ref;
        fn CFDataGetLength(data: Ref) -> isize;
        fn CFDataGetBytePtr(data: Ref) -> *const u8;
        fn CFPropertyListCreateData(
            alloc: Ref,
            value: Ref,
            format: isize,
            options: usize,
            error: *mut Ref,
        ) -> Ref;
        fn CFPropertyListCreateWithData(
            alloc: Ref,
            data: Ref,
            options: usize,
            format: *mut isize,
            error: *mut Ref,
        ) -> Ref;
    }

    #[link(name = "SystemConfiguration", kind = "framework")]
    unsafe extern "C" {
        fn SCPreferencesCreate(alloc: Ref, name: Ref, id: Ref) -> Ref;
        fn SCPreferencesCreateWithAuthorization(alloc: Ref, name: Ref, id: Ref, auth: Ref) -> Ref;
        fn SCPreferencesLock(p: Ref, wait: u8) -> u8;
        fn SCPreferencesPathGetValue(p: Ref, path: Ref) -> Ref;
        fn SCPreferencesPathSetValue(p: Ref, path: Ref, value: Ref) -> u8;
        fn SCPreferencesCommitChanges(p: Ref) -> u8;
        fn SCPreferencesApplyChanges(p: Ref) -> u8;
        fn SCNetworkServiceCopyAll(p: Ref) -> Ref;
        fn SCNetworkServiceGetEnabled(s: Ref) -> u8;
        fn SCNetworkServiceGetServiceID(s: Ref) -> Ref;
    }

    #[link(name = "Security", kind = "framework")]
    unsafe extern "C" {
        fn AuthorizationCreate(rights: Ref, environment: Ref, flags: u32, auth: *mut Ref) -> i32;
        fn AuthorizationFree(auth: Ref, flags: u32) -> i32;
    }

    struct Owned(Ref);
    impl Owned {
        fn new(obj: Ref) -> Result<Self> {
            anyhow::ensure!(!obj.is_null(), "could not access macOS network preferences");
            Ok(Self(obj))
        }
        fn string(s: &str) -> Result<Self> {
            let c = CString::new(s)?;
            Self::new(unsafe { CFStringCreateWithCString(null(), c.as_ptr(), 0x08000100) })
        }
    }
    impl Drop for Owned {
        fn drop(&mut self) {
            unsafe { CFRelease(self.0) };
        }
    }
    struct Authorization(Ref);
    impl Drop for Authorization {
        fn drop(&mut self) {
            unsafe { AuthorizationFree(self.0, 0) };
        }
    }

    fn prefs() -> Result<Owned> {
        let name = Owned::string("BoxPilot")?;
        Owned::new(unsafe { SCPreferencesCreate(null(), name.0, null()) })
    }

    pub(super) fn services() -> Result<Vec<String>> {
        let prefs = prefs()?;
        let all = Owned::new(unsafe { SCNetworkServiceCopyAll(prefs.0) })?;
        let mut ids = Vec::new();
        for i in 0..unsafe { CFArrayGetCount(all.0) } {
            let svc = unsafe { CFArrayGetValueAtIndex(all.0, i) };
            if unsafe { SCNetworkServiceGetEnabled(svc) } == 0 {
                continue;
            }
            let id = unsafe { SCNetworkServiceGetServiceID(svc) };
            let mut buf = [0i8; 256];
            anyhow::ensure!(
                !id.is_null()
                    && unsafe { CFStringGetCString(id, buf.as_mut_ptr(), 256, 0x08000100) } != 0,
                "invalid network service ID"
            );
            let id = unsafe { std::ffi::CStr::from_ptr(buf.as_ptr()) }
                .to_str()?
                .to_owned();
            let path = Owned::string(&format!("/NetworkServices/{id}/Proxies"))?;
            if !unsafe { SCPreferencesPathGetValue(prefs.0, path.0) }.is_null() {
                ids.push(id);
            }
        }
        Ok(ids)
    }

    fn from_xml(xml: &str) -> Result<Owned> {
        let data = Owned::new(unsafe { CFDataCreate(null(), xml.as_ptr(), xml.len() as isize) })?;
        Owned::new(unsafe {
            CFPropertyListCreateWithData(null(), data.0, 0, null_mut(), null_mut())
        })
    }
    fn to_xml(property: Ref) -> Result<String> {
        let data =
            Owned::new(unsafe { CFPropertyListCreateData(null(), property, 100, 0, null_mut()) })?;
        let bytes = unsafe {
            std::slice::from_raw_parts(CFDataGetBytePtr(data.0), CFDataGetLength(data.0) as usize)
        };
        Ok(std::str::from_utf8(bytes)?.into())
    }
    pub(super) fn canonical(element: &str) -> Result<String> {
        let xml = format!("<plist version=\"1.0\">{element}</plist>");
        to_xml(from_xml(&xml)?.0)
    }

    fn location(key: &ProxyKey) -> Result<(Owned, Owned)> {
        anyhow::ensure!(
            !key.service.is_empty()
                && key
                    .service
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-'),
            "invalid network service ID"
        );
        anyhow::ensure!(
            [
                "HTTPEnable",
                "HTTPProxy",
                "HTTPPort",
                "HTTPSEnable",
                "HTTPSProxy",
                "HTTPSPort",
                "SOCKSEnable",
                "SOCKSProxy",
                "SOCKSPort",
                "ExceptionsList"
            ]
            .contains(&key.field.as_str()),
            "invalid proxy setting"
        );
        Ok((
            Owned::string(&format!("/NetworkServices/{}/Proxies", key.service))?,
            Owned::string(&key.field)?,
        ))
    }

    pub(super) fn read(key: &ProxyKey) -> Result<Option<String>> {
        let prefs = prefs()?;
        let (path, field) = location(key)?;
        let dict = unsafe { SCPreferencesPathGetValue(prefs.0, path.0) };
        anyhow::ensure!(
            !dict.is_null(),
            "network service {} unavailable",
            key.service
        );
        let value = unsafe { CFDictionaryGetValue(dict, field.0) };
        if value.is_null() {
            Ok(None)
        } else {
            Ok(Some(to_xml(value)?))
        }
    }

    pub(super) fn write(changes: &[(&ProxyKey, Option<&str>)]) -> Result<()> {
        let name = Owned::string("BoxPilot")?;
        let mut auth = null();
        anyhow::ensure!(
            unsafe { AuthorizationCreate(null(), null(), 0, &mut auth) } == 0,
            "could not authorize network preferences"
        );
        let auth = Authorization(auth);
        let prefs = Owned::new(unsafe {
            SCPreferencesCreateWithAuthorization(null(), name.0, null(), auth.0)
        })?;
        anyhow::ensure!(
            unsafe { SCPreferencesLock(prefs.0, 1) } != 0,
            "could not lock macOS network preferences"
        );
        for &(key, xml) in changes {
            let (path, field) = location(key)?;
            let existing = unsafe { SCPreferencesPathGetValue(prefs.0, path.0) };
            anyhow::ensure!(
                !existing.is_null(),
                "network service {} unavailable",
                key.service
            );
            let dict = Owned::new(unsafe { CFDictionaryCreateMutableCopy(null(), 0, existing) })?;
            if let Some(xml) = xml {
                let value = from_xml(xml)?;
                unsafe { CFDictionarySetValue(dict.0, field.0, value.0) };
            } else {
                unsafe { CFDictionaryRemoveValue(dict.0, field.0) };
            }
            anyhow::ensure!(
                unsafe { SCPreferencesPathSetValue(prefs.0, path.0, dict.0) } != 0,
                "could not set proxy preferences for {}",
                key.service
            );
        }
        anyhow::ensure!(
            unsafe { SCPreferencesCommitChanges(prefs.0) } != 0
                && unsafe { SCPreferencesApplyChanges(prefs.0) } != 0,
            "could not apply macOS network preferences"
        );
        Ok(())
    }
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(super) struct ProxyKey {
    service: String,
    field: String,
}

impl ProxyKey {
    pub(super) fn endpoint_scope(&self) -> Option<&str> {
        (self.field != "ExceptionsList").then_some(self.service.as_str())
    }
}

pub(super) fn proxy_changes(server: &str, bypass: &str) -> Result<Vec<proxy::Change>> {
    let (host, port) = split_host_port(server);
    let string = |s: &str| {
        format!(
            "<string>{}</string>",
            s.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
        )
    };
    let exceptions = bypass_hosts(bypass)
        .iter()
        .map(|s| string(s))
        .collect::<String>();
    let mut changes = Vec::new();
    for service in preferences::services()? {
        let mut add = |field: String, xml: &str| -> Result<()> {
            changes.push(proxy::Change::new(
                ProxyKey {
                    service: service.clone(),
                    field,
                },
                preferences::canonical(xml)?,
            )?);
            Ok(())
        };
        add(
            "ExceptionsList".into(),
            &format!("<array>{exceptions}</array>"),
        )?;
        for kind in ["HTTP", "HTTPS", "SOCKS"] {
            add(format!("{kind}Proxy"), &string(host))?;
            add(format!("{kind}Port"), &format!("<integer>{port}</integer>"))?;
            add(format!("{kind}Enable"), "<integer>1</integer>")?;
        }
    }
    anyhow::ensure!(
        !changes.is_empty(),
        "no network services with proxy settings"
    );
    Ok(changes)
}

pub(super) fn read_proxy(k: &ProxyKey) -> Result<Option<String>> {
    preferences::read(k)
}
pub(super) fn write_batch(changes: &[(&ProxyKey, Option<&str>)]) -> Result<()> {
    preferences::write(changes)
}

#[cfg(test)]
pub(super) fn test_proxy_key() -> ProxyKey {
    ProxyKey {
        service: "test".into(),
        field: "HTTPProxy".into(),
    }
}
