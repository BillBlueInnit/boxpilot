//! English, Simplified Chinese, Traditional Chinese, Russian.
pub(super) static STRINGS: &[super::Entry] = &[
    // accent
    ("accent.blue", ["Blue", "蓝", "藍", "Синий"]),
    ("accent.graphite", ["Graphite", "石墨", "石墨", "Графит"]),
    ("accent.green", ["Green", "绿", "綠", "Зелёный"]),
    ("accent.orange", ["Orange", "橙", "橙", "Оранжевый"]),
    ("accent.pink", ["Pink", "粉", "粉", "Розовый"]),
    (
        "accent.system",
        [
            "System accent colour",
            "系统强调色",
            "系統強調色",
            "Системный акцент",
        ],
    ),
    ("accent.teal", ["Teal", "青", "青", "Бирюзовый"]),
    ("accent.violet", ["Violet", "紫", "紫", "Фиолетовый"]),
    // admin
    (
        "admin.body_password",
        [
            "No polkit authentication agent is running to ask for your password, so BoxPilot asks instead. It is passed to sudo once, to let the sing-box core create the TUN interface, and is not stored.",
            "当前没有运行 polkit 认证代理来询问密码，因此由 BoxPilot 代为询问。密码只会交给 sudo 使用一次，用于授权 sing-box 内核创建 TUN 网卡，不会被保存。",
            "目前沒有執行 polkit 驗證代理程式來詢問密碼，因此由 BoxPilot 代為詢問。密碼只會交給 sudo 使用一次，用於授權 sing-box 核心建立 TUN 介面，不會被儲存。",
            "Агент аутентификации polkit не запущен, поэтому пароль запрашивает BoxPilot. Он один раз передаётся sudo, чтобы ядро sing-box могло создать интерфейс TUN, и нигде не сохраняется.",
        ],
    ),
    (
        "admin.body_run",
        [
            "BoxPilot will restart with administrator rights now.",
            "BoxPilot 将立即以管理员权限重启。",
            "BoxPilot 將立即以系統管理員權限重新啟動。",
            "BoxPilot сейчас перезапустится с правами администратора.",
        ],
    ),
    (
        "admin.body_tun",
        [
            "TUN mode creates a virtual network adapter, which Windows only allows for administrators. Restart BoxPilot as administrator to enable it.",
            "TUN 模式需要创建虚拟网卡，Windows 只允许管理员执行此操作。请以管理员身份重启 BoxPilot 以启用。",
            "TUN 模式需要建立虛擬網路卡，Windows 只允許系統管理員執行此操作。請以系統管理員身分重新啟動 BoxPilot 以啟用。",
            "Режим TUN создаёт виртуальный сетевой адаптер — Windows разрешает это только администраторам. Перезапустите BoxPilot от имени администратора.",
        ],
    ),
    (
        "admin.password",
        ["Your password", "你的密码", "你的密碼", "Ваш пароль"],
    ),
    (
        "admin.terminal",
        [
            "Or run this in a terminal, then turn TUN on again:",
            "也可以在终端中运行以下命令，然后重新开启 TUN：",
            "也可以在終端機中執行以下指令，然後重新開啟 TUN：",
            "Или выполните в терминале и снова включите TUN:",
        ],
    ),
    (
        "admin.title",
        [
            "Administrator rights required",
            "需要管理员权限",
            "需要系統管理員權限",
            "Нужны права администратора",
        ],
    ),
    (
        "admin.wrong_password",
        [
            "Incorrect password, try again.",
            "密码错误，请重试。",
            "密碼錯誤，請再試一次。",
            "Неверный пароль, попробуйте ещё раз.",
        ],
    ),
    // backdrop
    (
        "backdrop.acrylic",
        ["Acrylic", "亚克力", "壓克力", "Acrylic"],
    ),
    ("backdrop.frosted", ["Frosted", "雾透", "霧透", "Матовое"]),
    ("backdrop.mica", ["Mica", "云母", "雲母", "Mica"]),
    (
        "backdrop.mica_alt",
        ["Mica Alt", "云母 (浓)", "雲母 (濃)", "Mica Alt"],
    ),
    // font
    (
        "font.source_han_sans",
        ["Source Han Sans", "思源黑体", "思源黑體", "Source Han Sans"],
    ),
    (
        "font.system",
        ["System default", "跟随系统", "跟隨系統", "Системный"],
    ),
    // game_direct
    (
        "game_direct.builtin",
        [
            "Built-in presets",
            "内置预设（随版本维护）",
            "內建預設（隨版本維護）",
            "Встроенные наборы",
        ],
    ),
    (
        "game_direct.extra_domains",
        [
            "Extra domain suffixes",
            "自定义直连域名",
            "自訂直連網域",
            "Дополнительные домены",
        ],
    ),
    (
        "game_direct.extra_domains_hint",
        [
            "One domain suffix per line (# for comments), matched for both routing and direct DNS",
            "每行一个域名后缀（支持 # 注释），同步用于路由直连与 DNS 直连豁免 FakeIP",
            "每行一個網域後綴（支援 # 註解），同步用於路由直連與 DNS 直連豁免 FakeIP",
            "По одному суффиксу домена на строку (# — комментарий), применяется к маршрутам и DNS",
        ],
    ),
    (
        "game_direct.extra_procs",
        [
            "Extra process names",
            "自定义直连进程",
            "自訂直連程序",
            "Дополнительные процессы",
        ],
    ),
    (
        "game_direct.extra_procs_hint",
        [
            "One executable name per line (# for comments), e.g. r5apex_dx12.exe",
            "每行一个进程文件名（支持 # 注释），如 r5apex_dx12.exe",
            "每行一個程序檔名（支援 # 註解），如 r5apex_dx12.exe",
            "По одному имени файла на строку (# — комментарий), напр. r5apex_dx12.exe",
        ],
    ),
    (
        "game_direct.group.accelerators",
        [
            "Game accelerators (Leigod, UU, Qiyou, Xunyou, biubiu…)",
            "主流游戏加速器（雷神、网易 UU、奇游、迅游、腾讯、biubiu）",
            "主流遊戲加速器（雷神、網易 UU、奇遊、迅遊、騰訊、biubiu）",
            "Игровые ускорители (Leigod, UU, Qiyou, Xunyou, biubiu…)",
        ],
    ),
    (
        "game_direct.group.ace",
        [
            "Tencent ACE (Anti-Cheat Expert)",
            "腾讯 ACE 反作弊（三角洲行动、国服网游等）",
            "騰訊 ACE 反作弊",
            "Tencent ACE (Anti-Cheat Expert)",
        ],
    ),
    (
        "game_direct.group.battleye",
        ["BattlEye", "BattlEye 反作弊", "BattlEye 反作弊", "BattlEye"],
    ),
    (
        "game_direct.group.ea_anticheat",
        [
            "EA Javelin AntiCheat (Apex, EA FC, Battlefield)",
            "EA Javelin 反作弊（Apex 英雄、EA FC、战地）",
            "EA Javelin 反作弊（Apex 英雄、EA FC、戰地風雲）",
            "EA Javelin AntiCheat (Apex, EA FC, Battlefield)",
        ],
    ),
    (
        "game_direct.group.eac",
        [
            "Easy Anti-Cheat (EAC)",
            "Easy Anti-Cheat（小蓝熊 / EAC）",
            "Easy Anti-Cheat（小藍熊 / EAC）",
            "Easy Anti-Cheat (EAC)",
        ],
    ),
    (
        "game_direct.group.vanguard",
        [
            "Riot Vanguard (VALORANT, LoL)",
            "Riot Vanguard（无畏契约、英雄联盟）",
            "Riot Vanguard（特戰英豪、英雄聯盟）",
            "Riot Vanguard (VALORANT, LoL)",
        ],
    ),
    (
        "game_direct.saved",
        [
            "Game direct list saved",
            "游戏直连名单已保存",
            "遊戲直連名單已儲存",
            "Список прямых маршрутов сохранён",
        ],
    ),
    (
        "game_direct.subtitle",
        [
            "Active in Rule mode ahead of custom rules (Global mode still proxies everything).",
            "仅在规则模式下生效，优先级高于自定义规则（全局模式仍代理全部流量）。",
            "僅在規則模式下生效，優先順序高於自訂規則（全域模式仍代理全部流量）。",
            "Работает только в режиме правил, выше пользовательских правил (в глобальном режиме проксируется всё).",
        ],
    ),
    (
        "game_direct.title",
        [
            "Game direct list",
            "游戏直连名单",
            "遊戲直連名單",
            "Прямой список для игр",
        ],
    ),
    // gpu
    ("gpu.auto", ["Automatic", "自动", "自動", "Автоматически"]),
    (
        "gpu.cpu",
        [
            "software (CPU)",
            "软件 (CPU)",
            "軟體 (CPU)",
            "программно (CPU)",
        ],
    ),
    (
        "gpu.current",
        [
            "Rendering on {0}",
            "当前渲染设备：{0}",
            "目前渲染裝置：{0}",
            "Отрисовка: {0}",
        ],
    ),
    (
        "gpu.hardware",
        [
            "hardware accelerated",
            "硬件加速",
            "硬體加速",
            "аппаратное ускорение",
        ],
    ),
    (
        "gpu.mac",
        [
            "macOS renders on the energy-efficient GPU automatically",
            "macOS 自动使用节能显卡渲染",
            "macOS 自動使用節能顯示卡渲染",
            "macOS автоматически использует энергоэффективную GPU",
        ],
    ),
    (
        "gpu.no_display_driver",
        [
            "Your display runs on the {0} GPU, which has no Vulkan driver, so another GPU draws BoxPilot and every frame is copied across; scrolling can stutter. Install {1}.",
            "显示器由 {0} 显卡驱动，但它没有 Vulkan 驱动，因此由另一块显卡绘制 BoxPilot，每一帧都要跨显卡复制，滚动可能卡顿。请安装 {1}。",
            "顯示器由 {0} 顯示卡驅動，但它沒有 Vulkan 驅動程式，因此由另一張顯示卡繪製 BoxPilot，每一幀都要跨顯示卡複製，捲動可能卡頓。請安裝 {1}。",
            "Дисплей работает от GPU {0}, у которого нет драйвера Vulkan, поэтому BoxPilot рисует другой GPU и каждый кадр копируется между ними — прокрутка может подтормаживать. Установите {1}.",
        ],
    ),
    (
        "gpu.perf",
        [
            "High performance (discrete GPU)",
            "高性能 (独立显卡)",
            "高效能 (獨立顯示卡)",
            "Высокая производительность (дискретная GPU)",
        ],
    ),
    (
        "gpu.power",
        [
            "Power saving (integrated GPU)",
            "省电 (集成显卡)",
            "省電 (內建顯示卡)",
            "Энергосбережение (встроенная GPU)",
        ],
    ),
    (
        "gpu.software",
        [
            "Off (software rendering)",
            "关闭 (软件渲染)",
            "關閉 (軟體渲染)",
            "Выкл. (программная отрисовка)",
        ],
    ),
    // lang
    (
        "lang.system",
        ["System", "跟随系统", "跟隨系統", "Системный"],
    ),
    // reset
    (
        "reset.body",
        [
            "The core stops, the system proxy is restored, the ticked data is deleted and BoxPilot restarts. This cannot be undone.",
            "内核将停止、系统代理将恢复，勾选的数据会被删除，然后 BoxPilot 重启。此操作无法撤销。",
            "核心將停止、系統代理將恢復，勾選的資料會被刪除，然後 BoxPilot 重新啟動。此操作無法復原。",
            "Ядро остановится, системный прокси восстановится, отмеченные данные удалятся, и BoxPilot перезапустится. Это нельзя отменить.",
        ],
    ),
    ("reset.caches", ["Caches", "缓存", "快取", "Кэш"]),
    (
        "reset.caches_desc",
        [
            "Generated config, remembered node choices, downloaded rule-sets and GeoIP data; they are rebuilt as needed.",
            "生成的配置、记住的节点选择、下载的规则集和 GeoIP 数据；需要时会重新生成。",
            "產生的設定、記住的節點選擇、下載的規則集和 GeoIP 資料；需要時會重新產生。",
            "Сгенерированный конфиг, запомненный выбор узлов, загруженные наборы правил и GeoIP; всё создаётся заново.",
        ],
    ),
    (
        "reset.keeps_core",
        [
            "The downloaded sing-box core is kept.",
            "已下载的 sing-box 内核会保留。",
            "已下載的 sing-box 核心會保留。",
            "Загруженное ядро sing-box сохраняется.",
        ],
    ),
    (
        "reset.rules",
        [
            "Imported rule-sets",
            "导入的规则集",
            "匯入的規則集",
            "Импортированные наборы правил",
        ],
    ),
    (
        "reset.rules_desc",
        [
            "Imported rule sets and services added from the library or a profile.",
            "包括手动导入的规则集、服务库和方案添加的服务。",
            "包含手動匯入的規則集、服務庫與方案新增的服務。",
            "Импортированные наборы и сервисы из каталога или профиля.",
        ],
    ),
    ("reset.settings", ["Settings", "设置", "設定", "Настройки"]),
    (
        "reset.settings_desc",
        [
            "Ports, DNS, personal rules, groups, node pools, appearance and login preferences.",
            "包括端口、DNS、自定义规则、规则组、节点池、外观和开机启动设置。",
            "包含連接埠、DNS、自訂規則、規則群組、節點池、外觀與登入啟動設定。",
            "Порты, DNS, личные правила, группы, пулы узлов, оформление и автозапуск.",
        ],
    ),
    ("reset.subs", ["Subscriptions", "订阅", "訂閱", "Подписки"]),
    (
        "reset.subs_desc",
        [
            "All subscriptions and their nodes, imported or pasted.",
            "所有订阅及其节点，包括导入和粘贴的。",
            "所有訂閱及其節點，包括匯入和貼上的。",
            "Все подписки и их узлы, импортированные и вставленные.",
        ],
    ),
    (
        "reset.title",
        [
            "Reset BoxPilot?",
            "重置 BoxPilot？",
            "重設 BoxPilot？",
            "Сбросить BoxPilot?",
        ],
    ),
    // scale
    (
        "scale.system",
        [
            "System ({0}%)",
            "跟随系统 ({0}%)",
            "跟隨系統 ({0}%)",
            "Системный ({0}%)",
        ],
    ),
    // set
    (
        "set.about",
        [
            "BoxPilot {0} · powered by sing-box",
            "BoxPilot {0} · 基于 sing-box",
            "BoxPilot {0} · 基於 sing-box",
            "BoxPilot {0} · на базе sing-box",
        ],
    ),
    (
        "set.accent",
        ["Theme colour", "主题色", "主題色", "Цвет темы"],
    ),
    (
        "set.advanced",
        ["Advanced", "高级", "進階", "Дополнительно"],
    ),
    (
        "set.api_port",
        [
            "Controller port",
            "控制器端口",
            "控制器連接埠",
            "Порт контроллера",
        ],
    ),
    (
        "set.api_port_desc",
        [
            "Local Clash API port used by BoxPilot",
            "BoxPilot 使用的本地 Clash API 端口",
            "BoxPilot 使用的本機 Clash API 連接埠",
            "Локальный порт Clash API",
        ],
    ),
    (
        "set.appearance",
        ["Appearance", "外观", "外觀", "Оформление"],
    ),
    (
        "set.auto_test",
        [
            "Test nodes automatically",
            "自动测试节点",
            "自動測試節點",
            "Проверять узлы автоматически",
        ],
    ),
    (
        "set.auto_test_desc",
        [
            "Measure node latency at the selected interval to guide automatic selection.",
            "按设定的间隔测试节点延迟，供自动选点使用。",
            "依設定的間隔測試節點延遲，供自動選取使用。",
            "Проверять задержку с заданным интервалом для автовыбора.",
        ],
    ),
    (
        "set.autoconnect",
        [
            "Connect on launch",
            "启动时自动连接",
            "啟動時自動連線",
            "Подключаться при запуске",
        ],
    ),
    (
        "set.autoconnect_desc",
        [
            "Start the core automatically when opening BoxPilot",
            "打开应用时自动启动内核",
            "開啟應用程式時自動啟動核心",
            "Автоматически запускать ядро при открытии",
        ],
    ),
    ("set.backdrop", ["Material", "材质", "材質", "Материал"]),
    (
        "set.block_quic",
        ["Block QUIC", "阻止 QUIC", "封鎖 QUIC", "Блокировать QUIC"],
    ),
    (
        "set.block_quic_desc",
        [
            "Block QUIC so compatible apps can retry over TCP.",
            "阻止 QUIC 连接，支持回退的应用会改用 TCP。",
            "封鎖 QUIC 連線，支援回退的應用程式會改用 TCP。",
            "Блокировать QUIC. Приложения с поддержкой TCP смогут повторить подключение.",
        ],
    ),
    (
        "set.bypass",
        ["Bypass list", "绕过列表", "略過清單", "Исключения"],
    ),
    (
        "set.bypass_desc",
        [
            "Hosts that skip the system proxy",
            "不经过系统代理的地址列表",
            "不經過系統代理的位址清單",
            "Узлы, обходящие системный прокси",
        ],
    ),
    (
        "set.clear_proxy_login",
        [
            "Disable manual proxy at login",
            "开机启动时关闭手动代理",
            "開機啟動時關閉手動代理",
            "Отключать ручной прокси при входе",
        ],
    ),
    (
        "set.clear_proxy_login_desc",
        [
            "On automatic launch only, turn off the Windows manual proxy, even if set by another app. BoxPilot can turn it back on when connected.",
            "仅自动启动时先关闭 Windows 手动代理，包括其他应用设置的代理。连接后仍按 BoxPilot 的设置启用。",
            "僅在自動啟動時先關閉 Windows 手動代理，包括其他應用程式設定的代理。連線後仍依 BoxPilot 的設定啟用。",
            "Только при автозапуске отключает ручной прокси Windows, в том числе заданный другими программами. При подключении BoxPilot может включить его снова.",
        ],
    ),
    (
        "set.close_tray",
        [
            "Close to tray",
            "关闭时最小化到托盘",
            "關閉時縮小至系統匣",
            "Сворачивать в трей",
        ],
    ),
    (
        "set.close_tray_desc",
        [
            "Keep running in the system tray when the window closes",
            "关闭窗口后继续在托盘运行",
            "關閉視窗後繼續於系統匣執行",
            "Продолжать работу в трее после закрытия окна",
        ],
    ),
    (
        "set.config_copied",
        [
            "Configuration copied",
            "配置已复制",
            "已複製設定",
            "Конфигурация скопирована",
        ],
    ),
    (
        "set.core",
        [
            "sing-box core",
            "sing-box 内核",
            "sing-box 核心",
            "Ядро sing-box",
        ],
    ),
    (
        "set.core_folder",
        ["Core folder", "内核目录", "核心資料夾", "Папка ядра"],
    ),
    (
        "set.core_path",
        [
            "Custom core path",
            "自定义内核路径",
            "自訂核心路徑",
            "Свой путь к ядру",
        ],
    ),
    (
        "set.core_path_desc",
        [
            "Use a local sing-box executable instead",
            "指定本地已有的 sing-box 可执行文件",
            "指定本機現有的 sing-box 執行檔",
            "Использовать существующий файл sing-box",
        ],
    ),
    (
        "set.core_path_ph",
        [
            "Leave empty to use the downloaded core",
            "留空使用自动下载的内核",
            "留空使用自動下載的核心",
            "Пусто — использовать скачанное ядро",
        ],
    ),
    (
        "set.data_folder",
        ["Data folder", "数据目录", "資料夾", "Папка данных"],
    ),
    (
        "set.default_interval",
        [
            "Default update interval (hours)",
            "默认更新间隔 (小时)",
            "預設更新間隔 (小時)",
            "Интервал по умолчанию (часы)",
        ],
    ),
    (
        "set.default_interval_desc",
        [
            "Applied to newly added subscriptions",
            "用于新添加的订阅",
            "用於新增的訂閱",
            "Для новых подписок",
        ],
    ),
    ("set.dns", ["DNS", "DNS", "DNS", "DNS"]),
    (
        "set.dns_direct",
        ["Direct DNS", "直连 DNS", "直連 DNS", "Прямой DNS"],
    ),
    (
        "set.dns_direct_desc",
        [
            "Used for direct and Chinese domains",
            "用于直连及国内域名解析",
            "用於直連及中國大陸網域解析",
            "Для прямых и китайских доменов",
        ],
    ),
    (
        "set.dns_remote",
        ["Remote DNS", "远程 DNS", "遠端 DNS", "Удалённый DNS"],
    ),
    (
        "set.dns_remote_desc",
        [
            "Resolved through proxy · supports https://, tls://, quic://, h3:// or IP",
            "经代理解析 · 支持 https://、tls://、quic://、h3:// 或 IP",
            "經代理解析 · 支援 https://、tls://、quic://、h3:// 或 IP",
            "Через прокси · https://, tls://, quic://, h3:// или IP",
        ],
    ),
    (
        "set.export",
        [
            "Generated configuration",
            "生成的配置",
            "產生的設定",
            "Сгенерированная конфигурация",
        ],
    ),
    (
        "set.export_desc",
        [
            "Copy the generated sing-box configuration. It may contain credentials. Keep it private.",
            "复制生成的 sing-box 配置。内容可能包含节点凭据，请勿公开分享。",
            "複製產生的 sing-box 設定。內容可能包含節點憑證，請勿公開分享。",
            "Скопировать конфигурацию sing-box. Она может содержать данные доступа. Не публикуйте её.",
        ],
    ),
    ("set.fakeip", ["FakeIP", "FakeIP", "FakeIP", "FakeIP"]),
    (
        "set.fakeip_desc",
        [
            "Return virtual IPs for faster connections (recommended with TUN)",
            "返回虚拟地址以加快连接 (推荐配合 TUN 使用)",
            "回傳虛擬位址以加快連線 (建議配合 TUN 使用)",
            "Фиктивные адреса для ускорения (рекомендуется с TUN)",
        ],
    ),
    (
        "set.game_direct",
        [
            "Game accelerators & anti-cheat direct",
            "游戏加速器与反作弊直连",
            "遊戲加速器與反作弊直連",
            "Прямой маршрут для игровых ускорителей и античитов",
        ],
    ),
    (
        "set.game_direct_desc",
        [
            "In Rule mode, selected game tools and verification domains connect directly. Their domains bypass FakeIP.",
            "规则模式下，指定的加速器、反作弊进程和校验域名直接连接，相关域名跳过 FakeIP。",
            "在規則模式下，指定的加速器、反作弊程序和驗證網域直接連線，相關網域略過 FakeIP。",
            "В режиме правил игровые утилиты и домены проверки подключаются напрямую. Для этих доменов отключается FakeIP.",
        ],
    ),
    (
        "set.game_direct_warn",
        [
            "Game bypass relaxes strict routing and excludes private and CGNAT networks from TUN. Some traffic and DNS queries may go direct. Turn it off to restore the previous settings.",
            "游戏直连会放宽严格路由，并将私有和 CGNAT 网段排除在 TUN 外。部分流量和 DNS 查询可能直连。关闭后恢复之前的设置。",
            "遊戲直連會放寬嚴格路由，並將私人及 CGNAT 網段排除在 TUN 外。部分流量與 DNS 查詢可能直連。關閉後會還原先前設定。",
            "Исключения для игр ослабляют строгую маршрутизацию и выводят частные сети и CGNAT из TUN. Часть трафика и DNS-запросов может идти напрямую. При отключении вернутся прежние настройки.",
        ],
    ),
    ("set.general", ["General", "常规", "一般", "Общие"]),
    (
        "set.gpu",
        [
            "Hardware acceleration",
            "硬件加速",
            "硬體加速",
            "Аппаратное ускорение",
        ],
    ),
    (
        "set.gpu_desc",
        [
            "Choose which GPU renders the UI; applies after restart",
            "选择绘制界面的显卡，重启后生效",
            "選擇繪製介面的顯示卡，重新啟動後生效",
            "Выбор видеокарты для интерфейса; применяется после перезапуска",
        ],
    ),
    (
        "set.graphics",
        [
            "Display & motion",
            "显示与动效",
            "顯示與動態效果",
            "Экран и анимация",
        ],
    ),
    ("set.ipv6", ["IPv6", "IPv6", "IPv6", "IPv6"]),
    (
        "set.ipv6_desc",
        [
            "Resolve and route IPv6 addresses",
            "解析并路由 IPv6 地址",
            "解析並路由 IPv6 位址",
            "Разрешать и маршрутизировать IPv6",
        ],
    ),
    (
        "set.lan",
        [
            "Allow LAN connections",
            "允许局域网连接",
            "允許區域網路連線",
            "Разрешить подключения из LAN",
        ],
    ),
    (
        "set.lan_desc",
        [
            "Listen on all network interfaces",
            "监听所有网络接口",
            "監聽所有網路介面",
            "Слушать на всех сетевых интерфейсах",
        ],
    ),
    ("set.language", ["Language", "语言", "語言", "Язык"]),
    (
        "set.launch_login",
        [
            "Launch at login",
            "开机启动",
            "開機啟動",
            "Запускать при входе",
        ],
    ),
    (
        "set.launch_login_desc",
        [
            "Start BoxPilot when you sign in",
            "登录系统时自动启动 BoxPilot",
            "登入系統時自動啟動 BoxPilot",
            "Запускать BoxPilot при входе в систему",
        ],
    ),
    (
        "set.lightweight",
        [
            "Lightweight mode",
            "轻量模式",
            "輕量模式",
            "Облегчённый режим",
        ],
    ),
    (
        "set.lightweight_desc",
        [
            "Unload the UI when closing the window to save memory while keeping the proxy active",
            "关闭窗口时释放界面内存，代理在托盘持续运行",
            "關閉視窗時釋放介面記憶體，代理於系統匣持續執行",
            "Выгружать интерфейс при закрытии окна для экономии памяти; прокси работает в трее",
        ],
    ),
    (
        "set.log_level",
        [
            "Core log level",
            "内核日志级别",
            "核心日誌層級",
            "Уровень журнала ядра",
        ],
    ),
    (
        "set.mica",
        [
            "Translucent window",
            "半透明窗口",
            "半透明視窗",
            "Полупрозрачное окно",
        ],
    ),
    (
        "set.mirror",
        [
            "GitHub mirror",
            "GitHub 镜像",
            "GitHub 鏡像",
            "Зеркало GitHub",
        ],
    ),
    (
        "set.mirror_desc",
        [
            "Optional download proxy prefix when GitHub is slow",
            "GitHub 访问较慢时可填写加速前缀，留空则直连",
            "GitHub 連線較慢時可填寫加速前綴，留空則直連",
            "Необязательный префикс-зеркало для ускорения загрузок с GitHub",
        ],
    ),
    (
        "set.mirror_ph",
        [
            "Optional mirror URL prefix",
            "可选，输入镜像地址前缀",
            "選填，輸入鏡像網址前綴",
            "Префикс URL зеркала, необязательно",
        ],
    ),
    (
        "set.mixed_port",
        ["Mixed port", "混合端口", "混合連接埠", "Смешанный порт"],
    ),
    (
        "set.mixed_port_desc",
        [
            "HTTP and SOCKS5 share one port",
            "HTTP 与 SOCKS5 共用同一端口",
            "HTTP 與 SOCKS5 共用同一連接埠",
            "HTTP и SOCKS5 на одном порту",
        ],
    ),
    ("set.mtu", ["MTU", "MTU", "MTU", "MTU"]),
    (
        "set.prerelease",
        [
            "Include pre-releases",
            "包含预发布版本",
            "包含預先發行版本",
            "Включая предварительные версии",
        ],
    ),
    (
        "set.prerelease_desc",
        [
            "Include beta and alpha builds of sing-box",
            "包含 sing-box 的 beta 与 alpha 测试版",
            "包含 sing-box 的 beta 與 alpha 測試版",
            "Предлагать бета- и альфа-сборки sing-box",
        ],
    ),
    ("set.proxy", ["Proxy", "代理", "代理", "Прокси"]),
    (
        "set.proxy_udp",
        ["Proxy UDP", "代理 UDP", "代理 UDP", "Проксировать UDP"],
    ),
    (
        "set.proxy_udp_desc",
        [
            "Route UDP (games, calls, QUIC) via proxy; when off, UDP goes direct (DNS unaffected)",
            "通过代理转发 UDP (游戏、语音、QUIC)，关闭后 UDP 直连且不影响 DNS",
            "透過代理轉發 UDP (遊戲、語音、QUIC)，關閉後 UDP 直連且不影響 DNS",
            "Направлять UDP (игры, звонки, QUIC) через прокси; при выкл. — напрямую",
        ],
    ),
    (
        "set.reduce_motion",
        [
            "Reduce motion",
            "减弱动画效果",
            "減弱動畫效果",
            "Уменьшить движение",
        ],
    ),
    (
        "set.reduce_motion_desc",
        [
            "Turn off smooth scrolling and transitions.",
            "关闭平滑滚动和界面过渡。",
            "關閉平滑捲動和介面轉場。",
            "Отключить плавную прокрутку и переходы.",
        ],
    ),
    (
        "set.reload",
        [
            "Reload core after updates",
            "更新后重载内核",
            "更新後重新載入核心",
            "Перезапускать ядро после обновлений",
        ],
    ),
    (
        "set.reload_desc",
        [
            "Apply new nodes immediately when a subscription updates",
            "订阅更新后立即应用最新节点",
            "訂閱更新後立即套用最新節點",
            "Применять новые узлы сразу после обновления подписки",
        ],
    ),
    (
        "set.reset",
        [
            "Reset BoxPilot",
            "重置 BoxPilot",
            "重設 BoxPilot",
            "Сбросить BoxPilot",
        ],
    ),
    (
        "set.reset_desc",
        [
            "Restore to a clean state — choose which settings, subscriptions, rules or caches to clear",
            "恢复到初始状态，可自选要清除的设置、订阅、规则集与缓存",
            "恢復至初始狀態，可自選要清除的設定、訂閱、規則集與快取",
            "Сброс к исходному состоянию — с выбором очищаемых данных",
        ],
    ),
    (
        "set.run_admin",
        [
            "Run as administrator",
            "以管理员身份运行",
            "以系統管理員身分執行",
            "Запускать от администратора",
        ],
    ),
    (
        "set.run_admin_desc",
        [
            "Start with administrator rights for TUN. At login, BoxPilot uses a scheduled task.",
            "以管理员权限启动以使用 TUN。开机启动时通过计划任务运行。",
            "以系統管理員權限啟動以使用 TUN。登入時透過排程工作執行。",
            "Запуск с правами администратора для TUN. При входе используется планировщик заданий.",
        ],
    ),
    (
        "set.scale",
        [
            "Interface size",
            "界面大小",
            "介面大小",
            "Размер интерфейса",
        ],
    ),
    (
        "set.source_han_missing",
        [
            "Source Han Sans / Noto Sans SC is not installed on this system; using the system fallback.",
            "当前系统未安装思源黑体 / Noto Sans SC，已自动回退到系统字体。",
            "目前系統未安裝思源黑體 / Noto Sans SC，已自動回退至系統字體。",
            "Source Han Sans / Noto Sans SC не установлен в системе; используется системный шрифт.",
        ],
    ),
    ("set.stack", ["Stack", "协议栈", "協定堆疊", "Стек"]),
    (
        "set.stack_desc",
        [
            "mixed is recommended · gvisor is most compatible",
            "推荐 mixed · gvisor 兼容性最佳",
            "建議 mixed · gvisor 相容性最佳",
            "Рекомендуется mixed · gvisor — самый совместимый",
        ],
    ),
    (
        "set.start_min",
        [
            "Start minimized",
            "启动时最小化",
            "啟動時最小化",
            "Запускать свёрнутым",
        ],
    ),
    (
        "set.start_min_desc",
        [
            "Stay in the system tray when launched at login",
            "开机启动时仅驻留在系统托盘",
            "開機啟動時僅駐留於系統匣",
            "При автозапуске оставаться в трее",
        ],
    ),
    (
        "set.strict",
        [
            "Strict route",
            "严格路由",
            "嚴格路由",
            "Строгая маршрутизация",
        ],
    ),
    (
        "set.strict_desc",
        [
            "Reduce traffic bypassing the TUN interface",
            "减少绕过 TUN 网卡的流量",
            "減少繞過 TUN 網卡的流量",
            "Ограничить трафик в обход TUN",
        ],
    ),
    (
        "set.strict_relaxed",
        [
            "Temporarily relaxed while Game direct is on — restores automatically when turned off",
            "游戏直连开启期间已临时放宽，关闭后自动恢复",
            "遊戲直連開啟期間已暫時放寬，關閉後自動恢復",
            "Временно ослаблена при прямом режиме для игр — восстановится автоматически после выключения",
        ],
    ),
    ("set.subs", ["Subscriptions", "订阅", "訂閱", "Подписки"]),
    (
        "set.sysproxy",
        [
            "Set system proxy",
            "设置系统代理",
            "設定系統代理",
            "Системный прокси",
        ],
    ),
    (
        "set.sysproxy_desc",
        [
            "Applied while connected and restored on exit",
            "连接时自动设置，退出时自动恢复",
            "連線時自動設定，結束時自動還原",
            "Действует при подключении, сбрасывается при выходе",
        ],
    ),
    (
        "set.test_interval",
        [
            "Node test interval (minutes)",
            "节点测试间隔 (分钟)",
            "節點測試間隔 (分鐘)",
            "Интервал проверки узлов (мин)",
        ],
    ),
    (
        "set.test_url",
        [
            "Latency test URL",
            "延迟测试地址",
            "延遲測試網址",
            "URL проверки задержки",
        ],
    ),
    ("set.theme", ["Theme", "主题", "主題", "Тема"]),
    (
        "set.timeout",
        [
            "Download timeout (seconds)",
            "下载超时 (秒)",
            "下載逾時 (秒)",
            "Тайм-аут загрузки (с)",
        ],
    ),
    (
        "set.transparency",
        ["Transparency", "透明度", "透明度", "Прозрачность"],
    ),
    (
        "set.traffic_chart",
        [
            "Traffic chart on the dashboard",
            "首页流量图",
            "首頁流量圖",
            "График трафика на главной",
        ],
    ),
    (
        "set.traffic_chart_desc",
        [
            "Show the last minute under the upload and download speeds.",
            "在上传和下载速度下方显示最近一分钟的走势。",
            "在上傳和下載速度下方顯示最近一分鐘的走勢。",
            "Показывать последнюю минуту под скоростью отдачи и загрузки.",
        ],
    ),
    ("set.tun", ["TUN", "TUN", "TUN", "TUN"]),
    (
        "set.tun_enable",
        [
            "Enable TUN mode",
            "启用 TUN 模式",
            "啟用 TUN 模式",
            "Включить режим TUN",
        ],
    ),
    (
        "set.tun_enable_desc",
        [
            "Route system traffic through a virtual adapter",
            "通过虚拟网卡接管系统流量",
            "透過虛擬網卡接管系統流量",
            "Направлять трафик через виртуальный адаптер",
        ],
    ),
    (
        "set.tun_enable_desc_admin",
        [
            "Requires running as administrator",
            "需要以管理员身份运行",
            "需要以系統管理員身分執行",
            "Требуется запуск от администратора",
        ],
    ),
    (
        "set.tun_enable_desc_grant",
        [
            "Asks once for your password to let the core create the TUN interface",
            "首次使用需输入密码以授权内核创建 TUN 网卡",
            "首次使用需輸入密碼以授權核心建立 TUN 介面",
            "Один раз запросит пароль для создания интерфейса TUN",
        ],
    ),
    (
        "set.ua",
        [
            "Default User-Agent",
            "默认 User-Agent",
            "預設 User-Agent",
            "User-Agent по умолчанию",
        ],
    ),
    (
        "set.ua_desc",
        [
            "Some providers use this value to choose the subscription format.",
            "部分服务商会根据此值选择返回的订阅格式。",
            "部分服務商會依此值選擇回傳的訂閱格式。",
            "Некоторые провайдеры выбирают формат подписки по этому значению.",
        ],
    ),
    (
        "set.ui_font",
        ["Interface font", "界面字体", "介面字體", "Шрифт интерфейса"],
    ),
    (
        "set.update_mode",
        [
            "When a new version is out",
            "有新版本时",
            "有新版本時",
            "Когда выходит новая версия",
        ],
    ),
    (
        "set.update_mode_desc",
        [
            "Checks GitHub releases automatically once a day",
            "每天自动检查一次 GitHub 新版本",
            "每天自動檢查一次 GitHub 新版本",
            "Автоматическая проверка релизов на GitHub раз в день",
        ],
    ),
    ("set.updates", ["Updates", "更新", "更新", "Обновления"]),
    // settings
    (
        "settings.subtitle",
        [
            "Changes apply immediately. The core reloads when needed.",
            "更改立即生效，必要时自动重载内核",
            "變更立即生效，必要時自動重新載入核心",
            "Изменения вступают в силу сразу. При необходимости ядро перезагрузится.",
        ],
    ),
    // theme
    ("theme.dark", ["Dark", "深色", "深色", "Тёмная"]),
    ("theme.light", ["Light", "浅色", "淺色", "Светлая"]),
    (
        "theme.system",
        ["System", "跟随系统", "跟隨系統", "Системная"],
    ),
    // trans
    ("trans.balanced", ["Balanced", "适中", "適中", "Средний"]),
    ("trans.clear", ["Clear", "通透", "通透", "Прозрачный"]),
    ("trans.solid", ["Solid", "实底", "實底", "Плотный"]),
    ("trans.subtle", ["Subtle", "微透", "微透", "Лёгкий"]),
    ("trans.ultra", ["Ultra", "极透", "極透", "Максимум"]),
    // upd
    (
        "upd.available",
        [
            "Version {0} is available",
            "新版本 {0} 可用",
            "新版本 {0} 可用",
            "Доступна версия {0}",
        ],
    ),
    (
        "upd.checked",
        [
            "· Last checked {0}",
            "· 上次检查：{0}",
            "· 上次檢查：{0}",
            "· Проверено: {0}",
        ],
    ),
    (
        "upd.checking",
        [
            "Checking for updates…",
            "正在检查更新…",
            "正在檢查更新…",
            "Проверка обновлений…",
        ],
    ),
    (
        "upd.installed",
        [
            "Version {0} is installed. Restart BoxPilot to finish.",
            "已安装 {0}，重启 BoxPilot 后生效。",
            "已安裝 {0}，重新啟動 BoxPilot 後生效。",
            "Версия {0} установлена. Перезапустите BoxPilot.",
        ],
    ),
    (
        "upd.installing",
        [
            "Downloading version {0}…",
            "正在下载 {0}…",
            "正在下載 {0}…",
            "Загрузка версии {0}…",
        ],
    ),
    (
        "upd.latest",
        [
            "Up to date",
            "已是最新版本",
            "已是最新版本",
            "Установлена последняя версия",
        ],
    ),
    (
        "upd.mode_auto",
        [
            "Install automatically",
            "自动安装",
            "自動安裝",
            "Устанавливать автоматически",
        ],
    ),
    (
        "upd.mode_notify",
        ["Just remind me", "仅提醒", "僅提醒", "Только напоминать"],
    ),
    (
        "upd.mode_off",
        ["Off", "关闭自动检查", "關閉自動檢查", "Не проверять"],
    ),
    (
        "upd.never",
        [
            "Not checked yet",
            "尚未检查",
            "尚未檢查",
            "Ещё не проверялось",
        ],
    ),
    (
        "upd.no_asset",
        [
            "There is no download for this platform; see the release page.",
            "该版本没有适用于本平台的安装包，请查看发布页。",
            "該版本沒有適用於本平台的安裝包，請查看發佈頁。",
            "Для этой платформы нет сборки — см. страницу релиза.",
        ],
    ),
    (
        "upd.package_manager",
        [
            "Update it with your package manager (apt, dnf, yay…).",
            "请使用系统的包管理器（apt、dnf、yay 等）更新。",
            "請使用系統的套件管理員（apt、dnf、yay 等）更新。",
            "Обновите её через пакетный менеджер (apt, dnf, yay…).",
        ],
    ),
];
