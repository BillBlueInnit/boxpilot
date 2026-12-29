# Contributing to BoxPilot

Use stable Rust and the workspace lockfile. Run commands from the repository root. The [architecture guide](ARCHITECTURE.md) describes what belongs in the engine and what belongs in the app. For native Linux build packages, use the dependency list in the [CI workflow](.github/workflows/ci.yml).

## Local checks

```sh
rustup component add rustfmt clippy
cargo fmt --all -- --check
cargo clippy -p boxpilot-core --lib --locked -- -D warnings
cargo clippy -p boxpilot --bin boxpilot --locked -- -A clippy::all -D clippy::disallowed_methods -D unfulfilled_lint_expectations
cargo test --workspace --locked
```

Apply the default formatter with `cargo fmt --all`. Keep repository-wide formatting changes in their own commit. CI runs the core library lint on each desktop OS to cover conditional code. The app command enforces the [button rule](crates/app/clippy.toml) on the desktop binary. Clippy resolves the constructor through imports and aliases. The only exception is the body of `widgets::btn`.

## Change checklist

1. Read the [project conventions](AGENTS.md) and [architecture](ARCHITECTURE.md). Inspect the working tree before editing.
2. Add a regression test for each behavior fix. Use a disposable data directory. For persistence changes, exercise read failure, write failure and reopening after interruption. For preferences, verify that a desktop edit emits no engine settings change.
3. Run the checks above plus `cargo check --workspace --all-targets --locked`. Inspect `git diff --check` and `git status --short`, including new modules. Report checks that could not run.
4. Commit updates to this guide, `AGENTS.md`, `CLAUDE.md` and `ARCHITECTURE.md` with the changes they describe. Keep personal subscriptions, credentials and runtime data outside Git.

## Testing against sing-box

Use the platform's sing-box binary. The following Bash commands create a fresh test directory, validate the generated 1.14 configurations with a compatible 1.14 core, then exercise start, selection, traffic, reload and stop in both routing scenarios. Set `SING_BOX` to the absolute path of the binary first. The smoke example removes and recreates its data directory, so always give it a disposable path.

```bash
set -euo pipefail
: "${SING_BOX:?Set SING_BOX to the absolute path of sing-box}"
work=$(mktemp -d)
cargo run --locked -p boxpilot-core --example gen_config -- "$work/cfg"
for config in "$work"/cfg/*-1.14.json; do
  "$SING_BOX" check -D "$work/cfg" -c "$(basename "$config")"
done
cargo run --locked -p boxpilot-core --example engine_smoke -- "$SING_BOX" "$work/normal"
cargo run --locked -p boxpilot-core --example engine_smoke -- "$SING_BOX" "$work/china" cn
```

For changes to OS integration, the [live proxy workflow](.github/workflows/live.yml) runs the `platform_live` example in `sysproxy` and `tun` modes on native runners. These tests change OS proxy or DNS settings and exercise platform privileges. Use an isolated desktop session or a disposable runner. Push a `live/**` branch for CI and the live checks on relevant changes. The Linux live job installs the temporary udev rule and DNS unit, checks per-link DNS before and after a restart and records unexpected calls to resolvectl by the core. The [main CI workflow](.github/workflows/ci.yml) also opens the UI with `--smoke-test`, installs the packaged macOS update, and checks the Linux packages.

## Routing and material checks

Run `cargo test -p boxpilot-core --lib --locked engine::routing::tests -- --include-ignored --test-threads=1` with `SING_BOX` set to a local binary. The live test uses three loopback HTTP endpoints. Check that the AI service selector sends a new tunnel to the new node and that the original tunnel still answers through its original node. CI and live proxy tests run on macOS 26 ARM64, Windows x64 and Linux x64. On Windows, run `cargo test -p boxpilot --bin boxpilot --locked frosted::tests::retint_keeps_the_same_effect -- --ignored --exact --nocapture` from an interactive desktop session. This measures compositor submissions and brush reuse. Frame rate and GPU time require a separate display benchmark.

For local side-by-side trials build `cargo build -p boxpilot --release --locked --features routing-preview`. Give the binary its own folder and a distinct filename. Keep the test data and binary separate from the regular installation. The material preview uses an independent instance suffix and prefers loopback ports 57892, 59290 and 59291. For smoke tests set `BOXPILOT_SMOKE_PAGE` to `dashboard`, `proxies`, `subscriptions`, `rules`, `connections`, `logs` or `settings`. Never include personal node credentials in an archive.

## UI conventions

- Create every button with `widgets::btn(id)`. Its one-rem line height keeps small-button labels centered at fractional DPI scales. Check icon and caret padding on both sides of a label. Use `widgets::picker_trigger` for popup choices, `widgets::compact_menu` for menus and submenus, and anchor right-edge triggers with `Anchor::TopRight`. For cards, use `card(cx)` and its shared hairline border. [Shared widgets](crates/app/src/ui/widgets.rs)
- Check alignment changes across all uses of the shared control, including 100%, 125%, 150%, 175% and 200% scaling. Give truncated text enough line height for descenders (at least 1.35, typically 1.4 for small text). Keep switch knobs centered and column-resize deltas scaled to the interface. Columns left of a dragged divider stay in place.
- The Rules page shows the base profile and fallback at the top. Use one inline action for creating rules. Test a fixed node, a shared pool used by multiple rules, and existing custom selectors. Keep the group and text tools accessible from that editor. Test every profile with a manual service and a dedicated node. Use the same settings card helper and spacing throughout Settings. Separate rows with whitespace. Keep navigation between Rules, Proxies and Connections in context. Put advanced settings behind disclosure controls and complex tools in dialogs so header actions stay in place.
- Follow the native window frame and corner treatment for each OS. Use shared theme radii and a continuous canvas for translucent modes. Check both themes and all five transparency levels. On Windows, the Frosted composition layer supplies vibrancy; stacking translucent light fills in GPUI can turn cards grey. Preserve optical alignment when switching fonts and bundle only fonts with suitable open-source licences.
- Use the interruptible springs in [anim.rs](crates/app/src/ui/anim.rs) and respect reduced motion. Keep the sidebar highlight and accent together. Switch pages without a blank fade. Reset scroll on navigation, except when Logs follows its tail. Outside clicks should release input focus and commit edits; scrolling should dismiss open menus.
- Put user-facing UI copy in [i18n.rs](crates/app/src/i18n.rs) for English, Simplified Chinese, Traditional Chinese and Russian. Carry engine notices as translation keys and arguments. Check the relevant Windows, macOS and Linux paths when a platform-specific behavior changes.

## Releases

Keep bug fixes and UI polish in patch releases. For assisted development, the maintainer requests commits and pushes separately. Use the actual author for commit attribution and omit generated-by trailers.

For a release, set the workspace version, update the lockfile and packaging versions, and wait for main CI on that exact commit. The `vX.Y.Z` tag must match the workspace version. Preserve the asset names used by the updater and the Arch repository. The [release workflow](.github/workflows/release.yml) verifies the commit and required packages before publishing. Routine checks and local commits do not require a release tag.
