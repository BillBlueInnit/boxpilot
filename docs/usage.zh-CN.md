# BoxPilot 使用说明

[English](usage.md) · **简体中文** · [Русский](usage.ru.md) · [返回 README](../README.zh-CN.md)

本说明带你从安装 BoxPilot 开始，一直到按自己的想法让各个应用经由节点上网。

## 1. 安装

从 [Releases](https://github.com/BillBlueInnit/boxpilot/releases) 下载对应系统的文件。

| 系统 | 文件 | 方法 |
| --- | --- | --- |
| Windows 10/11 | `BoxPilot-<版本>-windows-x64.zip` | 解压到任意位置，运行 `boxpilot.exe`。 |
| macOS，Apple 芯片 | `BoxPilot-<版本>-macos-arm64.dmg` | 打开 .dmg，把 **BoxPilot** 拖到 **Applications（应用程序）**。 |
| Debian、Ubuntu、Mint（x64） | `boxpilot_<版本>-1_amd64.deb` | `sudo apt install ./boxpilot_<版本>-1_amd64.deb` |
| Fedora、openSUSE（x64） | `boxpilot-<版本>-1.x86_64.rpm` | `sudo dnf install ./boxpilot-<版本>-1.x86_64.rpm`（openSUSE：`sudo zypper install …`） |
| Arch、Manjaro、EndeavourOS | BoxPilot 的 pacman 仓库中的 `boxpilot-bin` | 见下文 **Arch**。 |
| 任意 Linux x64 | `BoxPilot-<版本>-linux-x64.tar.gz` | 解压后运行 `./boxpilot`。 |

**macOS 首次打开。** BoxPilot 没有经过 Apple 公证，第一次打开时 macOS 会询问。在“应用程序”中右键点击
BoxPilot → **打开** → **打开**。macOS 15 及更新版本：先打开一次，然后前往**系统设置 → 隐私与安全性**，
点击**仍要打开**。如果提示应用“已损坏”，在终端运行一次下面的命令后再打开：

```bash
xattr -dr com.apple.quarantine /Applications/BoxPilot.app
```

**Linux。** 安装包需要 64 位 glibc 2.39 及以上（Ubuntu 24.04、Debian 13、Fedora 40 或更新），安装后
BoxPilot 会出现在应用菜单中。托盘图标需要支持 AppIndicator 的托盘（GNOME 需安装 AppIndicator 扩展；
niri、sway、Hyprland 需要带托盘的状态栏，例如 Waybar）。压缩包版本的托盘需要 `libayatana-appindicator3`；
其中的 `share/` 文件夹包含菜单项和图标，可复制到 `~/.local/share`。在平铺式合成器（niri、sway、Hyprland、
river、i3）上，窗口边框和阴影由合成器绘制；设置 `BOXPILOT_DECORATIONS=client` 可恢复 BoxPilot 自己的边框。

**Arch。** 最新的 GitHub 发布本身就是一个 pacman 仓库。添加一次后安装，之后像其他软件包一样随
`sudo pacman -Syu`（或 `yay`）更新：

```bash
printf '\n[boxpilot]\nSigLevel = Optional TrustAll\nServer = https://github.com/BillBlueInnit/boxpilot/releases/latest/download\n' | sudo tee -a /etc/pacman.conf
sudo pacman -Syu boxpilot-bin
```

这些包没有签名，因此该仓库条目信任 BoxPilot GitHub 发布页提供的文件。如果只想安装一次最新的包
（不会自动更新）：

```bash
curl -LO https://github.com/BillBlueInnit/boxpilot/releases/latest/download/boxpilot-bin-x86_64.pkg.tar.zst
sudo pacman -U ./boxpilot-bin-x86_64.pkg.tar.zst
```

BoxPilot 会自行更新：在**设置 → 更新**中选择新版本是自动安装、仅提醒还是从不通知。通过 .deb、.rpm 或
Arch 包安装时只会提醒，请照常使用 `apt`、`dnf` 或 `pacman` 更新。

## 2. 获取 sing-box 内核

BoxPilot 驱动 [sing-box](https://sing-box.sagernet.org) 内核，但不附带它。在**仪表盘**点击**下载内核**
（或**设置 → sing-box 内核 → 下载最新版**），BoxPilot 会从 GitHub 下载适合你系统的官方版本。如果
GitHub 访问较慢，可先在同一栏设置 **GitHub 镜像**前缀。

## 3. 添加节点

### 服务商提供的订阅

**订阅 → 添加 → 添加订阅**，粘贴订阅链接并点击**添加**。也可以先复制链接，再点**粘贴**——BoxPilot
会识别剪贴板中的内容。分享链接、base64 列表、Clash / Clash.Meta YAML 和 sing-box JSON 都可以。

每张订阅卡片都可以停用、立即更新、编辑（更新间隔、启动时更新、User-Agent、包含 / 排除过滤）或删除。
点**选择**可以一次操作多个订阅。

### 单个节点（本地节点）

要添加单独得到的节点——`ss://`、`vmess://`、`vless://`、`trojan://`、`hysteria2://`、`hysteria://`、
`tuic://`、`anytls://`、`socks5://`、`http(s)://`、`wireguard://` 或 `ssh://`：

1. **订阅 → 添加 → 添加节点**（或复制链接后点**粘贴**）。
2. 粘贴一个或多个链接，每行一个，点击**添加**。

这些节点集中在**本地节点**卡片中，并在代理页作为独立的**本地节点**分组出现。每一行都有分享和删除按钮；
卡片上的开关可以整体启用或停用该分组。

### 分享节点

- 在**代理**页，把鼠标移到节点卡片上，点击名称旁的分享图标，分享链接就会复制到剪贴板。
- 在**订阅卡片**上，分享按钮会复制该订阅全部节点的链接。
- 在**本地节点**中，使用每行的分享按钮，或卡片上的复制按钮复制全部链接。

没有链接格式的节点（例如部分仅 sing-box 支持的类型）会被跳过，并在提示中计数。

## 4. 连接

**仪表盘 → 连接。** 状态卡片会显示当前模式、正在使用的节点以及流量的接入方式。

应用如何接入 BoxPilot（**仪表盘 → 快捷设置**）：

- **系统代理**——最简单的方式，浏览器和大多数应用都会遵循。在 macOS 上，BoxPilot 会为每个网络服务
  （Wi-Fi、以太网……）设置代理；如果 macOS 拒绝，会请求一次你的密码。
- **TUN 模式**——接管全部流量，包括不遵循系统代理的应用。Windows 需要以管理员身份运行 BoxPilot
  （它会提示以该方式重启）；macOS 首次会请求密码为内核授权；Linux 通过 polkit（`pkexec`）授权一次；如果没有运行 polkit 认证代理（平铺式窗口管理器上很常见），
  BoxPilot 会自己询问密码并交给 `sudo` 使用一次。更新内核后需要重新授权。在 macOS 上，
  TUN 开启期间系统 DNS 会指向它（由 BoxPilot 而不是路由器解析域名），关闭 TUN 后恢复你原来的 DNS 设置。
- 都不开启——应用仍可使用本地代理 `127.0.0.1:7890`（同一端口提供 HTTP 和 SOCKS5，可在
  **设置 → 代理**中修改）。

模式：**规则**按你的规则分流，**全局**让全部流量走代理，**直连**完全不走代理。切换即时生效。

## 5. 选择节点

**代理**页为每个分组提供一个标签。

- **节点选择**是总开关：自动选择、某个订阅分组或单个节点。
- **自动选择**替你挑选节点，可选方式：
  - **响应最快**——延迟最低，不会为微小差距频繁切换。
  - **稳定优先**——保留可用节点，只在失败或差距很大时切换。
  - **按列表顺序**——按列表顺序使用第一个可用节点，恢复后自动切回。
  - **带宽优先**——不时对最快的几个节点测速，保留速度最快的。

  还可以限定一个**地区**。两者修改后立即生效，无需重启内核。
- **测试延迟**、**真实延迟**和**测速**会测量当前显示的全部节点；点击卡片上的小数值只测该节点。
  节点也会按定时自动测试（**设置 → 高级 → 自动测试节点**）。

## 6. 规则

**规则**页决定规则模式下流量的去向，页面从上到下严格对应真实匹配优先级（**① 自定义规则 → ② 分流规则集 → ③ 默认兜底**）：

- **一键方案**：顶部提供**日常推荐**、**极简绕过大陆**、**流媒体与游戏**和**直连优先**四套预设方案，点一下即可完成配置；切换方案不会影响你的自定义规则和手动添加的规则集。
- **测试匹配**：点击顶部的**测试匹配**，输入任意域名、网址、IP 或应用名，立即查看命中的是哪一层、哪条规则以及最终去向。
- **① 自定义规则与自定义分组**：默认以清晰的可视化列表展示，顶部一行即可快速添加（支持网站含子域名、精确域名、关键词、应用/进程并可直接选文件、IP/网段、端口、GeoSite/GeoIP；粘贴完整网址会自动提取域名）。点击**新建分组**可创建自己命名的分组（如「我的 AI」「工作网站」「游戏」），直接**拖动任意规则**到目标分组或「未分组」中；分组内所有规则统一遵循该分组的去向，设为**独立节点组**后会出现在**代理**页中，可单独指定地区 IP 或自动选优策略。随时可切换为**文本**模式或用外部编辑器打开 `CustomRule.list`（以 `#!group 分组名` 组织，双向完全同步）。
- **② 分流规则集**：点击**常用服务库**即可一键勾选 AI、YouTube、Netflix、Disney+、Telegram、GitHub、Steam、哔哩哔哩等高频服务，无需自己找链接；也可通过**添加规则集**或**导入 ACL4SSR**接入外部列表。每行右侧可直接切换去向，包括设为**独立节点组（代理页选择）**并一键跳转到代理页对应分组。
- **③ 默认兜底**：控制**绕过中国大陆**、**拦截广告**以及**其余未匹配流量**的去向（走代理或直连）。Geosite / GeoIP 下载模板等底层选项收在可折叠的**高级规则设置**中。
- **从连接添加**：在**连接**页右键点击一行，可直接选择**始终直连**、**始终走代理**、**始终拦截**或**指定节点组**，规则会立即写入并显示在自定义规则列表中。
- **连接页的列**：拖动两个标题之间的边线可调整列宽，双击边线可按最长内容自动适应，列宽会被记住。列宽超出
  页面时，可使用下方的滚动条、横向滚轮或 Shift + 滚轮。

## 7. 值得了解的设置

- **常规**：语言、主题、**主题色**、开机启动、关闭到托盘和**轻量模式**（关闭窗口即释放界面，代理在
  托盘中继续运行）。
- **开机启动时关闭手动代理**（仅 Windows，默认关闭）：开启**开机启动**后可见。仅在登录自动启动时，
  BoxPilot 会先恢复上次异常退出前的设置，再关闭当前用户的手动代理（包括其他应用设置的代理）。
  保留地址和绕过列表，不改 PAC 或自动检测。连接后仍可按设置启用 BoxPilot 系统代理。
- **图形**：**界面大小**（跟随系统文字缩放或手动指定比例）、**界面字体**（**跟随系统** 或本机已安装的**思源黑体**，下拉菜单直接以对应字体预览且基线统一）、**GPU 偏好**、
  **半透明窗口**、**材质**（Windows 11 支持 **Mica**、默认 **Mica Alt**、**Acrylic** 与自研 GPU
  **雾透**材质；macOS 与 KDE Plasma 使用系统模糊）以及 5 档语义**透明度**（**实底 / 微透 / 适中 / 通透 / 极透**）。
- **代理 / TUN / DNS**：端口、局域网访问、UDP 与 QUIC 处理、TUN 协议栈、DNS 服务器、FakeIP。
- **更新**：BoxPilot 如何处理新版本，以及**检查更新**。
- **高级 → 重置 BoxPilot**：清除设置、订阅、规则集或缓存。

## 8. 常见问题

- **连接后打不开网页**——打开**日志**查看（点击某一行可查看完整内容并复制）。确认节点有响应（在代理页点**测试延迟**），并确认系统代理或
  TUN 已开启。
- **macOS 上出现“系统代理：……”错误**——在弹出的密码框中授权；如果没有弹出，请确认你的账户是管理员。
- **TUN 无法启动**——Windows 上以管理员身份重启 BoxPilot；macOS 上关闭再开启 TUN 以弹出密码授权。
- **规则集显示错误**——该行会说明原因；修正来源（或编辑过的文件）后点它的更新按钮。
- **从头开始**——**设置 → 高级 → 重置 BoxPilot**。

数据位置：`%APPDATA%\BoxPilot`（Windows）、`~/Library/Application Support/BoxPilot`（macOS）、
`$XDG_CONFIG_HOME/BoxPilot`（Linux）。
