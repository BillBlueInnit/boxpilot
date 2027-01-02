# BoxPilot architecture

BoxPilot converts subscriptions locally and runs sing-box on Windows, macOS and Linux. Keep the two Rust crates in one Cargo workspace with a shared lockfile and desktop release. App depends on Core through a path dependency. Core builds without GPUI. There is no second Core checkout to synchronize. The archived TUI and the planned mobile rewrite are outside the desktop development and release process.

## Ownership and runtime

| Component | Responsibility |
| --- | --- |
| [Engine](crates/core/src/engine.rs) | Own the shared network state, provide commands and snapshots, and emit `Event` messages. Keep feature implementations in the modules below. |
| [Engine settings](crates/core/src/model.rs) | Connection, DNS, routing, core, subscription, and login settings. `EngineSettings` is also available under the name `Settings`. |
| [Desktop controller](crates/app/src/desktop.rs) | Own desktop preferences and application update state. Emit `DesktopEvent` messages without rebuilding network configuration. |
| [Desktop app](crates/app/src/state.rs) | Handle GPUI windows, page state, navigation, tray interactions and translation. Render engine snapshots and submit commands. |
| [Process](crates/core/src/process.rs) and [Clash API](crates/core/src/clash_api.rs) | Validate and supervise the sing-box child. Select nodes and measure traffic and latency on loopback. |

The app creates one Tokio runtime, then the engine and desktop controller. Keep blocking network work off the GPUI thread. Use typed errors for decisions such as prompting for a password, elevating the app or offering to install a missing core. Keep translated wording in the app. Preserve the current command and event flow when adding pages.

## Where to make changes

- [lifecycle](crates/core/src/engine/lifecycle.rs) owns startup, shutdown, crash recovery and reset. [platform](crates/core/src/engine/platform.rs) coordinates system proxy, DNS and login integration. Platform implementations live under [sys](crates/core/src/sys.rs).
- [settings](crates/core/src/engine/settings.rs) applies engine settings. [configuration](crates/core/src/engine/configuration.rs) prepares, compares and reloads runtime configurations. Keep sing-box version decisions in [config.rs](crates/core/src/config.rs).
- [subscriptions](crates/core/src/engine/subscriptions.rs) manages subscription writes and refreshes. [custom_rules](crates/core/src/engine/custom_rules.rs) owns edits to rule text and groups. [rule_providers](crates/core/src/engine/rule_providers.rs) manages rule-sets, services and profiles.
- [proxies](crates/core/src/engine/proxies.rs), [auto](crates/core/src/engine/auto.rs), [probes](crates/core/src/engine/probes.rs) and [countries](crates/core/src/engine/countries.rs) own selection, automatic strategies, measurements and geolocation.
- [downloads](crates/core/src/engine/downloads.rs) provides shared transport and archive verification. [core_install](crates/core/src/engine/core_install.rs) manages sing-box. [App updates](crates/app/src/update.rs) own the desktop executable, bundle installation and release discovery. Use the App package version for desktop updates.

## Desktop redraws

Keep the sidebar and the scrolling viewport in separate, explicitly sized GPUI view caches. Navigation, preference and shell changes invalidate both. Child views still notify on their own data changes. The dashboard draws one bar per second under the download and upload speeds, each on its own scale, and redraws only when a sample arrives or the pointer moves to another bar. Do not add interpolated frames or smoothing: the bars must agree with the figures beside them. The scale moves in powers of two so bars keep their height between samples.

Continue collecting traffic history while idle or while the chart is hidden by the `traffic_chart` desktop preference. Clear it when the core stops, because the core sends no closing sample. Keep session counters, history decay and relative timestamps correct.

The dashboard must fit its window without scrolling. `Fit` in [dashboard](crates/app/src/ui/dashboard.rs) picks the sizes from the window height and reserves room for an error message. Check the smallest window, 125% to 175% interface size, a long node name and Russian after changing its rows. The node picker and its three tests live in the subscription card; the tests share the row evenly so a running test never moves its neighbours. The Connections page owns a cancellable polling task only while visible and connected. Test static and varying samples, hidden windows, navigation, scrolling, display scaling and page interaction. Report GPUI draw and component render counts separately from GPU presentation, power or end-to-end FPS.

## Desktop materials

[Appearance](crates/app/src/ui/settings/appearance.rs) owns the live controls for theme, accent, backdrop and opacity. [Layout](crates/app/src/ui/layout.rs) selects geometry from the material actually applied. [Accent](crates/app/src/ui/accent.rs) supplies theme tokens. [Widgets](crates/app/src/ui/widgets.rs) provides a shared picker trigger, card, divider and segmented control. Sidebar selection uses a neutral row, a moving accent indicator and an active glyph. Keep dropdown backgrounds opaque. Put a pale wash on a card with `widgets::tint` or `widgets::over_card`, never a bare `opacity`: since gpui-kit 0.8.1 the Windows renderer blends overlapping alpha correctly, and these keep light translucent cards at the look the palette was tuned for.

The Windows frame uses DWM's default border colour and rounded corners. Light Acrylic uses DWM blur with a single neutral colour layer below GPUI. It brightens the shared canvas over dark applications. Use a lighter card fill and white controls for contrast. Dark Acrylic needs no extra layer. Keep the contrast test based on a dark background and verify the native frame separately.

Frosted uses a single Windows Composition blur and a three-stop tint under the GPUI surface. The tint admits more colour along the navigation edge. Retinting updates the existing gradient stops. Solid releases the target. Keep Mica and Acrylic on native DWM backdrops. A flat composition brush limits wallpaper tint on Mica and improves light Acrylic contrast. Reuse it across transparency changes. Verify the dark and light settings pages, long menus, high UI scaling, and loss of compositor support. An offscreen frame checks GPUI geometry. Only a live desktop shows actual background sampling.

## Routing policy

[Routing](crates/core/src/routing.rs) defines portable, serializable conditions, ordered priority rules and node pools. [Engine routing](crates/core/src/engine/routing.rs) validates edits and supplies a credential-free node snapshot. Clients can reuse the data model and decisions independently of GPUI. Platform-specific process metadata and VPN integration stay with their hosts. Treat unavailable metadata as unknown. Do not assume a process name is visible on every platform.

- Use [one Rules page](crates/app/src/ui/rules.rs) with a single virtualized list. Its [overview](crates/app/src/ui/rules/overview.rs) keeps the base profile and default route visible in the first viewport. Place the fallback control on Rules only. It remains the final routing decision regardless of its on-screen position. A new unmodified install matches the minimal profile, with domestic bypass and a proxy fallback.
- Keep the default view concise. Reveal the four profiles and built-in switches from the base profile control. Use one [inline editor](crates/app/src/ui/rules/priority.rs) for new rules. Offer fixed nodes, custom selectors and named pools in the exit picker. Keep group administration and bulk text editing under the same header. Keep service presets, ACL import and source settings under services. Reuse Core decisions and avoid separate basic and advanced modes.
- Preserve manual providers, user-added library entries, priority rules, candidate pools, and custom rule documents when replacing profile-owned services. Older service entries that lack an ownership marker retain the original profile-managed behavior. A failed synchronous save must return an error to the editor before old cache files are removed.
- System handling, private network bypass, proxy mode and game bypass retain their precedence. In Rule mode the first matching priority rule wins, followed by custom rules, rule-sets and fallback. New priority rules enter at the top. The rule tester and compiler share normalized conditions. Explicit IP matches accept IPv4, IPv6 and CIDR. The tester accepts a single connection description and cannot infer unavailable process or DNS metadata.
- Fixed bindings use outbound identity independent of display names. An exclusive node cannot participate in shared selectors or another priority rule. The compiler removes it from subscription selectors, proxy and measurement groups, and rejects legacy targets that name it. A missing fixed node or empty restricted group must not silently pick an unrelated exit. Changing endpoint details can require rebinding.
- Each routing rule owns a stable selector identity. Users may create a named pool before adding any rules. Entering pool management from a rule preserves the unfinished edit and defaults to a new empty selection. When an automatic rule supplies a pool name, save its membership and the rule in one transaction. Subsequent rules use the shared pool ID, retaining individual selection strategies. Private pools use the rule key. Missing references fail closed. Deleting a rule leaves the named pool intact and deleting an in-use pool is disallowed. Existing dedicated group selectors can serve as exits by ID.
- A group may list members explicitly or select them by region, source, protocol and name. Explicit pool regions are hard limits. Unknown regions and empty matches cannot widen the selector. Recompute membership when country data changes. Automatic region preferences operate within that set. Automatic strategies operate on that group's eligible leaves. Preserve membership across restarts. Test overlap, missing nodes, empty groups, shadowed rules and operation before core startup.

Manual rules and text groups precede imported rule-sets. Imported sources precede library services, which precede profile-managed presets. Keep stable order within each class in storage, editing, testing and compilation. An enabled AI service includes a local domain list and can expand it with its cached rule-set. Limit the local list to dedicated hosts. Keep web-only choices separate from developer APIs. User process rules, group names, regions and node assignments belong to local data.

The optional `routing-preview` App feature uses an independent instance lock and a `preview-data` folder beside the executable. The [isolated engine](crates/core/src/engine.rs) reserves distinct local ports at startup and disables machine-wide proxy recovery, login hooks, elevation, network sharing, TUN and application replacement. With auto-start off, preview startup reads the local core version and uses only local country hints and cached GeoIP, skipping background subscriptions and probes. Keep production defaults on standard builds.

## Settings and recovery boundaries

The primary desktop instance imports UI fields from legacy `settings.json` into `desktop.json` before the engine can rewrite the legacy document. Only the [desktop schema](crates/app/src/preferences.rs) is serialized. Network credentials stay out of the desktop file. Preserve unreadable files and show the path. Window bounds, connection column widths, GPU, language, theme, fonts, animation and update preferences never require a sing-box reload. Reset desktop preferences only when the settings scope is selected.

`CustomRule.list` owns custom rule text. Read the legacy copy only when the list is missing. A failed read must preserve the original bytes. Serialize rule edits with settings changes. Commit files before publishing snapshots or notifying the UI. For edits spanning groups and text, the [recovery record](crates/core/src/store/group_edit.rs) distinguishes the old and new snapshots. The list replacement commits the pair. Preserve conflicting external edits for manual recovery. Exercise interruptions on either side of the commit.

## From subscription to running core

1. The [converter](crates/core/src/convert/) parses share links, Clash subscriptions and sing-box JSON. Preserve supported nodes in a mixed subscription and report skipped entries. A subscription with no usable nodes produces an error.
2. The [config builder](crates/core/src/config.rs) combines enabled nodes, settings and rules for the detected core version. Keep compatibility decisions here and use `CoreVersion::MIN_SUPPORTED` as the lower bound. The engine caches rule-sets and gives sing-box local files. Missing downloads can be retried after startup.
3. The engine validates the desktop config with `sing-box check`, starts the child and waits for its controller to answer. Config changes are debounced so several edits can share a reload. Use the same selector builder for every group. Automatic and manual switches via the Clash API affect new connections only. Established streams keep their original outbound until closed. A full core restart still drops them. Desktop crash recovery permits up to three restarts in ten minutes.

Country display uses the measured exit first, then a hint in the node name, then the server IP's GeoIP result. Relays can exit in a different country from their entry server. Recheck the exit when the node in use changes.

On Linux with sing-box 1.14 or newer, the native packages install a udev rule and a systemd oneshot service for the BoxPilot TUN link, then reload udev and systemd. The link index identifies each run. The service sets per-link DNS to the IPv4 TUN peer (which also answers AAAA queries) and routes all domains there. Removing the link removes those settings. Keep the peer address, interface name and explicit DNS route in sync with the package. A portable build asks once for the administrator password and writes the same files under `/etc`. On hosts running systemd-resolved without the hook, the desktop engine retains sing-box native DNS to avoid silently losing link DNS.

## Persistence and recovery

The [store](crates/core/src/store.rs) selects portable or per-user paths. Subscription writers prepare a new snapshot under a writer lock. A content edit stages a separate immutable cache generation. Replacing `subscriptions.json` publishes that generation on disk. The engine then publishes the snapshot to readers and retires the old cache. Deletion removes the entry from the index before cleaning its files. Keep file I/O outside the subscription state lock so getters can return the previous snapshot while a write is pending.

After a write error or process interruption, reopening the store must select a complete committed version. The [interruption tests](crates/core/src/engine/persistence_tests.rs) exercise both sides of the index replacement. This guarantee covers process interruption. Power-loss durability would also require filesystem synchronization guarantees.

Preserve unreadable documents for recovery. A malformed cache isolates its subscription. A malformed subscription index makes subscription management read-only. Settings and rule documents are protected independently. Surface the affected path and backup result so the user can close the app, repair the file and restart. Preserve credential-file permissions and keep subscription URLs out of diagnostics.

System proxy and macOS TUN DNS changes have recovery records separate from the subscription index. Record the original settings before takeover, restore values still belonging to BoxPilot, and retain the record if restoration fails. For core updates, stage and verify the download before replacing installed files and retain rollback information until installation commits. [System proxy recovery](crates/core/src/sys/proxy.rs) · [Core installation transaction](crates/core/src/core_download/transaction.rs)
