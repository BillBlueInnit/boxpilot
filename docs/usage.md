# How to use BoxPilot

**English** · [简体中文](usage.zh-CN.md) · [Русский](usage.ru.md) · [Back to README](../README.md)

This guide covers installation, local nodes and subscriptions, and routing. Already connected? Jump to [Rules and node pools](#routing) or [Troubleshooting](#help).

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

  A region preference can fall back to other candidates. Use a node pool to restrict the region.
- **Test latency**, **Real latency** and **Speed test** measure every node shown; the small values on
  each card test that node alone. Nodes are also tested automatically on a timer (**Settings →
  Advanced → Test nodes automatically**).

<a id="routing"></a>

## 6. Rules and node pools

Select **Rule** mode on the **Dashboard**. Open **Rules** and choose a **Base profile**. The **Default route** at the top handles traffic that matched nothing else. A profile is enough to get started.

### Send a website to one node

1. Under **My rules**, choose **Domain & subdomains** and enter `example.org`. Choose **Exact domain** for one host. Pasting a URL keeps only its hostname and discards the path and query.
2. Open the menu to the right of the arrow and choose a node. Enable **Reserve for this rule** to exclude the node from other rules and groups.
3. Click **Add rule**. Use **Test route** to check `www.example.org` and `example.net`. The first should match your rule. The second should follow another rule or the default route.

You can also match services, IP addresses, subnets, ports and processes. Use **Add condition** and match all conditions to restrict a specific app to a destination port. Match any condition to give several destinations the same exit. Process matching requires process information from the OS.

### Share nodes across rules

A **node pool** defines which nodes are eligible. The **selection strategy** decides which one to use.

1. Click **Node pools** in the top right. Name the new pool.
2. Choose **Select nodes** to check individual nodes, or **Filter nodes** by region, subscription, protocol and name. Filters apply together. Check the eligible count and click **Create pool**.
3. Choose the saved pool in a rule’s exit menu. Select quickest response, steady operation, list order or bandwidth. Rules sharing a pool can use different strategies.

For a single rule, choose **Custom pool** in the exit menu and leave the name blank. Editing a shared pool changes its membership for every linked rule. Reassign those rules before deleting the pool.

**Region preference and pool filters differ.** A region preference on **Proxies** can fall back to other candidates. A pool region admits only nodes identified in that region. Names and server GeoIP are estimates. A missing fixed node or an empty restricted pool blocks matching traffic. A listed node that stops responding can also cause connection failures.

### Set a service policy and add exceptions

Enable a service in **Service library**. Under **Services & rule sets**, give the service its own node group. Use the pool control in its row to limit membership and choose a strategy. The AI preset includes dedicated domains locally and uses a downloaded rule set for additional coverage. Web, API and desktop traffic can use different hosts.

For example, choose **Service → Gemini web** in **My rules** and give it a fixed node. AI Studio and API requests still follow their own matching rules. You can also send additional domains to an enabled service group from the exit menu.

### How to check a match

The core first handles DNS, transport restrictions, private addresses, proxy mode and enabled game bypasses. It then uses the first match in this order.

| Order | Where to look |
| --- | --- |
| 1 | My rules. New entries start at the top. Use the arrows to reorder them. |
| 2 | Groups & text. Ungrouped entries come first, then groups in list order. |
| 3 | Imported rule sets, then services you added, then services from the base profile. Reorder within each category. |
| 4 | Built-in ad blocking and regional routing when enabled, then the default route. |

Use **Groups & text** to drag text entries between groups or edit `CustomRule.list` in bulk. Rules added from **Connections** appear here. **My rules** and pools live in `settings.json`. Desktop preferences migrate to `desktop.json` on first upgrade. Quit BoxPilot before backing up the whole data folder. Subscriptions, share links and exported configurations may contain credentials. Keep them private.

**Test route** works while disconnected. Matches against binary rule sets may be estimates. For actual traffic, check the matched rule and outbound in **Connections** after connecting.

## 7. Settings and data

- **Appearance** controls the theme, accent and translucent window. On Windows 11, choose Mica, Mica Alt, Acrylic or Frosted. Transparency defaults to Balanced. Solid disables the backdrop.
- **Display & motion** controls interface scaling, font, GPU and animation. Restart after changing the rendering device.
- **General** controls language, login and tray behaviour. In Lightweight mode, closing the window frees the UI while the proxy keeps running.
- **Disable manual proxy at login** appears on Windows when launch at login is enabled. It is off by default. It can disable a manual proxy set by another app at automatic login. Addresses, bypass lists, PAC and auto-detection settings are preserved.
- **Proxy**, **TUN** and **DNS** cover ports, LAN access, UDP, QUIC, virtual interfaces and name resolution. Only enable LAN access on a trusted network.
- **Updates** controls automatic installation and notifications. Back up your data before using **Advanced → Reset BoxPilot** to delete selected items.

<a id="help"></a>

## 8. Troubleshooting

- **Nothing loads after connecting** — open **Logs** (click a line to read it in full and copy it). Check that the node answers (**Test latency**
  on the Proxies page) and that System proxy or TUN is on.
- **"System proxy: …" error on macOS** — approve the password prompt; if there was none,
  check that your account is an administrator.
- **Repeated Linux password prompts** — use sing-box 1.14 or newer. The native package installs the DNS service and reloads it. A portable build asks once for the administrator password and installs the same service. On systemd-resolved, DNS is set only for the BoxPilot link and expires when the link disappears. The existing core grant survives restarts and reboots. If that one-time install is cancelled, native DNS may still prompt.
- **TUN fails to start** — on Windows restart BoxPilot as administrator; on macOS turn TUN off and
  on again to get the password prompt.
- **A rule-set shows an error** — the row says why; fix the source (or the edited file) and press
  its update button.
- **Start over** — **Settings → Advanced → Reset BoxPilot**.

Where data lives: `%APPDATA%\BoxPilot` (Windows), `~/Library/Application Support/BoxPilot` (macOS),
`$XDG_CONFIG_HOME/BoxPilot` (Linux).
