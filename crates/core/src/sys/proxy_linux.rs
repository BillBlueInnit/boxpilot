#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(super) enum ProxyKey {
    Kde(String),
    Gnome { schema: String, name: String },
}

impl ProxyKey {
    pub(super) fn endpoint_scope(&self) -> Option<&str> {
        match self {
            Self::Kde(k) => (k != "NoProxyFor").then_some("kde"),
            Self::Gnome { name, .. } => (name != "ignore-hosts").then_some("gnome"),
        }
    }

    fn validate(&self) -> Result<()> {
        let valid = match self {
            Self::Kde(k) => matches!(
                k.as_str(),
                "httpProxy" | "httpsProxy" | "socksProxy" | "NoProxyFor" | "ProxyType"
            ),
            Self::Gnome { schema, name } => match schema.as_str() {
                "org.gnome.system.proxy" => matches!(name.as_str(), "ignore-hosts" | "mode"),
                "org.gnome.system.proxy.http"
                | "org.gnome.system.proxy.https"
                | "org.gnome.system.proxy.socks" => matches!(name.as_str(), "host" | "port"),
                _ => false,
            },
        };
        anyhow::ensure!(valid, "unknown desktop proxy setting");
        Ok(())
    }
}

pub(super) fn proxy_changes(server: &str, bypass: &str) -> Result<Vec<proxy::Change>> {
    let (host, port) = split_host_port(server);
    let hosts = bypass_hosts(bypass);
    let mut changes = Vec::new();
    if kreadconfig(&[
        "--file",
        "kioslaverc",
        "--group",
        "Proxy Settings",
        "--key",
        "ProxyType",
    ])
    .is_some()
    {
        for (name, value) in [
            ("httpProxy", format!("http://{host} {port}")),
            ("httpsProxy", format!("http://{host} {port}")),
            ("socksProxy", format!("socks://{host} {port}")),
            ("NoProxyFor", hosts.join(",")),
            ("ProxyType", "1".into()),
        ] {
            changes.push(proxy::Change::new(ProxyKey::Kde(name.into()), value)?);
        }
    }
    if gsettings(&["get", "org.gnome.system.proxy", "mode"]).is_ok() {
        let mut add = |schema: &str, name: &str, value| -> Result<()> {
            changes.push(proxy::Change::new(
                ProxyKey::Gnome {
                    schema: schema.into(),
                    name: name.into(),
                },
                value,
            )?);
            Ok(())
        };
        for kind in ["http", "https", "socks"] {
            let schema = format!("org.gnome.system.proxy.{kind}");
            add(&schema, "host", format!("'{host}'"))?;
            add(&schema, "port", port.into())?;
        }
        let quote = |h: &String| format!("'{}'", h.replace('\\', "\\\\").replace('\'', "\\'"));
        let ignores = if hosts.is_empty() {
            "@as []".into()
        } else {
            format!(
                "[{}]",
                hosts.iter().map(quote).collect::<Vec<_>>().join(", ")
            )
        };
        add("org.gnome.system.proxy", "ignore-hosts", ignores)?;
        add("org.gnome.system.proxy", "mode", "'manual'".into())?;
    }
    anyhow::ensure!(!changes.is_empty(), "no desktop proxy settings available");
    Ok(changes)
}

pub(super) fn read_proxy(key: &ProxyKey) -> Result<Option<String>> {
    key.validate()?;
    match key {
        ProxyKey::Kde(name) => {
            let absent = "BoxPilot:missing-kconfig-value";
            let v = kreadconfig(&[
                "--file",
                "kioslaverc",
                "--group",
                "Proxy Settings",
                "--key",
                name,
                "--default",
                absent,
            ])
            .context("read KDE proxy settings")?;
            Ok((v != absent).then_some(v))
        }
        ProxyKey::Gnome { schema, name } => Ok(Some(
            run("gsettings", &["get", schema, name])?.trim().to_owned(),
        )),
    }
}

pub(super) fn write_proxy(key: &ProxyKey, value: Option<&str>) -> Result<()> {
    key.validate()?;
    match key {
        ProxyKey::Kde(name) => {
            let mut args = vec![
                "--file",
                "kioslaverc",
                "--group",
                "Proxy Settings",
                "--key",
                name.as_str(),
            ];
            if let Some(v) = value {
                args.push(v);
            } else {
                args.push("--delete");
            }
            kwriteconfig(&args)?;
            reload_kio();
            Ok(())
        }
        ProxyKey::Gnome { schema, name } => {
            gsettings(&["set", schema, name, value.context("missing GVariant")?])
        }
    }
}

#[cfg(test)]
pub(super) fn test_proxy_key() -> ProxyKey {
    ProxyKey::Kde("httpProxy".into())
}
