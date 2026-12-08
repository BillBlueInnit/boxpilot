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
    notify_wininet();
    Ok(())
}

#[cfg(test)]
pub(super) fn test_proxy_key() -> ProxyKey {
    ProxyKey::ProxyServer
}
