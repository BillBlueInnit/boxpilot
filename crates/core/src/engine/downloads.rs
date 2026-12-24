use super::*;

impl Engine {
    /// Downloads a URL through the proxy when running, falling back to direct.
    pub(super) async fn download(&self, url: &str) -> Result<Vec<u8>> {
        self.download_with(url, Duration::from_secs(30)).await
    }

    /// Proxy first while the core runs, then direct.
    pub fn routes(&self) -> Vec<Route> {
        if self.status().is_running() {
            vec![Route::Proxy(self.mixed_proxy_url()), Route::Direct]
        } else {
            vec![Route::Direct]
        }
    }

    pub(super) async fn download_with(&self, url: &str, timeout: Duration) -> Result<Vec<u8>> {
        fetch::bounded_body(
            self.download_response(url, timeout).await?,
            64 * 1024 * 1024,
        )
        .await
    }

    /// Download an archive using the same proxy fallback and verification as core installs.
    pub async fn download_archive(
        &self,
        url: &str,
        size: u64,
        digest: Option<&str>,
    ) -> Result<std::fs::File> {
        let response = self
            .download_response(url, Duration::from_secs(600))
            .await?;
        crate::archive::download(response, size, digest, |_, _| {}).await
    }

    async fn download_response(&self, url: &str, timeout: Duration) -> Result<reqwest::Response> {
        let routes = self.routes();
        let mirror = self.settings().github_mirror.trim().to_string();
        let url = if !mirror.is_empty()
            && (url.starts_with("https://raw.githubusercontent.com/")
                || url.starts_with("https://github.com/"))
        {
            format!("{mirror}{url}")
        } else {
            url.to_string()
        };
        let mut last = anyhow!("no route");
        for route in &routes {
            let client = fetch::client(route, timeout, "BoxPilot")?;
            match client
                .get(&url)
                .send()
                .await
                .and_then(|r| r.error_for_status())
            {
                Ok(resp) => return Ok(resp),
                Err(e) => last = e.without_url().into(),
            }
        }
        Err(last)
    }
}
