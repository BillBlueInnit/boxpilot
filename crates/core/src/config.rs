//! Generates a complete sing-box configuration from settings and nodes.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::IpAddr;

use serde_json::{Map, Value, json};

use crate::model::{Node, Settings};
use crate::rules::{CustomRuleGroup, GROUP_PREFIX, RuleFormat, RuleProvider};

pub const TAG_PROXY: &str = "Proxy";
pub const TAG_AUTO: &str = "Auto";
pub const TAG_DIRECT: &str = "direct";
/// Legacy single probe selector tag (kept for compatibility; probe slots use `probe_tag`).
pub const TAG_PROBE: &str = "BoxPilot-probe";
/// Number of concurrent probe selectors sharing the single internal `probe-in` port via `auth_user`.
pub const PROBE_SLOTS: usize = 8;
pub const PROBE_PASS: &str = "bp";
const PROBE_INBOUND: &str = "probe-in";
const RESERVED: &[&str] = &[
    TAG_PROXY, TAG_AUTO, TAG_DIRECT, TAG_PROBE, "GLOBAL", "REJECT", "DIRECT",
];

pub fn probe_tag(slot: usize) -> String {
    format!("{TAG_PROBE}-{slot}")
}

pub fn probe_user(slot: usize) -> String {
    format!("p{slot}")
}

pub fn is_probe_tag(tag: &str) -> bool {
    tag == TAG_PROBE || tag.starts_with("BoxPilot-probe-")
}

/// sing-box version, used to emit options the running core understands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CoreVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl CoreVersion {
    pub const MIN_SUPPORTED: CoreVersion = CoreVersion {
        major: 1,
        minor: 12,
        patch: 0,
    };

    /// Parses `sing-box version 1.14.4` or `1.15.0-alpha.17`, returning both
    /// the numeric `(major, minor, patch)` and the full version string including
    /// any prerelease suffix (e.g. `1.15.0-alpha.17`).
    pub fn parse_full(text: &str) -> Option<(Self, String)> {
        let token = text.split_whitespace().find_map(|raw| {
            let t = raw.trim_matches(|c: char| matches!(c, ',' | ';' | ')' | '('));
            let s = t.strip_prefix(['v', 'V']).unwrap_or(t);
            (s.chars().next().is_some_and(|c| c.is_ascii_digit()) && s.contains('.')).then_some(s)
        })?;
        let core = token.split(['-', '+']).next()?;
        let mut parts = core.split('.').map(|s| s.parse::<u32>().ok());
        let ver = Self {
            major: parts.next()??,
            minor: parts.next()??,
            patch: parts.next().flatten().unwrap_or(0),
        };
        Some((ver, token.to_string()))
    }

    /// Parses `sing-box version 1.14.4` or `1.14.4-beta.1`.
    pub fn parse(text: &str) -> Option<Self> {
        Self::parse_full(text).map(|(v, _)| v)
    }

    /// Compares two SemVer strings including prerelease tags (`1.15.0 > 1.15.0-rc.1
    /// > 1.15.0-beta.2 > 1.15.0-alpha.17 > 1.15.0-alpha.2 > 1.14.4`).
    pub fn compare_semver(a: &str, b: &str) -> Option<std::cmp::Ordering> {
        let (va, sa) = Self::parse_full(a)?;
        let (vb, sb) = Self::parse_full(b)?;
        let ord = va.cmp(&vb);
        if ord != std::cmp::Ordering::Equal {
            return Some(ord);
        }
        let pre_a = sa
            .split('+')
            .next()
            .unwrap_or(&sa)
            .split_once('-')
            .map(|(_, p)| p);
        let pre_b = sb
            .split('+')
            .next()
            .unwrap_or(&sb)
            .split_once('-')
            .map(|(_, p)| p);
        Some(match (pre_a, pre_b) {
            (None, None) => std::cmp::Ordering::Equal,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (Some(_), None) => std::cmp::Ordering::Less,
            (Some(pa), Some(pb)) => {
                let mut ia = pa.split('.');
                let mut ib = pb.split('.');
                loop {
                    match (ia.next(), ib.next()) {
                        (None, None) => break std::cmp::Ordering::Equal,
                        (None, Some(_)) => break std::cmp::Ordering::Less,
                        (Some(_), None) => break std::cmp::Ordering::Greater,
                        (Some(xa), Some(xb)) => {
                            let c = match (xa.parse::<u64>(), xb.parse::<u64>()) {
                                (Ok(na), Ok(nb)) => na.cmp(&nb),
                                (Ok(_), Err(_)) => std::cmp::Ordering::Less,
                                (Err(_), Ok(_)) => std::cmp::Ordering::Greater,
                                (Err(_), Err(_)) => {
                                    xa.to_ascii_lowercase().cmp(&xb.to_ascii_lowercase())
                                }
                            };
                            if c != std::cmp::Ordering::Equal {
                                break c;
                            }
                        }
                    }
                }
            }
        })
    }

    pub fn at_least(&self, major: u32, minor: u32) -> bool {
        (self.major, self.minor) >= (major, minor)
    }
}

impl std::fmt::Display for CoreVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Nodes of one enabled subscription.
pub struct NodeGroup<'a> {
    pub name: &'a str,
    pub nodes: &'a [Node],
}

pub struct BuildInput<'a> {
    pub settings: &'a Settings,
    pub groups: Vec<NodeGroup<'a>>,
    pub version: CoreVersion,
    /// When set, rule-sets are referenced as local files `<dir>/<tag>.srs`
    /// managed by the app; rules whose file is missing are left out.
    /// When `None`, sing-box downloads them itself (remote rule-sets).
    pub rule_set_dir: Option<&'a std::path::Path>,
    /// Imported rule-sets, applied in order after the custom rules.
    pub providers: &'a [RuleProvider],
    /// User-defined groups inside Custom Rules (`#!group <name>` sections).
    pub custom_groups: &'a [CustomRuleGroup],
}

/// Where a provider's converted rule-set is stored.
pub fn provider_file(dir: &std::path::Path, p: &RuleProvider) -> Option<std::path::PathBuf> {
    let ext = match p.stored? {
        RuleFormat::SingBoxBinary => "srs",
        _ => "json",
    };
    Some(dir.join(format!("{}.{ext}", p.tag())))
}

fn apply_target(rule: &mut Map<String, Value>, target: &str, known_tags: &HashSet<String>) -> bool {
    match target.to_ascii_lowercase().as_str() {
        "proxy" => {
            rule.insert("outbound".into(), json!(TAG_PROXY));
        }
        "direct" => {
            rule.insert("outbound".into(), json!(TAG_DIRECT));
        }
        "reject" | "block" => {
            rule.insert("action".into(), json!("reject"));
        }
        _ if known_tags.contains(target) => {
            rule.insert("outbound".into(), json!(target));
        }
        _ => {
            rule.insert("outbound".into(), json!(TAG_PROXY));
            return false;
        }
    }
    true
}

/// A rule-set the configuration wants, with where to download it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleSetSpec {
    pub tag: String,
    pub url: String,
}

pub struct BuiltConfig {
    pub config: Value,
    pub node_count: usize,
    /// Warnings about custom rules that were ignored.
    pub warnings: Vec<String>,
    /// Every rule-set referenced by the settings (present or not).
    pub rule_sets: Vec<RuleSetSpec>,
    /// Rule-sets that were left out because their local file is missing.
    pub missing_rule_sets: Vec<RuleSetSpec>,
    /// The node group of each rule-set that has one: (provider id, group tag).
    pub provider_groups: Vec<(String, String)>,
    pub priority_groups: Vec<(String, String)>,
    /// Leaf restrictions indexed by the actual selector tag.
    pub restricted_members: HashMap<String, Vec<String>>,
    /// The node group of each custom rule group that has one: (group id, group tag).
    pub custom_rule_groups: Vec<(String, String)>,
}

pub fn rule_set_file(dir: &std::path::Path, tag: &str) -> std::path::PathBuf {
    dir.join(format!("{tag}.srs"))
}

pub(crate) struct TagAllocator {
    used: HashSet<String>,
}

impl TagAllocator {
    pub(crate) fn new() -> Self {
        let mut used: HashSet<String> = RESERVED.iter().map(|s| s.to_string()).collect();
        for slot in 0..PROBE_SLOTS {
            used.insert(probe_tag(slot));
        }
        Self { used }
    }

    pub(crate) fn alloc(&mut self, wanted: &str) -> String {
        let base = if wanted.trim().is_empty() {
            "node"
        } else {
            wanted.trim()
        };
        if self.used.insert(base.to_string()) {
            return base.to_string();
        }
        (2..)
            .map(|i| format!("{base} ({i})"))
            .find(|t| self.used.insert(t.clone()))
            .unwrap()
    }
}

/// The TUN peer address. DNS sent there enters TUN and the DNS hijack
/// answers it; macOS points its network services here while TUN runs.
pub const TUN_DNS: &str = "172.19.0.2";

/// Sends the core's system-resolver lookups (`local` DNS servers, used to
/// find DoH hosts by name) to `upstream`. While the system's DNS points at
/// TUN they would otherwise come back to the core itself.
pub fn use_upstream_for_local_dns(config: &mut Value, upstream: IpAddr) {
    let Some(servers) = config
        .pointer_mut("/dns/servers")
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    for server in servers.iter_mut().filter(|s| s["type"] == "local") {
        let tag = server["tag"].clone();
        *server = json!({ "type": "udp", "tag": tag, "server": upstream.to_string() });
    }
}

pub fn build_config(input: &BuildInput) -> BuiltConfig {
    build_config_with_countries(input, &HashMap::new())
}

pub(crate) fn build_config_with_countries(
    input: &BuildInput,
    countries: &HashMap<String, crate::geo::Country>,
) -> BuiltConfig {
    let s = input.settings;
    let v = input.version;
    let mut tags = TagAllocator::new();
    let mut outbounds: Vec<Value> = Vec::new();
    let mut endpoints: Vec<Value> = Vec::new();
    let mut all_tags: Vec<String> = Vec::new();
    let mut catalog = Vec::new();
    let mut dedicated = HashSet::new();
    let mut priority_groups = Vec::new();
    let mut restricted_members = HashMap::new();
    let mut group_tags: Vec<String> = Vec::new();
    let mut group_outbounds: Vec<Value> = Vec::new();

    let multi = input.groups.iter().filter(|g| !g.nodes.is_empty()).count() > 1;
    for group in &input.groups {
        if group.nodes.is_empty() {
            continue;
        }
        let mut members = Vec::new();
        for node in group.nodes {
            let tag = tags.alloc(&node.name);
            let mut ob = node.outbound.clone();
            if let Some(obj) = ob.as_object_mut() {
                obj.insert("tag".into(), json!(tag));
                obj.insert("type".into(), json!(node.protocol));
            }
            if node.is_endpoint() {
                endpoints.push(ob);
            } else {
                outbounds.push(ob);
            }
            if !s.routing.is_empty() {
                let mut candidate = crate::routing::Candidate::from_node(node, group.name);
                if let Some(country) = countries.get(&tag) {
                    candidate.country.clone_from(&country.code);
                }
                let reserved = s.routing.owner(&candidate.key).is_some();
                catalog.push((candidate, tag.clone()));
                if reserved {
                    dedicated.insert(tag);
                    continue;
                }
            }
            members.push(tag.clone());
            all_tags.push(tag);
        }
        if multi && !members.is_empty() {
            let gtag = tags.alloc(group.name);
            group_outbounds.push(json!({
                "type": "selector",
                "tag": gtag,
                "outbounds": members,
                "interrupt_exist_connections": true,
            }));
            group_tags.push(gtag);
        }
    }

    let mut head: Vec<Value> = Vec::new();
    let mut proxy_members: Vec<String> = Vec::new();
    if !all_tags.is_empty() {
        proxy_members.push(TAG_AUTO.into());
        proxy_members.extend(group_tags.iter().cloned());
        proxy_members.extend(all_tags.iter().cloned());
    }
    proxy_members.push(TAG_DIRECT.into());
    head.push(json!({
        "type": "selector",
        "tag": TAG_PROXY,
        "outbounds": proxy_members,
        "default": if all_tags.is_empty() { TAG_DIRECT } else { TAG_AUTO },
        "interrupt_exist_connections": true,
    }));
    if !all_tags.is_empty() {
        // BoxPilot picks Auto's node through the Clash API (the engine's auto
        // loop), so changing how it picks or which region never touches the
        // config, and never restarts the core.
        head.push(json!({
            "type": "selector",
            "tag": TAG_AUTO,
            "outbounds": all_tags,
            "default": all_tags[0],
            "interrupt_exist_connections": false,
        }));
    }
    let probe = !all_tags.is_empty() && s.probe_port != 0;
    if probe {
        for slot in 0..PROBE_SLOTS {
            head.push(json!({
                "type": "selector",
                "tag": probe_tag(slot),
                "outbounds": all_tags,
                "default": all_tags[0],
                "interrupt_exist_connections": false,
            }));
        }
    }
    head.extend(group_outbounds);
    // Rule-set groups go in ahead of the nodes, after the subscription groups.
    let outbounds_len = outbounds.len();
    head.extend(outbounds);
    head.push(json!({ "type": "direct", "tag": TAG_DIRECT }));

    let mut rule_sets = RuleSets::new(s, v, input.rule_set_dir);
    let mut warnings = Vec::new();
    let base_known = all_known_tags(&head, &endpoints);

    // Allocate selectors for user-defined custom rule groups FIRST (ahead of rule-set groups)
    // so custom groups appear prominently on the Proxies page and can also be targeted by rules.
    let mut custom_rule_groups = Vec::new();
    let mut custom_group_targets: HashMap<String, Option<String>> = HashMap::new();
    let mut custom_group_order: Vec<String> = Vec::new();
    for g in input.custom_groups {
        let key = g.name.trim().to_ascii_lowercase();
        if key.is_empty() {
            continue;
        }
        if !g.enabled {
            custom_group_targets.insert(key, None);
            continue;
        }
        custom_group_order.push(key.clone());
        if g.own_group && g.can_own_group() && !all_tags.is_empty() {
            let gtag = tags.alloc(if g.name.trim().is_empty() {
                "Custom"
            } else {
                g.name.trim()
            });
            let start = match g.target.to_ascii_lowercase().as_str() {
                "direct" => TAG_DIRECT.to_string(),
                _ if base_known.contains(&g.target) => g.target.clone(),
                _ => TAG_PROXY.to_string(),
            };
            let mut members = vec![TAG_PROXY.to_string()];
            members.extend(group_tags.iter().cloned());
            members.extend(all_tags.iter().cloned());
            members.push(TAG_DIRECT.into());
            let start = if members.contains(&start) {
                start
            } else {
                TAG_PROXY.to_string()
            };
            head.insert(
                head.len() - 1 - outbounds_len,
                json!({
                    "type": "selector",
                    "tag": gtag,
                    "outbounds": members,
                    "default": start,
                    "interrupt_exist_connections": true,
                }),
            );
            custom_rule_groups.push((g.id.clone(), gtag.clone()));
            custom_group_targets.insert(key, Some(gtag));
        } else {
            let restricted = g.own_group
                && g.can_own_group()
                && all_tags.is_empty()
                && s.routing.pools.contains_key(&format!("custom:{}", g.id));
            custom_group_targets.insert(
                key,
                Some(if restricted {
                    "reject".to_owned()
                } else {
                    g.target.clone()
                }),
            );
        }
    }

    // Prepare enabled rule-sets and allocate their own node groups BEFORE
    // parsing custom rules so custom rules can also target a rule-set's own group.
    let mut provider_groups = Vec::new();
    let mut provider_rules = Vec::new();
    let mut proxy_dns_sets: Vec<String> = Vec::new();
    {
        for p in crate::rules::ordered_providers(input.providers) {
            let mut tags_for_provider = Vec::new();
            // Include the shipped list even before the first update, and retain
            // any additional coverage supplied by the downloaded rule-set.
            if p.is_ai() {
                let tag = format!("{}-builtin", p.tag());
                let local = json!({
                    "type": "inline",
                    "tag": tag,
                    "rules": [{"domain_suffix": &*crate::routing::AI_DOMAINS}]
                });
                rule_sets.sets.insert(tag.clone(), local);
                tags_for_provider.push(tag);
            }
            if let Some(path) = input
                .rule_set_dir
                .and_then(|dir| provider_file(dir, p))
                .filter(|f| f.is_file())
            {
                let tag = p.tag();
                let format = if p.stored == Some(RuleFormat::SingBoxBinary) {
                    "binary"
                } else {
                    "source"
                };
                rule_sets.sets.insert(
                    tag.clone(),
                    json!({"type":"local","tag":tag,"format":format,"path":path.to_string_lossy()}),
                );
                tags_for_provider.push(tag);
            }
            if tags_for_provider.is_empty() {
                continue;
            }
            let mut rule = Map::new();
            rule.insert("rule_set".into(), json!(tags_for_provider));
            if !apply_target(&mut rule, &p.target, &base_known) {
                warnings.push(format!(
                    "rule-set {}: unknown target `{}`, using Proxy",
                    p.name, p.target
                ));
            }
            let is_direct_or_reject = matches!(
                p.target.to_ascii_lowercase().as_str(),
                "direct" | "reject" | "block"
            );
            if p.own_group && p.can_own_group() && !all_tags.is_empty() {
                // A selector of its own: it starts on the rule-set's target and
                // can be switched by hand or picked for like Auto.
                let gtag = tags.alloc(if p.name.trim().is_empty() {
                    "Rule-set"
                } else {
                    &p.name
                });
                let start = rule
                    .get("outbound")
                    .and_then(Value::as_str)
                    .unwrap_or(TAG_PROXY)
                    .to_string();
                let mut members = vec![TAG_PROXY.to_string()];
                members.extend(group_tags.iter().cloned());
                members.extend(all_tags.iter().cloned());
                members.push(TAG_DIRECT.into());
                let start = if members.contains(&start) {
                    start
                } else {
                    TAG_PROXY.to_string()
                };
                head.insert(
                    head.len() - 1 - outbounds_len,
                    json!({
                        "type": "selector",
                        "tag": gtag,
                        "outbounds": members,
                        "default": start,
                        "interrupt_exist_connections": true,
                    }),
                );
                rule.insert("outbound".into(), json!(gtag));
                provider_groups.push((p.id.clone(), gtag));
            }
            if !is_direct_or_reject || (p.own_group && p.can_own_group()) {
                proxy_dns_sets.extend(tags_for_provider);
            }
            if p.own_group
                && p.can_own_group()
                && all_tags.is_empty()
                && s.routing.pools.contains_key(&format!("rule:{}", p.id))
            {
                rule.remove("outbound");
                rule.insert("action".into(), json!("reject"));
            }
            provider_rules.push(Value::Object(rule));
        }
    }

    let known = all_known_tags(&head, &endpoints);
    let mut custom = parse_custom_rules(
        &s.custom_rules,
        &custom_group_targets,
        &custom_group_order,
        &mut rule_sets,
        &known,
        &mut warnings,
    );
    custom.extend(provider_rules);

    // Dedicated nodes are physical outbounds. Protect every legacy entry
    // point, including raw rule targets and selector indirection.
    let mut blocked = dedicated.clone();
    let mut restrict = |tag: &str, key: String| {
        if let Some(pool) = s.routing.pools.get(&key) {
            let members: Vec<_> = catalog
                .iter()
                .filter(|(n, t)| !dedicated.contains(t) && pool.accepts(n))
                .map(|(_, t)| t.clone())
                .collect();
            if members.is_empty() {
                blocked.insert(tag.to_owned());
            }
            restricted_members.insert(tag.to_owned(), members);
        }
    };
    restrict(TAG_AUTO, "auto".into());
    for (id, tag) in &custom_rule_groups {
        restrict(tag, format!("custom:{id}"));
    }
    for (id, tag) in &provider_groups {
        restrict(tag, format!("rule:{id}"));
    }
    if (!dedicated.is_empty() && all_tags.is_empty()) || blocked.contains(TAG_AUTO) {
        blocked.insert(TAG_PROXY.into());
        blocked.insert(TAG_AUTO.into());
    }
    // A restricted selector contains only eligible leaves, never nested groups
    // that could select an arbitrary node or silently fall back to Direct.
    head.retain_mut(|ob| {
        if ob["type"] != "selector" {
            return true;
        }
        let tag = ob["tag"].as_str().unwrap_or_default().to_owned();
        if let Some(allowed) = restricted_members.get(&tag) {
            if allowed.is_empty() {
                return false;
            }
            ob["outbounds"] = json!(allowed);
            ob["default"] = json!(allowed[0]);
        } else if blocked.contains(TAG_AUTO) && tag == TAG_PROXY {
            if let Some(list) = ob["outbounds"].as_array_mut() {
                list.retain(|v| v != TAG_AUTO);
            }
            ob["default"] = ob["outbounds"][0].clone();
        }
        true
    });
    if restricted_members.contains_key(TAG_AUTO) {
        for (_, tag) in custom_rule_groups.iter().chain(provider_groups.iter()) {
            restricted_members
                .entry(tag.clone())
                .or_insert_with(|| all_tags.clone());
        }
    }
    for entry in &mut custom {
        if entry["outbound"]
            .as_str()
            .is_some_and(|t| blocked.contains(t))
        {
            if let Some(obj) = entry.as_object_mut() {
                obj.remove("outbound");
            }
            entry["action"] = json!("reject");
        }
    }
    let mut priority = Vec::new();
    for r in s.routing.rules.iter().filter(|r| r.enabled) {
        let Ok(mut filter) = r.compile() else {
            warnings.push(format!("invalid route {}", r.id));
            continue;
        };
        use crate::routing::Output;
        let target = match r.output {
            Output::Proxy => {
                (!blocked.contains(TAG_PROXY) && !all_tags.is_empty()).then(|| TAG_PROXY.to_owned())
            }
            Output::Group => {
                let (groups, key) = if let Some(id) = r.pool_id.strip_prefix("rule:") {
                    (&provider_groups, id)
                } else {
                    (&custom_rule_groups, r.pool_id.as_str())
                };
                groups
                    .iter()
                    .find(|(id, tag)| id == key && !blocked.contains(tag))
                    .map(|(_, tag)| tag.clone())
            }
            Output::Fixed => catalog
                .iter()
                .find(|(n, _)| {
                    n.key == r.fixed && s.routing.owner(&n.key).is_none_or(|o| o.id == r.id)
                })
                .map(|(_, tag)| tag.clone()),
            Output::Auto => {
                let candidates: Vec<_> = catalog
                    .iter()
                    .filter(|(n, _)| s.routing.eligible(r, n))
                    .map(|(_, t)| t.clone())
                    .collect();
                if candidates.is_empty() {
                    None
                } else {
                    let tag = tags.alloc(&format!(
                        "Route · {}",
                        r.label().chars().take(48).collect::<String>()
                    ));
                    head.push(json!({"type":"selector","tag":tag,"outbounds":candidates,"default":candidates[0],"interrupt_exist_connections":false}));
                    restricted_members.insert(tag.clone(), candidates);
                    priority_groups.push((r.id.clone(), tag.clone()));
                    Some(tag)
                }
            }
            Output::Direct => Some(TAG_DIRECT.to_owned()),
            Output::Reject => None,
        };
        if let Some(t) = target {
            filter["outbound"] = json!(t)
        } else {
            if r.output != Output::Reject {
                warnings.push(format!("route {} has no eligible node", r.id));
            }
            filter["action"] = json!("reject");
        }
        priority.push(filter);
    }
    priority.extend(custom);
    let mut route = build_route(s, &mut rule_sets, priority);
    if blocked.contains(TAG_PROXY) {
        // Do not accidentally expose unmatched traffic when the only node is reserved.
        if let Some(rules) = route["rules"].as_array_mut() {
            for item in rules.iter_mut().filter(|r| r["outbound"] == TAG_PROXY) {
                item.as_object_mut().unwrap().remove("outbound");
                item["action"] = json!("reject");
            }
            if !s.final_direct {
                rules.push(json!({"action":"reject"}));
            }
        }
    }
    if probe {
        // Ahead of the mode and private-IP rules, so each probe slot always reaches its chosen node.
        if let Some(rules) = route["rules"].as_array_mut() {
            for slot in (0..PROBE_SLOTS).rev() {
                rules.insert(
                    0,
                    json!({
                        "inbound": [PROBE_INBOUND],
                        "auth_user": [probe_user(slot)],
                        "outbound": probe_tag(slot),
                    }),
                );
            }
        }
    }
    let dns = build_dns(s, &mut rule_sets, &proxy_dns_sets);

    let mut config = Map::new();
    config.insert(
        "log".into(),
        json!({ "level": s.log_level, "timestamp": true }),
    );
    config.insert("dns".into(), dns);
    let mut inbounds = build_inbounds(s, v);
    if probe {
        let users: Vec<Value> = (0..PROBE_SLOTS)
            .map(|slot| json!({ "username": probe_user(slot), "password": PROBE_PASS }))
            .collect();
        inbounds.push(json!({
            "type": "mixed",
            "tag": PROBE_INBOUND,
            "listen": "127.0.0.1",
            "listen_port": s.probe_port,
            "users": users,
        }));
    }
    config.insert("inbounds".into(), json!(inbounds));
    if !endpoints.is_empty() {
        config.insert("endpoints".into(), json!(endpoints));
    }
    config.insert("outbounds".into(), json!(head));
    let uses_remote = rule_sets.has_remote();
    let (sets, wanted, missing) = rule_sets.finish();
    route["rule_set"] = json!(sets);
    if v.at_least(1, 14) && s.ruleset_via_proxy && uses_remote {
        config.insert(
            "http_clients".into(),
            json!([{ "tag": "ruleset-client", "detour": TAG_PROXY }]),
        );
        route["default_http_client"] = json!("ruleset-client");
    }
    config.insert("route".into(), route);
    config.insert(
        "experimental".into(),
        json!({
            "clash_api": {
                "external_controller": format!("127.0.0.1:{}", s.clash_api_port),
                "secret": s.clash_api_secret,
                "default_mode": s.mode.as_str(),
            },
            "cache_file": {
                "enabled": true,
                "path": "cache.db",
                "store_fakeip": s.fake_ip,
            },
        }),
    );

    BuiltConfig {
        config: Value::Object(config),
        node_count: input.groups.iter().map(|g| g.nodes.len()).sum(),
        warnings,
        rule_sets: wanted,
        missing_rule_sets: missing,
        provider_groups,
        priority_groups,
        restricted_members,
        custom_rule_groups,
    }
}

fn all_known_tags(outbounds: &[Value], endpoints: &[Value]) -> HashSet<String> {
    outbounds
        .iter()
        .chain(endpoints)
        .filter_map(|o| o.get("tag").and_then(Value::as_str).map(String::from))
        .collect()
}

fn build_inbounds(s: &Settings, version: CoreVersion) -> Vec<Value> {
    let mut inbounds = vec![json!({
        "type": "mixed",
        "tag": "mixed-in",
        "listen": if s.allow_lan { "::" } else { "127.0.0.1" },
        "listen_port": s.mixed_port,
    })];
    if s.tun_enabled {
        let mut address = vec!["172.19.0.1/30"];
        if s.ipv6 {
            address.push("fdfe:dcba:9876::1/126");
        }
        let strict_route = s.tun_strict_route && !s.game_direct_bypass;
        let mut tun = json!({
            "type": "tun",
            "tag": "tun-in",
            "address": address,
            "mtu": s.tun_mtu,
            "auto_route": true,
            "strict_route": strict_route,
            "stack": s.tun_stack.as_str(),
        });
        // On Linux the default invokes resolvectl once per link property,
        // each a separate polkit action. The packaged device hook sets link
        // DNS instead. Keep auto_route and the explicit hijack-dns rule.
        if cfg!(target_os = "linux") && version.at_least(1, 14) {
            tun["dns_mode"] = json!("disabled");
        }
        if s.game_direct_bypass {
            // Exclude private / CGNAT / link-local ranges from TUN routing so
            // split-tunnel game accelerator virtual adapters coexist cleanly
            // (keeps 172.19.0.1/30 & TUN_DNS untouched on the TUN interface).
            let mut exclude = vec![
                "10.0.0.0/8",
                "100.64.0.0/10",
                "169.254.0.0/16",
                "192.168.0.0/16",
            ];
            if s.ipv6 {
                exclude.push("fc00::/7");
                exclude.push("fe80::/10");
            }
            tun["route_exclude_address"] = json!(exclude);
        }
        // Apple systems only take `utunN` names; sing-box picks a free one there.
        if !cfg!(any(target_os = "macos", target_os = "ios")) {
            tun["interface_name"] = json!("BoxPilot");
        }
        inbounds.push(tun);
    }
    inbounds
}

struct RuleSets<'a> {
    sets: BTreeMap<String, Value>,
    wanted: Vec<RuleSetSpec>,
    missing: Vec<RuleSetSpec>,
    geosite_url: String,
    geoip_url: String,
    legacy_detour: bool,
    dir: Option<&'a std::path::Path>,
}

impl<'a> RuleSets<'a> {
    fn new(s: &Settings, v: CoreVersion, dir: Option<&'a std::path::Path>) -> Self {
        Self {
            sets: BTreeMap::new(),
            wanted: Vec::new(),
            missing: Vec::new(),
            geosite_url: s.geosite_url.clone(),
            geoip_url: s.geoip_url.clone(),
            legacy_detour: s.ruleset_via_proxy && !v.at_least(1, 14),
            dir,
        }
    }

    /// Registers a rule-set; returns its tag, or `None` when it is unavailable.
    fn remote(&mut self, tag: String, url: String) -> Option<String> {
        if let Some(existing) = self.sets.get(&tag) {
            return (!existing.is_null()).then_some(tag);
        }
        let spec = RuleSetSpec {
            tag: tag.clone(),
            url: url.clone(),
        };
        self.wanted.push(spec.clone());
        let entry = match self.dir {
            Some(dir) => {
                let path = rule_set_file(dir, &tag);
                if path.is_file() {
                    json!({
                        "type": "local",
                        "tag": tag,
                        "format": "binary",
                        "path": path.to_string_lossy(),
                    })
                } else {
                    self.missing.push(spec);
                    Value::Null
                }
            }
            None => {
                let format = if url.ends_with(".json") {
                    "source"
                } else {
                    "binary"
                };
                let mut rs = json!({
                    "type": "remote",
                    "tag": tag,
                    "format": format,
                    "url": url,
                    "update_interval": "1d",
                });
                if self.legacy_detour {
                    rs["download_detour"] = json!(TAG_PROXY);
                }
                rs
            }
        };
        let ok = !entry.is_null();
        self.sets.insert(tag.clone(), entry);
        ok.then_some(tag)
    }

    fn geosite(&mut self, name: &str) -> Option<String> {
        let url = self.geosite_url.replace("{name}", name);
        self.remote(format!("geosite-{name}"), url)
    }

    fn geoip(&mut self, name: &str) -> Option<String> {
        let url = self.geoip_url.replace("{name}", name);
        self.remote(format!("geoip-{name}"), url)
    }

    fn has_remote(&self) -> bool {
        self.sets.values().any(|v| v["type"] == "remote")
    }

    fn finish(self) -> (Vec<Value>, Vec<RuleSetSpec>, Vec<RuleSetSpec>) {
        (
            self.sets.into_values().filter(|v| !v.is_null()).collect(),
            self.wanted,
            self.missing,
        )
    }
}

fn build_route(s: &Settings, rs: &mut RuleSets, custom: Vec<Value>) -> Value {
    let mut rules = vec![
        json!({ "action": "sniff" }),
        json!({ "protocol": "dns", "action": "hijack-dns" }),
    ];
    // After sniffing (QUIC is recognised there) and DNS, before any routing.
    if s.block_quic {
        rules.push(json!({ "protocol": "quic", "action": "reject" }));
    }
    if !s.proxy_udp {
        rules.push(json!({ "network": "udp", "outbound": TAG_DIRECT }));
    }
    rules.extend([
        json!({ "ip_is_private": true, "outbound": TAG_DIRECT }),
        json!({ "clash_mode": "Direct", "outbound": TAG_DIRECT }),
        json!({ "clash_mode": "Global", "outbound": TAG_PROXY }),
    ]);
    // Rule-mode game accelerator & kernel anti-cheat direct bypass: sits after
    // Global (so Global mode still proxies everything) and before Custom Rules
    // (so broad custom domain rules cannot accidentally hijack anti-cheats).
    let (game_procs, game_doms) = crate::rules::active_game_direct_lists(s);
    if !game_procs.is_empty() {
        rules.push(json!({ "process_name": game_procs, "outbound": TAG_DIRECT }));
    }
    if !game_doms.is_empty() {
        rules.push(json!({ "domain_suffix": game_doms, "outbound": TAG_DIRECT }));
    }
    rules.extend(custom);
    if s.block_ads
        && let Some(ads) = rs.geosite("category-ads-all")
    {
        rules.push(json!({ "rule_set": [ads], "action": "reject" }));
    }
    if s.bypass_cn {
        if let Some(cn) = rs.geosite("cn") {
            rules.push(json!({ "rule_set": [cn], "outbound": TAG_DIRECT }));
        }
        if let Some(not_cn) = rs.geosite("geolocation-!cn") {
            rules.push(json!({ "rule_set": [not_cn], "outbound": TAG_PROXY }));
        }
        if let Some(cn_ip) = rs.geoip("cn") {
            rules.push(json!({ "action": "resolve", "server": "dns-remote" }));
            rules.push(json!({ "rule_set": [cn_ip], "outbound": TAG_DIRECT }));
        }
    }
    json!({
        "rules": rules,
        "final": if s.final_direct { TAG_DIRECT } else { TAG_PROXY },
        "auto_detect_interface": true,
        "find_process": true,
        "default_domain_resolver": { "server": "dns-direct" },
    })
}

fn build_dns(s: &Settings, rs: &mut RuleSets, proxy_dns_sets: &[String]) -> Value {
    let mut servers = vec![
        json!({ "type": "local", "tag": "dns-local" }),
        dns_server(&s.dns_remote, "dns-remote", Some(TAG_PROXY)),
        dns_server(&s.dns_direct, "dns-direct", None),
    ];
    let mut rules = vec![
        json!({ "clash_mode": "Direct", "server": "dns-direct" }),
        json!({ "clash_mode": "Global", "server": "dns-remote" }),
    ];
    // Route game accelerator & anti-cheat DNS directly (ahead of FakeIP) so
    // both direct process lookups and Windows Dnscache (svchost.exe) queries
    // resolve real IPs for split-tunnel boosters and anti-cheat checks.
    let (game_procs, game_doms) = crate::rules::active_game_direct_lists(s);
    if !game_procs.is_empty() {
        rules.push(json!({ "process_name": game_procs, "server": "dns-direct" }));
    }
    if !game_doms.is_empty() {
        rules.push(json!({ "domain_suffix": game_doms, "server": "dns-direct" }));
    }
    if s.block_ads
        && let Some(ads) = rs.geosite("category-ads-all")
    {
        rules.push(json!({ "rule_set": [ads], "action": "reject" }));
    }
    if s.bypass_cn
        && let Some(cn) = rs.geosite("cn")
    {
        rules.push(json!({ "rule_set": [cn], "server": "dns-direct" }));
    }
    if s.final_direct && !proxy_dns_sets.is_empty() {
        rules.push(json!({ "rule_set": proxy_dns_sets, "server": "dns-remote" }));
    }
    if s.fake_ip {
        servers.push(json!({
            "type": "fakeip",
            "tag": "dns-fakeip",
            "inet4_range": "198.18.0.0/15",
            "inet6_range": "fc00::/18",
        }));
        rules.push(json!({ "query_type": ["A", "AAAA"], "server": "dns-fakeip" }));
    }
    json!({
        "servers": servers,
        "rules": rules,
        "final": if s.final_direct { "dns-direct" } else { "dns-remote" },
        "strategy": if s.ipv6 { "prefer_ipv4" } else { "ipv4_only" },
    })
}

/// Converts `https://1.1.1.1/dns-query`, `tls://dns.google`, `8.8.8.8`, `local`, ...
/// into the sing-box 1.12+ DNS server format.
pub fn dns_server(addr: &str, tag: &str, detour: Option<&str>) -> Value {
    let addr = addr.trim();
    if addr.is_empty() || addr.eq_ignore_ascii_case("local") {
        return json!({ "type": "local", "tag": tag });
    }
    if addr.eq_ignore_ascii_case("dhcp") || addr.starts_with("dhcp://") {
        return json!({ "type": "dhcp", "tag": tag });
    }
    let (scheme, rest) = addr.split_once("://").unwrap_or(("udp", addr));
    let ty = match scheme.to_ascii_lowercase().as_str() {
        "https" | "doh" => "https",
        "h3" => "h3",
        "tls" | "dot" => "tls",
        "quic" | "doq" => "quic",
        "tcp" => "tcp",
        _ => "udp",
    };
    let (hostport, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, ""),
    };
    let (host, port) = crate::convert::split_host_port(hostport);
    let port: Option<u16> = port.parse().ok();
    let mut server = Map::new();
    server.insert("type".into(), json!(ty));
    server.insert("tag".into(), json!(tag));
    server.insert("server".into(), json!(host));
    if let Some(p) = port {
        server.insert("server_port".into(), json!(p));
    }
    if matches!(ty, "https" | "h3") && !path.is_empty() && path != "/dns-query" {
        server.insert("path".into(), json!(path));
    }
    if host.parse::<std::net::IpAddr>().is_err() {
        server.insert("domain_resolver".into(), json!("dns-local"));
    }
    if let Some(d) = detour {
        server.insert("detour".into(), json!(d));
    }
    Value::Object(server)
}

/// Custom rule lines: `TYPE,VALUE,TARGET` (Clash style names are accepted),
/// optionally organized under `#!group <GroupName>` sections.
/// Ungrouped rules are emitted first, followed by enabled registered groups in
/// `custom_group_order`, followed by any ad-hoc `#!group` sections.
fn parse_custom_rules(
    text: &str,
    group_targets: &HashMap<String, Option<String>>,
    group_order: &[String],
    rs: &mut RuleSets,
    known_tags: &HashSet<String>,
    warnings: &mut Vec<String>,
) -> Vec<Value> {
    let mut ungrouped: Vec<Value> = Vec::new();
    let mut grouped: HashMap<String, Vec<Value>> = HashMap::new();
    let mut adhoc_order: Vec<String> = Vec::new();
    let mut current_group: Option<String> = None;

    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix(GROUP_PREFIX) {
            let g = rest.trim().to_ascii_lowercase();
            current_group = (!g.is_empty()).then_some(g);
            continue;
        }
        if line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        // Skip rules inside a disabled custom group.
        let override_target = match current_group.as_deref() {
            Some(gk) => match group_targets.get(gk) {
                Some(None) => continue,
                Some(Some(t)) => Some(t.as_str()),
                None => None,
            },
            None => None,
        };
        let parts: Vec<&str> = line.splitn(3, ',').map(str::trim).collect();
        if parts.len() != 3 {
            warnings.push(format!("rule {}: expected TYPE,VALUE,TARGET", i + 1));
            continue;
        }
        let (kind, value, target) = (
            parts[0].to_ascii_lowercase(),
            parts[1],
            override_target.unwrap_or(parts[2]),
        );
        let values: Vec<String> = value
            .split('|')
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .collect();
        let key = match kind.replace('_', "-").as_str() {
            "domain" => "domain",
            "domain-suffix" => "domain_suffix",
            "domain-keyword" => "domain_keyword",
            "domain-regex" => "domain_regex",
            "ip-cidr" | "ip-cidr6" => "ip_cidr",
            "src-ip-cidr" | "source-ip-cidr" => "source_ip_cidr",
            "process-name" => "process_name",
            "process-path" => "process_path",
            "dst-port" | "port" => "port",
            "network" => "network",
            "geosite" | "geoip" | "rule-set" => "rule_set",
            _ => {
                warnings.push(format!("rule {}: unknown type `{}`", i + 1, parts[0]));
                continue;
            }
        };
        let mut rule = Map::new();
        match (kind.as_str(), key) {
            (_, "rule_set") => {
                let tags: Vec<String> = values
                    .iter()
                    .enumerate()
                    .filter_map(|(j, v)| match kind.as_str() {
                        "geosite" => rs.geosite(&v.to_ascii_lowercase()),
                        "geoip" => rs.geoip(&v.to_ascii_lowercase()),
                        _ => rs.remote(format!("custom-{}-{}", i + 1, j + 1), v.clone()),
                    })
                    .collect();
                if tags.is_empty() {
                    // Rule-set not downloaded yet; the rule is added once it is.
                    continue;
                }
                rule.insert("rule_set".into(), json!(tags));
            }
            (_, "port") => {
                let ports: Vec<u16> = values.iter().filter_map(|p| p.parse().ok()).collect();
                rule.insert("port".into(), json!(ports));
            }
            (_, "network") => {
                rule.insert("network".into(), json!(values));
            }
            _ => {
                rule.insert(key.into(), json!(values));
            }
        }
        if !apply_target(&mut rule, target, known_tags) {
            warnings.push(format!(
                "rule {}: unknown target `{target}`, using Proxy",
                i + 1
            ));
        }
        let val = Value::Object(rule);
        match &current_group {
            None => ungrouped.push(val),
            Some(gk) => {
                if !group_targets.contains_key(gk) && !adhoc_order.contains(gk) {
                    adhoc_order.push(gk.clone());
                }
                grouped.entry(gk.clone()).or_default().push(val);
            }
        }
    }

    let mut rules = ungrouped;
    for gk in group_order {
        if let Some(list) = grouped.remove(gk) {
            rules.extend(list);
        }
    }
    for gk in adhoc_order {
        if let Some(list) = grouped.remove(&gk) {
            rules.extend(list);
        }
    }
    rules
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::parse_subscription;

    #[test]
    fn version_parse() {
        let (v, full) =
            CoreVersion::parse_full("sing-box version 1.14.4\n\nEnvironment: go1.25").unwrap();
        assert_eq!(
            v,
            CoreVersion {
                major: 1,
                minor: 14,
                patch: 4
            }
        );
        assert_eq!(full, "1.14.4");

        let (v_pre, full_pre) =
            CoreVersion::parse_full("sing-box version 1.15.0-alpha.17\n\nEnvironment: go1.25")
                .unwrap();
        assert_eq!(
            v_pre,
            CoreVersion {
                major: 1,
                minor: 15,
                patch: 0
            }
        );
        assert_eq!(full_pre, "1.15.0-alpha.17");
        assert!(CoreVersion::parse("1.13.0-beta.2").unwrap().at_least(1, 13));

        use std::cmp::Ordering::*;
        assert_eq!(
            CoreVersion::compare_semver("1.15.0-alpha.17", "1.15.0-alpha.17"),
            Some(Equal)
        );
        assert_eq!(
            CoreVersion::compare_semver("1.15.0-alpha.17", "1.15.0-alpha.2"),
            Some(Greater)
        );
        assert_eq!(
            CoreVersion::compare_semver("1.15.0-beta.1", "1.15.0-alpha.17"),
            Some(Greater)
        );
        assert_eq!(
            CoreVersion::compare_semver("1.15.0-rc.1", "1.15.0-beta.2"),
            Some(Greater)
        );
        assert_eq!(
            CoreVersion::compare_semver("1.15.0", "1.15.0-rc.1"),
            Some(Greater)
        );
        assert_eq!(
            CoreVersion::compare_semver("1.15.0-alpha.17", "1.14.9"),
            Some(Greater)
        );
    }

    #[test]
    fn dns_formats() {
        assert_eq!(
            dns_server("https://1.1.1.1/dns-query", "r", Some("Proxy"))["type"],
            "https"
        );
        let d = dns_server("tls://dns.google:853", "r", None);
        assert_eq!(d["server_port"], 853);
        assert_eq!(d["domain_resolver"], "dns-local");
        assert_eq!(dns_server("223.5.5.5", "d", None)["type"], "udp");
    }

    #[test]
    fn tun_dns_is_versioned_and_linux_only() {
        let mut settings = Settings::default();
        settings.tun_enabled = true;
        settings.fake_ip = true;
        for minor in [12, 13, 14, 15] {
            let version = CoreVersion {
                major: 1,
                minor,
                patch: 0,
            };
            let built = build_config(&BuildInput {
                settings: &settings,
                groups: vec![],
                version,
                rule_set_dir: None,
                providers: &[],
                custom_groups: &[],
            });
            let config = &built.config;
            let tun = &config["inbounds"][1];
            assert_eq!(tun["auto_route"], true);
            if cfg!(target_os = "linux") && minor >= 14 {
                assert_eq!(tun["dns_mode"], "disabled");
                assert_eq!(tun["interface_name"], "BoxPilot");
            } else {
                assert!(tun.get("dns_mode").is_none());
            }
            assert_eq!(config["route"]["rules"][1]["action"], "hijack-dns");
            assert!(
                config["dns"]["servers"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|s| s["type"] == "fakeip")
            );
            settings.tun_enabled = false;
            assert_eq!(build_inbounds(&settings, version).len(), 1);
            settings.tun_enabled = true;
        }
    }

    #[test]
    fn full_config() {
        let a = parse_subscription("trojan://p@a.com:443#Same\nvless://u@b.com:443#Same").unwrap();
        let b = parse_subscription(
            "wireguard://k@1.1.1.1:51820?publickey=p#WG\nhy2://x@c.com:443#Proxy",
        )
        .unwrap();
        let mut settings = Settings::default();
        settings.tun_enabled = true;
        settings.custom_rules =
            "DOMAIN-SUFFIX,example.com,direct\ngeosite,netflix,proxy\nbad".into();
        let out = build_config(&BuildInput {
            settings: &settings,
            groups: vec![
                NodeGroup {
                    name: "Sub A",
                    nodes: &a.nodes,
                },
                NodeGroup {
                    name: "Sub B",
                    nodes: &b.nodes,
                },
            ],
            version: CoreVersion {
                major: 1,
                minor: 14,
                patch: 0,
            },
            rule_set_dir: None,
            providers: &[],
            custom_groups: &[],
        });
        let c = &out.config;
        let tags: Vec<&str> = c["outbounds"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o["tag"].as_str().unwrap())
            .collect();
        assert_eq!(tags[0], "Proxy");
        assert!(tags.contains(&"Same"));
        assert!(tags.contains(&"Same (2)"));
        // A node named like a reserved tag is renamed.
        assert!(tags.contains(&"Proxy (2)"));
        assert!(tags.contains(&"Sub A"));
        assert_eq!(c["endpoints"][0]["tag"], "WG");
        assert_eq!(c["inbounds"][1]["type"], "tun");
        assert_eq!(c["http_clients"][0]["detour"], "Proxy");
        let rs: Vec<&str> = c["route"]["rule_set"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["tag"].as_str().unwrap())
            .collect();
        assert!(rs.contains(&"geosite-netflix"));
        assert!(rs.contains(&"geoip-cn"));
        assert_eq!(out.warnings.len(), 1);
        assert_eq!(c["route"]["rules"][5]["domain_suffix"][0], "example.com");
    }

    #[test]
    fn rule_sets_with_their_own_group() {
        let dir = std::env::temp_dir().join(format!("bp-own-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let nodes = parse_subscription(
            "trojan://p@a.com:443#A
vless://u@b.com:443#B",
        )
        .unwrap();
        let provider = |id: &str, name: &str, target: &str, own: bool| {
            let p = RuleProvider {
                id: id.into(),
                name: name.into(),
                target: target.into(),
                own_group: own,
                stored: Some(RuleFormat::SingBoxSource),
                ..Default::default()
            };
            std::fs::write(provider_file(&dir, &p).unwrap(), b"{}").unwrap();
            p
        };
        let providers = [
            provider("g", "Google", "proxy", true),
            provider("d", "Domestic", "direct", true),
            provider("r", "Ads", "reject", true),
            provider("n", "Netflix", "proxy", false),
        ];
        let out = build_config(&BuildInput {
            settings: &Settings::default(),
            groups: vec![NodeGroup {
                name: "Sub",
                nodes: &nodes.nodes,
            }],
            version: CoreVersion {
                major: 1,
                minor: 14,
                patch: 4,
            },
            rule_set_dir: Some(&dir),
            providers: &providers,
            custom_groups: &[],
        });
        assert_eq!(
            out.provider_groups,
            vec![
                ("g".to_string(), "Google".to_string()),
                ("d".to_string(), "Domestic".to_string())
            ]
        );
        let obs = out.config["outbounds"].as_array().unwrap();
        let group = obs.iter().find(|o| o["tag"] == "Google").unwrap();
        assert_eq!(group["type"], "selector");
        assert_eq!(group["default"], "Proxy");
        assert_eq!(group["outbounds"], json!(["Proxy", "A", "B", "direct"]));
        // A direct rule-set's group starts on Direct.
        assert_eq!(
            obs.iter().find(|o| o["tag"] == "Domestic").unwrap()["default"],
            "direct"
        );
        // Groups sit ahead of the nodes.
        let at = |tag: &str| obs.iter().position(|o| o["tag"] == tag).unwrap();
        assert!(at("Google") < at("A"));
        let rules = out.config["route"]["rules"].as_array().unwrap();
        let outbound =
            |rs: &str| rules.iter().find(|r| r["rule_set"][0] == rs).unwrap()["outbound"].clone();
        assert_eq!(outbound("rp-g"), "Google");
        assert_eq!(outbound("rp-d"), "Domestic");
        let ads = rules.iter().find(|r| r["rule_set"][0] == "rp-r").unwrap();
        assert_eq!(ads["action"], "reject");
        assert!(ads.get("outbound").is_none());
        assert_eq!(outbound("rp-n"), "Proxy");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn local_dns_goes_upstream_under_tun() {
        let mut settings = Settings::default();
        settings.dns_direct = "local".into();
        let mut c = build_config(&BuildInput {
            settings: &settings,
            groups: vec![],
            version: CoreVersion {
                major: 1,
                minor: 14,
                patch: 4,
            },
            rule_set_dir: None,
            providers: &[],
            custom_groups: &[],
        })
        .config;
        use_upstream_for_local_dns(&mut c, "192.168.1.1".parse().unwrap());
        let servers = c["dns"]["servers"].as_array().unwrap();
        assert!(servers.iter().all(|s| s["type"] != "local"));
        let direct = servers.iter().find(|s| s["tag"] == "dns-direct").unwrap();
        assert_eq!(direct["server"], "192.168.1.1");
        // Local rule-sets keep their type.
        assert!(
            c["route"]["rule_set"]
                .as_array()
                .is_none_or(|r| r.iter().all(|x| x["type"] != "udp"))
        );
    }

    #[test]
    fn legacy_detour_before_1_14() {
        let settings = Settings::default();
        let out = build_config(&BuildInput {
            settings: &settings,
            groups: vec![],
            version: CoreVersion {
                major: 1,
                minor: 12,
                patch: 0,
            },
            rule_set_dir: None,
            providers: &[],
            custom_groups: &[],
        });
        assert!(out.config.get("http_clients").is_none());
        assert_eq!(
            out.config["route"]["rule_set"][0]["download_detour"],
            "Proxy"
        );
        assert_eq!(out.config["outbounds"][0]["outbounds"], json!(["direct"]));
    }

    #[test]
    fn local_rule_sets_skip_missing_files() {
        let dir = std::env::temp_dir().join(format!("bp-rs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(rule_set_file(&dir, "geosite-cn"), b"x").unwrap();
        let mut settings = Settings::default();
        settings.custom_rules = "GEOSITE,netflix,proxy".into();
        let out = build_config(&BuildInput {
            settings: &settings,
            groups: vec![],
            version: CoreVersion {
                major: 1,
                minor: 14,
                patch: 4,
            },
            rule_set_dir: Some(&dir),
            providers: &[],
            custom_groups: &[],
        });
        let sets = out.config["route"]["rule_set"].as_array().unwrap();
        assert_eq!(sets.len(), 1);
        assert_eq!(sets[0]["type"], "local");
        assert_eq!(out.rule_sets.len(), 4);
        assert_eq!(out.missing_rule_sets.len(), 3);
        assert!(out.config.get("http_clients").is_none());
        let rules = out.config["route"]["rules"].to_string();
        assert!(
            !rules.contains("geoip-cn")
                && !rules.contains("netflix")
                && rules.contains("geosite-cn")
        );

        let provider = RuleProvider {
            id: "abc".into(),
            name: "Ads".into(),
            target: "reject".into(),
            stored: Some(RuleFormat::SingBoxSource),
            ..Default::default()
        };
        std::fs::write(provider_file(&dir, &provider).unwrap(), b"{}").unwrap();
        let out = build_config(&BuildInput {
            settings: &settings,
            groups: vec![],
            version: CoreVersion {
                major: 1,
                minor: 14,
                patch: 4,
            },
            rule_set_dir: Some(&dir),
            providers: std::slice::from_ref(&provider),
            custom_groups: &[],
        });
        let rules = out.config["route"]["rules"].as_array().unwrap();
        let r = rules.iter().find(|r| r["rule_set"][0] == "rp-abc").unwrap();
        assert_eq!(r["action"], "reject");
        // Providers come before the built-in China rules.
        let pos = |tag: &str| rules.iter().position(|r| r["rule_set"][0] == tag).unwrap();
        assert!(pos("rp-abc") < pos("geosite-cn"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn auto_group(settings: &Settings) -> Value {
        let a = parse_subscription(
            "trojan://p@a.com:443#HK-1\ntrojan://p@b.com:443#JP-1\ntrojan://p@c.com:443#JP-2",
        )
        .unwrap();
        let out = build_config(&BuildInput {
            settings,
            groups: vec![NodeGroup {
                name: "Sub",
                nodes: &a.nodes,
            }],
            version: CoreVersion {
                major: 1,
                minor: 14,
                patch: 4,
            },
            rule_set_dir: None,
            providers: &[],
            custom_groups: &[],
        });
        out.config["outbounds"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["tag"] == TAG_AUTO)
            .unwrap()
            .clone()
    }

    #[test]
    fn auto_is_one_selector_whatever_the_mode() {
        // Mode and region are applied through the Clash API, never the config,
        // so switching them cannot restart the core.
        let mut s = Settings::default();
        let base = auto_group(&s);
        assert_eq!(base["type"], "selector");
        assert_eq!(base["outbounds"], json!(["HK-1", "JP-1", "JP-2"]));
        assert_eq!(base["interrupt_exist_connections"], false);
        s.auto_strategy = crate::model::AutoStrategy::Ordered;
        s.auto_region = "JP".into();
        assert_eq!(auto_group(&s), base);
    }

    #[test]
    fn udp_and_quic_rules() {
        let mut s = Settings::default();
        let rules = |s: &Settings| {
            build_config(&BuildInput {
                settings: s,
                groups: vec![],
                version: CoreVersion {
                    major: 1,
                    minor: 14,
                    patch: 4,
                },
                rule_set_dir: None,
                providers: &[],
                custom_groups: &[],
            })
            .config["route"]["rules"]
                .clone()
        };
        let default = rules(&s).to_string();
        assert!(!default.contains("quic") && !default.contains("\"network\":\"udp\""));
        s.block_quic = true;
        s.proxy_udp = false;
        let r = rules(&s);
        // Right after sniff + DNS hijack, ahead of every routing rule.
        assert_eq!(r[2], json!({ "protocol": "quic", "action": "reject" }));
        assert_eq!(r[3], json!({ "network": "udp", "outbound": TAG_DIRECT }));
    }

    #[test]
    fn custom_rule_targets_provider_group_and_final_direct() {
        let dir = std::env::temp_dir().join(format!("bp-cg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let nodes = parse_subscription("trojan://p@a.com:443#NodeA").unwrap();
        let p = RuleProvider {
            id: "ai1".into(),
            name: "AI Services".into(),
            target: "proxy".into(),
            own_group: true,
            stored: Some(RuleFormat::SingBoxSource),
            ..Default::default()
        };
        std::fs::write(provider_file(&dir, &p).unwrap(), b"{}").unwrap();

        let mut s = Settings::default();
        s.probe_port = 17891;
        s.final_direct = true;
        s.bypass_cn = false;
        s.custom_rules = "DOMAIN-SUFFIX,my-ai.test,AI Services".into();
        let out = build_config(&BuildInput {
            settings: &s,
            groups: vec![NodeGroup {
                name: "Sub",
                nodes: &nodes.nodes,
            }],
            version: CoreVersion {
                major: 1,
                minor: 14,
                patch: 4,
            },
            rule_set_dir: Some(&dir),
            providers: std::slice::from_ref(&p),
            custom_groups: &[],
        });
        assert!(out.warnings.is_empty(), "warnings: {:?}", out.warnings);
        assert_eq!(out.config["route"]["final"], "direct");
        assert_eq!(out.config["dns"]["final"], "dns-direct");
        let rules = out.config["route"]["rules"].as_array().unwrap();
        // Custom rule targets the rule-set's own group without falling back to Proxy.
        let custom_rule = rules
            .iter()
            .find(|r| r["domain_suffix"][0] == "my-ai.test")
            .unwrap();
        assert_eq!(custom_rule["outbound"], "AI Services");
        // Probe pool emits PROBE_SLOTS auth_user rules.
        let probe_rules = rules
            .iter()
            .filter(|r| r["inbound"][0] == PROBE_INBOUND)
            .count();
        assert_eq!(probe_rules, PROBE_SLOTS);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn custom_rule_groups_emit_selectors_and_priority() {
        let nodes =
            parse_subscription("trojan://p@a.com:443#US-1\nvless://u@b.com:443#JP-1").unwrap();
        let groups = vec![
            CustomRuleGroup {
                id: "g-work".into(),
                name: "Work".into(),
                target: "direct".into(),
                enabled: true,
                own_group: false,
                ..Default::default()
            },
            CustomRuleGroup {
                id: "g-ai".into(),
                name: "My AI".into(),
                target: "proxy".into(),
                enabled: true,
                own_group: true,
                ..Default::default()
            },
            CustomRuleGroup {
                id: "g-off".into(),
                name: "Paused".into(),
                target: "reject".into(),
                enabled: false,
                own_group: false,
                ..Default::default()
            },
        ];
        let mut s = Settings::default();
        s.bypass_cn = false;
        // Notice My AI appears before Work in text, but `groups` puts Work before My AI.
        s.custom_rules = "\
DOMAIN-SUFFIX,top.example,reject
#!group My AI
DOMAIN-SUFFIX,myai.test,proxy
#!group Work
DOMAIN-SUFFIX,corp.test,proxy
#!group Paused
DOMAIN-SUFFIX,paused.test,reject
"
        .into();

        let out = build_config(&BuildInput {
            settings: &s,
            groups: vec![NodeGroup {
                name: "Sub",
                nodes: &nodes.nodes,
            }],
            version: CoreVersion {
                major: 1,
                minor: 14,
                patch: 4,
            },
            rule_set_dir: None,
            providers: &[],
            custom_groups: &groups,
        });
        assert!(out.warnings.is_empty(), "warnings: {:?}", out.warnings);
        assert_eq!(
            out.custom_rule_groups,
            vec![("g-ai".into(), "My AI".into())]
        );
        let obs = out.config["outbounds"].as_array().unwrap();
        let ai_sel = obs.iter().find(|o| o["tag"] == "My AI").unwrap();
        assert_eq!(ai_sel["type"], "selector");
        assert_eq!(
            ai_sel["outbounds"],
            json!(["Proxy", "US-1", "JP-1", "direct"])
        );
        let rules = out.config["route"]["rules"].as_array().unwrap();
        let pos = |dom: &str| rules.iter().position(|r| r["domain_suffix"][0] == dom);
        let p_top = pos("top.example").unwrap();
        let p_work = pos("corp.test").unwrap();
        let p_ai = pos("myai.test").unwrap();
        assert!(p_top < p_work && p_work < p_ai);
        // Group owns its target even if line had `proxy`.
        assert_eq!(rules[p_work]["outbound"], "direct");
        assert_eq!(rules[p_ai]["outbound"], "My AI");
        // Disabled group rules are omitted.
        assert!(pos("paused.test").is_none());
    }

    #[test]
    fn game_direct_bypass_relaxes_strict_route_and_injects_route_and_dns_rules() {
        let mut s = Settings::default();
        s.tun_enabled = true;
        s.tun_strict_route = true;
        s.fake_ip = true;
        s.bypass_cn = false;
        s.custom_rules = "DOMAIN-SUFFIX,ea.com,proxy".into();

        // Disabled by default: strict_route stays true, no route_exclude_address, no game rules.
        let off = build_config(&BuildInput {
            settings: &s,
            groups: vec![],
            version: CoreVersion {
                major: 1,
                minor: 14,
                patch: 4,
            },
            rule_set_dir: None,
            providers: &[],
            custom_groups: &[],
        });
        let tun_off = off.config["inbounds"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["type"] == "tun")
            .unwrap();
        assert_eq!(tun_off["strict_route"], json!(true));
        assert!(tun_off.get("route_exclude_address").is_none());

        // Enabled: relaxes strict_route, adds private/CGNAT route_exclude_address,
        // inserts process & domain direct rules after Global and ahead of Custom Rules & FakeIP.
        s.game_direct_bypass = true;
        s.game_direct_disabled_groups = vec!["vanguard".into()];
        s.game_direct_extra_processes = "# my game\nr5apex_dx12.exe\n".into();
        s.game_direct_extra_domains = ".custom-ac.example\n".into();

        let on = build_config(&BuildInput {
            settings: &s,
            groups: vec![],
            version: CoreVersion {
                major: 1,
                minor: 14,
                patch: 4,
            },
            rule_set_dir: None,
            providers: &[],
            custom_groups: &[],
        });
        let tun = on.config["inbounds"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["type"] == "tun")
            .unwrap();
        assert_eq!(tun["strict_route"], json!(false));
        let excluded = tun["route_exclude_address"].as_array().unwrap();
        assert!(excluded.contains(&json!("10.0.0.0/8")));
        assert!(excluded.contains(&json!("100.64.0.0/10")));
        assert!(excluded.contains(&json!("192.168.0.0/16")));
        assert!(!excluded.contains(&json!("172.16.0.0/12")));

        let route_rules = on.config["route"]["rules"].as_array().unwrap();
        let pos_global = route_rules
            .iter()
            .position(|r| r["clash_mode"] == "Global")
            .unwrap();
        let pos_proc = route_rules
            .iter()
            .position(|r| {
                r["outbound"] == "direct"
                    && r["process_name"]
                        .as_array()
                        .is_some_and(|a| a.contains(&json!("EAAntiCheat.GameService.exe")))
            })
            .unwrap();
        let pos_dom = route_rules
            .iter()
            .position(|r| {
                r["outbound"] == "direct"
                    && r["domain_suffix"]
                        .as_array()
                        .is_some_and(|a| a.contains(&json!("anticheat.ea.com")))
            })
            .unwrap();
        let pos_custom = route_rules
            .iter()
            .position(|r| r["domain_suffix"][0] == "ea.com")
            .unwrap();
        assert!(pos_global < pos_proc && pos_proc < pos_dom && pos_dom < pos_custom);

        let procs = route_rules[pos_proc]["process_name"].as_array().unwrap();
        assert!(procs.contains(&json!("leigod.exe")));
        assert!(procs.contains(&json!("networktunnel_proxy.exe")));
        assert!(procs.contains(&json!("r5apex_dx12.exe")));
        assert!(!procs.contains(&json!("vgc.exe")));

        let doms = route_rules[pos_dom]["domain_suffix"].as_array().unwrap();
        assert!(doms.contains(&json!("custom-ac.example")));
        assert!(!doms.contains(&json!("anticheat.riotgames.com")));

        let dns_rules = on.config["dns"]["rules"].as_array().unwrap();
        let dns_global = dns_rules
            .iter()
            .position(|r| r["clash_mode"] == "Global")
            .unwrap();
        let dns_proc = dns_rules
            .iter()
            .position(|r| {
                r["server"] == "dns-direct"
                    && r["process_name"]
                        .as_array()
                        .is_some_and(|a| a.contains(&json!("EAAntiCheat.GameService.exe")))
            })
            .unwrap();
        let dns_dom = dns_rules
            .iter()
            .position(|r| {
                r["server"] == "dns-direct"
                    && r["domain_suffix"]
                        .as_array()
                        .is_some_and(|a| a.contains(&json!("anticheat.ea.com")))
            })
            .unwrap();
        let dns_fakeip = dns_rules
            .iter()
            .position(|r| r["server"] == "dns-fakeip")
            .unwrap();
        assert!(dns_global < dns_proc && dns_proc < dns_dom && dns_dom < dns_fakeip);
    }
}
