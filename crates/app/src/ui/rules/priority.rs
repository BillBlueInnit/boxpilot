//! Compact route editor. Validation, node ownership and rule order live in Core.
use super::*;
use crate::ui::proxies::auto_label;
use crate::ui::toast;
use boxpilot_core::model::AutoStrategy;
use boxpilot_core::routing::{Candidate, Condition, Kind, Output, Pool, Rule, SERVICES};

pub(super) struct Editor {
    draft: Rule,
    pool: Pool,
    group: Option<String>,
    inputs: Vec<Entity<InputState>>,
    keyword: Entity<InputState>,
    pool_name: Entity<InputState>,
    _keyword_watch: Subscription,
    // Preserve the inline draft while editing a saved rule or shared pool.
    pending: Option<Box<Editor>>,
    events: Vec<Subscription>,
    nodes: Option<Rc<Vec<Candidate>>>,
    error: Option<String>,
    offset: usize,
}
impl Editor {
    pub(super) fn new(window: &mut Window, cx: &mut Context<RulesPage>) -> Self {
        let first = input("", window, cx);
        let keyword = input("", window, cx);
        let watch = watch_keyword(&keyword, cx);
        let events = vec![watch_input(&first, window, cx)];
        Self {
            draft: Rule::default(),
            pool: Pool::default(),
            group: None,
            inputs: vec![first],
            pool_name: input("", window, cx),
            pending: None,
            events,
            keyword,
            _keyword_watch: watch,
            nodes: None,
            error: None,
            offset: 0,
        }
    }
    pub(super) fn invalidate(&mut self) {
        self.nodes = None;
    }
    fn load(
        &mut self,
        r: Rule,
        pool: Pool,
        group: Option<String>,
        window: &mut Window,
        cx: &mut Context<RulesPage>,
    ) {
        self.inputs = r
            .conditions
            .iter()
            .map(|c| {
                input(
                    if c.kind == Kind::Service {
                        ""
                    } else {
                        &c.value
                    },
                    window,
                    cx,
                )
            })
            .collect();
        self.events = self
            .inputs
            .iter()
            .map(|f| watch_input(f, window, cx))
            .collect();
        self.pool_name = input("", window, cx);
        self.keyword = input(&pool.keyword, window, cx);
        self._keyword_watch = watch_keyword(&self.keyword, cx);
        self.draft = r;
        self.pool = pool;
        self.group = group;
        self.error = None;
        self.offset = 0;
        cx.notify();
    }
}
fn input(value: &str, window: &mut Window, cx: &mut Context<RulesPage>) -> Entity<InputState> {
    cx.new(|cx| InputState::new(window, cx).default_value(value.to_owned()))
}
fn watch_keyword(field: &Entity<InputState>, cx: &mut Context<RulesPage>) -> Subscription {
    cx.subscribe(field, |page, field, event: &InputEvent, cx| {
        if matches!(event, InputEvent::Change) && page.priority.keyword == field {
            page.change(cx, |_| {});
        }
    })
}
fn watch_input(
    field: &Entity<InputState>,
    window: &mut Window,
    cx: &mut Context<RulesPage>,
) -> Subscription {
    cx.subscribe_in(field, window, |page, field, ev: &InputEvent, window, cx| {
        if !page.priority.inputs.contains(field) {
            return;
        }
        match ev {
            InputEvent::PressEnter { .. } => page.commit_priority(window, cx),
            InputEvent::Change if page.priority.error.is_some() => page.change(cx, |_| {}),
            _ => {}
        }
    })
}
fn kind_label(k: Kind) -> &'static str {
    match k {
        Kind::Service => t!("route.service"),
        Kind::Suffix => t!("kind.domain_suffix"),
        Kind::Exact => t!("kind.domain"),
        Kind::Keyword => t!("kind.domain_keyword"),
        Kind::Ip => t!("kind.ip_cidr"),
        Kind::Port => t!("kind.dst_port"),
        Kind::Process => t!("kind.process_name"),
    }
}
fn service_name(name: &'static str) -> &'static str {
    match name {
        "Gemini Web" => t!("route.gemini_web"),
        "Gemini" => t!("route.gemini_full"),
        _ => name,
    }
}
fn output_label(o: Output) -> &'static str {
    match o {
        Output::Proxy => t!("target.proxy"),
        Output::Group => t!("route.group"),
        Output::Fixed => t!("route.fixed"),
        Output::Auto => t!("route.pool"),
        Output::Direct => t!("target.direct"),
        Output::Reject => t!("target.reject"),
    }
}
fn short(label: &str) -> String {
    if label.chars().count() > 34 {
        format!("{}…", label.chars().take(33).collect::<String>())
    } else {
        label.to_string()
    }
}
// Reserved for unsaved pool drafts. Persistent keys always have a namespace
// (pool:, custom:, rule:) or the built-in "auto" value.
const CREATE_POOL: &str = "new";
fn pool_groups(engine: &boxpilot_core::Engine) -> Vec<(String, String)> {
    let mut groups = vec![(CREATE_POOL.into(), t!("route.create_pool").to_owned())];
    groups.extend(engine.settings().routing.named_pools);
    groups.push(("auto".into(), t!("route.automatic").into()));
    groups.extend(
        engine
            .custom_rule_groups()
            .into_iter()
            .filter(|g| g.enabled && g.own_group)
            .map(|g| (format!("custom:{}", g.id), g.name)),
    );
    groups.extend(
        engine
            .rule_providers()
            .into_iter()
            .filter(|p| p.enabled && p.own_group)
            .map(|p| (format!("rule:{}", p.id), p.name)),
    );
    groups
}
impl RulesPage {
    fn change(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Editor)) {
        f(&mut self.priority);
        self.priority.error = None;
        self.scroll.remeasure_items(1..2);
        cx.notify();
    }
    pub(super) fn managing_pool(&self) -> bool {
        self.priority.group.is_some()
    }

    pub(super) fn toggle_pools(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.managing_pool() {
            self.finish_edit(window, cx);
        } else {
            self.profiles_open = false;
            self.open_pool(CREATE_POOL.to_owned(), window, cx);
        }
        self.scroll.remeasure_items(0..2);
        self.scroll_to_top();
    }

    fn begin_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A pool editor can sit above either a new rule or an existing rule.
        // Switching pools stays on the same level.
        if !self.managing_pool() {
            let pending = std::mem::replace(&mut self.priority, Editor::new(window, cx));
            self.priority.pending = Some(Box::new(pending));
        }
    }

    fn restore_draft(&mut self, cx: &mut Context<Self>) {
        if let Some(draft) = self.priority.pending.take() {
            self.priority = *draft;
        }
        self.priority.invalidate();
        self.scroll.remeasure_items(0..2);
        cx.notify();
    }

    fn finish_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.priority.pending.is_none() {
            self.priority = Editor::new(window, cx);
        }
        self.restore_draft(cx);
    }

    pub(super) fn edit_existing_priority(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Following a group link must not replace an unfinished editor.
        if self.priority.pending.is_some() {
            return;
        }
        let book = self.state.read(cx).engine.settings().routing;
        if let Some(r) = book.rules.iter().find(|r| r.id == id) {
            let pool = book.pools.get(&r.key()).cloned().unwrap_or_default();
            self.begin_edit(window, cx);
            self.priority.load(r.clone(), pool, None, window, cx);
            self.profiles_open = false;
            self.scroll.remeasure_items(0..2);
            self.scroll_to_top();
        }
    }

    pub(super) fn open_pool(&mut self, key: String, window: &mut Window, cx: &mut Context<Self>) {
        let engine = self.state.read(cx).engine.clone();
        let pool = if key == CREATE_POOL {
            Pool {
                selected: Some(Default::default()),
                ..Pool::default()
            }
        } else {
            engine
                .settings()
                .routing
                .pools
                .get(&key)
                .cloned()
                .unwrap_or_default()
        };
        self.begin_edit(window, cx);
        self.priority
            .load(Rule::default(), pool, Some(key), window, cx);
        self.scroll.remeasure_items(0..2);
        self.scroll_to_top();
    }
    fn commit_priority(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let engine = self.state.read(cx).engine.clone();
        let editor = &mut self.priority;
        let mut draft = editor.draft.clone();
        for (i, c) in draft.conditions.iter_mut().enumerate() {
            if c.kind != Kind::Service {
                c.value = editor.inputs[i].read(cx).value().trim().to_string();
            }
        }
        let mut pool = editor.pool.clone();
        if pool.selected.is_none() {
            pool.keyword = editor.keyword.read(cx).value().trim().into();
        }
        let res = if let Some(key) = &editor.group {
            if key == CREATE_POOL {
                let name = editor.pool_name.read(cx).value();
                engine.create_named_pool(&name, pool)
            } else {
                engine.set_pool(key, pool)
            }
        } else {
            if draft.conditions.iter().any(|c| c.normalized().is_err()) {
                editor.error = Some(t!("route.bad_match").into());
                self.scroll.remeasure_items(1..2);
                cx.notify();
                return;
            }
            let name = editor.pool_name.read(cx).value();
            engine.save_route(draft, pool, &name)
        };
        match res {
            Ok(()) => {
                self.finish_edit(window, cx);
                toast::success(t!("route.applied"), window, cx);
            }
            Err(e) => {
                editor.error = Some(match e.to_string().as_str() {
                    "duplicate pool name" => t!("route.duplicate").into(),
                    "invalid pool name" => t!("route.bad_name").into(),
                    "no eligible node" | "missing node" => t!("route.missing").into(),
                    "node is reserved by another rule" => t!("route.conflict").into(),
                    "missing group" | "missing node pool" => t!("route.unavailable").into(),
                    "missing condition" | "unknown service" => t!("route.invalid").into(),
                    _ => {
                        log::warn!("saving routing configuration failed: {e:#}");
                        t!("route.save_error").into()
                    }
                });
                self.scroll.remeasure_items(1..2);
                cx.notify();
            }
        }
    }
    fn match_inputs(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let d = &self.priority.draft;
        let multiple = d.conditions.len() > 1;
        let mut section = v_flex().flex_1().min_w(dp(278.)).gap_2();
        for (i, c) in d.conditions.iter().enumerate() {
            let weak = cx.entity().downgrade();
            let options = [
                Kind::Suffix,
                Kind::Exact,
                Kind::Ip,
                Kind::Service,
                Kind::Keyword,
                Kind::Port,
                Kind::Process,
            ]
            .into_iter()
            .map(|k| (SharedString::from(kind_label(k)), k))
            .collect();
            let mut row = h_flex().w_full().items_center().gap_2().child(choice(
                format!("match-kind-{i}"),
                c.kind,
                options,
                move |v, _, cx| {
                    let _ = weak.update(cx, |page, cx| {
                        page.change(cx, |e| {
                            let c = &mut e.draft.conditions[i];
                            if c.kind != v {
                                c.kind = v;
                                c.value.clear();
                            }
                        })
                    });
                },
            ));
            let weak = cx.entity().downgrade();
            if c.kind == Kind::Service {
                let options =
                    std::iter::once((SharedString::from(t!("route.pick_service")), 0usize))
                        .chain(SERVICES.iter().enumerate().map(|(j, (label, _))| {
                            (SharedString::from(service_name(label)), j + 1)
                        }))
                        .collect();
                let selected = SERVICES
                    .iter()
                    .position(|(label, _)| *label == c.value)
                    .map_or(0, |j| j + 1);
                row = row.child(div().flex_1().child(choice(
                    format!("service-{i}"),
                    selected,
                    options,
                    move |j, _, cx| {
                        let _ = weak.update(cx, |page, cx| {
                            page.change(cx, |e| {
                                e.draft.conditions[i].value = if j == 0 {
                                    String::new()
                                } else {
                                    SERVICES[j - 1].0.into()
                                }
                            })
                        });
                    },
                )));
            } else {
                let value = &self.priority.inputs[i];
                let hint = match c.kind {
                    Kind::Suffix | Kind::Exact => t!("rules.quick_placeholder_domain"),
                    Kind::Keyword => t!("rules.quick_placeholder_keyword"),
                    Kind::Ip => t!("rules.quick_placeholder_ip"),
                    Kind::Port => t!("rules.quick_placeholder_port"),
                    Kind::Process => t!("rules.quick_placeholder_process"),
                    Kind::Service => unreachable!(),
                };
                sync_placeholder(value, hint, window, cx);
                row = row.child(div().flex_1().min_w_0().child(blur_on_outside_click(
                    value,
                    Input::new(value).small(),
                    cx,
                )));
                if c.kind == Kind::Process {
                    let value = value.clone();
                    row = row.child(
                        btn(("pick-process", i))
                            .small()
                            .label(t!("btn.browse"))
                            .on_click(cx.listener(move |_, _, w, cx| {
                                let rx = cx.prompt_for_paths(PathPromptOptions {
                                    files: true,
                                    directories: false,
                                    multiple: false,
                                    prompt: None,
                                });
                                let field = value.clone();
                                cx.spawn_in(w, async move |this: WeakEntity<Self>, cx| {
                                    let Ok(Ok(Some(paths))) = rx.await else {
                                        return;
                                    };
                                    let Some(name) = paths.first().and_then(|p| p.file_name())
                                    else {
                                        return;
                                    };
                                    let _ = this.update_in(cx, |_, w, cx| {
                                        field.update(cx, |f, cx| {
                                            f.set_value(name.to_string_lossy().into_owned(), w, cx)
                                        })
                                    });
                                })
                                .detach();
                            })),
                    );
                }
            }
            if multiple {
                row = row.child(
                    btn(("remove-cond", i))
                        .small()
                        .ghost()
                        .icon(IconName::Close)
                        .on_click(cx.listener(move |page, _, _, cx| {
                            page.change(cx, |e| {
                                e.inputs.remove(i);
                                drop(e.events.remove(i));
                                e.draft.conditions.remove(i);
                            });
                        })),
                );
            }
            section = section.child(row);
        }
        section
    }

    fn condition_actions(&self, cx: &Context<Self>) -> Div {
        let count = self.priority.draft.conditions.len();
        let mut actions = h_flex().items_center().gap_2().flex_wrap();
        if count > 1 {
            let weak = cx.entity().downgrade();
            actions = actions.child(choice(
                "join-conditions",
                self.priority.draft.all,
                vec![
                    (t!("route.all").into(), true),
                    (t!("route.any").into(), false),
                ],
                move |v, _, cx| {
                    let _ = weak.update(cx, |page, cx| page.change(cx, |e| e.draft.all = v));
                },
            ));
        }
        if count < 8 {
            actions = actions.child(
                btn("add-condition")
                    .small()
                    .ghost()
                    .icon(IconName::Plus)
                    .label(t!("route.condition"))
                    .on_click(cx.listener(|page, _, window, cx| {
                        let field = input("", window, cx);
                        let event = watch_input(&field, window, cx);
                        page.change(cx, |e| {
                            e.inputs.push(field);
                            e.events.push(event);
                            e.draft.conditions.push(Condition {
                                kind: Kind::Suffix,
                                value: String::new(),
                            });
                        });
                    })),
            );
        }
        actions
    }

    fn pool_editor(&self, nodes: Rc<Vec<Candidate>>, cx: &Context<Self>) -> Div {
        let ed = &self.priority;
        let mut rows = v_flex().gap_2();
        let mut toggles = h_flex().items_center().flex_wrap().gap_2();
        if ed.group.is_none() {
            let weak = cx.entity().downgrade();
            toggles = toggles.child(
                h_flex().child(choice(
                    "priority-strategy",
                    ed.draft.strategy,
                    AutoStrategy::ALL
                        .into_iter()
                        .map(|a| (SharedString::from(auto_label(a)), a))
                        .collect(),
                    move |v, _, cx| {
                        let _ =
                            weak.update(cx, |page, cx| page.change(cx, |e| e.draft.strategy = v));
                    },
                )),
            );
        }
        if ed.group.is_none() && !ed.draft.pool_id.is_empty() {
            let routing = self.state.read(cx).engine.settings().routing;
            let count = nodes
                .iter()
                .filter(|n| routing.eligible(&ed.draft, n))
                .count();
            return rows.child(toggles.child(overview::detail(t!("route.eligible", count), cx)));
        }
        let manual = ed.pool.selected.is_some();
        for (idx, mode) in [false, true].into_iter().enumerate() {
            toggles = toggles.child(
                btn(("pool-mode", idx))
                    .small()
                    .when(mode == manual, |b| b.primary())
                    .label(if mode {
                        t!("route.manual")
                    } else {
                        t!("route.filter")
                    })
                    .on_click(cx.listener(move |page, _, window, cx| {
                        if page.priority.pool.selected.is_some() == mode {
                            return;
                        }
                        page.priority
                            .keyword
                            .update(cx, |f, cx| f.set_value("", window, cx));
                        page.change(cx, |e| {
                            e.pool = Pool {
                                selected: mode.then(Default::default),
                                ..Default::default()
                            };
                            e.offset = 0;
                        });
                    })),
            );
        }
        if ed.group.is_none() || ed.group.as_deref() == Some(CREATE_POOL) {
            toggles = toggles.child(div().flex_1().min_w(dp(190.)).child(blur_on_outside_click(
                &ed.pool_name,
                Input::new(&ed.pool_name).small(),
                cx,
            )));
        }
        rows = rows.child(toggles);
        if let Some(selected) = &ed.pool.selected {
            let count = nodes.iter().filter(|n| selected.contains(&n.key)).count();
            rows = rows.child(div().text_xs().child(t!("route.eligible", count)));
            for (i, n) in nodes.iter().enumerate().skip(ed.offset).take(10) {
                let id = n.key.clone();
                let on = selected.contains(&id);
                rows = rows.child(
                    h_flex()
                        .gap_2()
                        .w_full()
                        .id(("pool-select", i))
                        .px_1()
                        .py_1()
                        .cursor_pointer()
                        .child(Checkbox::new(("pool-check", i)).checked(on))
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .text_sm()
                                .line_height(gpui_kit::relative(1.4))
                                .truncate()
                                .child(n.name.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(short(&n.source)),
                        )
                        .when(!n.country.is_empty(), |d| {
                            d.child(div().text_xs().child(n.country.clone()))
                        })
                        .child(div().text_xs().child(n.protocol.clone()))
                        .on_click(cx.listener(move |page, _, _, cx| {
                            page.change(cx, |e| {
                                if let Some(ids) = e.pool.selected.as_mut()
                                    && !ids.remove(&id)
                                {
                                    ids.insert(id.clone());
                                }
                            })
                        })),
                );
            }
            if nodes.len() > 10 {
                rows = rows.child(
                    h_flex()
                        .gap_2()
                        .child(
                            btn("prev-members")
                                .small()
                                .label("←")
                                .disabled(ed.offset == 0)
                                .on_click(cx.listener(|page, _, _, cx| {
                                    page.change(cx, |e| e.offset = e.offset.saturating_sub(10))
                                })),
                        )
                        .child(format!(
                            "{} / {}",
                            ed.offset / 10 + 1,
                            nodes.len().div_ceil(10)
                        ))
                        .child(
                            btn("next-members")
                                .small()
                                .label("→")
                                .disabled(ed.offset + 10 >= nodes.len())
                                .on_click(cx.listener(|page, _, _, cx| {
                                    page.change(cx, |e| e.offset += 10)
                                })),
                        ),
                );
            }
        } else {
            let mut line = h_flex().items_center().flex_wrap().gap_2();
            let mut regions: Vec<_> = nodes
                .iter()
                .map(|n| n.country.clone())
                .filter(|c| !c.is_empty())
                .collect();
            if !ed.pool.region.is_empty() {
                regions.push(ed.pool.region.clone());
            }
            regions.sort();
            regions.dedup();
            regions.insert(0, String::new());
            let selected = regions
                .iter()
                .position(|c| c == &ed.pool.region)
                .unwrap_or(0);
            let choices = regions
                .iter()
                .enumerate()
                .map(|(idx, c)| {
                    let label = if idx == 0 {
                        t!("auto.region_any").to_owned()
                    } else {
                        format!(
                            "{} · {}",
                            c,
                            nodes.iter().filter(|n| n.country == *c).count()
                        )
                    };
                    (SharedString::from(label), idx)
                })
                .collect();
            let weak = cx.entity().downgrade();
            line = line.child(choice(
                "pool-region",
                selected,
                choices,
                move |idx, _, cx| {
                    let _ = weak.update(cx, |page, cx| {
                        page.change(cx, |e| e.pool.region = regions[idx].clone())
                    });
                },
            ));
            for protocol in [false, true] {
                let mut values = vec![String::new()];
                for n in nodes.iter() {
                    let value = if protocol { &n.protocol } else { &n.source };
                    if !values.contains(value) {
                        values.push(value.clone());
                    }
                }
                let val = if protocol {
                    &ed.pool.protocol
                } else {
                    &ed.pool.source
                };
                if !values.contains(val) {
                    values.push(val.clone());
                }
                let idx = values.iter().position(|s| s == val).unwrap_or(0);
                let opts = values
                    .iter()
                    .enumerate()
                    .map(|(i, s)| {
                        let title = if i == 0 {
                            if protocol {
                                t!("route.protocols")
                            } else {
                                t!("route.sources")
                            }
                            .to_string()
                        } else {
                            short(s)
                        };
                        (SharedString::from(title), i)
                    })
                    .collect();
                let weak = cx.entity().downgrade();
                line = line.child(choice(
                    if protocol { "pool-type" } else { "pool-source" },
                    idx,
                    opts,
                    move |i, _, cx| {
                        let _ = weak.update(cx, |page, cx| {
                            page.change(cx, |e| {
                                if protocol {
                                    e.pool.protocol = values[i].clone()
                                } else {
                                    e.pool.source = values[i].clone()
                                }
                            })
                        });
                    },
                ));
            }
            let mut filter = ed.pool.clone();
            filter.keyword = ed.keyword.read(cx).value().trim().to_owned();
            let count = nodes.iter().filter(|n| filter.accepts(n)).count();
            rows =
                rows.child(line.child(div().flex_1().min_w(dp(165.)).child(
                    blur_on_outside_click(&ed.keyword, Input::new(&ed.keyword).small(), cx),
                )))
                .child(overview::detail(t!("route.eligible", count), cx));
        }
        rows.child(overview::detail(t!("route.limit"), cx))
    }

    fn priority_form(
        &self,
        engine: &boxpilot_core::Engine,
        nodes: Rc<Vec<Candidate>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let ed = &self.priority;
        let d = &ed.draft;
        let book = engine.settings().routing;
        let available = Rc::new(
            nodes
                .iter()
                .filter(|n| {
                    book.owner(&n.key)
                        .is_none_or(|owner| ed.group.is_none() && owner.id == d.id)
                })
                .cloned()
                .collect::<Vec<_>>(),
        );
        let mut panel = card(cx).gap_3();
        let mut row = h_flex().gap_2().items_start().flex_wrap().w_full();
        let mut actions = h_flex().items_center().gap_2().flex_wrap();
        if let Some(key) = &ed.group {
            let choices = pool_groups(engine);
            let idx = choices.iter().position(|(k, _)| k == key).unwrap_or(0);
            let weak = cx.entity().downgrade();
            row = row
                .child(section_title(t!("route.manage"), cx))
                .child(choice(
                    "existing-group",
                    idx,
                    choices
                        .iter()
                        .enumerate()
                        .map(|(i, (_, name))| (SharedString::from(short(name)), i))
                        .collect(),
                    move |i, window, cx| {
                        let _ = weak.update(cx, |page, cx| {
                            page.open_pool(choices[i].0.clone(), window, cx)
                        });
                    },
                ))
                .child(div().flex_1());
            if book.named_pools.contains_key(key) {
                let used = book.rules.iter().filter(|r| r.pool_id == *key).count();
                let id = key.clone();
                let engine = self.state.read(cx).engine.clone();
                let weak = cx.entity().downgrade();
                actions = actions
                    .child(overview::detail(t!("route.used", used), cx))
                    .child(
                        btn("remove-pool")
                            .small()
                            .ghost()
                            .disabled(used > 0)
                            .label(t!("btn.delete"))
                            .on_click(move |_, window, cx| {
                                let engine = engine.clone();
                                let id = id.clone();
                                let weak = weak.clone();
                                confirm_delete(
                                    t!("btn.delete"),
                                    t!("route.remove_pool").into(),
                                    move |cx| {
                                        let result = engine.remove_named_pool(&id);
                                        let _ = weak.update(cx, |page, cx| {
                                            if let Err(err) = result {
                                                page.priority.error = Some(
                                                    if err.to_string() == "pool in use" {
                                                        t!("route.pool_busy")
                                                    } else {
                                                        t!("route.save_error")
                                                    }
                                                    .into(),
                                                );
                                            } else {
                                                page.restore_draft(cx);
                                            }
                                            cx.notify();
                                        });
                                    },
                                    window,
                                    cx,
                                );
                            }),
                    );
            }
        } else {
            let group_count = self.parsed_rules.len();
            let title = if self.priority.pending.is_some() {
                section_title(t!("route.edit_rule"), cx)
            } else {
                overview::module_title(Module::Priority, book.rules.len(), cx)
            };
            let heading = h_flex()
                .w_full()
                .items_center()
                .flex_wrap()
                .gap_2()
                .justify_between()
                .child(title);
            let mut tools = self.condition_actions(cx);
            if self.priority.pending.is_none() {
                let manager = if group_count == 0 {
                    t!("route.groups").to_owned()
                } else {
                    format!("{} · {}", t!("route.groups"), group_count)
                };
                tools = tools.child(
                    btn("manage-groups")
                        .small()
                        .ghost()
                        .icon(extra_icon(Lucide::FilePen))
                        .label(manager)
                        .child(if self.custom_open {
                            IconName::ChevronUp
                        } else {
                            IconName::ChevronDown
                        })
                        .on_click(
                            cx.listener(|page, _, _, cx| page.toggle_section(Module::Custom, cx)),
                        ),
                );
            } else {
                tools = tools.child(
                    btn("cancel-edit")
                        .small()
                        .ghost()
                        .label(t!("btn.cancel"))
                        .on_click(cx.listener(|page, _, w, cx| page.finish_edit(w, cx))),
                );
            }
            panel = panel.child(heading.child(tools));
            row = row.child(self.match_inputs(window, cx));
            // The picker binds stable ids, never translated names or row positions.
            let mut exits: Vec<(String, Output, String)> =
                [Output::Proxy, Output::Direct, Output::Reject, Output::Auto]
                    .into_iter()
                    .map(|kind| (output_label(kind).into(), kind, String::new()))
                    .collect();
            exits.extend(book.named_pools.iter().map(|(id, name)| {
                (
                    format!("{} · {}", t!("route.saved_pool"), short(name)),
                    Output::Auto,
                    id.clone(),
                )
            }));
            exits.extend(
                engine
                    .custom_rule_groups()
                    .into_iter()
                    .filter(|g| g.enabled && g.own_group && g.can_own_group())
                    .map(|g| {
                        (
                            format!("{} · {}", t!("route.group"), short(&g.name)),
                            Output::Group,
                            g.id,
                        )
                    }),
            );
            exits.extend(
                engine
                    .rule_providers()
                    .into_iter()
                    .filter(|p| p.enabled && p.own_group && p.can_own_group())
                    .map(|p| {
                        let name = p
                            .preset
                            .as_deref()
                            .and_then(service_label)
                            .unwrap_or(&p.name);
                        (
                            format!("{} · {}", t!("route.group"), short(name)),
                            Output::Group,
                            format!("rule:{}", p.id),
                        )
                    }),
            );
            exits.extend(available.iter().map(|n| {
                (
                    format!("{} · {}", short(&n.name), short(&n.source)),
                    Output::Fixed,
                    n.key.clone(),
                )
            }));
            let current = if d.output == Output::Fixed {
                &d.fixed
            } else {
                &d.pool_id
            };
            let idx = exits
                .iter()
                .position(|(_, o, k)| *o == d.output && k == current)
                .unwrap_or_else(|| {
                    exits.push((
                        t!("route.unavailable").to_owned(),
                        d.output,
                        current.clone(),
                    ));
                    exits.len() - 1
                });
            let weak = cx.entity().downgrade();
            let picker = choice(
                "priority-output",
                idx,
                exits
                    .iter()
                    .enumerate()
                    .map(|(i, (name, _, _))| (SharedString::from(name.clone()), i))
                    .collect(),
                move |i, _, cx| {
                    let _ = weak.update(cx, |page, cx| {
                        page.change(cx, |e| {
                            let (_, kind, id) = &exits[i];
                            if *kind != Output::Fixed || e.draft.fixed != *id {
                                e.draft.exclusive = false;
                            }
                            e.draft.output = *kind;
                            e.draft.fixed.clear();
                            e.draft.pool_id.clear();
                            if *kind == Output::Fixed {
                                e.draft.fixed = id.clone();
                            } else {
                                e.draft.pool_id = id.clone();
                            }
                        })
                    });
                },
            );
            actions = actions
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child("→"),
                )
                .child(picker);
        }
        let requires_node = ed.group.is_some()
            || matches!(
                d.output,
                Output::Auto | Output::Fixed | Output::Group | Output::Proxy
            );
        if ed.group.is_some() {
            actions = actions.child(
                btn("reset-rule")
                    .small()
                    .label(t!("btn.cancel"))
                    .on_click(cx.listener(|page, _, w, cx| page.finish_edit(w, cx))),
            );
        }
        actions = actions.child(
            btn("apply-route")
                .small()
                .primary()
                .label(if ed.group.as_deref() == Some(CREATE_POOL) {
                    t!("route.save_pool")
                } else if self.priority.pending.is_some() {
                    t!("btn.save")
                } else {
                    t!("route.add")
                })
                .on_click(cx.listener(|page, _, w, cx| page.commit_priority(w, cx))),
        );
        panel = panel.child(row.child(actions));
        if ed.group.is_none() && d.output == Output::Fixed {
            let weak = cx.entity().downgrade();
            panel = panel.child(setting_row(
                t!("route.only"),
                d.exclusive.then_some(t!("route.only_hint")),
                Toggle::new("node-exclusive")
                    .checked(d.exclusive)
                    .on_change(move |on, _, cx| {
                        let _ = weak
                            .update(cx, |page, cx| page.change(cx, |e| e.draft.exclusive = *on));
                    }),
                cx,
            ));
        }
        let creating = ed.group.as_deref() == Some(CREATE_POOL);
        if creating {
            panel = panel.child(overview::detail(t!("route.pool_usage"), cx));
        }
        sync_placeholder(
            &ed.pool_name,
            if creating {
                t!("route.pool_title")
            } else {
                t!("route.pool_name")
            },
            window,
            cx,
        );
        sync_placeholder(&ed.keyword, t!("route.keyword"), window, cx);
        if ed.group.is_some() || d.output == Output::Auto {
            panel = panel.child(self.pool_editor(available.clone(), cx));
        }
        if requires_node && available.is_empty() {
            let state = self.state.clone();
            panel = panel.child(
                h_flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(overview::detail(
                        if nodes.is_empty() {
                            t!("route.empty")
                        } else {
                            t!("route.missing")
                        },
                        cx,
                    ))
                    .when(nodes.is_empty(), |r| {
                        r.child(
                            btn("route-import")
                                .small()
                                .label(t!("nav.subscriptions"))
                                .on_click(move |_, _, cx| {
                                    state.update(cx, |s, cx| {
                                        s.set_page(crate::state::Page::Subscriptions, cx)
                                    });
                                }),
                        )
                    }),
            );
        }
        panel.when_some(ed.error.clone(), |p, err| {
            p.child(div().text_sm().text_color(cx.theme().danger).child(err))
        })
    }

    pub(super) fn priority_section(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let engine = self.state.read(cx).engine.clone();
        let settings = engine.settings();
        let nodes = self
            .priority
            .nodes
            .get_or_insert_with(|| Rc::new(engine.routing_nodes()))
            .clone();
        let mut saved = self.priority_form(&engine, nodes.clone(), window, cx);
        if self.priority.pending.is_some() {
            return saved;
        }
        let book = &settings.routing;
        for (idx, r) in book.rules.iter().enumerate() {
            let label = if r.conditions.len() == 1 && r.conditions[0].kind == Kind::Service {
                SERVICES
                    .iter()
                    .find(|(key, _)| *key == r.conditions[0].value)
                    .map_or_else(|| r.label(), |(key, _)| service_name(key).to_string())
            } else {
                r.label()
            };
            let output = match r.output {
                Output::Fixed => nodes
                    .iter()
                    .find(|n| n.key == r.fixed)
                    .map_or_else(|| t!("route.missing").to_string(), |n| n.name.clone()),
                Output::Auto => {
                    let count = nodes.iter().filter(|n| book.eligible(r, n)).count();
                    let title = book
                        .named_pools
                        .get(&r.pool_id)
                        .map_or(String::new(), |name| format!("{name} · "));
                    format!(
                        "{title}{} · {}",
                        auto_label(r.strategy),
                        t!("route.eligible", count)
                    )
                }
                Output::Group if r.pool_id.starts_with("rule:") => engine
                    .rule_providers()
                    .iter()
                    .find(|p| {
                        p.enabled
                            && p.own_group
                            && Some(p.id.as_str()) == r.pool_id.strip_prefix("rule:")
                    })
                    .map_or_else(
                        || t!("route.unavailable").to_string(),
                        |p| {
                            p.preset
                                .as_deref()
                                .and_then(service_label)
                                .unwrap_or(&p.name)
                                .to_owned()
                        },
                    ),
                Output::Group => engine
                    .custom_rule_groups()
                    .iter()
                    .find(|g| g.id == r.pool_id && g.enabled && g.own_group)
                    .map_or_else(|| t!("route.unavailable").to_string(), |g| g.name.clone()),
                o => output_label(o).to_string(),
            };
            let mut row = h_flex()
                .items_center()
                .flex_wrap()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("{:02}", idx + 1)),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(dp(120.))
                        .gap_1()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .line_height(gpui_kit::relative(1.4))
                                .truncate()
                                .child(label.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .line_height(gpui_kit::relative(1.4))
                                .truncate()
                                .child(format!("→ {output}")),
                        ),
                )
                .when(r.exclusive, |d| {
                    d.child(pill(
                        t!("route.reserved"),
                        cx.theme().primary,
                        cx.theme().muted,
                    ))
                });
            for (dir, symbol) in [(-1, "↑"), (1, "↓")] {
                let key = r.id.clone();
                let e = engine.clone();
                row = row.child(
                    btn(SharedString::from(format!("priority-{idx}-{dir}")))
                        .small()
                        .ghost()
                        .label(symbol)
                        .disabled(if dir < 0 {
                            idx == 0
                        } else {
                            idx + 1 == book.rules.len()
                        })
                        .on_click(move |_, window, cx| {
                            if let Err(err) = e.move_priority_rule(&key, dir) {
                                toast::error(format!("{err:#}"), window, cx)
                            }
                        }),
                );
            }
            let edited_id = r.id.clone();
            let e = engine.clone();
            let key = r.id.clone();
            row = row
                .child(
                    btn(("edit-priority", idx))
                        .small()
                        .label(t!("route.edit"))
                        .on_click(cx.listener(move |page, _, window, cx| {
                            page.edit_existing_priority(&edited_id, window, cx);
                        })),
                )
                .child(
                    btn(("delete-priority", idx))
                        .small()
                        .ghost()
                        .icon(IconName::Close)
                        .on_click(move |_, window, cx| {
                            let engine = e.clone();
                            let key = key.clone();
                            confirm_delete(
                                t!("btn.delete"),
                                t!("route.remove").into(),
                                move |cx| {
                                    if let Err(e) = engine.remove_priority_rule(&key) {
                                        log::warn!("delete priority route: {e:#}");
                                    }
                                    AppState::global(cx)
                                        .update(cx, |_, cx| cx.emit(crate::state::Page::Rules));
                                },
                                window,
                                cx,
                            );
                        }),
                );
            saved = saved.child(divider(cx)).child(row);
        }
        saved
    }
}
