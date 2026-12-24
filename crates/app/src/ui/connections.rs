use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use boxpilot_core::Engine;
use boxpilot_core::clash_api::{Connection, ConnectionsSnapshot};
use boxpilot_core::rules::base_domain;
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::Disableable as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, AsyncApp, ClipboardItem, Context, CursorStyle, DispatchPhase, Entity, FontWeight,
    MouseButton, MouseMoveEvent, MouseUpEvent, ScrollWheelEvent, SharedString, Subscription, Task,
    UniformListScrollHandle, WeakEntity, Window, canvas, div, uniform_list,
};

use super::layout::dp;
use super::widgets::*;
use crate::state::{AppState, Page};
use crate::t;

/// Host, process, rule, outbound, network, down, up, time.
const COLUMNS: usize = 8;
const DEFAULT_WIDTHS: [f32; COLUMNS] = [200., 90., 90., 100., 40., 64., 64., 44.];
const MIN_WIDTH: f32 = 40.;
const MAX_WIDTH: f32 = 1600.;
/// `px_3` and `gap_3` of a row, and the close button at its end.
const PAD: f32 = 12.;
const GAP: f32 = 12.;
const CLOSE: f32 = 24.;
const FIXED_CHROME: f32 = PAD * 2.0 + GAP * COLUMNS as f32 + CLOSE;

/// What the pointer is dragging on the page.
#[derive(Clone, Copy)]
enum Drag {
    /// Divider between column `index` and `index + 1`.
    Column {
        index: usize,
        start_x: f32,
        start_widths: [f32; COLUMNS],
        viewport: f32,
    },
    /// The horizontal scrollbar's thumb; `ratio` is content px per thumb px.
    Bar {
        start_x: f32,
        start_offset: f32,
        ratio: f32,
    },
}

fn laid_out_widths(mut widths: [f32; COLUMNS], viewport: f32) -> ([f32; COLUMNS], f32) {
    let total = FIXED_CHROME + widths.iter().sum::<f32>();
    if total < viewport {
        widths[0] += viewport - total;
    }
    (widths, total.max(viewport))
}

// While the first snapshot is pending (or the filter is empty), there
// are no rows to scroll. Keep the empty state in the list's entire slot.
fn horizontal_thumb(rows: usize, viewport: f32, total: f32) -> Option<(f32, f32)> {
    if rows == 0 || total <= viewport || viewport <= 0. {
        return None;
    }
    let thumb = (viewport * viewport / total).max(40.).min(viewport);
    Some((thumb, (total - viewport) / (viewport - thumb).max(1.)))
}

/// Resizes column `index` by `dx` (in `dp`) starting from materialized
/// `start` widths (`total >= viewport`). Columns to the left of `index` never
/// move: shrinking past `viewport` gives the freed room to the right neighbor
/// instead of letting `laid_out_widths` push `Host` rightward; widening takes
/// slack from the right neighbor down to `MIN_WIDTH` before expanding into
/// horizontal scroll.
fn resize_columns(start: [f32; COLUMNS], index: usize, dx: f32, viewport: f32) -> [f32; COLUMNS] {
    let mut widths = start;
    if index + 1 >= COLUMNS {
        return widths;
    }
    let next = index + 1;
    let new_left = (start[index] + dx).clamp(MIN_WIDTH, MAX_WIDTH);
    let actual_dx = new_left - start[index];
    widths[index] = new_left;

    if actual_dx < 0.0 {
        let total = FIXED_CHROME + widths.iter().sum::<f32>();
        if total < viewport {
            let mut deficit = viewport - total;
            for col in &mut widths[next..] {
                let room = (MAX_WIDTH - *col).max(0.0);
                let take = deficit.min(room);
                *col += take;
                deficit -= take;
                if deficit <= 0.0 {
                    break;
                }
            }
            if deficit > 0.0 {
                widths[index] += deficit;
            }
        }
    } else if actual_dx > 0.0 {
        let shrink = actual_dx.min((start[next] - MIN_WIDTH).max(0.0));
        widths[next] = start[next] - shrink;
    }
    widths
}

#[derive(Clone)]
struct Row {
    conn: Connection,
    up_speed: u64,
    down_speed: u64,
    age: String,
}

pub struct ConnectionsPage {
    state: Entity<AppState>,
    search: Entity<InputState>,
    search_text: String,
    snapshot: ConnectionsSnapshot,
    rows: Rc<Vec<Row>>,
    prev: HashMap<String, (u64, u64)>,
    /// Remembers the resolved process path per active connection ID so brief
    /// socket teardown states (`CLOSE_WAIT` / `TIME_WAIT`) never blank the cell.
    resolved_procs: HashMap<String, String>,
    scroll: UniformListScrollHandle,
    /// Column widths as dragged; the host column also takes any spare room.
    widths: [f32; COLUMNS],
    /// How far the columns are scrolled sideways.
    h_offset: f32,
    drag: Option<Drag>,
    poll: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

fn empty_snapshot_unchanged(a: &ConnectionsSnapshot, b: &ConnectionsSnapshot) -> bool {
    a.connections.as_ref().is_none_or(Vec::is_empty)
        && b.connections.as_ref().is_none_or(Vec::is_empty)
        && a.upload_total == b.upload_total
        && a.download_total == b.download_total
}

impl ConnectionsPage {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = AppState::global(cx);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(t!("conn.filter")));
        let _subs = vec![
            cx.subscribe(&search, |this, input, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    this.search_text = input.read(cx).value().to_string();
                    this.rebuild_rows(None);
                    cx.notify();
                }
            }),
            cx.observe_in(&state, window, |this, _, window, cx| {
                this.sync_poll(window.is_visible(), cx);
            }),
            cx.observe_window_visibility(window, |this, visibility, _, cx| {
                this.sync_poll(visibility.is_visible(), cx);
            }),
        ];
        let saved = state.read(cx).desktop.settings().conn_columns;
        let widths = <[f32; COLUMNS]>::try_from(saved.as_slice()).unwrap_or(DEFAULT_WIDTHS);
        let mut page = Self {
            state,
            search,
            search_text: String::new(),
            snapshot: ConnectionsSnapshot::default(),
            rows: Rc::new(vec![]),
            prev: HashMap::new(),
            resolved_procs: HashMap::new(),
            scroll: UniformListScrollHandle::new(),
            widths,
            h_offset: 0.0,
            drag: None,
            poll: None,
            _subs,
        };
        page.sync_poll(window.is_visible(), cx);
        page
    }

    // Dropping the GPUI task cancels its timer. Never poll a background page
    // or a minimized window. Fetch immediately when the page becomes visible.
    fn sync_poll(&mut self, visible: bool, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let running = state.engine.status().is_running();
        if !visible || !running || state.page != Page::Connections {
            self.poll = None;
            self.prev.clear();
            if !running
                && (self.snapshot.connections.is_some()
                    || self.snapshot.download_total != 0
                    || self.snapshot.upload_total != 0)
            {
                self.snapshot = ConnectionsSnapshot::default();
                self.resolved_procs.clear();
                self.rows = Rc::new(vec![]);
                cx.notify();
            }
            return;
        }
        if self.poll.is_some() {
            return;
        }
        let engine = state.engine.clone();
        self.poll = Some(
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                loop {
                    let api = engine.api();
                    let snap = engine
                        .runtime()
                        .spawn(async move { api.connections().await })
                        .await;
                    if let Ok(Ok(snapshot)) = snap {
                        let _ = this.update(cx, |page, cx| {
                            if !empty_snapshot_unchanged(&page.snapshot, &snapshot) {
                                page.rebuild_rows(Some(snapshot));
                                cx.notify();
                            }
                        });
                    }
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                }
            }),
        );
    }

    /// Resets vertical and horizontal scroll to the top-left when entering the page.
    pub fn scroll_to_top(&mut self) {
        self.h_offset = 0.0;
        self.scroll.scroll_to_item(0, gpui_kit::ScrollStrategy::Top);
    }

    fn rebuild_rows(&mut self, snap: Option<ConnectionsSnapshot>) {
        let fresh = snap.is_some();
        if let Some(mut s) = snap {
            if let Some(conns) = s.connections.as_mut() {
                let mut next_procs = HashMap::with_capacity(conns.len());
                for c in conns.iter_mut() {
                    if !c.process().is_empty() {
                        let stored = if !c.metadata.process_path.is_empty() {
                            c.metadata.process_path.clone()
                        } else {
                            c.metadata.process.clone()
                        };
                        next_procs.insert(c.id.clone(), stored);
                    } else if let Some(prev) = self.resolved_procs.get(&c.id) {
                        c.metadata.process_path = prev.clone();
                        next_procs.insert(c.id.clone(), prev.clone());
                    }
                }
                self.resolved_procs = next_procs;
            } else {
                self.resolved_procs.clear();
            }
            self.snapshot = s;
        }
        let now = chrono::Utc::now();
        let mut next_prev = HashMap::new();
        let filter = self.search_text.to_lowercase();
        let mut rows: Vec<Row> = self
            .snapshot
            .connections
            .iter()
            .flatten()
            .map(|c| {
                let (pu, pd) = self
                    .prev
                    .get(&c.id)
                    .copied()
                    .unwrap_or((c.upload, c.download));
                next_prev.insert(c.id.clone(), (c.upload, c.download));
                let age = chrono::DateTime::parse_from_rfc3339(&c.start)
                    .map(|s| fmt_span((now - s.with_timezone(&chrono::Utc)).num_seconds()))
                    .unwrap_or_default();
                Row {
                    conn: c.clone(),
                    up_speed: c.upload.saturating_sub(pu),
                    down_speed: c.download.saturating_sub(pd),
                    age,
                }
            })
            .filter(|r| {
                filter.is_empty()
                    || r.conn.target().to_lowercase().contains(&filter)
                    || r.conn.process().to_lowercase().contains(&filter)
                    || r.conn.rule.to_lowercase().contains(&filter)
                    || r.conn
                        .chains
                        .iter()
                        .any(|c| c.to_lowercase().contains(&filter))
            })
            .collect();
        rows.sort_by(|a, b| {
            (b.down_speed + b.up_speed)
                .cmp(&(a.down_speed + a.up_speed))
                .then(b.conn.start.cmp(&a.conn.start))
        });
        if fresh {
            self.prev = next_prev;
        }
        self.rows = Rc::new(rows);
    }

    /// The widths to draw at, and the width of a whole row: spare room goes to
    /// the host, so the columns always fill the card.
    fn laid_out(&self, viewport: f32) -> ([f32; COLUMNS], f32) {
        laid_out_widths(self.widths, viewport)
    }

    fn save_widths(&self, cx: &App) {
        let widths = self.widths.to_vec();
        self.state
            .read(cx)
            .desktop
            .update_settings(move |s| s.conn_columns = widths);
    }

    /// Double-clicking a column's edge fits it to what it shows now.
    fn fit_column(&mut self, index: usize, viewport: f32, cx: &mut Context<Self>) {
        let label = text_width(column_title(index));
        let widest = self
            .rows
            .iter()
            .map(|r| text_width(&cell_text(r, index)))
            .fold(label, f32::max);
        let target = (widest.ceil() + 6.0).clamp(MIN_WIDTH, MAX_WIDTH);
        let (start, _) = self.laid_out(viewport);
        self.widths = resize_columns(start, index, target - start[index], viewport);
        self.save_widths(cx);
        cx.notify();
    }
}

fn column_title(index: usize) -> &'static str {
    match index {
        0 => t!("col.host"),
        1 => t!("col.process"),
        2 => t!("col.rule"),
        3 => t!("col.outbound"),
        4 => t!("col.net"),
        5 => t!("col.down"),
        6 => t!("col.up"),
        _ => t!("col.time"),
    }
}

fn cell_text(r: &Row, index: usize) -> String {
    let c = &r.conn;
    match index {
        0 => c.target(),
        1 => c.process().to_string(),
        2 if c.rule_payload.is_empty() => c.rule.clone(),
        2 => format!("{} {}", c.rule, c.rule_payload),
        3 => outbound_label(c.outbound()),
        4 => c.metadata.network.to_uppercase(),
        5 => fmt_speed(r.down_speed),
        6 => fmt_speed(r.up_speed),
        _ => r.age.clone(),
    }
}

/// Adds a rule to `CustomRule.list` and says what happened.
fn add_rule(engine: &Arc<Engine>, rule: &str, window: &mut Window, cx: &mut App) {
    match engine.add_custom_rule(rule) {
        Ok(true) => super::toast::success(t!("conn.rule_added", rule), window, cx),
        Ok(false) => super::toast::info(t!("conn.rule_exists"), window, cx),
        Err(e) => super::toast::error(format!("{e:#}"), window, cx),
    }
}

#[cfg(windows)]
fn connection_exe(c: &Connection) -> Option<std::path::PathBuf> {
    use std::path::{Component, Path, Prefix};
    // Never resolve a bare process name against BoxPilot's working directory
    // or let a remote share trigger a filesystem lookup from the menu.
    [&c.metadata.process_path, &c.metadata.process]
        .into_iter()
        .find_map(|raw| {
            let path = Path::new(raw.trim());
            (path.is_absolute()
                && matches!(path.components().next(), Some(Component::Prefix(p))
                if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
                && path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("exe")))
            .then(|| path.to_owned())
        })
}

/// Right-click on a connection: always route what it matches one way, by
/// site, host, process or (without a host) address.
fn connection_menu(
    menu: PopupMenu,
    c: &Connection,
    engine: &Arc<Engine>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let host = c.metadata.host.clone();
    let mut matches: Vec<(String, String)> = Vec::new();
    if let Some(base) = base_domain(&host) {
        if base != host {
            matches.push((t!("conn.match_host", host), format!("DOMAIN,{host}")));
        }
        matches.push((t!("conn.match_site", base), format!("DOMAIN-SUFFIX,{base}")));
    } else if !host.is_empty() {
        matches.push((t!("conn.match_host", host), format!("DOMAIN,{host}")));
    }
    let ip = c.metadata.destination_ip.clone();
    if host.is_empty() && !ip.is_empty() {
        let bits = if ip.contains(':') { 128 } else { 32 };
        matches.push((t!("conn.match_ip", ip), format!("IP-CIDR,{ip}/{bits}")));
    }
    let process = c.process().to_string();
    if !process.is_empty() {
        matches.push((
            t!("conn.match_process", process),
            format!("PROCESS-NAME,{process}"),
        ));
    }
    let matches = Rc::new(matches);
    let mut menu = compact_menu(menu).label(c.target());
    for (label, target) in [
        (t!("conn.always_direct"), "direct"),
        (t!("conn.always_proxy"), "proxy"),
        (t!("conn.always_block"), "reject"),
    ] {
        let (matches, engine) = (matches.clone(), engine.clone());
        menu = menu.submenu(label, window, cx, move |sub, _, _| {
            let mut sub = compact_menu(sub);
            for (label, key) in matches.iter() {
                let (rule, engine) = (format!("{key},{target}"), engine.clone());
                sub = sub.item(
                    PopupMenuItem::new(label.clone())
                        .on_click(move |_, window, cx| add_rule(&engine, &rule, window, cx)),
                );
            }
            sub
        });
    }
    // Also offer routing to any rule-set or subscription group.
    let extra_groups: Vec<String> = engine
        .groups()
        .into_iter()
        .map(|g| g.name)
        .filter(|n| n != boxpilot_core::config::TAG_PROXY && n != boxpilot_core::config::TAG_AUTO)
        .collect();
    if !extra_groups.is_empty() && !matches.is_empty() {
        let (matches, engine) = (matches.clone(), engine.clone());
        menu = menu.submenu(
            t!("conn.route_to_group"),
            window,
            cx,
            move |sub, window, cx| {
                let mut sub = compact_menu(sub);
                for group_name in &extra_groups {
                    let (matches, engine, target) =
                        (matches.clone(), engine.clone(), group_name.clone());
                    sub = sub.submenu(outbound_label(group_name), window, cx, move |leaf, _, _| {
                        let mut leaf = compact_menu(leaf);
                        for (label, key) in matches.iter() {
                            let (rule, engine) = (format!("{key},{target}"), engine.clone());
                            leaf = leaf.item(PopupMenuItem::new(label.clone()).on_click(
                                move |_, window, cx| add_rule(&engine, &rule, window, cx),
                            ));
                        }
                        leaf
                    });
                }
                sub
            },
        );
    }
    #[cfg(windows)]
    {
        use super::settings::privacy;
        let path = connection_exe(c);
        let label = if path.is_some() {
            t!("privacy.block_app")
        } else {
            t!("privacy.browse_missing")
        };
        menu = menu
            .separator()
            .item(PopupMenuItem::new(label).on_click(move |_, window, cx| {
                if let Some(path) = &path {
                    privacy::confirm_app(path.clone(), window, cx);
                } else {
                    privacy::browse_app(window, cx);
                }
            }));
    }
    let target = c.target();
    let (id, e_close) = (c.id.clone(), engine.clone());
    menu.separator()
        .item(
            PopupMenuItem::new(t!("conn.copy_address")).on_click(move |_, window, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(target.clone()));
                super::toast::info(t!("conn.copied"), window, cx);
            }),
        )
        .item(
            PopupMenuItem::new(t!("conn.close")).on_click(move |_, _, _| {
                let (api, id) = (e_close.api(), id.clone());
                e_close.runtime().spawn(async move {
                    let _ = api.close_connection(&id).await;
                });
            }),
        )
}

impl Render for ConnectionsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        sync_placeholder(&self.search, t!("conn.filter"), window, cx);
        let engine = self.state.read(cx).engine.clone();
        let running = engine.status().is_running();
        let t = cx.theme();
        let total = self.snapshot.connections.as_ref().map_or(0, Vec::len);
        let e_all = engine.clone();
        let actions = vec![
            div()
                .w(dp(240.))
                .child(blur_on_outside_click(
                    &self.search,
                    Input::new(&self.search).small().cleanable(true),
                    cx,
                ))
                .into_any_element(),
            btn("close-all")
                .small()
                .icon(extra_icon(Lucide::Unplug))
                .label(t!("btn.close_all"))
                .disabled(total == 0)
                .on_click(move |_, _, _| {
                    let api = e_all.api();
                    e_all.runtime().spawn(async move {
                        let _ = api.close_all_connections().await;
                    });
                })
                .into_any_element(),
        ];
        let subtitle = t!(
            "conn.subtitle",
            total,
            fmt_bytes(self.snapshot.upload_total),
            fmt_bytes(self.snapshot.download_total)
        );
        let header = page(t!("nav.connections"), Some(subtitle), actions, cx);
        if !running {
            return header
                .child(card(cx).child(empty_state(
                    extra_icon(Lucide::Cable),
                    t!("proxies.not_connected"),
                    t!("conn.offline_hint"),
                    None,
                    cx,
                )))
                .into_any_element();
        }

        // The card's inside; its border takes a pixel on each side.
        let viewport = super::layout::metrics(window).content - 2.0;
        let (widths, total) = self.laid_out(viewport);
        let max_offset = (total - viewport).max(0.0);
        self.h_offset = self.h_offset.clamp(0.0, max_offset);
        let offset = self.h_offset;

        let rows = self.rows.clone();
        let (fg, muted, border, hover, danger, primary) = (
            t.foreground,
            t.muted_foreground,
            t.border,
            t.muted,
            t.danger,
            t.primary,
        );
        let row_count = rows.len();
        let base = self.scroll.0.borrow().base_handle.clone();
        let list = uniform_list("conn-list", row_count, move |range, _, _| {
            range
                .map(|i| {
                    let r = &rows[i];
                    let c = &r.conn;
                    let id = c.id.clone();
                    let (e_menu, c_menu, engine) = (engine.clone(), c.clone(), engine.clone());
                    // Host, process, rule and outbound read as text; the rest as small figures.
                    let cell = |index: usize| {
                        div()
                            .w(dp(widths[index]))
                            .flex_none()
                            .line_height(gpui_kit::relative(1.4))
                            .truncate()
                            .when(index >= 4, |d| d.text_xs())
                            .when(matches!(index, 1 | 2 | 4 | 7), |d| d.text_color(muted))
                            .when(index == 0, |d| d.text_color(fg))
                            .child(cell_text(r, index))
                    };
                    // List items are laid out as roots: without a width they
                    // shrink to their content and the columns drift, and their
                    // own margin is ignored, so the row scrolls inside a box.
                    div().w(dp(viewport)).h(dp(36.)).child(
                        h_flex()
                            .id(("conn", i))
                            .w(dp(total))
                            .flex_none()
                            .ml(dp(-offset))
                            .h(dp(36.))
                            .px(dp(PAD))
                            .gap(dp(GAP))
                            .items_center()
                            .border_b_1()
                            .border_color(border)
                            .text_sm()
                            .hover(|d| d.bg(hover))
                            .children((0..COLUMNS).map(cell))
                            .child(
                                div()
                                    .id(SharedString::from(format!("x-{id}")))
                                    .w(dp(CLOSE))
                                    .flex_none()
                                    .text_color(muted)
                                    .cursor_pointer()
                                    .hover(|d| d.text_color(danger))
                                    .on_click(move |_, _, _| {
                                        let api = engine.api();
                                        let id = id.clone();
                                        engine.runtime().spawn(async move {
                                            let _ = api.close_connection(&id).await;
                                        });
                                    })
                                    .child(IconName::Close),
                            )
                            .context_menu(move |menu, window, cx| {
                                connection_menu(menu, &c_menu, &e_menu, window, cx)
                            }),
                    )
                })
                .collect::<Vec<_>>()
        })
        .track_scroll(&self.scroll)
        .flex_1()
        .min_h_0();

        // Column titles, with a draggable divider between each pair of columns.
        let this = cx.entity().downgrade();
        let dragging_col = match self.drag {
            Some(Drag::Column { index, .. }) => Some(index),
            _ => None,
        };
        let title = |index: usize| {
            let this = this.clone();
            let active = dragging_col == Some(index);
            let group = SharedString::from(format!("col-edge-{index}"));
            div()
                .relative()
                .w(dp(widths[index]))
                .flex_none()
                .h_full()
                .flex()
                .items_center()
                .child(
                    div()
                        .min_w_0()
                        .line_height(gpui_kit::relative(1.4))
                        .truncate()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(muted)
                        .child(column_title(index)),
                )
                .when(index + 1 < COLUMNS, |d| {
                    d.child(
                        div()
                            .id(("col-edge", index))
                            .group(group.clone())
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .right(dp(-(GAP / 2.0 + 5.0)))
                            .w(dp(10.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor(CursorStyle::ResizeColumn)
                            .on_mouse_down(MouseButton::Left, move |e, _, cx| {
                                cx.stop_propagation();
                                let (count, x) = (e.click_count, f32::from(e.position.x));
                                let _ = this.update(cx, |page, cx| {
                                    if count >= 2 {
                                        page.fit_column(index, viewport, cx);
                                    } else {
                                        page.drag = Some(Drag::Column {
                                            index,
                                            start_x: x,
                                            start_widths: widths,
                                            viewport,
                                        });
                                        cx.notify();
                                    }
                                });
                            })
                            .child(
                                div()
                                    .w(dp(if active { 2. } else { 1. }))
                                    .h(dp(14.))
                                    .rounded_full()
                                    .bg(if active { primary } else { border })
                                    .group_hover(group, move |d| d.bg(primary)),
                            ),
                    )
                })
        };
        let header_row = h_flex()
            .w(dp(total))
            .flex_none()
            .ml(dp(-offset))
            .h(dp(34.))
            .px(dp(PAD))
            .gap(dp(GAP))
            .items_center()
            .children((0..COLUMNS).map(title))
            .child(div().w(dp(CLOSE)).flex_none());

        // A scrollbar along the bottom when the columns outgrow the card.
        let bar = horizontal_thumb(row_count, viewport, total).map(|(thumb, ratio)| {
            let this = this.clone();
            div().flex_none().relative().h(dp(12.)).w_full().child(
                div()
                    .id("conn-hbar")
                    .absolute()
                    .top(dp(3.))
                    .left(dp(offset / ratio))
                    .w(dp(thumb))
                    .h(dp(6.))
                    .rounded_full()
                    .bg(muted.opacity(0.35))
                    .hover(move |d| d.bg(muted.opacity(0.6)))
                    .on_mouse_down(MouseButton::Left, move |e, _, cx| {
                        cx.stop_propagation();
                        let x = f32::from(e.position.x);
                        let _ = this.update(cx, |page, cx| {
                            page.drag = Some(Drag::Bar {
                                start_x: x,
                                start_offset: page.h_offset,
                                ratio,
                            });
                            cx.notify();
                        });
                    }),
            )
        });

        // Sideways wheel, Shift + wheel and drags, wherever the pointer goes.
        let (this_events, dragging) = (this.clone(), self.drag.is_some());
        let events = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let this = this_events.clone();
                window.on_mouse_event(move |e: &ScrollWheelEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture || !bounds.contains(&e.position) {
                        return;
                    }
                    let delta = e.delta.pixel_delta(window.line_height());
                    let (dx, dy) = (f32::from(delta.x), f32::from(delta.y));
                    let sideways = if dx != 0.0 {
                        dx
                    } else if e.modifiers.shift {
                        dy
                    } else {
                        0.0
                    };
                    if sideways == 0.0 {
                        return;
                    }
                    let _ = this.update(cx, |page, cx| {
                        let next = (page.h_offset - sideways).clamp(0.0, max_offset);
                        if (next - page.h_offset).abs() > f32::EPSILON {
                            page.h_offset = next;
                            if gpui_kit::base::GlobalState::is_in_deferred_context(cx) {
                                window
                                    .dispatch_action(Box::new(gpui_kit::base::actions::Cancel), cx);
                            }
                            cx.notify();
                        }
                    });
                    if e.modifiers.shift {
                        cx.stop_propagation();
                    }
                });
                if !dragging {
                    return;
                }
                let this = this_events.clone();
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    let x = f32::from(e.position.x);
                    let held = e.pressed_button == Some(MouseButton::Left);
                    let _ = this.update(cx, |page, cx| {
                        match page.drag {
                            // Let go outside the window: the release never came.
                            Some(Drag::Column { .. }) if !held => {
                                page.drag = None;
                                page.save_widths(cx);
                            }
                            Some(_) if !held => page.drag = None,
                            Some(Drag::Column {
                                index,
                                start_x,
                                start_widths,
                                viewport,
                            }) => {
                                let dx = (x - start_x) / super::layout::scale();
                                page.widths = resize_columns(start_widths, index, dx, viewport);
                            }
                            Some(Drag::Bar {
                                start_x,
                                start_offset,
                                ratio,
                            }) => {
                                let dx = (x - start_x) / super::layout::scale();
                                page.h_offset = (start_offset + dx * ratio).clamp(0.0, max_offset);
                            }
                            None => {}
                        }
                        cx.notify();
                    });
                });
                let this = this_events.clone();
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    let _ = this.update(cx, |page, cx| {
                        if matches!(page.drag.take(), Some(Drag::Column { .. })) {
                            page.save_widths(cx);
                        }
                        cx.notify();
                    });
                });
            },
        )
        .absolute()
        .inset_0();

        header
            .flex_1()
            .min_h_0()
            .child(
                card(cx)
                    .relative()
                    .p_0()
                    .gap_0()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(
                        div()
                            .flex_none()
                            .w_full()
                            .overflow_hidden()
                            .border_b_1()
                            .border_color(border)
                            .when(!super::layout::translucent(), |d| {
                                d.bg(t.muted.opacity(0.5))
                            })
                            .child(header_row),
                    )
                    .when(row_count == 0, |d| {
                        d.child(
                            empty_state(
                                extra_icon(Lucide::Cable),
                                t!("conn.none"),
                                t!("conn.none_hint"),
                                None,
                                cx,
                            )
                            .flex_1()
                            .min_h_0(),
                        )
                    })
                    .when(row_count > 0, |d| {
                        d.child(
                            super::smooth_scroll::with_scrollbar(
                                "conn-scrollbar",
                                &self.scroll,
                                super::smooth_scroll::smooth_scroll("conn-smooth", &base, list),
                            )
                            .flex_1()
                            .min_h_0(),
                        )
                    })
                    .children(bar)
                    .child(events),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_skip_empty_snapshots_with_unchanged_totals() {
        let empty = ConnectionsSnapshot::default();
        let mut snap = ConnectionsSnapshot {
            connections: Some(Vec::new()),
            ..Default::default()
        };
        assert!(empty_snapshot_unchanged(&empty, &snap));
        snap.upload_total = 10;
        assert!(!empty_snapshot_unchanged(&empty, &snap));
        snap.upload_total = 0;
        snap.connections = Some(vec![serde_json::from_str(r#"{"id":"1"}"#).unwrap()]);
        assert!(!empty_snapshot_unchanged(&empty, &snap));
        assert!(!empty_snapshot_unchanged(&snap, &empty));
        assert!(!empty_snapshot_unchanged(&snap, &snap));
    }

    #[test]
    fn horizontal_scroll_waits_for_rows_and_overflow() {
        assert_eq!(horizontal_thumb(0, 800., 1200.), None);
        assert_eq!(horizontal_thumb(1, 800., 800.), None);
        let (thumb, ratio) = horizontal_thumb(1, 800., 1200.).unwrap();
        assert!((thumb + 400. / ratio - 800.).abs() < 0.001);
        assert_eq!(horizontal_thumb(0, 800., 1200.), None);
    }

    #[cfg(windows)]
    #[test]
    fn protection_needs_an_absolute_local_executable() {
        let mut c: Connection = serde_json::from_str(r#"{"id":"1"}"#).unwrap();
        for raw in [
            "",
            "same.exe",
            r"C:relative.exe",
            r"\\server\share\app.exe",
            r"C:\Temp\x.txt",
        ] {
            c.metadata.process_path = raw.to_owned();
            assert!(connection_exe(&c).is_none());
        }
        c.metadata.process = r"D:\Apps\My App.EXE".to_owned();
        assert_eq!(
            connection_exe(&c).unwrap(),
            std::path::Path::new(&c.metadata.process)
        );
        c.metadata.process_path = r"C:\Apps\app.exe".to_owned();
        assert_eq!(
            connection_exe(&c).unwrap(),
            std::path::Path::new(&c.metadata.process_path)
        );
    }

    #[test]
    fn dragging_middle_divider_left_never_moves_columns_to_its_left() {
        let viewport = 1000.0;
        let (start, _) = laid_out_widths(DEFAULT_WIDTHS, viewport);

        // Drag divider between Rule (2) and Outbound (3) left by 40 dp.
        let resized = resize_columns(start, 2, -40.0, viewport);
        let (drawn, total) = laid_out_widths(resized, viewport);

        assert_eq!(drawn[0], start[0]);
        assert_eq!(drawn[1], start[1]);
        assert_eq!(drawn[2], start[2] - 40.0);
        assert_eq!(drawn[3], start[3] + 40.0);
        assert!((total - viewport).abs() < 1e-3);
    }

    #[test]
    fn dragging_left_past_overflow_consumes_scroll_then_grows_right_neighbor() {
        let viewport = 900.0;
        let mut start = DEFAULT_WIDTHS;
        start[2] = 200.0; // Total > viewport (horizontal overflow)
        let (start, start_total) = laid_out_widths(start, viewport);
        let overflow = start_total - viewport;
        assert!(overflow > 0.0);

        // Dragging Rule (2) left past the overflow by an extra 30 dp.
        let dx = -(overflow + 30.0);
        let resized = resize_columns(start, 2, dx, viewport);
        let (drawn, total) = laid_out_widths(resized, viewport);

        assert_eq!(drawn[0], start[0]);
        assert_eq!(drawn[1], start[1]);
        assert!((drawn[2] - (start[2] + dx)).abs() < 1e-3);
        assert!((drawn[3] - (start[3] + 30.0)).abs() < 1e-3);
        assert!((total - viewport).abs() < 1e-3);
    }

    #[test]
    fn dragging_host_divider_left_and_right_tracks_without_dead_zone() {
        let viewport = 1000.0;
        let (start, _) = laid_out_widths(DEFAULT_WIDTHS, viewport);

        let left = resize_columns(start, 0, -50.0, viewport);
        let (drawn_left, _) = laid_out_widths(left, viewport);
        assert_eq!(drawn_left[0], start[0] - 50.0);
        assert_eq!(drawn_left[1], start[1] + 50.0);

        // Dragging right shrinks Process down to MIN_WIDTH, then overflows smoothly.
        let right = resize_columns(start, 0, 120.0, viewport);
        let (drawn_right, total_right) = laid_out_widths(right, viewport);
        assert_eq!(drawn_right[0], start[0] + 120.0);
        assert_eq!(drawn_right[1], MIN_WIDTH);
        assert!(total_right > viewport);
    }
}
