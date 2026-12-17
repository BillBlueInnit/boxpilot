#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[expect(
    clippy::enum_variant_names,
    reason = "Serialized recovery keys match the WinINet registry names"
)]
pub(super) enum ProxyKey {
    ProxyEnable,
    ProxyServer,
    ProxyOverride,
}

impl ProxyKey {
    pub(super) fn endpoint_scope(&self) -> Option<&str> {
        match self {
            Self::ProxyOverride => None,
            _ => Some("wininet"),
        }
    }
    fn name(&self) -> &'static str {
        match self {
            Self::ProxyEnable => "ProxyEnable",
            Self::ProxyServer => "ProxyServer",
            Self::ProxyOverride => "ProxyOverride",
        }
    }
}

pub(super) fn proxy_changes(server: &str, bypass: &str) -> Result<Vec<proxy::Change>> {
    Ok(vec![
        proxy::Change::new(ProxyKey::ProxyServer, server.into())?,
        proxy::Change::new(ProxyKey::ProxyOverride, bypass.into())?,
        proxy::Change::new(ProxyKey::ProxyEnable, "1".into())?,
    ])
}

pub(super) fn read_proxy(field: &ProxyKey) -> Result<Option<String>> {
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(INTERNET_SETTINGS)?;
    let value = match field {
        ProxyKey::ProxyEnable => key.get_value::<u32, _>(field.name()).map(|v| v.to_string()),
        _ => key.get_value::<String, _>(field.name()),
    };
    match value {
        Ok(v) => Ok(Some(v)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

pub(super) fn write_proxy(field: &ProxyKey, value: Option<&str>) -> Result<()> {
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(INTERNET_SETTINGS, KEY_SET_VALUE)?;
    match (field, value) {
        (_, None) => key.delete_value(field.name())?,
        (ProxyKey::ProxyEnable, Some(v)) => key.set_value(field.name(), &v.parse::<u32>()?)?,
        (_, Some(v)) => key.set_value(field.name(), &v)?,
    }
    Ok(())
}

#[cfg(test)]
pub(super) fn test_proxy_key() -> ProxyKey {
    ProxyKey::ProxyServer
}

// WinINet settings persist in HKCU independently of the portable run directory.
// Mirror the before/applied journal in the same hive, not just an "owned" bit:
// even if the file disappears, we can restore an existing proxy, not disable it.
const RECOVERY_KEY: &str = r"Software\BoxPilot";
const RECOVERY_VALUE: &str = "SystemProxyRecovery";

pub(super) fn registry_journal() -> Result<Option<Vec<u8>>> {
    let result = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(RECOVERY_KEY)
        .and_then(|key| key.get_value::<String, _>(RECOVERY_VALUE));
    match result {
        Ok(data) => Ok(Some(data.into_bytes())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

pub(super) fn save_registry_journal(data: &str) -> Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RECOVERY_KEY)?;
    key.set_value(RECOVERY_VALUE, &data)?;
    Ok(())
}

pub(super) fn remove_registry_journal() -> Result<()> {
    let key =
        RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(RECOVERY_KEY, KEY_SET_VALUE)?;
    key.delete_value(RECOVERY_VALUE)?;
    Ok(())
}

/// Fail closed on unreadable policy keys, locked proxy controls and
/// machine-wide settings. The opt-in only applies to per-user manual proxy.
pub(super) fn manual_proxy_managed() -> Result<bool> {
    const CONTROL: &str = r"Software\Policies\Microsoft\Internet Explorer\Control Panel";
    const SETTINGS: &str = r"Software\Policies\Microsoft\Windows\CurrentVersion\Internet Settings";
    for hive in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        let root = RegKey::predef(hive);
        for (path, name, blocked) in [(CONTROL, "Proxy", 1), (SETTINGS, "ProxySettingsPerUser", 0)]
        {
            match root
                .open_subkey(path)
                .and_then(|key| key.get_value::<u32, _>(name))
            {
                Ok(value) if value == blocked => return Ok(true),
                Ok(_) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
        }
    }
    Ok(false)
}
