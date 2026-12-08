# BoxPilot architecture

BoxPilot converts subscriptions locally and runs sing-box for routing. The Windows, macOS and Linux clients share a Rust engine and a GPUI front end. The Android and iOS app also consumes the core crate through a Flutter/Rust bridge, so a change to config generation or persistence affects both desktop and mobile.

## Ownership and runtime

| Component | Owns |
| --- | --- |
| [Engine](crates/core/src/engine.rs) | Settings, subscriptions, nodes, routing choices, core lifecycle and background work on its Tokio runtime. Engine methods apply changes and emit `Event`s. |
| [Desktop app](crates/app/src/state.rs) | Windows, page and dialog state, filters, navigation and rendering. It reads Engine getters, submits commands and redraws in response to events. |
| [Desktop process host](crates/core/src/process.rs) | Starting and stopping the sing-box child, checking its version and validating its generated configuration. |
| [Clash API client](crates/core/src/clash_api.rs) | Runtime control on loopback, including selecting a node, measuring latency and observing traffic. |

Implement shared behavior in the engine first. Keep GPUI types in the app. On mobile, `CoreHost` hands the generated configuration to libbox inside the platform VPN service. The host advertises supported protocols through `supports()`; the engine reads embedded core logs from the Clash API. Guard desktop process, privilege and system-settings code with platform checks so the mobile host can use the same engine.

## From subscription to running core

1. The [converter](crates/core/src/convert/) parses share links, Clash subscriptions and sing-box JSON. Preserve supported nodes in a mixed subscription and report skipped entries. A subscription with no usable nodes produces an error.
2. The [config builder](crates/core/src/config.rs) combines enabled nodes, settings and rules for the detected core version. Keep compatibility decisions here and use `CoreVersion::MIN_SUPPORTED` as the lower bound. The engine caches rule-sets and gives sing-box local files. Missing downloads can be retried after startup.
3. The engine validates the desktop config with `sing-box check`, starts the child and waits for its controller to answer. Config changes are debounced so several edits can share a reload. Auto node selection should preserve established connections. Desktop crash recovery permits up to three restarts in ten minutes. On mobile the platform controls VPN restarts.

Country display uses the measured exit first, then a hint in the node name, then the server IP's GeoIP result. Relays can exit in a different country from their entry server. Recheck the exit when the node in use changes.

## Persistence and recovery

The [store](crates/core/src/store.rs) selects portable or per-user paths. Subscription writers prepare a new snapshot under a writer lock. A content edit stages a separate immutable cache generation. Replacing `subscriptions.json` publishes that generation on disk. The engine then publishes the snapshot to readers and retires the old cache. Deletion removes the entry from the index before cleaning its files. Keep file I/O outside the subscription state lock so getters can return the previous snapshot while a write is pending.

After a write error or process interruption, reopening the store must select a complete committed version. The [interruption tests](crates/core/src/engine/persistence_tests.rs) exercise both sides of the index replacement. This guarantee covers process interruption. Power-loss durability would also require filesystem synchronization guarantees.

Preserve unreadable documents for recovery. A malformed cache isolates its subscription; a malformed subscription index makes subscription management read-only. Settings and rule documents are protected independently. Surface the affected path and backup result so the user can close the app, repair the file and restart. Preserve credential-file permissions and keep subscription URLs out of diagnostics.

System proxy and macOS TUN DNS changes have recovery records separate from the subscription index. Record the original settings before takeover, restore values still belonging to BoxPilot, and retain the record if restoration fails. For core updates, stage and verify the download before replacing installed files and retain rollback information until installation commits. [System proxy recovery](crates/core/src/sys/proxy.rs) · [Core installation transaction](crates/core/src/core_download/transaction.rs)
