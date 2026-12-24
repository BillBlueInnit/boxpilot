use super::*;

impl Engine {
    pub fn speed(&self, tag: &str) -> Option<speed::SpeedResult> {
        self.with(|s| s.speeds.get(tag).copied())
    }

    pub fn is_speed_testing(&self, tag: &str) -> bool {
        self.with(|s| s.speed_testing.contains(tag))
    }

    pub fn real_delay(&self, tag: &str) -> Option<Option<u32>> {
        self.with(|s| s.real_delays.get(tag).copied())
    }

    pub fn is_real_testing(&self, tag: &str) -> bool {
        self.with(|s| s.real_testing.contains(tag))
    }

    pub fn any_real_testing(&self) -> bool {
        self.with(|s| !s.real_testing.is_empty())
    }

    /// Real-connection latency through each node: concurrent HTTPS requests via
    /// the multi-slot probe pool (no data beyond the handshake).
    pub fn test_real_latency(self: &Arc<Self>, tags: Vec<String>) {
        if !self.status().is_running() {
            self.notice(NoticeKind::Warning, Msg::new("notice.start_core_first"));
            return;
        }
        let queued: Vec<String> = self.with(|s| {
            tags.into_iter()
                .filter(|t| s.real_testing.insert(t.clone()))
                .collect()
        });
        if queued.is_empty() {
            return;
        }
        self.emit(Event::Proxies);
        let this = self.clone();
        self.rt.spawn(async move {
            let port = this.with(|s| s.settings.probe_port);
            futures_util::stream::iter(queued)
                .for_each_concurrent(crate::config::PROBE_SLOTS, |tag| {
                    let this = this.clone();
                    async move {
                        let d = if port == 0 || !this.status().is_running() {
                            None
                        } else if let Some(lease) = this.probe_pool.acquire().await {
                            match this.api().select(&lease.tag(), &tag).await {
                                Ok(()) => speed::latency(&lease.proxy_url(port)).await,
                                Err(_) => None,
                            }
                        } else {
                            None
                        };
                        this.with(|s| {
                            s.real_testing.remove(&tag);
                            s.real_delays.insert(tag.clone(), d);
                        });
                        this.emit(Event::Proxies);
                    }
                })
                .await;
        });
    }

    pub fn any_speed_testing(&self) -> bool {
        self.with(|s| !s.speed_testing.is_empty())
    }

    /// Cancels any running speed test immediately.
    pub fn cancel_speed_test(&self) {
        self.speed_cancel.store(true, Ordering::Relaxed);
        let cleared = self.with(|s| {
            let had = !s.speed_testing.is_empty();
            s.speed_testing.clear();
            had
        });
        if cleared {
            self.emit(Event::Proxies);
        }
    }

    /// Download speed and real-connection latency through each node.
    ///
    /// For batches (> 1 node), runs a fast parallel liveness check first so dead
    /// nodes fail in ~2 s instead of blocking the queue, then measures alive nodes
    /// fastest-first (one at a time so local bandwidth isn't split).
    pub fn speed_test(self: &Arc<Self>, tags: Vec<String>) {
        if !self.status().is_running() {
            self.notice(NoticeKind::Warning, Msg::new("notice.start_core_first"));
            return;
        }
        let queued: Vec<String> = self.with(|s| {
            tags.into_iter()
                .filter(|t| s.speed_testing.insert(t.clone()))
                .collect()
        });
        if queued.is_empty() {
            return;
        }
        self.speed_cancel.store(false, Ordering::Relaxed);
        self.emit(Event::Proxies);
        let this = self.clone();
        self.rt.spawn(async move {
            let mut order = queued;
            if order.len() > 1 {
                // Phase 1: fast parallel liveness pre-check via Clash API delay (3 s timeout).
                let api = this.api();
                let url = this.settings().urltest_url;
                let checked: Vec<(String, Option<u32>)> = futures_util::stream::iter(order)
                    .map(|tag| {
                        let (api, url, cancel) =
                            (api.clone(), url.clone(), this.speed_cancel.clone());
                        async move {
                            if cancel.load(Ordering::Relaxed) {
                                return (tag, None);
                            }
                            let d = api.delay(&tag, &url, 3000).await.ok();
                            (tag, d)
                        }
                    })
                    .buffer_unordered(16)
                    .collect()
                    .await;
                let mut alive: Vec<(String, u32)> = Vec::new();
                for (tag, delay) in checked {
                    if this.speed_cancel.load(Ordering::Relaxed) {
                        this.with(|s| s.speed_testing.remove(&tag));
                        continue;
                    }
                    match delay {
                        Some(ms) => {
                            this.with(|s| s.delays.insert(tag.clone(), Some(ms)));
                            alive.push((tag, ms));
                        }
                        None => {
                            // Dead node: mark failed immediately without wasting download time.
                            this.with(|s| {
                                s.speed_testing.remove(&tag);
                                s.delays.insert(tag.clone(), None);
                                s.speeds.insert(tag.clone(), speed::SpeedResult::default());
                                s.real_delays.insert(tag.clone(), None);
                            });
                        }
                    }
                }
                this.emit(Event::Proxies);
                alive.sort_by_key(|(_, ms)| *ms);
                order = alive.into_iter().map(|(tag, _)| tag).collect();
            }

            // Phase 2: measure alive nodes sequentially for accurate unsplit throughput.
            for tag in order {
                if this.speed_cancel.load(Ordering::Relaxed) || !this.status().is_running() {
                    this.with(|s| s.speed_testing.remove(&tag));
                    continue;
                }
                let result = this
                    .speed_test_one_cancellable(&tag, speed::DOWNLOAD_BYTES)
                    .await;
                let cancelled = this.speed_cancel.load(Ordering::Relaxed);
                this.with(|s| {
                    s.speed_testing.remove(&tag);
                    if !cancelled {
                        s.speeds.insert(tag.clone(), result);
                        s.real_delays.insert(tag.clone(), result.latency_ms);
                    }
                });
                this.emit(Event::Proxies);
            }
        });
    }

    pub(super) async fn speed_test_one(&self, tag: &str, bytes: u64) -> speed::SpeedResult {
        let port = self.with(|s| s.settings.probe_port);
        if port == 0 || !self.status().is_running() {
            return speed::SpeedResult::default();
        }
        let Some(lease) = self.probe_pool.acquire().await else {
            return speed::SpeedResult::default();
        };
        if self.api().select(&lease.tag(), tag).await.is_err() {
            return speed::SpeedResult::default();
        }
        speed::measure(&lease.proxy_url(port), bytes).await
    }

    async fn speed_test_one_cancellable(&self, tag: &str, bytes: u64) -> speed::SpeedResult {
        let port = self.with(|s| s.settings.probe_port);
        if port == 0 || !self.status().is_running() || self.speed_cancel.load(Ordering::Relaxed) {
            return speed::SpeedResult::default();
        }
        let Some(lease) = self.probe_pool.acquire().await else {
            return speed::SpeedResult::default();
        };
        if self.speed_cancel.load(Ordering::Relaxed)
            || self.api().select(&lease.tag(), tag).await.is_err()
        {
            return speed::SpeedResult::default();
        }
        speed::measure_cancellable(&lease.proxy_url(port), bytes, &self.speed_cancel).await
    }
}
