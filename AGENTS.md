# BoxPilot AI 开发入口

所有接手本项目的 AI，在首次分析、修改或审查代码之前，必须完整阅读本文件及以下两份项目规范。新会话、切换仓库副本或交接工作时重新确认。若缺少文档，请说明缺少哪一份，并以现有代码、测试和仓库配置核实相关约束。

1. [ARCHITECTURE.md](ARCHITECTURE.md) 说明模块职责、数据流、设置迁移、并发和恢复机制。
2. [CONTRIBUTING.md](CONTRIBUTING.md) 说明开发流程、检查命令、界面规范和发布步骤。

## 工作约定

- 开始前查看当前分支、`git status --short --branch` 和相关文件的差异。保留已有改动。以用户本次明确要求为准。
- 默认在本仓库的 Cargo workspace 内工作。保持 `crates/app → crates/core` 单向依赖。TUI 已归档，移动端另行重构。除非用户明确要求，不为它们维护副本、适配或同步依赖。
- 先确认数据归属和失败行为。修复缺陷时添加能复现原问题的回归测试。系统代理、TUN、登录项和 DNS 的实机测试使用隔离环境。
- 完成后核对差异，说明验证结果、未验证的平台和已知限制。调整架构、存储格式或检查流程时，同步修订对应的仓库规范。
- 维护者按步骤授权提交、推送、打标签和发布。只执行本次已授权的操作。保留真实作者信息，不添加 AI 联合作者、署名或生成标记。
- 开发入口、架构说明和贡献指南随代码一起提交。换机后先拉取当前分支，核对工作区与最近提交，再按贡献指南恢复开发环境。用户配置、节点凭据、订阅和本地运行数据不得提交。

## 产品和平台约定

BoxPilot 是 Windows、macOS 与 Linux 桌面客户端。订阅转换在本地进行。代码职责、配置迁移及恢复边界见 ARCHITECTURE.md。

## Behaviour rules

- Node countries: a measured exit (checked through the node via the probe selector) outranks
  the node name, which outranks the server's GeoIP. The node in use is exit-checked whenever it
  changes. Relays and transit nodes are entered in one country and leave from another.
- Generated configs target sing-box 1.12+ (1.14 recommended). Minimum is `CoreVersion::MIN_SUPPORTED`.
- Unsupported subscription entries (SSR, xhttp…) are logged, never fatal to an import.
- The system proxy is always restored: on exit, and after a crash (marker file in `run/`).
- Each OS gets its native mechanism (see README "Platforms" table). Never a lowest common
  denominator.
- English, 简体中文, 繁體中文, Русский. Every user-visible string goes through `i18n.rs`.

## Routing and presentation

Keep matching, membership, reservations and selection policy in Core so other clients can reuse them. The first interaction should require only the destination and the exit. Use precise action labels such as “添加条件”, “候选节点” and “路由测试”. Show advanced controls only on demand. Start with an empty destination. Use neutral prompts, leaving service names for the service picker. Keep theme choices compact and text-based. Always give hand-written overrides and imported rule-sets precedence over service presets. Never include personal rules or node selections in shared defaults or release archives.

Keep Acrylic native to Windows. Return the frame colour to DWM and preserve native rounded corners. Light Acrylic may use a flat compositor tint to support text on dark backgrounds. Avoid horizontal dividers between settings inside a single card. Frosted uses a soft, grain-free macOS-inspired material. Balanced is the default transparency tier. Solid turns off backdrop work. Ultra exposes more color while maintaining readable labels. Use a non-linear tint curve. Reuse the compositor target and blur brush across tier changes, release them when the window is destroyed, and keep controls legible on both bright and dark backgrounds.

## Visual and motion principles

- One design language across modes: a shared palette and layer model.
- **Clarity, hierarchy & spatial continuity (Apple HIG spirit)**:
  - Keep visual hierarchy crisp: everyday actions up front, technical/geek knobs (e.g. rule-set URL templates) collapsed in disclosure sections.
  - Make **where things come from and where they go** explicit ("从哪来到哪去"): the Rules page shows the current profile and final fallback in its first viewport and presents the matching sections in priority order (`My rules → Groups & text → Services & rule sets`), rule-set node groups jump straight to their tab on Proxies and Proxies links back to Rules, and Connections right-click routes straight into Custom rules.
  - Keep routing behavior consistent across Windows, macOS and Linux while following the native appearance conventions of each desktop.
- **Zero layout/alignment defects (strict — NEVER regress)**:
  - **Every button goes through `widgets::btn(id)`** (`line_height(rems(1.0))`), never raw `Button::new(...)`. `gpui-component`'s default `line_height(relative(1.25))` (`17.5 px` inside a `24 px` small button) leaves a fractional `3.25 px` inset that rounds downward by `+1 px` on any half-pixel row, making labels visibly sit low inside buttons. `1.0 rem` yields an exact integer vertical inset (`0.25 rem` / `0.5 rem`) at 100% / 125% / 150% / 175% / 200% scale.
  - Use `widgets::picker_trigger` for popup choices, including the font picker. Keep labels and icons optically centered. Use double vertical chevrons on Frosted and a single down chevron on native Windows materials.
  - **Every `PopupMenu` goes through `widgets::compact_menu(menu)`** (`min_w(px(0.))`), including submenus. `gpui-component`'s `PopupMenu` hardcodes `min_w(rems(8.))` (`128 px`), which creates an ugly ~40 px blank void on the right side of short menus. Right-edge triggers (Settings rows, page-header dropdowns, row target pickers) must anchor with `Anchor::TopRight` (`choice_right` / `dropdown_menu_with_anchor(Anchor::TopRight, ...)`) so opened menus sit flush with the trigger's right edge and never overhang into the window margin.
  - **Whole-app audit**: whenever fixing any alignment, spacing, clipping, or popup sizing defect, grep and fix **every single call site across the entire codebase** — never patch only the one screen shown in a screenshot.
  - Text inside buttons, pills, segmented controls, tabs, dropdowns, badges, and switch knobs must be optically and geometrically centered at every DPI and UI scale (prefer flexbox `items_center()` + uniform insets over manual `-1 px` border hacks).
  - Any element using `.truncate()` (`overflow: hidden`) must set `line_height >= 1.35` (prefer `1.4` for `text_sm()`) so Latin descenders (`g / j / p / q / y`) are never clipped.
  - Avoid full-width Chinese punctuation (`（）`) with trailing gap inside compact dropdown labels; use clean half-width ` (...)` so text balances symmetrically before chevrons.
  - Outer card borders must be uniform across all pages (`card(cx)` with `hairline(cx)`); never override a single page's outer card border with `t.border`.
- **Platform-native corner radii (unified everywhere)**:
  - Window corners always match the host OS standard (even borderless windows): Windows 11 explicitly enforces `DWMWA_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND` and never passes `DWMWA_BORDER_COLOR = NONE` (which breaks rounding on `!WS_CAPTION` windows); macOS uses native AppKit squircle corners; Linux follows compositor/frame corners.
  - Use the shared material geometry in `layout::shape_radii`. Frosted uses 7/13 dp for controls/cards, native Windows materials use 5/9 dp and other desktops use 6/10 dp. Scale them with the interface. Use a neutral sidebar selection with the accent limited to the glyph and indicator. Default buttons and dropdowns share a borderless rounded surface to avoid uneven fractional-DPI outlines.
  - Dropdown popovers/menus harmonize with the app's active theme and translucency (high-opacity cool-charcoal / porcelain frosted surface when translucent, crisp matching solid tone when opaque) while staying opaque enough that `popover_shadow` never bleeds through.
- **Translucency, materials & card harmony**:
  - All translucent materials (Mica, Mica Alt, Acrylic, Frosted, macOS/Linux Blur) share one seamless window-wide canvas with **no hard vertical divider** between sidebar and content; only opaque mode uses a raised content sheet (`rounded_tl(t.radius_lg)`).
  - **Never stack two translucent light fills inside GPUI**: GPUI's DirectX alpha blend composites stacked translucent whites into flat grey. For Windows `Frosted` (`雾透`, Windows-only), run a dedicated `Windows.UI.Composition` GPU vibrancy engine (`topmost = false` underneath GPUI's `topmost = true` swapchain: `DWMWA_USE_HOSTBACKDROPBRUSH = 17` + `HostBackdropBrush` → `D2D1 Saturation` → `D2D1 GaussianBlur` + GPU `tint_visual`), keeping GPUI's root transparent so cards stay bright and harmonious while differing clearly in texture from classic Windows `Acrylic`.
  - Five semantic transparency tiers (`Solid / Subtle / Balanced / Clear / Ultra`, stored as `0 / 20 / 40 / 60 / 80`, default `Balanced = 40`): card colours must remain harmonious across every theme (Light/Dark) and every tier without jarring tint swings.
- **Typography & font licensing**:
  - Prefer modern optical system fonts (`Segoe UI Variable Text` / `Microsoft YaHei UI` + `Cascadia Mono` on Windows 11, native system fonts on macOS/Linux).
  - Keep the system font and Source Han Sans aligned. Preview each available font without shifting the surrounding layout.
  - **Open-source licensing only**: never bundle proprietary fonts (e.g. MiSans, HarmonyOS Sans, PingFang) into the repository.
- **Motion & interaction polish**:
  - Springs (`ui/anim.rs`: `SNAPPY`, `BOUNCY`, `SMOOTH`, `GENTLE`) are interruptible and respect "reduce motion".
  - **No page-switch flicker**: never wrap pages or page cards in `opacity(0 -> 1)` entrance fades that flash blank when switching tabs.
  - Sidebar selection highlight and left accent bar travel together as one synchronized single-row unit (`SNAPPY` spring).
  - Switching to any page resets its scroll position back to the top (except `Logs` when `Follow` tailing is enabled).
  - Clicking outside any text input (`Input` / `Textarea`) immediately clears focus (`on_mouse_down_out` + `window.blur(cx)`) and commits changes; scrolling a page dismisses any open dropdown/popover (`GlobalState::is_in_deferred_context` + `Cancel`) so menus never float orphaned away from their triggers.
  - Table column resizing (`Connections`): columns to the left of the dragged divider never move; inter-column dividers only (centered vertically, never overflowing); drag deltas scale by `layout::scale()`.
- **Controls**:
  - Switches use a clean, borderless soft-filled pill (`38×22 dp`, `18 dp` circular knob, `2 dp` uniform inset, `h_flex().items_center()`, outer focus ring) that looks crisp in both Light and Dark modes.
  - Keep page header actions stable (use dialogs for complex tools like Rule Match Tester instead of width-changing toggles that reflow headers).
