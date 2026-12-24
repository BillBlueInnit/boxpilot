//! Portable priority routes. The UI edits this model, and the tester and
//! sing-box compiler consume the same normalized conditions and node identities.
use crate::model::{AutoStrategy, Node};
use crate::rules::{domain_matches_suffix, ip_in_cidr};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::net::IpAddr;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Routing {
    pub rules: Vec<Rule>,
    /// Membership is attached to the stable group id, never a translated name.
    pub pools: BTreeMap<String, Pool>,
    /// Named pools share membership, while each route keeps its own selection strategy.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub named_pools: BTreeMap<String, String>,
}
impl Routing {
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty() && self.pools.is_empty() && self.named_pools.is_empty()
    }
    pub fn owner(&self, key: &str) -> Option<&Rule> {
        self.rules
            .iter()
            .find(|r| r.exclusive && r.output == Output::Fixed && r.fixed == key)
    }
    /// A dangling named reference must never widen the candidate set.
    pub fn eligible(&self, r: &Rule, node: &Candidate) -> bool {
        if self.owner(&node.key).is_some() {
            return false;
        }
        if r.pool_id.is_empty() {
            self.pools.get(&r.key()).is_none_or(|p| p.accepts(node))
        } else {
            self.named_pools.contains_key(&r.pool_id)
                && self.pools.get(&r.pool_id).is_some_and(|p| p.accepts(node))
        }
    }
    pub fn validate(&self) -> Result<()> {
        let mut ids = BTreeSet::new();
        for r in &self.rules {
            ensure!(!r.id.is_empty() && ids.insert(&r.id), "duplicate rule id");
            ensure!(!r.conditions.is_empty(), "missing condition");
            for condition in &r.conditions {
                condition.normalized()?;
            }
            if r.output == Output::Auto && !r.pool_id.is_empty() {
                ensure!(
                    self.named_pools.contains_key(&r.pool_id)
                        && self.pools.contains_key(&r.pool_id),
                    "missing node pool"
                );
            }
            if r.output == Output::Fixed {
                ensure!(!r.fixed.is_empty(), "missing node");
                ensure!(
                    self.owner(&r.fixed).is_none_or(|owner| owner.id == r.id),
                    "node is reserved by another rule"
                );
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct Pool {
    /// None follows subscription changes. Some(empty) deliberately matches nothing.
    pub selected: Option<BTreeSet<String>>,
    /// Strict membership filter. Unknown countries never satisfy a non-empty region.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub region: String,
    pub keyword: String,
    pub protocol: String,
    pub source: String,
}
impl Pool {
    pub fn accepts(&self, n: &Candidate) -> bool {
        self.selected
            .as_ref()
            .is_none_or(|set| set.contains(&n.key))
            && (self.region.is_empty() || self.region.eq_ignore_ascii_case(&n.country))
            && (self.protocol.is_empty() || self.protocol.eq_ignore_ascii_case(&n.protocol))
            && (self.source.is_empty() || self.source == n.source)
            && (self.keyword.trim().is_empty()
                || n.name
                    .to_lowercase()
                    .contains(&self.keyword.trim().to_lowercase()))
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Candidate {
    pub key: String,
    pub name: String,
    pub country: String,
    pub source: String,
    pub protocol: String,
}
impl Candidate {
    pub fn from_node(node: &Node, source: &str) -> Self {
        // An outbound identity survives display-name changes and ordering changes.
        // Never bind a deleted node's dedicated rule to a same-name replacement.
        let mut data = node.outbound.clone();
        if let Some(o) = data.as_object_mut() {
            o.remove("tag");
        }
        data.sort_all_objects();
        let bytes = serde_json::to_vec(&(&node.protocol, &node.server, node.port, data))
            .expect("JSON value");
        Self {
            key: format!("{:x}", Sha256::digest(bytes)),
            name: node.name.clone(),
            country: crate::geo::from_name(&node.name)
                .unwrap_or_default()
                .to_owned(),
            protocol: node.protocol.clone(),
            source: source.into(),
        }
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Output {
    Proxy,
    Group,
    Fixed,
    Auto,
    Direct,
    Reject,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Kind {
    Service,
    Suffix,
    Exact,
    Keyword,
    Ip,
    Port,
    Process,
}
// Only service-specific hosts belong here. Shared SSO, CDN and cloud roots
// would also capture unrelated browsing. Keep web-only exceptions separate.
const GPT: &[&str] = &[
    "chatgpt.com",
    "openai.com",
    "oaistatic.com",
    "oaiusercontent.com",
];
const CLAUDE: &[&str] = &[
    "claude.ai",
    "anthropic.com",
    "claude.com",
    "claude.app",
    "claudeusercontent.com",
    "claudemcpcontent.com",
];
const GEMINI_WEB: &[&str] = &["gemini.google.com", "gemini.gstatic.com"];
const GEMINI_API: &[&str] = &["aistudio.google.com", "generativelanguage.googleapis.com"];
const ANTIGRAVITY: &[&str] = &[
    "antigravity.google",
    "antigravity.google.com",
    "cloudcode-pa.googleapis.com",
    "daily-cloudcode-pa.googleapis.com",
    "aicode.googleapis.com",
    "businessaicode.googleapis.com",
    "businessaicode.us.rep.googleapis.com",
    "businessaicode.eu.rep.googleapis.com",
    "businessaicode.mtls.googleapis.com",
    "antigravity-hub-auto-updater-974169037036.us-central1.run.app",
    "antigravity-cli-auto-updater-974169037036.us-central1.run.app",
];
pub(crate) static AI_DOMAINS: std::sync::LazyLock<Vec<&'static str>> =
    std::sync::LazyLock::new(|| {
        [
            GPT,
            CLAUDE,
            GEMINI_WEB,
            GEMINI_API,
            ANTIGRAVITY,
            &[
                "perplexity.ai",
                "grok.com",
                "x.ai",
                "cursor.sh",
                "cursor.com",
                "poe.com",
                "copilot.microsoft.com",
            ],
        ]
        .concat()
    });

pub(crate) fn ai_domain(domain: &str) -> bool {
    AI_DOMAINS.iter().any(|s| domain_matches_suffix(domain, s))
}
pub const SERVICES: &[(&str, &[&str])] = &[
    ("ChatGPT", GPT),
    ("Claude", CLAUDE),
    ("Antigravity", ANTIGRAVITY),
    ("Gemini Web", GEMINI_WEB),
    ("Gemini API", GEMINI_API),
    // Preserve the exact scope of existing saved Gemini rules.
    (
        "Gemini",
        &[
            "gemini.google.com",
            "aistudio.google.com",
            "generativelanguage.googleapis.com",
        ],
    ),
    (
        "GitHub",
        &["github.com", "githubusercontent.com", "githubassets.com"],
    ),
    (
        "YouTube",
        &["youtube.com", "youtu.be", "googlevideo.com", "ytimg.com"],
    ),
    ("Netflix", &["netflix.com", "nflxvideo.net", "nflximg.net"]),
    ("Telegram", &["telegram.org", "t.me", "telegram.me"]),
    (
        "Steam",
        &["steampowered.com", "steamcommunity.com", "steamstatic.com"],
    ),
];
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Condition {
    pub kind: Kind,
    pub value: String,
}
impl Condition {
    pub fn normalized(&self) -> Result<Vec<String>> {
        if self.kind == Kind::Service {
            let domains = SERVICES
                .iter()
                .find(|(k, _)| *k == self.value)
                .ok_or_else(|| anyhow::anyhow!("unknown service"))?
                .1;
            return Ok(domains.iter().map(|s| s.to_string()).collect());
        }
        let mut result = Vec::new();
        for raw in self
            .value
            .split([',', '，', '|', '\n'])
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let value = match self.kind {
                Kind::Ip => {
                    let (host, prefix) = raw
                        .split_once('/')
                        .map_or((raw, None), |(a, b)| (a, Some(b)));
                    let addr = host.parse::<IpAddr>()?;
                    let max = if addr.is_ipv4() { 32 } else { 128 };
                    let n = prefix.map(str::parse::<u8>).transpose()?.unwrap_or(max);
                    ensure!(n <= max, "invalid prefix");
                    format!("{addr}/{n}")
                }
                Kind::Port => {
                    let port = raw.parse::<u16>()?;
                    ensure!(port > 0, "invalid port");
                    port.to_string()
                }
                Kind::Exact | Kind::Suffix => {
                    let domain = raw.trim_start_matches("*.").trim_matches('.');
                    let url = if domain.contains("://") {
                        domain.to_string()
                    } else {
                        format!("https://{domain}")
                    };
                    let parsed = reqwest::Url::parse(&url)?;
                    let host = parsed.host_str().unwrap_or_default().trim_end_matches('.');
                    ensure!(
                        !host.is_empty()
                            && !host.contains(['*', '[', ']'])
                            && host.parse::<IpAddr>().is_err(),
                        "expected domain"
                    );
                    host.to_ascii_lowercase()
                }
                Kind::Keyword => raw.to_lowercase(),
                _ => raw.to_owned(),
            };
            result.push(value);
        }
        ensure!(!result.is_empty(), "empty condition");
        Ok(result)
    }
    fn json(&self) -> Result<Value> {
        let values = self.normalized()?;
        Ok(match self.kind {
            Kind::Service | Kind::Suffix => json!({"domain_suffix":values}),
            Kind::Exact => json!({"domain":values}),
            Kind::Keyword => json!({"domain_keyword":values}),
            Kind::Ip => json!({"ip_cidr":values}),
            Kind::Port => {
                json!({"port":values.iter().map(|s|s.parse::<u16>()).collect::<Result<Vec<_>,_>>()?})
            }
            Kind::Process => json!({"process_name":values}),
        })
    }
    fn matches(
        &self,
        domain: Option<&str>,
        ip: Option<IpAddr>,
        port: Option<u16>,
        process: Option<&str>,
    ) -> bool {
        self.normalized().is_ok_and(|vs| {
            vs.iter().any(|v| match self.kind {
                Kind::Service | Kind::Suffix => domain.is_some_and(|d| domain_matches_suffix(d, v)),
                Kind::Exact => domain.is_some_and(|d| v.eq_ignore_ascii_case(d)),
                Kind::Keyword => domain.is_some_and(|d| d.contains(v)),
                Kind::Ip => ip.is_some_and(|i| ip_in_cidr(i, v)),
                Kind::Port => port.is_some_and(|p| v.parse::<u16>() == Ok(p)),
                Kind::Process => process.is_some_and(|p| p.eq_ignore_ascii_case(v)),
            })
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Rule {
    pub id: String,
    pub enabled: bool,
    pub conditions: Vec<Condition>,
    pub all: bool,
    pub output: Output,
    pub fixed: String,
    /// Shared pool key for Auto or stable custom selector id for Group.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pool_id: String,
    pub exclusive: bool,
    pub strategy: AutoStrategy,
}
impl Default for Rule {
    fn default() -> Self {
        Self {
            id: crate::model::new_id(),
            enabled: true,
            conditions: vec![Condition {
                kind: Kind::Suffix,
                value: String::new(),
            }],
            all: true,
            output: Output::Proxy,
            pool_id: String::new(),
            fixed: String::new(),
            exclusive: false,
            strategy: AutoStrategy::Quickest,
        }
    }
}
impl Rule {
    pub fn key(&self) -> String {
        format!("route:{}", self.id)
    }
    pub fn label(&self) -> String {
        self.conditions
            .iter()
            .map(|c| c.value.clone())
            .collect::<Vec<_>>()
            .join(if self.all { " ∧ " } else { " ∨ " })
    }
    pub fn matches(
        &self,
        domain: Option<&str>,
        ip: Option<IpAddr>,
        port: Option<u16>,
        process: Option<&str>,
    ) -> bool {
        let mut hit = self
            .conditions
            .iter()
            .map(|c| c.matches(domain, ip, port, process));
        self.enabled
            && !self.conditions.is_empty()
            && if self.all {
                hit.all(|b| b)
            } else {
                hit.any(|b| b)
            }
    }
    pub(crate) fn compile(&self) -> Result<Value> {
        let mut rules = self
            .conditions
            .iter()
            .map(Condition::json)
            .collect::<Result<Vec<_>>>()?;
        ensure!(!rules.is_empty(), "no conditions");
        if rules.len() == 1 {
            return Ok(rules.remove(0));
        }
        Ok(json!({"type":"logical","mode":if self.all{"and"}else{"or"},"rules":rules}))
    }
}
