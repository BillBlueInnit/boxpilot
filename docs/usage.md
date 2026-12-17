# How to use BoxPilot

**English** · [简体中文](usage.zh-CN.md) · [Русский](usage.ru.md) · [Back to README](../README.md)

This guide walks you from installing BoxPilot to routing apps through your nodes the way you want.

## 1. Install

Get the file for your system from [Releases](https://github.com/BillBlueInnit/boxpilot/releases).

| System | File | How |
| --- | --- | --- |
| Windows 10/11 | `BoxPilot-<version>-windows-x64.zip` | Unzip anywhere and run `boxpilot.exe`. |
| macOS, Apple silicon | `BoxPilot-<version>-macos-arm64.dmg` | Open the .dmg, drag **BoxPilot** onto **Applications**. |
| Debian, Ubuntu, Mint (x64) | `boxpilot_<version>-1_amd64.deb` | `sudo apt install ./boxpilot_<version>-1_amd64.deb` |
| Fedora, openSUSE (x64) | `boxpilot-<version>-1.x86_64.rpm` | `sudo dnf install ./boxpilot-<version>-1.x86_64.rpm` (openSUSE: `sudo zypper install …`) |
| Arch, Manjaro, EndeavourOS | `boxpilot-bin` from BoxPilot's pacman repository | See **Arch** below. |
| Any Linux x64 | `BoxPilot-<version>-linux-x64.tar.gz` | Unpack and run `./boxpilot`. |

**macOS, first launch.** BoxPilot is not notarized by Apple, so macOS asks before opening it the
first time. Right-click BoxPilot in Applications → **Open** → **Open**. On macOS 15 and later, open it
once, then go to **System Settings → Privacy & Security** and click **Open Anyway**. If macOS says the
app "is damaged", run this once in Terminal and open it again:

```bash
xattr -dr com.apple.quarantine /Applications/BoxPilot.app
```

**Linux.** The packages need a 64-bit glibc 2.39 or newer (Ubuntu 24.04, Debian 13, Fedora 40 or
later) and add BoxPilot to your app menu. The tray icon needs an AppIndicator tray (on GNOME: the
AppIndicator extension; on niri, sway or Hyprland: a bar with a tray, such as Waybar). The
archive needs `libayatana-appindicator3` for the tray; its `share/` folder holds the menu entry and
icons, which you can copy to `~/.local/share`. On tiling compositors (niri, sway, Hyprland, river,
i3) the compositor draws the window's border and shadow; set `BOXPILOT_DECORATIONS=client` to get
BoxPilot's own frame back.

**Arch.** The latest GitHub release is a pacman repository. Add it once, then install; updates come
with `sudo pacman -Syu` (or `yay`) like any other package:

```bash
printf '\n[boxpilot]\nSigLevel = Optional TrustAll\nServer = https://github.com/BillBlueInnit/boxpilot/releases/latest/download\n' | sudo tee -a /etc/pacman.conf
sudo pacman -Syu boxpilot-bin
```

The packages are not signed, so this entry trusts what BoxPilot's GitHub releases serve. To install
the newest package once instead (no updates):

```bash
curl -LO https://github.com/BillBlueInnit/boxpilot/releases/latest/download/boxpilot-bin-x86_64.pkg.tar.zst
sudo pacman -U ./boxpilot-bin-x86_64.pkg.tar.zst
```

BoxPilot updates itself: **Settings → Updates** chooses whether new versions install automatically,
only show a reminder, or are never announced. Installed from a .deb, .rpm or the Arch package, it
only reminds you; update it with `apt`, `dnf` or `pacman` as usual.

## 2. Get the sing-box core

BoxPilot drives the [sing-box](https://sing-box.sagernet.org) core but doesn't ship it. On the
**Dashboard** click **Download core** (or **Settings → sing-box core → Download latest**). BoxPilot
fetches the official build for your system from GitHub. If GitHub is slow where you are, set a
**GitHub mirror** prefix in the same section first.

## 3. Add your nodes

### A subscription from your provider

**Subscriptions → Add → Add subscription**, paste the subscription URL and click **Add**. Or copy
the URL and press **Paste** — BoxPilot recognises what's on the clipboard. Share links, base64
lists, Clash / Clash.Meta YAML and sing-box JSON all work.

Each subscription card can be switched off, updated now, edited (update interval, update on start,
User-Agent, include / exclude filters) or deleted. **Select** lets you act on several at once.

### Single nodes (Local nodes)

To add a node you got on its own — `ss://`, `vmess://`, `vless://`, `trojan://`, `hysteria2://`,
`hysteria://`, `tuic://`, `anytls://`, `socks5://`, `http(s)://`, `wireguard://` or `ssh://`:

1. **Subscriptions → Add → Add node** (or copy the link and press **Paste**).
2. Paste one or more links, one per line, and click **Add**.

They are kept together in the **Local nodes** card and show up as their own **Local nodes** group
on the Proxies page. Each row has a share button and a delete button; the switch on the card turns
the whole group on or off.

### Share a node

- On the **Proxies** page, hover a node card and click the share icon next to its name: the share
  link is copied to the clipboard.
- On a **subscription card**, the share button copies the links of all its nodes.
- In **Local nodes**, use a row's share button, or the copy button on the card for all of them.

Nodes that have no link format (for example some sing-box-only types) are skipped and counted in
the message.

## 4. Connect

**Dashboard → Connect.** The status card shows the mode, the node in use and how traffic gets in.

How apps reach BoxPilot (**Dashboard → Quick settings**):

- **System proxy** — the simplest choice. Browsers and most apps follow it. On macOS BoxPilot sets
  it on every network service (Wi-Fi, Ethernet…); if macOS refuses, it asks once for your password.
- **TUN mode** — captures all traffic, including apps that ignore the system proxy. Windows needs
  BoxPilot to run as administrator (it offers to restart that way); macOS asks once for your
  password to allow the core; Linux asks once through polkit (`pkexec`), and where no polkit
agent is running (common on tiling window managers) BoxPilot asks for your password itself and
passes it to `sudo` once. The grant is needed again after a core update. On macOS, while TUN is on, the
  system's DNS points at it (so lookups are answered by BoxPilot, not by the router); your own
  DNS settings come back when TUN stops.
- Neither — apps can still use the local proxy at `127.0.0.1:7890` (HTTP and SOCKS5 on one port;
  change it under **Settings → Proxy**).

Modes: **Rule** routes by your rules, **Global** sends everything through the proxy, **Direct**
sends nothing through it. Switching is instant.

## 5. Choose nodes

The **Proxies** page has a tab for every group.

- **Proxy** is the main switch: Auto, a subscription group, or one node.
- **Auto** picks a node for you. Choose how:
  - **Quickest response** — the lowest latency, without hopping for tiny gains.
  - **Stay steady** — keeps a working node and only moves on failure or a big gap.
  - **List order** — the first working node in list order; returns when it recovers.
  - **Most bandwidth** — speed-tests the quickest few now and then and keeps the fastest.
  
  and optionally one **region**. Changing either applies at once without restarting the core.
- **Test latency**, **Real latency** and **Speed test** measure every node shown; the small values on
  each card test that node alone. Nodes are also tested automatically on a timer (**Settings →
  Advanced → Test nodes automatically**).

## 6. Rules

The **Rules** page decides where traffic goes in Rule mode, laid out from top to bottom in exact
matching order (**① Custom rules → ② Routing rule-sets → ③ Default fallback**):

- **One-click setups**: pick a preset profile (**Recommended Daily**, **Minimal Bypass CN**,
  **Streaming & Gaming**, or **Direct First**) to configure curated rule-sets and fallback switches
  in one click. Your custom rules and manually added rule-sets are always preserved.
- **Test match**: enter any domain, URL, IP or app name to immediately see which layer, rule and
  target it matches.
- **① Custom rules & custom groups**: visual rule editor with one-line quick add (choose site, exact
  domain, keyword, app/process with a file picker, IP/CIDR, port, GeoSite/GeoIP; pasting a URL
  extracts the domain automatically). Click **New group** to create your own named groups (such as
  "My AI", "Work", or "Gaming") and **drag-and-drop** any rule into or between groups (or back to
  **Ungrouped**). Each group decides the target for all rules inside it, and with **Own node group**
  it appears as its own tab on the **Proxies** page with region and strategy selection. Switch to
  **Text** mode or press **Edit file** anytime — it stays 100% synced with `CustomRule.list`
  (`#!group <Name>` sections).
- **② Routing rule-sets**: press **Service library** to add popular services (AI, YouTube, Netflix,
  Disney+, Telegram, GitHub, Steam, Bilibili…) in one click without URLs, or use **Add rule-set** /
  **Import ACL4SSR** for external lists. Change any rule-set's target inline — including **Own node
  group (Proxies)**, which gives it a dedicated tab on the **Proxies** page with a direct jump link.
- **③ Default fallback**: toggle **Bypass mainland China**, **Block ads**, and choose where
  unmatched traffic goes (**Proxy** or **Direct**). Geosite/GeoIP URL templates live inside the
  collapsible **Advanced rule sources** section.
- **From a connection**: on the **Connections** page, right-click a row and choose **Always go
  direct**, **Always use the proxy**, **Always block**, or **Route to group** for that host, its
  whole site or the app. The rule appears immediately in your custom rules.
- **Connections columns**: drag the edge between two titles to resize a column, or double-click it
  to fit the longest value. Widths are remembered. When the columns outgrow the page, use the bar
  below them, a sideways wheel or Shift + wheel.

## 7. Settings worth knowing

- **General**: language, theme, **Theme colour**, launch at login, close to tray and
  **Lightweight mode** (closing the window frees the UI; the proxy keeps running in the tray).
- **Disable manual proxy at login** (Windows, off by default): enable **Launch at login** to
  show this option. Only on automatic launch, after crash recovery, BoxPilot switches off the
  current user's manual proxy, including a third-party proxy. It keeps the address, bypass
  list, PAC and auto-detection settings. Connecting can enable the BoxPilot proxy again.
- **Graphics**: **Interface size** (follows OS text scale or custom percentage), **Interface font**
  (**System** or **Source Han Sans** if installed — previewed live in the
  picker with aligned vertical metrics), **GPU**, **Translucent window** with **Material** (Windows 11:
  **Mica**, **Mica Alt** default, **Acrylic**, or custom GPU **Frosted** vibrancy; macOS and KDE Plasma
  use the system blur), and 5 **Transparency** tiers (**Solid / Subtle / Balanced / Clear / Ultra**).
- **Proxy / TUN / DNS**: ports, LAN access, UDP and QUIC handling, TUN stack, DNS servers, FakeIP.
- **Updates**: how BoxPilot handles new versions, and **Check for updates** (matching the core section).
- **Advanced → Reset BoxPilot**: clear settings, subscriptions, rule-sets or caches.

## 8. Troubleshooting

- **Nothing loads after connecting** — open **Logs** (click a line to read it in full and copy it). Check that the node answers (**Test latency**
  on the Proxies page) and that System proxy or TUN is on.
- **"System proxy: …" error on macOS** — approve the password prompt; if there was none,
  check that your account is an administrator.
- **TUN fails to start** — on Windows restart BoxPilot as administrator; on macOS turn TUN off and
  on again to get the password prompt.
- **A rule-set shows an error** — the row says why; fix the source (or the edited file) and press
  its update button.
- **Start over** — **Settings → Advanced → Reset BoxPilot**.

Where data lives: `%APPDATA%\BoxPilot` (Windows), `~/Library/Application Support/BoxPilot` (macOS),
`$XDG_CONFIG_HOME/BoxPilot` (Linux).
