use super::*;

impl Engine {
    /// Where a proxy (by outbound tag) is, when known.
    pub fn country(&self, tag: &str) -> Option<geo::Country> {
        self.with(|s| s.countries.get(tag).cloned())
    }

    pub(super) fn geoip_file(&self) -> PathBuf {
        self.store.paths.root.join("geoip").join("country.mmdb")
    }

    /// Populate region choices before startup from names and a local MMDB only.
    /// Hostnames without a country hint remain unknown. No DNS or exit probes.
    pub async fn refresh_cached_countries(self: &Arc<Self>) {
        let _guard = self.geo_lock.lock().await;
        let hosts = geo::servers(&self.current_config_json());
        let db = self.geoip_file();
        let ips: Vec<IpAddr> = hosts
            .iter()
            .filter_map(|(_, host)| host.parse::<IpAddr>().ok())
            .filter(|ip| !geo::needs_exit_check(ip))
            .collect();
        let codes = tokio::task::spawn_blocking(move || geo::lookup(&db, &ips))
            .await
            .ok()
            .and_then(Result::ok)
            .unwrap_or_default();
        self.with(|s| {
            for (tag, host) in hosts {
                let country = if let Some(code) = geo::from_name(&tag) {
                    geo::Country {
                        code: code.to_string(),
                        origin: geo::Origin::Name,
                    }
                } else if let Ok(ip) = host.parse::<IpAddr>()
                    && let Some(code) = codes.get(&ip)
                {
                    geo::Country {
                        code: code.clone(),
                        origin: geo::Origin::Ip(ip),
                    }
                } else {
                    continue;
                };
                if !s.exit_checked.contains_key(&tag) {
                    s.countries.insert(tag, country);
                }
            }
        });
        self.emit(Event::Proxies);
    }

    fn refresh_region_pools(self: &Arc<Self>) {
        if self.status().is_running()
            && self.with(|s| {
                s.settings
                    .routing
                    .pools
                    .values()
                    .any(|p| !p.region.is_empty())
            })
        {
            // Debounced and skipped if the compiled membership is unchanged.
            self.request_reload();
        }
    }

    /// Works out every node's country: hints in the name right away, then a
    /// GeoIP lookup of the server address for the rest.
    pub fn refresh_countries(self: &Arc<Self>) {
        let this = self.clone();
        self.rt.spawn(async move {
            if this.isolated && !this.status().is_running() {
                this.refresh_cached_countries().await;
            } else {
                this.refresh_countries_async().await;
            }
        });
    }

    async fn refresh_countries_async(self: &Arc<Self>) {
        let _one_at_a_time = self.geo_lock.lock().await;
        let mut named = HashMap::new();
        let mut pending = Vec::new();
        for (tag, host) in geo::servers(&self.current_config_json()) {
            match geo::from_name(&tag) {
                Some(code) => {
                    named.insert(
                        tag,
                        geo::Country {
                            code: code.to_string(),
                            origin: geo::Origin::Name,
                        },
                    );
                }
                None => pending.push((tag, host)),
            }
        }
        // Earlier GeoIP answers stay visible while new ones load. A measured exit
        // outranks both the name and the server's GeoIP: relays and transit nodes
        // are entered in one country and leave from another.
        self.with(|s| {
            let old = std::mem::replace(&mut s.countries, named);
            for (tag, _) in &pending {
                if let Some(c) = old.get(tag) {
                    s.countries.insert(tag.clone(), c.clone());
                }
            }
            for (tag, (c, at)) in &s.exit_checked {
                if at.elapsed() < EXIT_REUSE {
                    s.countries.insert(tag.clone(), c.clone());
                }
            }
        });
        self.emit(Event::Proxies);
        if pending.is_empty() {
            return;
        }

        let db = self.geoip_file();
        if let Err(e) = self.ensure_geoip_db(&db).await {
            self.log_app(LogLevel::Warn, format!("GeoIP database unavailable: {e:#}"));
            return;
        }
        let routes = self.routes();
        let hosts: HashSet<String> = pending.iter().map(|(_, h)| h.clone()).collect();
        let resolved: HashMap<String, IpAddr> = futures_util::stream::iter(hosts)
            .map(|host| {
                let routes = routes.clone();
                async move {
                    let ip = geo::resolve(&host, &routes).await;
                    (host, ip)
                }
            })
            .buffer_unordered(8)
            .filter_map(|(host, ip)| async move { ip.map(|ip| (host, ip)) })
            .collect()
            .await;
        let ips: Vec<IpAddr> = resolved
            .values()
            .copied()
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let codes = match tokio::task::spawn_blocking(move || geo::lookup(&db, &ips)).await {
            Ok(Ok(codes)) => codes,
            Ok(Err(e)) => {
                self.log_app(LogLevel::Warn, format!("GeoIP lookup failed: {e:#}"));
                return;
            }
            Err(_) => return,
        };
        // Nodes whose server address can't place them get an exit check instead.
        let unsure: Vec<String> = self.with(|s| {
            let mut unsure = Vec::new();
            for (tag, host) in &pending {
                let ip = resolved.get(host);
                match (ip, ip.and_then(|ip| codes.get(ip))) {
                    _ if s
                        .exit_checked
                        .get(tag)
                        .is_some_and(|(_, at)| at.elapsed() < EXIT_REUSE) => {}
                    (Some(ip), Some(code)) if !geo::needs_exit_check(ip) => {
                        s.countries.insert(
                            tag.clone(),
                            geo::Country {
                                code: code.clone(),
                                origin: geo::Origin::Ip(*ip),
                            },
                        );
                    }
                    _ => unsure.push(tag.clone()),
                }
            }
            unsure
        });
        self.emit(Event::Proxies);
        self.refresh_region_pools();
        self.check_exits(unsure).await;
        // A region filter may now match different nodes.
        let regional = !self.settings().auto_region.is_empty()
            || self.with(|s| {
                s.providers
                    .iter()
                    .any(|p| p.own_group && p.pick.is_some() && !p.region.is_empty())
                    || s.custom_groups
                        .iter()
                        .any(|g| g.own_group && g.pick.is_some() && !g.region.is_empty())
            });
        if regional {
            self.wake_auto.notify_one();
        }
    }

    /// Asks an IP service through each node (via the hidden probe pool)
    /// where its traffic leaves. Needs the core running; answers are reused for 6 h.
    pub(super) async fn check_exits(self: &Arc<Self>, tags: Vec<String>) {
        let port = self.with(|s| s.settings.probe_port);
        if tags.is_empty() || port == 0 || !self.status().is_running() {
            return;
        }
        let api = self.api();
        futures_util::stream::iter(tags)
            .for_each_concurrent(4, |tag| {
                let (this, api) = (self.clone(), api.clone());
                async move {
                    let cached = this.with(|s| {
                        s.exit_checked
                            .get(&tag)
                            .filter(|(_, at)| at.elapsed() < EXIT_REUSE)
                            .map(|(c, _)| c.clone())
                    });
                    let country = match cached {
                        Some(c) => Some(c),
                        None => {
                            if !this.status().is_running() {
                                return;
                            }
                            let Some(lease) = this.probe_pool.acquire().await else {
                                return;
                            };
                            if api.select(&lease.tag(), &tag).await.is_err() {
                                return;
                            }
                            geo::exit_country(&lease.proxy_url(port))
                                .await
                                .map(|(ip, code)| geo::Country {
                                    code,
                                    origin: geo::Origin::Exit(ip),
                                })
                        }
                    };
                    if let Some(c) = country {
                        this.with(|s| {
                            s.exit_checked
                                .insert(tag.clone(), (c.clone(), Instant::now()));
                            s.countries.insert(tag, c);
                        });
                        this.emit(Event::Proxies);
                        this.refresh_region_pools();
                    }
                }
            })
            .await;
    }

    /// Downloads the GeoIP database when missing or older than 30 days; a
    /// stale copy is still used when the download fails.
    async fn ensure_geoip_db(&self, path: &Path) -> Result<()> {
        let age = std::fs::metadata(path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok());
        if age.is_some_and(|a| a < Duration::from_secs(30 * 86400)) {
            return Ok(());
        }
        let mut last = anyhow!("no source");
        for url in geo::DB_URLS {
            match self.download_with(url, Duration::from_secs(300)).await {
                Ok(bytes) if geo::is_database(&bytes) => {
                    if let Some(dir) = path.parent() {
                        std::fs::create_dir_all(dir)?;
                    }
                    let tmp = path.with_extension("tmp");
                    std::fs::write(&tmp, &bytes)?;
                    std::fs::rename(&tmp, path)?;
                    self.log_app(LogLevel::Info, "GeoIP database updated");
                    return Ok(());
                }
                Ok(_) => last = anyhow!("{url}: not a GeoIP database"),
                Err(e) => last = e.context(url.to_string()),
            }
        }
        if age.is_some() { Ok(()) } else { Err(last) }
    }
}
