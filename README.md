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
cargo run --locked --release -p boxpilot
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
- **Rules.** Start with a profile, then add exceptions for a domain, IP range, service or process. Manual rules and imported sets take precedence over presets. [Check a route](docs/usage.md#routing) before connecting.
- **Node pools.** Pin a site to one node, reserve that node, or let multiple rules share a filtered pool. Combine region, subscription, protocol and name filters. Each rule can use its own selection strategy.
- **DNS.** Choose DNS servers, FakeIP and IPv6 settings. BoxPilot caches rule sets for the core to load locally.
- **App**: English, 简体中文, 繁體中文 and Русский (follows the system language, switchable
  live); run as administrator (login start through a highest-privilege scheduled task, so no UAC
  prompt); tray icon with mode/system-proxy/TUN toggles, close to tray, single instance, launch at
  login (optionally minimized), live traffic chart, connections view with resizable columns, log viewer,
  light/dark themes, theme colour, selectable UI font (**System** or installed
  **Source Han Sans**), and a seamless translucent window (Windows 11 **Mica**, **Mica Alt**, **Acrylic**,
  or custom GPU **Frosted** vibrancy with 5 transparency tiers from Solid to Ultra; system blur on macOS
  and KDE Plasma).
- **Node regions.** A measured exit takes precedence over hints in the node name and the server’s GeoIP location. A region preference can fall back to other nodes. Set a pool filter to restrict membership.
- **Updates and display.** Configure app updates in Settings. Choose a theme, adjust transparency or reduce motion. Package-managed Linux installations update through their package manager.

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
version=$(cargo metadata --no-deps --format-version 1 | jq -r '.packages[] | select(.name=="boxpilot") | .version')
git tag -a "v$version" -m "BoxPilot v$version"
git push origin "v$version"
```

It attaches `BoxPilot-<version>-<platform>.zip|tar.gz` for Windows x64, macOS arm64 and
Linux x64 — the names the in-app updater looks for — plus a `.dmg` for macOS.

## Layout

| Path | What it does |
| --- | --- |
| `crates/core` | Subscription conversion, configuration, engine services (`src/engine/`), Clash API, sing-box installation and OS integration. |
| [routing.rs](crates/core/src/routing.rs) · [rules.rs](crates/core/src/rules.rs) | Match conditions, pool membership, node reservations and rule-set conversion. |
| `crates/app` | GPUI pages, tray and window management, translations, desktop preferences (`desktop.json`) and BoxPilot updates. |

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
