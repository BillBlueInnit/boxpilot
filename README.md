# BoxPilot

**English** · [简体中文](README.zh-CN.md) · [Русский](README.ru.md) · [How to use](docs/usage.md)

A clean desktop proxy client for Windows, macOS and Linux, written in Rust with
[GPUI](https://gpui.rs) (via gpui-kit). It drives the [sing-box](https://sing-box.sagernet.org) core
and has a built-in subscription converter.

## Getting started

Download BoxPilot for your platform from
[Releases](https://github.com/BillBlueInnit/boxpilot/releases):

- **Windows**: `BoxPilot-<version>-windows-x64.zip` — unzip and run `boxpilot.exe`.
- **macOS**: `BoxPilot-<version>-macos-arm64.dmg` (Apple silicon) — open it
  and drag BoxPilot into Applications. The app is not notarized: the first time, right-click it and
  choose **Open** (or allow it under System Settings → Privacy & Security).
- **Linux**:
  - Debian / Ubuntu: `sudo apt install ./boxpilot_<version>-1_amd64.deb`
  - Fedora / openSUSE: `sudo dnf install ./boxpilot-<version>-1.x86_64.rpm` (or `zypper install`)
  - Arch: the latest release is a pacman repository. Add it once, then install (`yay -Syu boxpilot-bin`
    works too) and get updates with `pacman -Syu`:

    ```bash
    printf '\n[boxpilot]\nSigLevel = Optional TrustAll\nServer = https://github.com/BillBlueInnit/boxpilot/releases/latest/download\n' | sudo tee -a /etc/pacman.conf
    sudo pacman -Syu boxpilot-bin
    ```

    Or install the newest package once, without updates:

    ```bash
    curl -LO https://github.com/BillBlueInnit/boxpilot/releases/latest/download/boxpilot-bin-x86_64.pkg.tar.zst
    sudo pacman -U ./boxpilot-bin-x86_64.pkg.tar.zst
    ```
  - anything else: `BoxPilot-<version>-linux-x64.tar.gz` — unpack and run `boxpilot`.

  The packages need glibc 2.39+ (Ubuntu 24.04, Debian 13, Fedora 40 or newer). Packaged installs
  are updated by the package manager; BoxPilot only reminds you.

Or build it yourself:

```
cargo run --release -p boxpilot
```

Then:

1. **Settings → sing-box core → Download latest.** The core is not bundled; BoxPilot fetches the
   official release for your platform from GitHub (through the proxy when one is running, or a
   mirror prefix you set).
2. **Subscriptions → Add**, paste your provider's URL (or **Paste** to import from the clipboard).
3. **Dashboard → Connect.**

The step-by-step guide is in [docs/usage.md](docs/usage.md). Data lives in the folder listed under
[Platforms](#platforms); on Windows, a `data` folder next to `boxpilot.exe` makes it portable.

## Features

- **Subscription converter**: v2ray/Shadowrocket share links (plain or base64), Clash / Clash.Meta
  YAML and sing-box JSON. Supports VLESS (REALITY, Vision), VMess, Trojan, Shadowsocks (incl. 2022,
  obfs and v2ray-plugin), Hysteria 2 (port hopping), Hysteria, TUIC, AnyTLS, WireGuard, SOCKS, HTTP(S)
  and SSH, over ws / grpc / h2 / httpupgrade / quic transports. Unsupported entries (SSR, xhttp…)
  are reported in the log instead of breaking the import.
- **Subscription updates**: per-subscription interval, update on startup, catch-up of updates missed
  while the app was closed, quicker retry after failures, proxy → direct fallback, custom User-Agent,
  include/exclude regex filters (re-applied offline), traffic/expiry from `subscription-userinfo`,
  provider title and interval hints. The core reloads once after a batch of updates.
- **Proxy**: Rule / Global / Direct modes (switched live), selector + Auto groups per
  subscription, latency tests, system proxy (restored on exit and after crashes), TUN mode with a
  "restart as administrator" flow, LAN sharing, UDP through the proxy (or direct) and an optional
  QUIC block. Config changes are batched into one core reload, Auto switching never cuts open
  connections, and a crashed core is restarted automatically.
- **Local nodes and sharing**: add single nodes from share links (ss, vmess, vless, trojan, hysteria2,
  tuic, anytls, socks5, http(s), wireguard, ssh — or Clash / sing-box node lists) into a **Local
  nodes** group, and copy any node — from a subscription or local — back out as a share link.
- **Auto group**: quickest response, stay steady (switches only on failure or a big gap), list
  order (failover down your list and back), or most bandwidth (periodic speed tests of the
  quickest nodes) — each optionally limited to one region.
- **Speed test**: download speed and real latency (a fresh HTTPS request through the node) per node
  or for all shown nodes, through a separate local probe so your selection is untouched.
- **Rules**: laid out from top to bottom in exact matching order (**Custom rules → Routing rule-sets → Default fallback**), with one-click preset profiles (**Recommended Daily**, **Minimal Bypass CN**, **Streaming & Gaming**, **Direct First**), an inline **Rule match tester**, and a built-in **Service library** (AI, YouTube, Netflix, Disney+, Telegram, GitHub, Steam, Bilibili…). Create named **custom rule groups** with drag-and-drop organization and optional **own node groups** on the Proxies page — kept in sync with `CustomRule.list` (`#!group` sections) and addable by right-clicking any connection. Also imports external sing-box `.srs` / `.json`, Clash rule providers (`payload:` YAML, domain / ipcidr / classical) and ACL4SSR `.list` / `.ini` (e.g. ACL4SSR_Online_Full) rule-sets, each routable to Proxy, Direct, Reject or its own node group and editable in your text editor with automatic reload on save.
- **DNS**: DoH/DoT/DoQ/UDP, FakeIP, IPv6. Rule-sets are cached by the app and handed to sing-box as
  local files, so a blocked GitHub or a dead node never stops the core from starting.
- **App**: English, 简体中文, 繁體中文 and Русский (follows the system language, switchable
  live); run as administrator (login start through a highest-privilege scheduled task, so no UAC
  prompt); tray icon with mode/system-proxy/TUN toggles, close to tray, single instance, launch at
  login (optionally minimized), live traffic chart, connections view with resizable columns, log viewer,
  light/dark themes, theme colour, selectable UI font (**System**, bundled **Google Sans**, or installed
  **Source Han Sans**), and a seamless translucent window (Windows 11 **Mica**, **Mica Alt**, **Acrylic**,
  or custom GPU **Frosted** vibrancy with 5 transparency tiers from Solid to Ultra; system blur on macOS
  and KDE Plasma).
- **Proxies page**: a country code on every node — from the node name (flag, place, code), else a
  GeoIP lookup of the server, else (anycast/CDN or private addresses) the exit IP checked through
  that node. Lightweight mode unloads the UI while the app sits in the tray.
- **App updates**: checks GitHub Releases once a day; install automatically, just remind, or never
  notify (Settings → Updates). Updates replace the executable in place and apply on restart.
- **Motion**: every transition is a damped spring (GPUI's analytic solver), so movement eases and
  settles like a physical object, keeps its velocity when interrupted and respects "reduce motion".

## Platforms

BoxPilot runs on every platform GPUI supports — Windows 10/11, macOS (Apple silicon)
and Linux (X11 and Wayland) — with the same features. Where the operating systems differ, each
one gets its native mechanism:

| | Windows | macOS | Linux |
| --- | --- | --- | --- |
| Install | zip | `.dmg` with BoxPilot.app (Dock, Launchpad) | `.deb`, `.rpm`, Arch package from the release's pacman repository, or tar.gz |
| Window | borderless, native rounded frame, snap layouts on Maximize, Mica / Mica Alt / Acrylic / Frosted | native traffic lights | client-side decorations (or the WM's own); tiling compositors (niri, sway, Hyprland, river, i3) draw the border and shadow |
| Caption buttons | Segoe Fluent / MDL2 glyphs, WinUI colours | AppKit traffic lights | Adwaita (GNOME) or Breeze (KDE) style, `button-layout` order and side |
| System proxy | WinINet (registry) | `networksetup`, every network service | KDE `kioslaverc` and GNOME `gsettings` (both, for KDE, GTK and Firefox) |
| TUN permission | run BoxPilot as administrator (login via scheduled task, no UAC prompt) | core made setuid root after one admin prompt; DNS points at TUN while it runs | `CAP_NET_ADMIN` on the core via `pkexec setcap` (or a setuid core where `setcap` isn't installed); without a polkit agent BoxPilot asks for the password and runs it through `sudo` |
| Launch at login | Run key / scheduled task | LaunchAgent | XDG autostart |
| Close to tray | hides the window | hides the app (Dock icon brings it back) | closes the window (tray reopens it) |
| Core cleanup if the app crashes | job object | stale-pid cleanup at next start | parent-death signal + stale-pid cleanup |
| Data folder | `%APPDATA%\BoxPilot` | `~/Library/Application Support/BoxPilot` | `$XDG_CONFIG_HOME/BoxPilot` |

Linux needs an AppIndicator-capable tray (GNOME: the AppIndicator extension; niri, sway, Hyprland:
a bar with a tray, such as Waybar) for the tray icon. `BOXPILOT_DECORATIONS=client` or `server`
overrides the choice of window frame.

To build the Linux packages yourself: `cargo install cargo-deb cargo-generate-rpm`, then
`packaging/linux/build.sh` writes the archive, `.deb`, `.rpm` and (on Arch) the `boxpilot-bin`
package with its pacman database to `dist/`. The packages are not signed: the repository entry
trusts what this project's GitHub releases serve. Recipes for the AUR are in `packaging/aur`
(`packaging/aur/publish.sh boxpilot-bin` pushes a release there).

`.github/workflows/ci.yml` builds and tests natively on Windows, macOS (arm64) and Linux:
unit tests, every generated config through `sing-box check`, a live engine test against the real
core (start, groups, selection, latency, mode switch, traffic, reload, stop) and a GUI start-up
check (`boxpilot --smoke-test`).

`.github/workflows/release.yml` publishes a release when a version tag is pushed. The tag must
match the workspace version in `Cargo.toml`:

```
git tag v1.0.0
git push origin v1.0.0
```

It attaches `BoxPilot-<version>-<platform>.zip|tar.gz` for Windows x64, macOS arm64 and
Linux x64 — the names the in-app updater looks for — plus a `.dmg` for macOS.

## Layout

See [Architecture](ARCHITECTURE.md) for engine ownership and recovery, and
[Contributing](CONTRIBUTING.md) for local checks and UI conventions.

| Path | What it does |
| --- | --- |
| `crates/core` | No UI. Converter (`convert/`), config generator (`config.rs`), engine with the process lifecycle, scheduler and updates (`engine.rs`), Clash API client, core downloader and Windows integration (`sys.rs`). |
| `crates/core` (`rules.rs`) | Rule-set conversion (Clash / ACL4SSR → sing-box) and ACL4SSR `.ini` parsing. |
| `crates/app` | GPUI front end: pages in `src/ui/`, springs in `ui/anim.rs`, translations in `i18n.rs`, tray, single instance, window handling. |

`cargo test -p boxpilot-core` runs the converter and config tests. To validate generated configs
against a real core:

```
cargo run -p boxpilot-core --example gen_config -- out
sing-box check -c out/everything-1.14.json
```

Generated configs target sing-box 1.12+ (1.14 recommended): rule actions, endpoints for WireGuard,
the new DNS server format and `http_clients`.

## License

MIT — see [LICENSE](LICENSE).
