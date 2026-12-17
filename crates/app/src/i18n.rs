//! UI translations: English, Simplified Chinese, Traditional Chinese, Russian.
//!
//! `t!("key")` returns the string for the active language; `t!("key", a, b)`
//! substitutes `{0}`, `{1}`, … Missing keys fall back to English, then the key.

use std::collections::HashMap;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use boxpilot_core::model::Language;

static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// Resolves `pref` (following Windows for `System`) and makes it active.
pub fn set_language(pref: Language) -> Language {
    let lang = match pref {
        Language::System => Language::from_locale(&boxpilot_core::sys::ui_locale()),
        l => l,
    };
    let idx = match lang {
        Language::SimplifiedChinese => 1,
        Language::TraditionalChinese => 2,
        Language::Russian => 3,
        _ => 0,
    };
    CURRENT.store(idx, Ordering::Relaxed);
    gpui_kit::component::set_locale(match idx {
        1 => "zh-CN",
        2 => "zh-TW",
        _ => "en",
    });
    lang
}

#[allow(dead_code)]
pub fn active_language() -> Language {
    match CURRENT.load(Ordering::Relaxed) {
        1 => Language::SimplifiedChinese,
        2 => Language::TraditionalChinese,
        3 => Language::Russian,
        _ => Language::English,
    }
}

static INDEX: LazyLock<HashMap<&'static str, &'static [&'static str; 4]>> =
    LazyLock::new(|| TABLE.iter().map(|(k, v)| (*k, v)).collect());

pub fn tr(key: &'static str) -> &'static str {
    match INDEX.get(key) {
        Some(v) => {
            let s = v[CURRENT.load(Ordering::Relaxed)];
            if s.is_empty() { v[0] } else { s }
        }
        None => {
            debug_assert!(false, "missing translation key `{key}`");
            key
        }
    }
}

/// Like [`tr`] for keys that are only known at runtime (e.g. notice keys).
pub fn tr_dyn(key: &str) -> String {
    INDEX
        .get(key)
        .map(|v| {
            let s = v[CURRENT.load(Ordering::Relaxed)];
            if s.is_empty() { v[0] } else { s }
        })
        .unwrap_or(key)
        .to_string()
}

pub fn fill(template: &str, args: &[&dyn std::fmt::Display]) -> String {
    let mut out = template.to_string();
    for (i, a) in args.iter().enumerate() {
        out = out.replace(&format!("{{{i}}}"), &a.to_string());
    }
    out
}

#[macro_export]
macro_rules! t {
    ($key:literal) => {
        $crate::i18n::tr($key)
    };
    ($key:literal, $($arg:expr),+ $(,)?) => {
        $crate::i18n::fill($crate::i18n::tr($key), &[$(&$arg as &dyn ::std::fmt::Display),+])
    };
}

/// `[English, 简体中文, 繁體中文, Русский]`
static TABLE: &[(&str, [&str; 4])] = &[
    // Windows network privacy
    (
        "privacy.checked",
        [
            "Snapshot at {0} · routes may change",
            "{0} 检测快照 · 分流路径可能变化",
            "{0} 檢測快照 · 分流路徑可能改變",
            "Снимок в {0} · маршруты могут измениться",
        ],
    ),
    (
        "privacy.title",
        [
            "Network privacy",
            "网络隐私",
            "網路隱私",
            "Конфиденциальность сети",
        ],
    ),
    (
        "privacy.offline",
        [
            "Start the core to check network paths.",
            "启动内核后可检测网络路径。",
            "啟動核心後可檢測網路路徑。",
            "Для диагностики запустите ядро.",
        ],
    ),
    (
        "privacy.no_tun",
        [
            "TUN is off. Windows DNS may bypass the app proxy.",
            "TUN 未开启，Windows 的 DNS 查询可能绕过应用代理。",
            "TUN 未開啟，Windows 的 DNS 查詢可能繞過應用程式代理。",
            "TUN выключен. Запросы DNS Windows могут идти в обход прокси.",
        ],
    ),
    (
        "privacy.relaxed",
        [
            "TUN strict routing is off or relaxed. Some traffic may go directly.",
            "TUN 严格路由已关闭或放宽，部分流量可能直连。",
            "TUN 嚴格路由已關閉或放寬，部分流量可能直連。",
            "Строгая маршрутизация TUN выключена или ослаблена. Возможны прямые подключения.",
        ],
    ),
    (
        "privacy.strict",
        [
            "TUN strict routing is enabled in settings. Direct rules still apply.",
            "已设置 TUN 严格路由，直连规则仍生效。",
            "已設定 TUN 嚴格路由，直連規則仍生效。",
            "Включена строгая маршрутизация TUN. Правила прямого подключения действуют.",
        ],
    ),
    (
        "privacy.check",
        [
            "IP and DNS check",
            "出口 IP 与 DNS 泄漏检测",
            "出口 IP 與 DNS 洩漏檢測",
            "Проверка IP и утечек DNS",
        ],
    ),
    (
        "privacy.disclosure",
        [
            "On request, ipify.org and dnsleak.dev see the exit IP under current rules. Windows resolves test names, revealing its resolvers to dnsleak.dev.",
            "点击后按当前分流规则访问 ipify.org 和 dnsleak.dev，服务方会看到出口 IP。Windows 会解析测试域名，dnsleak.dev 可看到所用的解析服务器。",
            "點擊後依目前分流規則存取 ipify.org 和 dnsleak.dev，服務方會看到出口 IP。Windows 會解析測試網域，dnsleak.dev 可看到所用的解析伺服器。",
            "По запросу ipify.org и dnsleak.dev увидят выходной IP согласно правилам маршрутизации. Запросы Windows к тестовым доменам покажут dnsleak.dev ваши DNS-серверы.",
        ],
    ),
    (
        "privacy.run",
        ["Run check", "开始检测", "開始檢測", "Проверить"],
    ),
    (
        "privacy.retry",
        [
            "The core changed or did not respond. Run the check again.",
            "内核发生切换或没有响应，请重新检测。",
            "核心已切換或沒有回應，請重新檢測。",
            "Ядро сменилось или не отвечает. Повторите проверку.",
        ],
    ),
    (
        "privacy.unavailable",
        ["Unavailable", "未测得", "未測得", "Нет данных"],
    ),
    (
        "privacy.ips",
        [
            "IPv4  {0}    IPv6  {1}",
            "IPv4  {0}    IPv6  {1}",
            "IPv4  {0}    IPv6  {1}",
            "IPv4  {0}    IPv6  {1}",
        ],
    ),
    (
        "privacy.proxy_on",
        [
            "Windows system proxy points to BoxPilot.",
            "Windows 系统代理指向 BoxPilot。",
            "Windows 系統代理指向 BoxPilot。",
            "Системный прокси Windows указывает на BoxPilot.",
        ],
    ),
    (
        "privacy.proxy_off",
        [
            "Windows system proxy is off or points elsewhere.",
            "Windows 系统代理未启用或指向其他地址。",
            "Windows 系統代理未啟用或指向其他位址。",
            "Системный прокси Windows отключён или указывает на другой адрес.",
        ],
    ),
    (
        "privacy.dns_ok",
        [
            "No DNS anomaly observed in this sample.",
            "本次 DNS 采样未发现异常。",
            "本次 DNS 取樣未發現異常。",
            "В этой выборке DNS отклонений не обнаружено.",
        ],
    ),
    (
        "privacy.dns_split",
        [
            "DNS queries took different paths. Check the providers below.",
            "DNS 查询出现分流，请核对下方的解析服务商。",
            "DNS 查詢出現分流，請核對下方的解析服務商。",
            "Запросы DNS разделились. Проверьте список операторов.",
        ],
    ),
    (
        "privacy.dns_unknown",
        [
            "DNS result inconclusive or incomplete.",
            "DNS 检测结果不足，无法判断。",
            "DNS 檢測結果不足，無法判斷。",
            "Недостаточно данных для вывода о DNS.",
        ],
    ),
    (
        "privacy.operators",
        [
            "DNS providers · {0}",
            "DNS 服务商 · {0}",
            "DNS 服務商 · {0}",
            "Операторы DNS · {0}",
        ],
    ),
    (
        "privacy.clear",
        [
            "Clear results",
            "清除结果",
            "清除結果",
            "Очистить результаты",
        ],
    ),
    (
        "privacy.audit",
        [
            "Connection audit",
            "连接审计",
            "連線稽核",
            "Аудит подключений",
        ],
    ),
    (
        "privacy.audit_desc",
        [
            "See apps, destinations, matched rules and outbound routes observed by the core.",
            "查看内核捕获的进程、目标、命中规则和实际出站。",
            "查看核心捕獲的程序、目標、命中規則與實際出站。",
            "Процессы, адреса, правила и выходные маршруты, видимые ядру.",
        ],
    ),
    (
        "privacy.audit_stats",
        [
            "Snapshot · {0} connections · {1} direct · {2} unknown process",
            "检测快照 · {0} 条连接 · {1} 条直连 · {2} 条进程未知",
            "檢測快照 · {0} 條連線 · {1} 條直連 · {2} 條程序未知",
            "Снимок · всего {0} · напрямую {1} · процесс неизвестен {2}",
        ],
    ),
    (
        "privacy.guard",
        [
            "Block direct connections by app",
            "应用断线保护",
            "應用程式斷線保護",
            "Защита приложений от прямых подключений",
        ],
    ),
    (
        "privacy.guard_desc",
        [
            "Requires administrator rights. Only loopback connections are allowed for selected EXEs until released or BoxPilot exits. Use a local app proxy. TUN alone is insufficient.",
            "需要管理员权限。选中的 EXE 只能连接本机回环地址，直到解除保护或退出 BoxPilot。应用需使用本地代理，单独使用 TUN 不适用。",
            "需要管理員權限。選取的 EXE 只能連到本機回環位址，直到解除保護或退出 BoxPilot。應用程式需使用本機代理，單獨使用 TUN 不適用。",
            "Нужны права администратора. Выбранным EXE разрешены только подключения через loopback до снятия защиты или выхода из BoxPilot. Настройте локальный прокси в приложении. Одного TUN недостаточно.",
        ],
    ),
    (
        "privacy.add",
        ["Add app", "添加应用", "新增應用程式", "Добавить приложение"],
    ),
    (
        "privacy.browse",
        [
            "Browse files…",
            "浏览本地程序…",
            "瀏覽本機程式…",
            "Выбрать файл…",
        ],
    ),
    (
        "privacy.from_connections",
        [
            "From Connections…",
            "从连接中选择…",
            "從連線中選取…",
            "Из подключений…",
        ],
    ),
    (
        "privacy.right_click",
        [
            "Right-click a connection to block direct access for its app.",
            "右键点击一条连接，选择“禁止此应用直连”。",
            "右鍵點選一條連線，選擇「禁止此應用程式直連」。",
            "Щёлкните правой кнопкой по подключению, чтобы запретить приложению прямой доступ.",
        ],
    ),
    (
        "privacy.block_app",
        [
            "Block direct access for this app…",
            "禁止此应用直连…",
            "禁止此應用程式直連…",
            "Запретить приложению прямой доступ…",
        ],
    ),
    (
        "privacy.browse_missing",
        [
            "Block direct access · Browse for missing app path…",
            "禁止应用直连 · 未获取路径，手动选择…",
            "禁止應用程式直連 · 未取得路徑，手動選取…",
            "Запретить прямой доступ · Указать путь к приложению…",
        ],
    ),
    (
        "privacy.enabled",
        [
            "Protection enabled. Restart the app. Manage protection in Settings.",
            "已启用保护，请重启所选应用。可在设置中解除保护。",
            "已啟用保護，請重新啟動所選程式。可在設定中解除保護。",
            "Защита включена. Перезапустите приложение. Отключить защиту можно в настройках.",
        ],
    ),
    (
        "privacy.confirm",
        [
            "Applies to every instance at this path, including LAN traffic. Other executables and system DNS are outside its scope. Restart the selected app after enabling.",
            "该路径下所有实例都会受限，包括局域网连接。其他 EXE 和系统 DNS 不在保护范围内。启用后请重启所选应用。",
            "該路徑下的所有執行個體都會受限，包括區域網路連線。其他 EXE 和系統 DNS 不在保護範圍內。啟用後請重新啟動所選程式。",
            "Ограничение затронет все экземпляры по этому пути, включая локальную сеть. Другие EXE и системный DNS не затрагиваются. Перезапустите выбранное приложение.",
        ],
    ),
    (
        "privacy.enable",
        [
            "Allow loopback only",
            "仅允许本机回环",
            "僅允許本機回環",
            "Только loopback",
        ],
    ),
    (
        "privacy.release",
        ["Remove protection", "解除保护", "解除保護", "Снять защиту"],
    ),
    (
        "privacy.failed",
        [
            "Could not change app protection. Check the EXE path and administrator rights. {0}",
            "无法修改保护规则，请检查程序路径和管理员权限。{0}",
            "無法修改保護規則，請檢查程式路徑與管理員權限。{0}",
            "Не удалось изменить защиту. Проверьте путь к EXE и права администратора. {0}",
        ],
    ),
    (
        "privacy.logs",
        [
            "BoxPilot masks URLs, common credentials, hosts and IP addresses in logs.",
            "BoxPilot 日志自动遮盖网址、常见凭据、主机名和 IP 地址。",
            "BoxPilot 日誌自動遮蔽網址、常見憑證、主機名稱及 IP 位址。",
            "В журналах BoxPilot скрываются URL, типичные учётные данные, имена узлов и IP-адреса.",
        ],
    ),
    // Navigation
    ("nav.dashboard", ["Dashboard", "仪表盘", "儀表板", "Обзор"]),
    ("nav.proxies", ["Proxies", "代理", "代理", "Прокси"]),
    (
        "nav.subscriptions",
        ["Subscriptions", "订阅", "訂閱", "Подписки"],
    ),
    (
        "subs.recovery",
        [
            "Recovery required",
            "需要恢复",
            "需要還原",
            "Требуется восстановление",
        ],
    ),
    ("nav.rules", ["Rules", "规则", "規則", "Правила"]),
    (
        "nav.connections",
        ["Connections", "连接", "連線", "Соединения"],
    ),
    ("nav.logs", ["Logs", "日志", "日誌", "Журнал"]),
    ("nav.settings", ["Settings", "设置", "設定", "Настройки"]),
    // Status
    (
        "status.connected",
        ["Connected", "已连接", "已連線", "Подключено"],
    ),
    (
        "status.connecting",
        ["Connecting…", "正在连接…", "正在連線…", "Подключение…"],
    ),
    (
        "status.disconnecting",
        ["Disconnecting…", "正在断开…", "正在中斷…", "Отключение…"],
    ),
    (
        "status.disconnected",
        ["Disconnected", "未连接", "未連線", "Отключено"],
    ),
    (
        "status.failed",
        [
            "Connection failed",
            "连接失败",
            "連線失敗",
            "Ошибка подключения",
        ],
    ),
    ("status.error", ["Error", "错误", "錯誤", "Ошибка"]),
    (
        "core.not_installed_short",
        [
            "core not installed",
            "未安装内核",
            "未安裝核心",
            "ядро не установлено",
        ],
    ),
    (
        "err.tun_admin",
        [
            "TUN mode requires administrator rights.",
            "TUN 模式需要管理员权限。",
            "TUN 模式需要系統管理員權限。",
            "Для режима TUN нужны права администратора.",
        ],
    ),
    (
        "err.core_missing",
        [
            "The sing-box core is not installed. Download it in Settings.",
            "尚未安装 sing-box 内核，请在设置中下载。",
            "尚未安裝 sing-box 核心，請在設定中下載。",
            "Ядро sing-box не установлено. Скачайте его в настройках.",
        ],
    ),
    // Modes
    ("mode.rule", ["Rule", "规则", "規則", "Правила"]),
    ("mode.global", ["Global", "全局", "全域", "Глобальный"]),
    ("mode.direct", ["Direct", "直连", "直連", "Напрямую"]),
    // Dashboard
    (
        "dash.detail_running",
        [
            "{0} mode · {1} · {2}",
            "{0}模式 · {1} · {2}",
            "{0}模式 · {1} · {2}",
            "Режим «{0}» · {1} · {2}",
        ],
    ),
    (
        "dash.via_sysproxy",
        [
            "system proxy :{0}",
            "系统代理 :{0}",
            "系統代理 :{0}",
            "системный прокси :{0}",
        ],
    ),
    (
        "dash.core_missing",
        [
            "The sing-box core is not installed yet.",
            "尚未安装 sing-box 内核。",
            "尚未安裝 sing-box 核心。",
            "Ядро sing-box ещё не установлено.",
        ],
    ),
    (
        "dash.no_nodes",
        [
            "Add a subscription to get started.",
            "添加订阅即可开始使用。",
            "新增訂閱即可開始使用。",
            "Добавьте подписку, чтобы начать.",
        ],
    ),
    (
        "dash.see_details",
        [
            "See the details below.",
            "详情见下方。",
            "詳情見下方。",
            "Подробности ниже.",
        ],
    ),
    (
        "dash.ready",
        [
            "{0} nodes ready · {1} mode",
            "{0} 个节点就绪 · {1}模式",
            "{0} 個節點就緒 · {1}模式",
            "Узлов готово: {0} · режим «{1}»",
        ],
    ),
    ("stat.upload", ["Upload", "上传", "上傳", "Отдача"]),
    ("stat.download", ["Download", "下载", "下載", "Загрузка"]),
    (
        "stat.current",
        ["current speed", "当前速度", "目前速度", "текущая скорость"],
    ),
    (
        "stat.session",
        ["Session", "本次会话", "本次工作階段", "Сеанс"],
    ),
    ("stat.nodes", ["Nodes", "节点", "節點", "Узлы"]),
    (
        "stat.from_subs",
        [
            "from {0} subscription(s)",
            "来自 {0} 个订阅",
            "來自 {0} 個訂閱",
            "подписок: {0}",
        ],
    ),
    ("chart.traffic", ["Traffic", "流量", "流量", "Трафик"]),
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
            "Show changes immediately throughout the app, including scrolling, transitions and the traffic graph.",
            "整个应用直接显示变化，关闭平滑滚动、过渡动画和流量图动画。",
            "整個應用程式直接顯示變化，關閉平滑捲動、轉場與流量圖動畫。",
            "Показывать изменения сразу во всём приложении, отключая анимацию прокрутки, переходов и графика трафика.",
        ],
    ),
    (
        "chart.peak",
        ["peak {0}", "峰值 {0}", "峰值 {0}", "пик {0}"],
    ),
    (
        "quick.title",
        [
            "Quick settings",
            "快捷设置",
            "快速設定",
            "Быстрые настройки",
        ],
    ),
    ("quick.mode", ["Mode", "模式", "模式", "Режим"]),
    (
        "quick.mode_desc",
        [
            "Rule routes by rules; Global proxies everything.",
            "规则模式按规则分流；全局模式代理全部流量。",
            "規則模式依規則分流；全域模式代理所有流量。",
            "«Правила» — по правилам; «Глобальный» — всё через прокси.",
        ],
    ),
    (
        "quick.sysproxy",
        ["System proxy", "系统代理", "系統代理", "Системный прокси"],
    ),
    (
        "quick.sysproxy_desc",
        [
            "Point the system at the local proxy while connected.",
            "连接时让系统使用本地代理。",
            "連線時讓系統使用本機代理。",
            "Направлять систему на локальный прокси при подключении.",
        ],
    ),
    (
        "quick.tun",
        ["TUN mode", "TUN 模式", "TUN 模式", "Режим TUN"],
    ),
    (
        "quick.tun_desc",
        [
            "Capture all traffic with a virtual adapter.",
            "通过虚拟网卡接管全部流量。",
            "透過虛擬網路卡接管所有流量。",
            "Перехват всего трафика через виртуальный адаптер.",
        ],
    ),
    (
        "quick.tun_desc_admin",
        [
            "Capture all traffic. Needs administrator rights.",
            "接管全部流量，需要管理员权限。",
            "接管所有流量，需要系統管理員權限。",
            "Перехват всего трафика. Нужны права администратора.",
        ],
    ),
    (
        "quick.tun_desc_grant",
        [
            "Capture all traffic. Asks once for your password.",
            "接管全部流量，首次需要输入密码授权。",
            "接管所有流量，首次需要輸入密碼授權。",
            "Перехват всего трафика. Один раз запросит пароль.",
        ],
    ),
    (
        "quick.lan",
        ["Allow LAN", "允许局域网", "允許區域網路", "Доступ из LAN"],
    ),
    (
        "quick.lan_desc",
        [
            "Let other devices use this proxy.",
            "允许其他设备使用此代理。",
            "允許其他裝置使用此代理。",
            "Разрешить другим устройствам использовать прокси.",
        ],
    ),
    (
        "subs.none_yet",
        [
            "No subscriptions yet.",
            "还没有订阅。",
            "尚無訂閱。",
            "Подписок пока нет.",
        ],
    ),
    (
        "subs.nodes_updated",
        [
            "{0} nodes · {1}",
            "{0} 个节点 · {1}",
            "{0} 個節點 · {1}",
            "узлов: {0} · {1}",
        ],
    ),
    (
        "subs.never_updated",
        ["never updated", "从未更新", "從未更新", "не обновлялась"],
    ),
    // Buttons
    (
        "btn.download_core",
        ["Download core", "下载内核", "下載核心", "Скачать ядро"],
    ),
    (
        "btn.downloading",
        ["Downloading…", "正在下载…", "正在下載…", "Загрузка…"],
    ),
    (
        "btn.add_subscription",
        [
            "Add subscription",
            "添加订阅",
            "新增訂閱",
            "Добавить подписку",
        ],
    ),
    ("btn.connect", ["Connect", "连接", "連線", "Подключить"]),
    (
        "btn.disconnect",
        ["Disconnect", "断开连接", "中斷連線", "Отключить"],
    ),
    (
        "btn.restart_admin_short",
        [
            "Restart as admin",
            "以管理员重启",
            "以管理員重新啟動",
            "Перезапуск от админа",
        ],
    ),
    (
        "btn.grant_tun",
        ["Grant permission", "授权", "授權", "Разрешить"],
    ),
    (
        "btn.restart_admin",
        [
            "Restart as administrator",
            "以管理员身份重启",
            "以系統管理員身分重新啟動",
            "Перезапустить от администратора",
        ],
    ),
    (
        "btn.update_all",
        ["Update all", "全部更新", "全部更新", "Обновить все"],
    ),
    (
        "btn.view_all",
        [
            "View all {0}",
            "查看全部 {0} 个",
            "檢視全部 {0} 個",
            "Показать все ({0})",
        ],
    ),
    (
        "tip.restart_core",
        [
            "Restart the core",
            "重启内核",
            "重新啟動核心",
            "Перезапустить ядро",
        ],
    ),
    (
        "auto.quickest",
        [
            "Quickest response",
            "响应最快",
            "回應最快",
            "Быстрый отклик",
        ],
    ),
    (
        "auto.steady",
        ["Stay steady", "稳定优先", "穩定優先", "Стабильность"],
    ),
    (
        "auto.ordered",
        [
            "List order",
            "按列表顺序",
            "按列表順序",
            "По порядку списка",
        ],
    ),
    (
        "auto.bandwidth",
        ["Most bandwidth", "带宽优先", "頻寬優先", "Макс. скорость"],
    ),
    (
        "auto.region_any",
        ["All regions", "全部地区", "全部地區", "Все регионы"],
    ),
    (
        "auto.exclude_short",
        ["Exclude", "排除", "排除", "Исключить"],
    ),
    (
        "auto.exclude",
        [
            "Exclude from auto selection in this group",
            "从本组自动选择中排除",
            "從此群組的自動選擇中排除",
            "Исключить из автовыбора в этой группе",
        ],
    ),
    (
        "auto.include",
        [
            "Include in auto selection again",
            "恢复参与本组自动选择",
            "恢復參與此群組的自動選擇",
            "Вернуть в автовыбор",
        ],
    ),
    (
        "auto.excluded",
        ["Excluded", "已排除", "已排除", "Исключён"],
    ),
    (
        "auto.last",
        [
            "Keep at least one node available for auto selection.",
            "请至少保留一个节点参与自动选择。",
            "請至少保留一個節點參與自動選擇。",
            "Оставьте хотя бы один узел для автовыбора.",
        ],
    ),
    (
        "auto.quickest_hint",
        [
            "Uses the node that answers quickest and moves when another is clearly quicker. Open connections are never cut.",
            "使用响应最快的节点，有明显更快的节点时切换。已建立的连接不会被中断。",
            "使用回應最快的節點，有明顯更快的節點時切換。已建立的連線不會被中斷。",
            "Узел с самым быстрым откликом; переключается, когда другой заметно быстрее. Открытые соединения не обрываются.",
        ],
    ),
    (
        "auto.steady_hint",
        [
            "Starts on the quickest node and stays there unless it fails or falls far behind — fewer switches, steadier sessions.",
            "先选最快的节点，之后除非失效或明显变慢否则不切换——切换更少，会话更稳定。",
            "先選最快的節點，之後除非失效或明顯變慢否則不切換——切換更少，工作階段更穩定。",
            "Начинает с самого быстрого узла и остаётся на нём, пока он работает и не отстаёт сильно — меньше переключений.",
        ],
    ),
    (
        "auto.ordered_hint",
        [
            "Uses the first working node in list order and moves down the list only when it fails; returns once it recovers.",
            "按列表顺序使用第一个可用节点，失效时才依次往下切换，恢复后切回。",
            "按列表順序使用第一個可用節點，失效時才依次往下切換，恢復後切回。",
            "Первый рабочий узел по порядку списка; переходит ниже только при сбое и возвращается после восстановления.",
        ],
    ),
    (
        "auto.bandwidth_hint",
        [
            "Speed-tests the three quickest nodes every 6 hours (about 25 MB) and uses the fastest download; checks it every 2 minutes.",
            "每 6 小时对最快的 3 个节点测速（约 25 MB），使用下载最快的节点；每 2 分钟检查一次是否可用。",
            "每 6 小時對最快的 3 個節點測速（約 25 MB），使用下載最快的節點；每 2 分鐘檢查一次是否可用。",
            "Каждые 6 часов измеряет скорость трёх самых быстрых узлов (~25 МБ) и берёт самый быстрый; проверка каждые 2 минуты.",
        ],
    ),
    (
        "dash.now_using",
        ["Now using", "当前节点", "目前節點", "Сейчас используется"],
    ),
    ("btn.change_node", ["Change", "切换", "切換", "Сменить"]),
    (
        "btn.real_latency",
        ["Real latency", "真实延迟", "真實延遲", "Реальная задержка"],
    ),
    (
        "tip.url_latency",
        [
            "Latency through the core's URL test, all nodes at once",
            "通过内核 URL 测试测量延迟，所有节点同时进行",
            "透過核心 URL 測試測量延遲，所有節點同時進行",
            "Задержка по URL-тесту ядра, все узлы сразу",
        ],
    ),
    (
        "tip.real_latency",
        [
            "A fresh HTTPS connection through each node shown, one at a time — what an app actually waits for",
            "逐个通过所显示节点建立全新 HTTPS 连接——应用实际等待的时间",
            "逐一透過所顯示節點建立全新 HTTPS 連線——應用實際等待的時間",
            "Новое HTTPS-соединение через каждый показанный узел по очереди — то, чего на деле ждёт приложение",
        ],
    ),
    (
        "tip.chip_latency",
        [
            "Latency (URL test) — click to test",
            "延迟（URL 测试）——点击测试",
            "延遲（URL 測試）——點擊測試",
            "Задержка (URL-тест) — нажмите для проверки",
        ],
    ),
    (
        "tip.chip_real",
        [
            "Real latency (fresh connection) — click to test",
            "真实延迟（全新连接）——点击测试",
            "真實延遲（全新連線）——點擊測試",
            "Реальная задержка (новое соединение) — нажмите для проверки",
        ],
    ),
    (
        "btn.speed_test",
        ["Speed test", "测速", "測速", "Тест скорости"],
    ),
    (
        "btn.test_latency",
        ["Test latency", "测试延迟", "測試延遲", "Проверить задержку"],
    ),
    ("btn.paste", ["Paste", "粘贴", "貼上", "Вставить"]),
    ("btn.add", ["Add", "添加", "新增", "Добавить"]),
    ("btn.cancel", ["Cancel", "取消", "取消", "Отмена"]),
    ("btn.delete", ["Delete", "删除", "刪除", "Удалить"]),
    ("btn.save", ["Save", "保存", "儲存", "Сохранить"]),
    (
        "btn.close_all",
        ["Close all", "全部断开", "全部中斷", "Закрыть все"],
    ),
    ("btn.follow", ["Follow", "跟随", "跟隨", "Следить"]),
    (
        "btn.record_stop",
        [
            "Stop recording",
            "停止记录",
            "停止記錄",
            "Остановить запись",
        ],
    ),
    (
        "btn.record_start",
        ["Start recording", "开始记录", "開始記錄", "Начать запись"],
    ),
    ("btn.open", ["Open", "打开", "開啟", "Открыть"]),
    (
        "btn.check_updates",
        [
            "Check for updates",
            "检查更新",
            "檢查更新",
            "Проверить обновления",
        ],
    ),
    (
        "btn.update_to",
        [
            "Update to {0}",
            "更新到 {0}",
            "更新至 {0}",
            "Обновить до {0}",
        ],
    ),
    (
        "btn.reinstall",
        [
            "Reinstall latest",
            "重新安装最新版",
            "重新安裝最新版",
            "Переустановить",
        ],
    ),
    (
        "btn.download_latest",
        [
            "Download latest",
            "下载最新版",
            "下載最新版",
            "Скачать последнюю",
        ],
    ),
    (
        "btn.copy_json",
        ["Copy JSON", "复制 JSON", "複製 JSON", "Копировать JSON"],
    ),
    (
        "btn.apply_rules",
        ["Apply rules", "应用规则", "套用規則", "Применить"],
    ),
    (
        "btn.import_acl",
        [
            "Import ACL4SSR",
            "导入 ACL4SSR",
            "匯入 ACL4SSR",
            "Импорт ACL4SSR",
        ],
    ),
    (
        "btn.add_ruleset",
        ["Add rule-set", "添加规则集", "新增規則集", "Добавить набор"],
    ),
    ("btn.import", ["Import", "导入", "匯入", "Импорт"]),
    ("btn.select", ["Select", "选择", "選取", "Выбрать"]),
    (
        "btn.select_all",
        ["Select all", "全选", "全選", "Выбрать все"],
    ),
    (
        "btn.select_none",
        ["Clear selection", "取消全选", "取消全選", "Снять выбор"],
    ),
    ("btn.enable", ["Enable", "启用", "啟用", "Включить"]),
    ("btn.disable", ["Disable", "停用", "停用", "Отключить"]),
    ("btn.update", ["Update", "更新", "更新", "Обновить"]),
    ("btn.done", ["Done", "完成", "完成", "Готово"]),
    (
        "bulk.selected",
        ["{0} selected", "已选 {0} 项", "已選 {0} 項", "Выбрано: {0}"],
    ),
    (
        "bulk.delete_title",
        [
            "Delete the selected items?",
            "删除所选项目？",
            "刪除所選項目？",
            "Удалить выбранное?",
        ],
    ),
    (
        "bulk.delete_body",
        [
            "{0} items will be removed.",
            "将移除 {0} 个项目。",
            "將移除 {0} 個項目。",
            "Будет удалено элементов: {0}.",
        ],
    ),
    ("btn.browse", ["Browse…", "浏览…", "瀏覽…", "Обзор…"]),
    // Tooltips
    ("tip.enabled", ["Enabled", "启用", "啟用", "Включено"]),
    (
        "tip.copy_url",
        ["Copy URL", "复制链接", "複製連結", "Копировать ссылку"],
    ),
    (
        "tip.update_now",
        ["Update now", "立即更新", "立即更新", "Обновить сейчас"],
    ),
    ("tip.edit", ["Edit", "编辑", "編輯", "Изменить"]),
    ("tip.delete", ["Delete", "删除", "刪除", "Удалить"]),
    ("tip.move_up", ["Move up", "上移", "上移", "Выше"]),
    ("tip.move_down", ["Move down", "下移", "下移", "Ниже"]),
    (
        "tip.paste",
        [
            "Add from a link or content on the clipboard",
            "从剪贴板中的链接或内容添加",
            "從剪貼簿中的連結或內容新增",
            "Добавить ссылку или текст из буфера обмена",
        ],
    ),
    ("tip.clear", ["Clear", "清空", "清除", "Очистить"]),
    (
        "geo.from_name",
        [
            "Location from the node name",
            "位置来自节点名称",
            "位置來自節點名稱",
            "Расположение по названию узла",
        ],
    ),
    (
        "geo.from_exit",
        [
            "Exit IP {0}, checked through this node",
            "出口 IP {0}（通过该节点检测）",
            "出口 IP {0}（透過該節點檢測）",
            "Выходной IP {0}, проверен через этот узел",
        ],
    ),
    (
        "geo.from_ip",
        [
            "Location of server IP {0}",
            "服务器 IP {0} 的位置",
            "伺服器 IP {0} 的位置",
            "Расположение IP сервера {0}",
        ],
    ),
    (
        "tip.record",
        [
            "Keep new log lines in memory. Turn off to save memory; the setting is remembered.",
            "在内存中保留新的日志。关闭可节省内存，设置会被记住。",
            "在記憶體中保留新的日誌。關閉可節省記憶體，設定會被記住。",
            "Хранить новые строки журнала в памяти. Отключите для экономии памяти; настройка сохраняется.",
        ],
    ),
    (
        "tip.open_folder",
        [
            "Open data folder",
            "打开数据目录",
            "開啟資料夾",
            "Открыть папку данных",
        ],
    ),
    (
        "tip.speed_test",
        [
            "Download speed and real latency of the nodes shown, one at a time (up to 20 MB each)",
            "逐个测试所显示节点的下载速度和真实延迟（每个最多 20 MB）",
            "逐一測試所顯示節點的下載速度和真實延遲（每個最多 20 MB）",
            "Скорость загрузки и реальная задержка показанных узлов по очереди (до 20 МБ на узел)",
        ],
    ),
    (
        "tip.speed_one",
        [
            "Test speed and real latency",
            "测试速度和真实延迟",
            "測試速度和真實延遲",
            "Проверить скорость и реальную задержку",
        ],
    ),
    (
        "tip.test_one",
        [
            "Click to test latency",
            "点击测试延迟",
            "點擊測試延遲",
            "Нажмите, чтобы проверить задержку",
        ],
    ),
    // Time
    ("time.just_now", ["just now", "刚刚", "剛剛", "только что"]),
    ("time.ago", ["{0} ago", "{0}前", "{0}前", "{0} назад"]),
    ("time.s", ["{0}s", "{0} 秒", "{0} 秒", "{0} с"]),
    ("time.m", ["{0}m", "{0} 分钟", "{0} 分鐘", "{0} мин"]),
    ("time.h", ["{0}h", "{0} 小时", "{0} 小時", "{0} ч"]),
    (
        "time.hm",
        [
            "{0}h {1}m",
            "{0} 小时 {1} 分",
            "{0} 小時 {1} 分",
            "{0} ч {1} мин",
        ],
    ),
    ("time.d", ["{0}d", "{0} 天", "{0} 天", "{0} д"]),
    ("time.manual", ["manual", "手动", "手動", "вручную"]),
    // Proxies
    (
        "proxies.not_connected",
        ["Not connected", "未连接", "未連線", "Нет подключения"],
    ),
    (
        "proxies.not_connected_hint",
        [
            "Connect to choose nodes, compare latency and switch groups.",
            "连接后即可选择节点、测试延迟和切换分组。",
            "連線後即可選擇節點、測試延遲及切換群組。",
            "Подключитесь, чтобы выбирать узлы, сравнивать задержку и переключать группы.",
        ],
    ),
    (
        "proxies.loading",
        [
            "Loading groups…",
            "正在加载分组…",
            "正在載入群組…",
            "Загрузка групп…",
        ],
    ),
    (
        "proxies.filter",
        ["Filter nodes", "筛选节点", "篩選節點", "Фильтр узлов"],
    ),
    (
        "proxies.subtitle",
        [
            "{0} groups · {1} mode",
            "{0} 个分组 · {1}模式",
            "{0} 個群組 · {1}模式",
            "Групп: {0} · режим «{1}»",
        ],
    ),
    (
        "proxies.selector",
        ["Manual selection", "手动选择", "手動選擇", "Ручной выбор"],
    ),
    (
        "proxies.urltest",
        [
            "Auto select (lowest latency)",
            "自动选择（延迟最低）",
            "自動選擇（延遲最低）",
            "Автовыбор (мин. задержка)",
        ],
    ),
    (
        "proxies.current",
        ["current: {0}", "当前：{0}", "目前：{0}", "текущий: {0}"],
    ),
    ("proxies.group", ["group", "分组", "群組", "группа"]),
    ("group.proxy", ["Proxy", "节点选择", "節點選擇", "Прокси"]),
    ("group.auto", ["Auto", "自动选择", "自動選擇", "Авто"]),
    ("group.direct", ["Direct", "直连", "直連", "Напрямую"]),
    ("latency.timeout", ["timeout", "超时", "逾時", "тайм-аут"]),
    // Subscriptions
    (
        "subs.subtitle",
        [
            "{0} subscriptions · {1} nodes",
            "{0} 个订阅 · {1} 个节点",
            "{0} 個訂閱 · {1} 個節點",
            "Подписок: {0} · узлов: {1}",
        ],
    ),
    (
        "subs.empty_title",
        ["No subscriptions", "没有订阅", "沒有訂閱", "Нет подписок"],
    ),
    (
        "subs.empty_hint",
        [
            "Add a subscription URL from your provider, or paste share links (vmess://, vless://, ss://, trojan://, hy2://, tuic://…), a Clash config or a sing-box config.",
            "添加服务商提供的订阅链接，或粘贴分享链接（vmess://、vless://、ss://、trojan://、hy2://、tuic:// 等）、Clash 配置或 sing-box 配置。",
            "新增服務商提供的訂閱連結，或貼上分享連結（vmess://、vless://、ss://、trojan://、hy2://、tuic:// 等）、Clash 設定或 sing-box 設定。",
            "Добавьте ссылку на подписку от провайдера или вставьте ссылки (vmess://, vless://, ss://, trojan://, hy2://, tuic://…), конфигурацию Clash или sing-box.",
        ],
    ),
    (
        "subs.clipboard_empty",
        [
            "The clipboard is empty",
            "剪贴板为空",
            "剪貼簿是空的",
            "Буфер обмена пуст",
        ],
    ),
    ("subs.local", ["Local", "本地", "本機", "Локальная"]),
    (
        "subs.updating",
        ["Updating…", "正在更新…", "正在更新…", "Обновление…"],
    ),
    (
        "subs.update_failed",
        ["Update failed", "更新失败", "更新失敗", "Ошибка обновления"],
    ),
    (
        "subs.pasted",
        [
            "Imported from pasted content",
            "从粘贴的内容导入",
            "從貼上的內容匯入",
            "Импортировано из вставленного текста",
        ],
    ),
    (
        "subs.untitled",
        ["Untitled", "未命名", "未命名", "Без названия"],
    ),
    (
        "subs.url_copied",
        [
            "URL copied",
            "链接已复制",
            "已複製連結",
            "Ссылка скопирована",
        ],
    ),
    (
        "subs.delete_title",
        [
            "Delete subscription?",
            "删除订阅？",
            "刪除訂閱？",
            "Удалить подписку?",
        ],
    ),
    (
        "subs.delete_body",
        [
            "“{0}” and its nodes will be removed.",
            "将移除“{0}”及其所有节点。",
            "將移除「{0}」及其所有節點。",
            "«{0}» и её узлы будут удалены.",
        ],
    ),
    (
        "meta.nodes",
        ["{0} nodes", "{0} 个节点", "{0} 個節點", "узлов: {0}"],
    ),
    (
        "meta.updated",
        ["updated {0}", "{0}更新", "{0}更新", "обновлено {0}"],
    ),
    (
        "meta.every",
        ["every {0}", "每 {0}", "每 {0}", "каждые {0}"],
    ),
    (
        "meta.due_now",
        ["due now", "即将更新", "即將更新", "обновится сейчас"],
    ),
    (
        "meta.next_in",
        [
            "next in {0}",
            "{0}后更新",
            "{0}後更新",
            "следующее через {0}",
        ],
    ),
    (
        "meta.auto_off",
        [
            "auto update off",
            "自动更新已关闭",
            "自動更新已關閉",
            "автообновление выкл.",
        ],
    ),
    (
        "meta.on_startup",
        ["on startup", "启动时更新", "啟動時更新", "при запуске"],
    ),
    (
        "usage.of",
        [
            "{0} of {1} used",
            "已用 {0} / {1}",
            "已用 {0} / {1}",
            "использовано {0} из {1}",
        ],
    ),
    (
        "usage.used",
        ["{0} used", "已用 {0}", "已用 {0}", "использовано {0}"],
    ),
    (
        "usage.expires",
        [
            "expires {0} ({1})",
            "{0} 到期（{1}）",
            "{0} 到期（{1}）",
            "истекает {0} ({1})",
        ],
    ),
    (
        "usage.left",
        ["{0} left", "剩余 {0}", "剩餘 {0}", "осталось {0}"],
    ),
    ("usage.expired", ["expired", "已过期", "已過期", "истекла"]),
    // Subscription editor
    (
        "editor.edit_title",
        [
            "Edit subscription",
            "编辑订阅",
            "編輯訂閱",
            "Изменить подписку",
        ],
    ),
    (
        "editor.remote",
        ["Remote URL", "远程链接", "遠端連結", "Ссылка"],
    ),
    (
        "editor.paste",
        ["Paste content", "粘贴内容", "貼上內容", "Вставить текст"],
    ),
    ("editor.name", ["Name", "名称", "名稱", "Название"]),
    (
        "editor.name_ph",
        [
            "Optional — taken from the provider when empty",
            "可选，留空则使用服务商提供的名称",
            "選填，留空則使用服務商提供的名稱",
            "Необязательно — возьмётся у провайдера",
        ],
    ),
    (
        "editor.url",
        [
            "Subscription URL",
            "订阅链接",
            "訂閱連結",
            "Ссылка на подписку",
        ],
    ),
    (
        "editor.url_hint",
        [
            "v2ray / Shadowrocket links, Clash and sing-box subscriptions are all supported.",
            "支持 v2ray / Shadowrocket 链接、Clash 和 sing-box 订阅。",
            "支援 v2ray / Shadowrocket 連結、Clash 及 sing-box 訂閱。",
            "Поддерживаются ссылки v2ray / Shadowrocket, подписки Clash и sing-box.",
        ],
    ),
    ("editor.content", ["Content", "内容", "內容", "Содержимое"]),
    (
        "editor.content_ph",
        [
            "Paste share links (one per line), base64, a Clash YAML or a sing-box JSON config",
            "粘贴分享链接（每行一个）、base64、Clash YAML 或 sing-box JSON 配置",
            "貼上分享連結（每行一個）、base64、Clash YAML 或 sing-box JSON 設定",
            "Ссылки (по одной в строке), base64, YAML Clash или JSON sing-box",
        ],
    ),
    (
        "editor.interval",
        [
            "Update every (hours)",
            "更新间隔（小时）",
            "更新間隔（小時）",
            "Интервал (часы)",
        ],
    ),
    (
        "editor.interval_hint",
        [
            "0 disables periodic updates",
            "0 表示不定时更新",
            "0 表示不定時更新",
            "0 — без периодических обновлений",
        ],
    ),
    (
        "editor.via",
        ["Download via", "下载方式", "下載方式", "Загружать через"],
    ),
    (
        "editor.via_hint",
        [
            "Auto tries the proxy first, then direct",
            "自动：先走代理，失败后直连",
            "自動：先走代理，失敗後直連",
            "Авто: сначала прокси, затем напрямую",
        ],
    ),
    ("via.auto", ["Auto", "自动", "自動", "Авто"]),
    ("via.direct", ["Direct", "直连", "直連", "Напрямую"]),
    ("via.proxy", ["Proxy", "代理", "代理", "Через прокси"]),
    (
        "editor.auto_update",
        [
            "Automatic updates",
            "自动更新",
            "自動更新",
            "Автообновление",
        ],
    ),
    (
        "editor.auto_update_desc",
        [
            "Refresh on the interval above, catching up after the app was closed.",
            "按上方间隔更新，应用关闭期间错过的更新会自动补上。",
            "依上方間隔更新，應用程式關閉期間錯過的更新會自動補上。",
            "Обновлять с этим интервалом, догоняя пропущенное, пока приложение было закрыто.",
        ],
    ),
    (
        "editor.update_start",
        [
            "Update on startup",
            "启动时更新",
            "啟動時更新",
            "Обновлять при запуске",
        ],
    ),
    (
        "editor.update_start_desc",
        [
            "Fetch the latest nodes every time BoxPilot starts.",
            "每次启动 BoxPilot 时获取最新节点。",
            "每次啟動 BoxPilot 時取得最新節點。",
            "Получать свежие узлы при каждом запуске BoxPilot.",
        ],
    ),
    (
        "editor.ua",
        ["User-Agent", "User-Agent", "User-Agent", "User-Agent"],
    ),
    (
        "editor.ua_hint",
        [
            "Providers pick the format by User-Agent; leave empty for the default.",
            "服务商会根据 User-Agent 返回不同格式，留空使用默认值。",
            "服務商會依 User-Agent 回傳不同格式，留空使用預設值。",
            "Провайдер выбирает формат по User-Agent; оставьте пустым для значения по умолчанию.",
        ],
    ),
    (
        "editor.ua_ph",
        [
            "Default ({0})",
            "默认（{0}）",
            "預設（{0}）",
            "По умолчанию ({0})",
        ],
    ),
    (
        "editor.include",
        [
            "Include (regex)",
            "保留（正则）",
            "保留（正規表示式）",
            "Оставить (regex)",
        ],
    ),
    (
        "editor.exclude",
        [
            "Exclude (regex)",
            "排除（正则）",
            "排除（正規表示式）",
            "Исключить (regex)",
        ],
    ),
    (
        "editor.err_interval",
        [
            "The update interval must be a number of hours",
            "更新间隔必须是小时数",
            "更新間隔必須是小時數",
            "Интервал должен быть числом часов",
        ],
    ),
    (
        "editor.err_content",
        [
            "Paste some content to import",
            "请粘贴要导入的内容",
            "請貼上要匯入的內容",
            "Вставьте содержимое для импорта",
        ],
    ),
    (
        "editor.err_url",
        [
            "Enter an http(s) subscription URL",
            "请输入 http(s) 订阅链接",
            "請輸入 http(s) 訂閱連結",
            "Введите ссылку http(s)",
        ],
    ),
    // Rules
    (
        "rules.subtitle",
        [
            "{0} rule-sets · matched in order, before the built-in rules",
            "{0} 个规则集 · 按顺序匹配，优先于内置规则",
            "{0} 個規則集 · 依序比對，優先於內建規則",
            "Наборов: {0} · проверяются по порядку, до встроенных правил",
        ],
    ),
    (
        "rules.builtin",
        [
            "Built-in rules",
            "内置规则",
            "內建規則",
            "Встроенные правила",
        ],
    ),
    (
        "rules.bypass_cn",
        [
            "Bypass mainland China",
            "绕过中国大陆",
            "繞過中國大陸",
            "Не проксировать Китай",
        ],
    ),
    (
        "rules.bypass_cn_desc",
        [
            "Send Chinese sites and IPs direct (geosite-cn, geoip-cn).",
            "中国网站和 IP 直连（geosite-cn、geoip-cn）。",
            "中國網站和 IP 直連（geosite-cn、geoip-cn）。",
            "Китайские сайты и IP — напрямую (geosite-cn, geoip-cn).",
        ],
    ),
    (
        "rules.block_ads",
        ["Block ads", "拦截广告", "攔截廣告", "Блокировать рекламу"],
    ),
    (
        "rules.block_ads_desc",
        [
            "Reject geosite-category-ads-all.",
            "拦截 geosite-category-ads-all。",
            "攔截 geosite-category-ads-all。",
            "Блокировать geosite-category-ads-all.",
        ],
    ),
    (
        "rules.via_proxy",
        [
            "Download rule-sets via proxy",
            "通过代理下载规则集",
            "透過代理下載規則集",
            "Загружать наборы через прокси",
        ],
    ),
    (
        "rules.via_proxy_desc",
        [
            "Useful when GitHub is blocked.",
            "适用于无法直连 GitHub 的网络。",
            "適用於無法直連 GitHub 的網路。",
            "Полезно, если GitHub заблокирован.",
        ],
    ),
    (
        "rules.geosite_url",
        ["Geosite URL", "Geosite 地址", "Geosite 網址", "URL geosite"],
    ),
    (
        "rules.geoip_url",
        ["GeoIP URL", "GeoIP 地址", "GeoIP 網址", "URL GeoIP"],
    ),
    (
        "rules.template_desc",
        [
            "Template, {name} is replaced.",
            "模板，{name} 会被替换。",
            "範本，{name} 會被替換。",
            "Шаблон, {name} подставляется.",
        ],
    ),
    (
        "rules.sets",
        ["Rule-sets", "规则集", "規則集", "Наборы правил"],
    ),
    (
        "rules.empty_title",
        [
            "No rule-sets",
            "没有规则集",
            "沒有規則集",
            "Нет наборов правил",
        ],
    ),
    (
        "rules.empty_hint",
        [
            "Import sing-box .srs / .json rule-sets, Clash rule providers or ACL4SSR lists, and choose where matching traffic goes.",
            "导入 sing-box .srs / .json 规则集、Clash 规则集或 ACL4SSR 列表，并指定匹配流量的去向。",
            "匯入 sing-box .srs / .json 規則集、Clash 規則集或 ACL4SSR 清單，並指定符合流量的去向。",
            "Импортируйте наборы sing-box .srs / .json, провайдеры правил Clash или списки ACL4SSR и укажите, куда направлять трафик.",
        ],
    ),
    (
        "rules.count",
        ["{0} rules", "{0} 条规则", "{0} 條規則", "правил: {0}"],
    ),
    (
        "rules.delete_title",
        [
            "Delete rule-set?",
            "删除规则集？",
            "刪除規則集？",
            "Удалить набор правил?",
        ],
    ),
    (
        "rules.delete_body",
        [
            "“{0}” will be removed.",
            "将移除“{0}”。",
            "將移除「{0}」。",
            "«{0}» будет удалён.",
        ],
    ),
    (
        "rules.edit_title",
        [
            "Edit rule-set",
            "编辑规则集",
            "編輯規則集",
            "Изменить набор",
        ],
    ),
    ("rules.source", ["Source", "来源", "來源", "Источник"]),
    (
        "rules.source_hint",
        [
            "URL or local file (.srs, .json, .list, .yaml, .txt)",
            "链接或本地文件（.srs、.json、.list、.yaml、.txt）",
            "連結或本機檔案（.srs、.json、.list、.yaml、.txt）",
            "Ссылка или локальный файл (.srs, .json, .list, .yaml, .txt)",
        ],
    ),
    ("rules.format", ["Format", "格式", "格式", "Формат"]),
    (
        "rules.target",
        ["Action", "处理方式", "處理方式", "Действие"],
    ),
    (
        "rules.target_hint",
        [
            "Where matching traffic goes",
            "匹配流量的去向",
            "符合流量的去向",
            "Куда направлять совпадения",
        ],
    ),
    (
        "rules.err_source",
        [
            "Enter a URL or an existing file",
            "请输入链接或已存在的文件路径",
            "請輸入連結或已存在的檔案路徑",
            "Укажите ссылку или существующий файл",
        ],
    ),
    (
        "rules.format_auto",
        ["Auto detect", "自动识别", "自動識別", "Автоопределение"],
    ),
    ("target.proxy", ["Proxy", "代理", "代理", "Прокси"]),
    ("target.direct", ["Direct", "直连", "直連", "Напрямую"]),
    ("target.reject", ["Reject", "拦截", "攔截", "Блокировать"]),
    (
        "acl.title",
        [
            "Import ACL4SSR / subconverter config",
            "导入 ACL4SSR / subconverter 配置",
            "匯入 ACL4SSR / subconverter 設定",
            "Импорт конфигурации ACL4SSR / subconverter",
        ],
    ),
    (
        "acl.desc",
        [
            "Paste the URL of an .ini config, or its content. Each ruleset= line becomes a rule-set; groups that start with DIRECT or REJECT keep that action, the rest go through the proxy.",
            "粘贴 .ini 配置的链接或内容。每行 ruleset= 会成为一个规则集；以 DIRECT 或 REJECT 开头的分组保持对应动作，其余走代理。",
            "貼上 .ini 設定的連結或內容。每行 ruleset= 會成為一個規則集；以 DIRECT 或 REJECT 開頭的群組保留對應動作，其餘走代理。",
            "Вставьте ссылку на .ini или его текст. Каждая строка ruleset= станет набором; группы, начинающиеся с DIRECT или REJECT, сохраняют действие, остальное — через прокси.",
        ],
    ),
    (
        "acl.preset",
        [
            "Use ACL4SSR Online Full",
            "使用 ACL4SSR 在线完整版",
            "使用 ACL4SSR 線上完整版",
            "ACL4SSR Online Full",
        ],
    ),
    (
        "acl.imported",
        [
            "Imported {0} rule-sets",
            "已导入 {0} 个规则集",
            "已匯入 {0} 個規則集",
            "Импортировано наборов: {0}",
        ],
    ),
    (
        "rules.custom",
        ["Custom rules", "自定义规则", "自訂規則", "Свои правила"],
    ),
    (
        "rules.custom_help",
        [
            "One per line: TYPE,VALUE,TARGET. Types: DOMAIN, DOMAIN-SUFFIX, DOMAIN-KEYWORD, DOMAIN-REGEX, IP-CIDR, SRC-IP-CIDR, PROCESS-NAME, PROCESS-PATH, DST-PORT, NETWORK, GEOSITE, GEOIP, RULE-SET (URL). TARGET: proxy, direct, reject or a group/node name. Use | for several values.",
            "每行一条：类型,值,目标。类型：DOMAIN、DOMAIN-SUFFIX、DOMAIN-KEYWORD、DOMAIN-REGEX、IP-CIDR、SRC-IP-CIDR、PROCESS-NAME、PROCESS-PATH、DST-PORT、NETWORK、GEOSITE、GEOIP、RULE-SET（链接）。目标：proxy、direct、reject 或分组/节点名称。多个值用 | 分隔。",
            "每行一條：類型,值,目標。類型：DOMAIN、DOMAIN-SUFFIX、DOMAIN-KEYWORD、DOMAIN-REGEX、IP-CIDR、SRC-IP-CIDR、PROCESS-NAME、PROCESS-PATH、DST-PORT、NETWORK、GEOSITE、GEOIP、RULE-SET（連結）。目標：proxy、direct、reject 或群組/節點名稱。多個值以 | 分隔。",
            "По одному в строке: ТИП,ЗНАЧЕНИЕ,ЦЕЛЬ. Типы: DOMAIN, DOMAIN-SUFFIX, DOMAIN-KEYWORD, DOMAIN-REGEX, IP-CIDR, SRC-IP-CIDR, PROCESS-NAME, PROCESS-PATH, DST-PORT, NETWORK, GEOSITE, GEOIP, RULE-SET (ссылка). ЦЕЛЬ: proxy, direct, reject или имя группы/узла. Несколько значений — через |.",
        ],
    ),
    (
        "rules.applied",
        [
            "Rules applied",
            "规则已应用",
            "已套用規則",
            "Правила применены",
        ],
    ),
    // Connections
    (
        "conn.filter",
        [
            "Filter host, process, rule…",
            "筛选主机、进程、规则…",
            "篩選主機、程序、規則…",
            "Фильтр: хост, процесс, правило…",
        ],
    ),
    (
        "conn.subtitle",
        [
            "{0} active · ↑ {1}  ↓ {2} total",
            "{0} 个活动连接 · 总计 ↑ {1}  ↓ {2}",
            "{0} 個活動連線 · 總計 ↑ {1}  ↓ {2}",
            "Активных: {0} · всего ↑ {1}  ↓ {2}",
        ],
    ),
    (
        "conn.offline_hint",
        [
            "Active connections appear here while the core is running.",
            "内核运行时，活动连接会显示在这里。",
            "核心執行時，活動連線會顯示在這裡。",
            "Активные соединения появятся здесь, когда ядро запущено.",
        ],
    ),
    (
        "conn.none",
        ["No connections", "没有连接", "沒有連線", "Нет соединений"],
    ),
    (
        "conn.none_hint",
        [
            "Nothing is going through the proxy right now.",
            "当前没有流量经过代理。",
            "目前沒有流量經過代理。",
            "Сейчас через прокси ничего не идёт.",
        ],
    ),
    ("col.host", ["Host", "主机", "主機", "Хост"]),
    ("col.process", ["Process", "进程", "程序", "Процесс"]),
    ("col.rule", ["Rule", "规则", "規則", "Правило"]),
    ("col.outbound", ["Outbound", "出站", "出站", "Выход"]),
    ("col.net", ["Net", "网络", "網路", "Сеть"]),
    ("col.down", ["↓ Speed", "↓ 速度", "↓ 速度", "↓ Скор."]),
    ("col.up", ["↑ Speed", "↑ 速度", "↑ 速度", "↑ Скор."]),
    ("col.time", ["Time", "时长", "時長", "Время"]),
    // Logs
    (
        "logs.search",
        ["Search logs", "搜索日志", "搜尋日誌", "Поиск в журнале"],
    ),
    (
        "logs.subtitle",
        ["{0} lines", "{0} 行", "{0} 行", "строк: {0}"],
    ),
    (
        "logs.stopped",
        [
            "recording stopped",
            "已停止记录",
            "已停止記錄",
            "запись остановлена",
        ],
    ),
    (
        "logs.empty",
        ["No logs yet", "暂无日志", "尚無日誌", "Журнал пуст"],
    ),
    (
        "logs.empty_hint",
        [
            "Core and app messages show up here.",
            "内核和应用的消息会显示在这里。",
            "核心及應用程式的訊息會顯示在這裡。",
            "Здесь появятся сообщения ядра и приложения.",
        ],
    ),
    // Connections: right-click menu
    (
        "conn.always_direct",
        [
            "Always go direct",
            "始终直连",
            "一律直連",
            "Всегда напрямую",
        ],
    ),
    (
        "conn.always_proxy",
        [
            "Always use the proxy",
            "始终走代理",
            "一律走代理",
            "Всегда через прокси",
        ],
    ),
    (
        "conn.always_block",
        ["Always block", "始终拦截", "一律封鎖", "Всегда блокировать"],
    ),
    (
        "conn.match_site",
        [
            "{0} and its subdomains",
            "{0} 及其子域名",
            "{0} 及其子網域",
            "{0} и поддомены",
        ],
    ),
    (
        "conn.match_host",
        ["{0} only", "仅 {0}", "僅 {0}", "только {0}"],
    ),
    (
        "conn.match_ip",
        ["Address {0}", "地址 {0}", "位址 {0}", "Адрес {0}"],
    ),
    (
        "conn.match_process",
        ["App {0}", "应用 {0}", "應用程式 {0}", "Приложение {0}"],
    ),
    (
        "conn.rule_added",
        [
            "Added to custom rules: {0}",
            "已添加到自定义规则：{0}",
            "已新增到自訂規則：{0}",
            "Добавлено в свои правила: {0}",
        ],
    ),
    (
        "conn.rule_exists",
        [
            "That rule is already in your custom rules",
            "自定义规则中已有这条规则",
            "自訂規則中已有這條規則",
            "Такое правило уже есть",
        ],
    ),
    (
        "conn.copy_address",
        ["Copy address", "复制地址", "複製位址", "Копировать адрес"],
    ),
    (
        "conn.copied",
        [
            "Address copied",
            "地址已复制",
            "已複製位址",
            "Адрес скопирован",
        ],
    ),
    (
        "conn.close",
        [
            "Close connection",
            "关闭连接",
            "關閉連線",
            "Закрыть соединение",
        ],
    ),
    // Custom rules file
    (
        "rules.custom_file",
        [
            "Saved in CustomRule.list in the data folder. Saves from any editor apply by themselves.",
            "保存在数据文件夹的 CustomRule.list 中，用任何编辑器保存后都会自动生效。",
            "儲存在資料夾的 CustomRule.list 中，用任何編輯器儲存後都會自動套用。",
            "Хранится в CustomRule.list в папке данных. Сохранения из любого редактора применяются сами.",
        ],
    ),
    (
        "btn.edit_file",
        ["Edit file", "编辑文件", "編輯檔案", "Изменить файл"],
    ),
    (
        "tip.edit_custom_file",
        [
            "Open CustomRule.list in your text editor",
            "在文本编辑器中打开 CustomRule.list",
            "在文字編輯器中開啟 CustomRule.list",
            "Открыть CustomRule.list в текстовом редакторе",
        ],
    ),
    (
        "logs.copied",
        [
            "Log line copied",
            "已复制日志行",
            "已複製日誌行",
            "Строка журнала скопирована",
        ],
    ),
    ("btn.copy", ["Copy", "复制", "複製", "Копировать"]),
    ("btn.close", ["Close", "关闭", "關閉", "Закрыть"]),
    // Settings
    (
        "settings.subtitle",
        [
            "Changes apply immediately; the core reloads when needed",
            "更改立即生效，必要时自动重载内核",
            "變更立即生效，必要時自動重新載入核心",
            "Изменения применяются сразу; ядро перезапускается при необходимости",
        ],
    ),
    ("set.general", ["General", "常规", "一般", "Общие"]),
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
            "Start elevated so TUN works; launch at login uses a scheduled task without UAC",
            "始终以管理员权限启动以支持 TUN，开机启动改用计划任务免 UAC 确认",
            "一律以系統管理員權限啟動以支援 TUN，開機啟動改用排程工作免 UAC 確認",
            "Запуск с повышенными правами для TUN; автозапуск через планировщик без UAC",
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
        "set.block_quic",
        ["Block QUIC", "阻止 QUIC", "封鎖 QUIC", "Блокировать QUIC"],
    ),
    (
        "set.block_quic_desc",
        [
            "Reject HTTP/3 so apps fall back to TCP when a node handles UDP poorly",
            "拒绝 HTTP/3 使应用回退至 TCP，节点 UDP 表现不佳时可改善体验",
            "拒絕 HTTP/3 使應用回退至 TCP，節點 UDP 表現不佳時可改善體驗",
            "Отклонять HTTP/3 для перехода на TCP, если узел плохо работает с UDP",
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
        "set.close_tray_desc",
        [
            "Keep running in the system tray when the window closes",
            "关闭窗口后继续在托盘运行",
            "關閉視窗後繼續於系統匣執行",
            "Продолжать работу в трее после закрытия окна",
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
        "set.mica_desc",
        [
            "Enable translucent backdrop behind the window",
            "开启窗口背景半透明材质效果",
            "開啟視窗背景半透明材質效果",
            "Полупрозрачный фон позади окна",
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
    ("btn.reset", ["Reset…", "重置…", "重設…", "Сбросить…"]),
    (
        "btn.reset_restart",
        [
            "Reset and restart",
            "重置并重启",
            "重設並重新啟動",
            "Сбросить и перезапустить",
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
    (
        "reset.body",
        [
            "The core stops, the system proxy is restored, the ticked data is deleted and BoxPilot restarts. This cannot be undone.",
            "内核将停止、系统代理将恢复，勾选的数据会被删除，然后 BoxPilot 重启。此操作无法撤销。",
            "核心將停止、系統代理將恢復，勾選的資料會被刪除，然後 BoxPilot 重新啟動。此操作無法復原。",
            "Ядро остановится, системный прокси восстановится, отмеченные данные удалятся, и BoxPilot перезапустится. Это нельзя отменить.",
        ],
    ),
    ("reset.settings", ["Settings", "设置", "設定", "Настройки"]),
    (
        "reset.settings_desc",
        [
            "Every option, including ports, DNS, custom rules, appearance and start at login.",
            "所有选项，包括端口、DNS、自定义规则、外观和开机启动。",
            "所有選項，包括連接埠、DNS、自訂規則、外觀和開機啟動。",
            "Все параметры: порты, DNS, свои правила, внешний вид и автозапуск.",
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
            "Rule-sets added from URLs, files or ACL4SSR.",
            "从网址、文件或 ACL4SSR 添加的规则集。",
            "從網址、檔案或 ACL4SSR 加入的規則集。",
            "Наборы из ссылок, файлов или ACL4SSR.",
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
        "set.accent",
        ["Theme colour", "主题色", "主題色", "Цвет темы"],
    ),
    (
        "set.accent_desc",
        [
            "Accent for buttons, switches and selections; System follows your OS",
            "用于按钮、开关与选中状态，跟随系统将同步系统强调色",
            "用於按鈕、開關與選取狀態，跟隨系統將同步系統強調色",
            "Цвет кнопок, переключателей и выделения; «Системный» — акцент ОС",
        ],
    ),
    (
        "accent.system",
        [
            "System accent colour",
            "系统强调色",
            "系統強調色",
            "Системный акцент",
        ],
    ),
    ("accent.blue", ["Blue", "蓝", "藍", "Синий"]),
    ("accent.teal", ["Teal", "青", "青", "Бирюзовый"]),
    ("accent.green", ["Green", "绿", "綠", "Зелёный"]),
    ("accent.violet", ["Violet", "紫", "紫", "Фиолетовый"]),
    ("accent.pink", ["Pink", "粉", "粉", "Розовый"]),
    ("accent.orange", ["Orange", "橙", "橙", "Оранжевый"]),
    ("accent.graphite", ["Graphite", "石墨", "石墨", "Графит"]),
    ("set.backdrop", ["Material", "材质", "材質", "Материал"]),
    (
        "set.backdrop_desc",
        [
            "Mica tints from wallpaper · Acrylic blurs behind · Frosted renders smooth glass",
            "云母随壁纸柔和着色 · 亚克力为系统磨砂 · 雾透为清透柔和玻璃",
            "雲母隨桌布柔和著色 · 壓克力為系統磨砂 · 霧透為清透柔和玻璃",
            "Mica — оттенок обоев · Acrylic — системное размытие · Матовое — мягкое стекло",
        ],
    ),
    ("backdrop.mica", ["Mica", "云母", "雲母", "Mica"]),
    (
        "backdrop.mica_alt",
        ["Mica Alt", "云母 (浓)", "雲母 (濃)", "Mica Alt"],
    ),
    (
        "backdrop.acrylic",
        ["Acrylic", "亚克力", "壓克力", "Acrylic"],
    ),
    ("backdrop.frosted", ["Frosted", "雾透", "霧透", "Матовое"]),
    (
        "set.transparency",
        ["Transparency", "透明度", "透明度", "Прозрачность"],
    ),
    (
        "set.transparency_desc",
        [
            "Controls how much background shows through the window and cards",
            "调节窗口与卡片透出背景的程度",
            "調整視窗與卡片透出背景的程度",
            "Степень просвечивания фона сквозь окно и карточки",
        ],
    ),
    ("trans.solid", ["Solid", "实底", "實底", "Плотный"]),
    ("trans.subtle", ["Subtle", "微透", "微透", "Лёгкий"]),
    ("trans.balanced", ["Balanced", "适中", "適中", "Средний"]),
    ("trans.clear", ["Clear", "通透", "通透", "Прозрачный"]),
    ("trans.ultra", ["Ultra", "极透", "極透", "Максимум"]),
    ("win.minimize", ["Minimize", "最小化", "最小化", "Свернуть"]),
    (
        "win.maximize",
        ["Maximize", "最大化", "最大化", "Развернуть"],
    ),
    ("win.restore", ["Restore", "还原", "還原", "Восстановить"]),
    ("win.close", ["Close", "关闭", "關閉", "Закрыть"]),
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
        "set.scale_desc",
        [
            "Scale interface text and controls; System follows OS text size",
            "缩放界面文字与控件，跟随系统将同步系统文字大小",
            "縮放介面文字與控制項，跟隨系統將同步系統文字大小",
            "Масштаб текста и элементов; «Системный» следует за ОС",
        ],
    ),
    (
        "scale.system",
        [
            "System ({0}%)",
            "跟随系统 ({0}%)",
            "跟隨系統 ({0}%)",
            "Системный ({0}%)",
        ],
    ),
    ("set.graphics", ["Graphics", "图形", "圖形", "Графика"]),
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
    ("gpu.auto", ["Automatic", "自动", "自動", "Автоматически"]),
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
        "gpu.perf",
        [
            "High performance (discrete GPU)",
            "高性能 (独立显卡)",
            "高效能 (獨立顯示卡)",
            "Высокая производительность (дискретная GPU)",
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
        "gpu.cpu",
        [
            "software (CPU)",
            "软件 (CPU)",
            "軟體 (CPU)",
            "программно (CPU)",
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
    ("set.updates", ["Updates", "更新", "更新", "Обновления"]),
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
        ["Never notify", "从不提醒", "從不提醒", "Не уведомлять"],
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
        "upd.latest",
        [
            "Up to date",
            "已是最新版本",
            "已是最新版本",
            "Установлена последняя версия",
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
        "upd.never",
        [
            "Not checked yet",
            "尚未检查",
            "尚未檢查",
            "Ещё не проверялось",
        ],
    ),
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
        "upd.installed",
        [
            "Version {0} is installed. Restart BoxPilot to finish.",
            "已安装 {0}，重启 BoxPilot 后生效。",
            "已安裝 {0}，重新啟動 BoxPilot 後生效。",
            "Версия {0} установлена. Перезапустите BoxPilot.",
        ],
    ),
    (
        "btn.check_now",
        [
            "Check for updates",
            "检查更新",
            "檢查更新",
            "Проверить обновления",
        ],
    ),
    (
        "btn.update_now",
        ["Update now", "立即更新", "立即更新", "Обновить"],
    ),
    (
        "btn.release_notes",
        ["Release notes", "更新说明", "更新說明", "Что нового"],
    ),
    (
        "btn.restart_apply",
        [
            "Restart to apply",
            "重启以应用",
            "重新啟動以套用",
            "Перезапустить",
        ],
    ),
    ("set.theme", ["Theme", "主题", "主題", "Тема"]),
    (
        "theme.system",
        ["System", "跟随系统", "跟隨系統", "Системная"],
    ),
    ("theme.light", ["Light", "浅色", "淺色", "Светлая"]),
    ("theme.dark", ["Dark", "深色", "深色", "Тёмная"]),
    (
        "lang.system",
        ["System", "跟随系统", "跟隨系統", "Системный"],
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
        "core.checking",
        [
            "Checking for updates…",
            "正在检查更新…",
            "正在檢查更新…",
            "Проверка обновлений…",
        ],
    ),
    (
        "core.available",
        [
            "sing-box {0} is available",
            "sing-box {0} 可用",
            "sing-box {0} 可用",
            "Доступна sing-box {0}",
        ],
    ),
    (
        "core.uptodate",
        [
            "Up to date ({0})",
            "已是最新 ({0})",
            "已是最新 ({0})",
            "Актуальная версия ({0})",
        ],
    ),
    (
        "core.downloading",
        [
            "Downloading {0} / {1}",
            "正在下载 {0} / {1}",
            "正在下載 {0} / {1}",
            "Загрузка {0} / {1}",
        ],
    ),
    (
        "core.installing",
        ["Installing…", "正在安装…", "正在安裝…", "Установка…"],
    ),
    (
        "core.installed",
        ["Installed", "已安装", "已安裝", "Установлено"],
    ),
    (
        "core.not_installed",
        ["Not installed", "未安装", "未安裝", "Не установлено"],
    ),
    (
        "core.not_installed_long",
        [
            "Not installed — download it to start using BoxPilot",
            "未安装，下载后即可使用 BoxPilot",
            "未安裝，下載後即可使用 BoxPilot",
            "Не установлено — скачайте, чтобы начать",
        ],
    ),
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
            "Optional, e.g. https://ghfast.top/",
            "留空直连，如 https://ghfast.top/",
            "留空直連，如 https://ghfast.top/",
            "Необязательно, напр. https://ghfast.top/",
        ],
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
        "set.core_folder",
        ["Core folder", "内核目录", "核心資料夾", "Папка ядра"],
    ),
    ("set.proxy", ["Proxy", "代理", "代理", "Прокси"]),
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
            "Route all system traffic through BoxPilot",
            "接管系统全部网络流量",
            "接管系統全部網路流量",
            "Направлять весь трафик системы через BoxPilot",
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
            "Prevent traffic leaks while TUN is active",
            "防止 TUN 开启时发生流量泄漏",
            "防止 TUN 開啟時發生流量外洩",
            "Предотвращать утечки при работе TUN",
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
            "Keep TUN active while routing accelerators and kernel anti-cheats directly in Rule mode (process + DNS)",
            "保持 TUN 不断联，在规则模式下将主流加速器与内核反作弊的进程及校验域名直连并跳过 FakeIP",
            "保持 TUN 不斷線，在規則模式下將主流加速器與核心反作弊的程序及驗證網域直連並跳過 FakeIP",
            "Сохранять TUN активным, направляя ускорители и античиты напрямую в режиме правил (процессы + DNS)",
        ],
    ),
    (
        "set.game_direct_warn",
        [
            "Strict route is temporarily relaxed and private/CGNAT ranges are excluded from TUN for booster compatibility. This may allow minor DNS or route leaks outside BoxPilot; turning this off restores strict routing automatically.",
            "为兼容进程/分流 TUN 模式加速器，开启后会临时放宽严格路由并排除私有与 CGNAT 网段，可能存在少量 DNS 或路由泄露风险；关闭后将自动恢复原严格路由设置。",
            "為相容程序／分流 TUN 模式加速器，開啟後會暫時放寬嚴格路由並排除私有與 CGNAT 網段，可能存在少量 DNS 或路由外洩風險；關閉後將自動恢復原嚴格路由設定。",
            "Для совместимости с ускорителями строгая маршрутизация временно ослаблена, а частные/CGNAT-сети исключены из TUN. Возможны незначительные утечки DNS или маршрутов; при выключении строгая маршрутизация восстановится автоматически.",
        ],
    ),
    (
        "btn.manage_list",
        ["Edit list", "编辑名单", "編輯名單", "Список"],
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
        "game_direct.builtin",
        [
            "Built-in presets",
            "内置预设（随版本维护）",
            "內建預設（隨版本維護）",
            "Встроенные наборы",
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
        "game_direct.group.battleye",
        ["BattlEye", "BattlEye 反作弊", "BattlEye 反作弊", "BattlEye"],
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
        "game_direct.group.ace",
        [
            "Tencent ACE (Anti-Cheat Expert)",
            "腾讯 ACE 反作弊（三角洲行动、国服网游等）",
            "騰訊 ACE 反作弊",
            "Tencent ACE (Anti-Cheat Expert)",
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
        "game_direct.saved",
        [
            "Game direct list saved",
            "游戏直连名单已保存",
            "遊戲直連名單已儲存",
            "Список прямых маршрутов сохранён",
        ],
    ),
    ("set.mtu", ["MTU", "MTU", "MTU", "MTU"]),
    ("set.dns", ["DNS", "DNS", "DNS", "DNS"]),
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
    ("set.subs", ["Subscriptions", "订阅", "訂閱", "Подписки"]),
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
            "clash.meta gets the most complete config from most providers",
            "多数机场对 clash.meta 返回最完整的配置格式",
            "多數機場對 clash.meta 回傳最完整的設定格式",
            "Для clash.meta большинство провайдеров отдают самый полный формат",
        ],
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
        "set.advanced",
        ["Advanced", "高级", "進階", "Дополнительно"],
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
        "set.test_url",
        [
            "Latency test URL",
            "延迟测试地址",
            "延遲測試網址",
            "URL проверки задержки",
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
            "Periodically measure node latencies so Auto always picks from fresh results",
            "按下方间隔定时测速，保持延迟最新以供自动选优使用",
            "依下方間隔定時測速，保持延遲最新以供自動選優使用",
            "Периодическая проверка задержки для актуального автовыбора",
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
            "Copy the active sing-box JSON configuration",
            "复制当前生成的 sing-box JSON 配置",
            "複製目前產生的 sing-box JSON 設定",
            "Скопировать сгенерированную конфигурацию sing-box",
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
        "set.data_folder",
        ["Data folder", "数据目录", "資料夾", "Папка данных"],
    ),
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
        "err.port",
        [
            "Enter a port between 1 and 65535",
            "请输入 1 到 65535 之间的端口",
            "請輸入 1 到 65535 之間的連接埠",
            "Введите порт от 1 до 65535",
        ],
    ),
    (
        "err.port_api",
        [
            "This port is used by the controller",
            "该端口已被控制器使用",
            "此連接埠已被控制器使用",
            "Этот порт занят контроллером",
        ],
    ),
    (
        "err.port_proxy",
        [
            "This port is used by the proxy",
            "该端口已被代理使用",
            "此連接埠已被代理使用",
            "Этот порт занят прокси",
        ],
    ),
    (
        "err.invalid",
        [
            "Invalid value",
            "无效的值",
            "無效的值",
            "Недопустимое значение",
        ],
    ),
    (
        "err.required",
        [
            "This field is required",
            "此项不能为空",
            "此欄位不可為空",
            "Обязательное поле",
        ],
    ),
    (
        "err.template",
        [
            "The URL must contain {name}",
            "地址必须包含 {name}",
            "網址必須包含 {name}",
            "URL должен содержать {name}",
        ],
    ),
    (
        "err.http_url",
        [
            "Enter an http(s) URL",
            "请输入 http(s) 地址",
            "請輸入 http(s) 網址",
            "Введите URL http(s)",
        ],
    ),
    // Dialogs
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
        "admin.body_tun",
        [
            "TUN mode creates a virtual network adapter, which Windows only allows for administrators. Restart BoxPilot as administrator to enable it.",
            "TUN 模式需要创建虚拟网卡，Windows 只允许管理员执行此操作。请以管理员身份重启 BoxPilot 以启用。",
            "TUN 模式需要建立虛擬網路卡，Windows 只允許系統管理員執行此操作。請以系統管理員身分重新啟動 BoxPilot 以啟用。",
            "Режим TUN создаёт виртуальный сетевой адаптер — Windows разрешает это только администраторам. Перезапустите BoxPilot от имени администратора.",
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
        "admin.body_password",
        [
            "No polkit authentication agent is running to ask for your password, so BoxPilot asks instead. It is passed to sudo once, to let the sing-box core create the TUN interface, and is not stored.",
            "当前没有运行 polkit 认证代理来询问密码，因此由 BoxPilot 代为询问。密码只会交给 sudo 使用一次，用于授权 sing-box 内核创建 TUN 网卡，不会被保存。",
            "目前沒有執行 polkit 驗證代理程式來詢問密碼，因此由 BoxPilot 代為詢問。密碼只會交給 sudo 使用一次，用於授權 sing-box 核心建立 TUN 介面，不會被儲存。",
            "Агент аутентификации polkit не запущен, поэтому пароль запрашивает BoxPilot. Он один раз передаётся sudo, чтобы ядро sing-box могло создать интерфейс TUN, и нигде не сохраняется.",
        ],
    ),
    (
        "admin.password",
        ["Your password", "你的密码", "你的密碼", "Ваш пароль"],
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
    (
        "admin.terminal",
        [
            "Or run this in a terminal, then turn TUN on again:",
            "也可以在终端中运行以下命令，然后重新开启 TUN：",
            "也可以在終端機中執行以下指令，然後重新開啟 TUN：",
            "Или выполните в терминале и снова включите TUN:",
        ],
    ),
    ("btn.grant", ["Grant", "授权", "授權", "Разрешить"]),
    (
        "btn.copy_command",
        ["Copy command", "复制命令", "複製指令", "Копировать команду"],
    ),
    // Tray
    (
        "tray.show",
        [
            "Show BoxPilot",
            "显示 BoxPilot",
            "顯示 BoxPilot",
            "Показать BoxPilot",
        ],
    ),
    ("tray.start", ["Start", "启动", "啟動", "Запустить"]),
    ("tray.stop", ["Stop", "停止", "停止", "Остановить"]),
    ("tray.mode", ["Mode", "模式", "模式", "Режим"]),
    (
        "tray.sysproxy",
        ["System Proxy", "系统代理", "系統代理", "Системный прокси"],
    ),
    (
        "tray.tun",
        ["TUN Mode", "TUN 模式", "TUN 模式", "Режим TUN"],
    ),
    (
        "tray.update_subs",
        [
            "Update Subscriptions",
            "更新订阅",
            "更新訂閱",
            "Обновить подписки",
        ],
    ),
    ("tray.quit", ["Quit", "退出", "結束", "Выход"]),
    // Notices
    (
        "notice.save_failed",
        [
            "Saving failed: {0}",
            "保存失败：{0}",
            "儲存失敗：{0}",
            "Не удалось сохранить: {0}",
        ],
    ),
    (
        "notice.storage_recovery",
        [
            "Read-only until repaired. Close BoxPilot, restore or repair the indicated file, then restart. {0}",
            "受影响的数据已设为只读。请关闭 BoxPilot，恢复或修复下列文件，再重新启动。{0}",
            "受影響的資料已設為唯讀。請關閉 BoxPilot，還原或修復下列檔案，再重新啟動。{0}",
            "Данные доступны только для чтения. Закройте BoxPilot, восстановите указанный файл и перезапустите приложение. {0}",
        ],
    ),
    (
        "notice.state_recovery",
        [
            "Engine state was interrupted. Restart BoxPilot before saving.",
            "引擎状态更新中断，请重启 BoxPilot 后再保存。",
            "引擎狀態更新中斷，請重新啟動 BoxPilot 後再儲存。",
            "Обновление состояния прервано. Перезапустите BoxPilot перед сохранением.",
        ],
    ),
    ("notice.core_exited", ["{0}", "{0}", "{0}", "{0}"]),
    (
        "notice.sysproxy_failed",
        [
            "System proxy: {0}",
            "系统代理：{0}",
            "系統代理：{0}",
            "Системный прокси: {0}",
        ],
    ),
    (
        "notice.tun_dns_failed",
        [
            "TUN DNS: {0}",
            "TUN DNS：{0}",
            "TUN DNS：{0}",
            "DNS для TUN: {0}",
        ],
    ),
    (
        "notice.login_failed",
        [
            "Launch at login: {0}",
            "开机启动：{0}",
            "開機啟動：{0}",
            "Автозапуск: {0}",
        ],
    ),
    (
        "notice.mode_failed",
        [
            "Switching mode failed: {0}",
            "切换模式失败：{0}",
            "切換模式失敗：{0}",
            "Не удалось сменить режим: {0}",
        ],
    ),
    (
        "notice.no_remote_subs",
        [
            "No remote subscriptions to update",
            "没有可更新的远程订阅",
            "沒有可更新的遠端訂閱",
            "Нет удалённых подписок для обновления",
        ],
    ),
    (
        "notice.sub_updated",
        [
            "{0}: {1} nodes",
            "{0}：{1} 个节点",
            "{0}：{1} 個節點",
            "{0}: узлов — {1}",
        ],
    ),
    (
        "notice.sub_failed",
        ["{0}: {1}", "{0}：{1}", "{0}：{1}", "{0}: {1}"],
    ),
    (
        "notice.select_failed",
        [
            "Could not select {0}: {1}",
            "无法选择 {0}：{1}",
            "無法選擇 {0}：{1}",
            "Не удалось выбрать {0}: {1}",
        ],
    ),
    (
        "notice.start_core_first",
        [
            "Connect first to test latency",
            "请先连接再测试延迟",
            "請先連線再測試延遲",
            "Сначала подключитесь, чтобы проверить задержку",
        ],
    ),
    (
        "notice.core_download_failed",
        [
            "Core download failed: {0}",
            "内核下载失败：{0}",
            "核心下載失敗：{0}",
            "Не удалось скачать ядро: {0}",
        ],
    ),
    (
        "notice.core_installed",
        [
            "sing-box {0} installed",
            "sing-box {0} 已安装",
            "sing-box {0} 已安裝",
            "sing-box {0} установлен",
        ],
    ),
    (
        "notice.rules_updated",
        [
            "{0}: {1} rules",
            "{0}：{1} 条规则",
            "{0}：{1} 條規則",
            "{0}: правил — {1}",
        ],
    ),
    (
        "notice.update_available",
        [
            "BoxPilot {0} is available. Open Settings to update.",
            "BoxPilot {0} 已发布，可在设置中更新。",
            "BoxPilot {0} 已發佈，可在設定中更新。",
            "Доступна BoxPilot {0}. Обновите в настройках.",
        ],
    ),
    (
        "notice.update_installed",
        [
            "BoxPilot {0} is installed and takes effect after a restart.",
            "BoxPilot {0} 已安装，重启后生效。",
            "BoxPilot {0} 已安裝，重新啟動後生效。",
            "BoxPilot {0} установлена и заработает после перезапуска.",
        ],
    ),
    (
        "notice.update_latest",
        [
            "BoxPilot is up to date.",
            "BoxPilot 已是最新版本。",
            "BoxPilot 已是最新版本。",
            "Установлена последняя версия BoxPilot.",
        ],
    ),
    (
        "notice.update_failed",
        [
            "Update failed: {0}",
            "更新失败：{0}",
            "更新失敗：{0}",
            "Ошибка обновления: {0}",
        ],
    ),
    (
        "notice.rules_batch",
        [
            "Rule-sets updated: {0} succeeded, {1} failed",
            "规则集已更新：成功 {0} 个，失败 {1} 个",
            "規則集已更新：成功 {0} 個，失敗 {1} 個",
            "Наборы обновлены: успешно {0}, ошибок {1}",
        ],
    ),
    (
        "notice.rules_failed",
        ["{0}: {1}", "{0}：{1}", "{0}：{1}", "{0}: {1}"],
    ),
    // Local nodes and sharing
    (
        "btn.add_node",
        ["Add node", "添加节点", "新增節點", "Добавить узел"],
    ),
    (
        "local.title",
        ["Local nodes", "本地节点", "本機節點", "Локальные узлы"],
    ),
    (
        "local.subtitle",
        [
            "Nodes added one by one from share links",
            "从分享链接逐个添加的节点",
            "從分享連結逐一新增的節點",
            "Узлы, добавленные по ссылкам",
        ],
    ),
    (
        "local.links",
        ["Share links", "分享链接", "分享連結", "Ссылки"],
    ),
    (
        "local.hint",
        [
            "One per line: ss, vmess, vless, trojan, hysteria2, hysteria, tuic, anytls, socks5, http(s), wireguard, ssh. Clash and sing-box node lists work too.",
            "每行一个：ss、vmess、vless、trojan、hysteria2、hysteria、tuic、anytls、socks5、http(s)、wireguard、ssh。也支持 Clash 和 sing-box 节点列表。",
            "每行一個：ss、vmess、vless、trojan、hysteria2、hysteria、tuic、anytls、socks5、http(s)、wireguard、ssh。也支援 Clash 和 sing-box 節點清單。",
            "По одной в строке: ss, vmess, vless, trojan, hysteria2, hysteria, tuic, anytls, socks5, http(s), wireguard, ssh. Подходят и списки узлов Clash и sing-box.",
        ],
    ),
    (
        "local.err_empty",
        [
            "Paste at least one link.",
            "请至少粘贴一个链接。",
            "請至少貼上一個連結。",
            "Вставьте хотя бы одну ссылку.",
        ],
    ),
    (
        "local.added",
        [
            "Added {0} nodes to Local nodes",
            "已添加 {0} 个节点到本地节点",
            "已新增 {0} 個節點到本機節點",
            "Добавлено узлов: {0}",
        ],
    ),
    (
        "local.delete_title",
        ["Delete node?", "删除节点？", "刪除節點？", "Удалить узел?"],
    ),
    (
        "local.delete_body",
        [
            "\"{0}\" will be removed from Local nodes.",
            "将从本地节点中移除“{0}”。",
            "將從本機節點中移除「{0}」。",
            "«{0}» будет удалён из локальных узлов.",
        ],
    ),
    (
        "tip.share",
        [
            "Copy share link",
            "复制分享链接",
            "複製分享連結",
            "Копировать ссылку узла",
        ],
    ),
    (
        "tip.copy_links",
        [
            "Copy node links",
            "复制节点链接",
            "複製節點連結",
            "Копировать ссылки узлов",
        ],
    ),
    (
        "share.copied",
        [
            "Share link copied",
            "分享链接已复制",
            "已複製分享連結",
            "Ссылка скопирована",
        ],
    ),
    (
        "share.copied_n",
        [
            "Copied {0} node links",
            "已复制 {0} 个节点链接",
            "已複製 {0} 個節點連結",
            "Скопировано ссылок: {0}",
        ],
    ),
    (
        "share.skipped",
        [
            " ({0} skipped: no link format)",
            "（跳过 {0} 个：无链接格式）",
            "（略過 {0} 個：無連結格式）",
            " (пропущено {0}: нет формата ссылки)",
        ],
    ),
    (
        "share.none",
        [
            "These nodes have no share-link format",
            "这些节点没有分享链接格式",
            "這些節點沒有分享連結格式",
            "У этих узлов нет формата ссылки",
        ],
    ),
    (
        "share.failed",
        [
            "Can't share",
            "无法分享",
            "無法分享",
            "Не удалось поделиться",
        ],
    ),
    // Rule-set node groups and file editing
    (
        "btn.enable_all",
        ["Enable all", "全部启用", "全部啟用", "Включить все"],
    ),
    (
        "btn.disable_all",
        ["Disable all", "全部停用", "全部停用", "Отключить все"],
    ),
    (
        "rules.own_group",
        [
            "Own node group on the Proxies page",
            "在代理页使用独立节点组",
            "在代理頁使用獨立節點組",
            "Своя группа узлов на странице прокси",
        ],
    ),
    (
        "rules.own_group_on",
        [
            "Own node group: choose its node on the Proxies page",
            "独立节点组：在代理页选择它的节点",
            "獨立節點組：在代理頁選擇它的節點",
            "Своя группа: узел выбирается на странице прокси",
        ],
    ),
    (
        "rules.target_custom",
        ["Custom", "自定义", "自訂", "Своя группа"],
    ),
    (
        "rules.edit_local",
        [
            "Opened in your text editor. Each save is applied automatically.",
            "已在文本编辑器中打开。每次保存都会自动生效。",
            "已在文字編輯器中開啟。每次儲存都會自動套用。",
            "Открыто в текстовом редакторе. Каждое сохранение применяется сразу.",
        ],
    ),
    (
        "rules.edit_cached",
        [
            "Opened the downloaded copy. Saves apply at once and last until its next download.",
            "已打开下载的副本。保存后立即生效，直到下次下载更新。",
            "已開啟下載的副本。儲存後立即生效，直到下次下載更新。",
            "Открыта загруженная копия. Изменения действуют сразу — до следующей загрузки.",
        ],
    ),
    (
        "tip.edit_file",
        [
            "Edit file in text editor",
            "在文本编辑器中编辑文件",
            "在文字編輯器中編輯檔案",
            "Изменить файл в редакторе",
        ],
    ),
    (
        "tip.edit_file_binary",
        [
            "Binary (.srs) or not downloaded yet: no text to edit",
            "二进制（.srs）或尚未下载：没有可编辑的文本",
            "二進位（.srs）或尚未下載：沒有可編輯的文字",
            "Двоичный (.srs) или ещё не загружен: нечего редактировать",
        ],
    ),
    ("auto.manual", ["Manual", "手动选择", "手動選擇", "Вручную"]),
    (
        "auto.manual_hint",
        [
            "You choose the node: click a card below. It starts on what the rule-set pointed to.",
            "由你选择节点：点击下方卡片。初始为规则集原本的去向。",
            "由你選擇節點：點擊下方卡片。初始為規則集原本的去向。",
            "Узел выбираете вы: нажмите карточку ниже. Сначала — куда вёл набор правил.",
        ],
    ),
    // Redesigned Rules page: Quick profiles, curated service library, visual custom rules, tester & cross-page links
    (
        "rules.pipeline_subtitle",
        [
            "Traffic is matched from top to bottom: Custom rules → Rule-sets → Default fallback",
            "流量按从上到下的顺序匹配：自定义规则 → 分流规则集 → 默认兜底",
            "流量依由上到下的順序比對：自訂規則 → 分流規則集 → 預設兜底",
            "Трафик проверяется сверху вниз: свои правила → наборы правил → правило по умолчанию",
        ],
    ),
    (
        "rules.profiles_title",
        ["One-click setups", "一键方案", "一鍵方案", "Готовые схемы"],
    ),
    (
        "rules.profiles_hint",
        [
            "Switch presets anytime — your custom rules and manually added rule-sets stay untouched.",
            "随时一键切换预设，不会影响你的自定义规则和手动添加的规则集。",
            "隨時一鍵切換預設，不會影響你的自訂規則和手動新增的規則集。",
            "Переключайте в один клик — ваши правила и добавленные вручную наборы не затрагиваются.",
        ],
    ),
    (
        "rules.profile_active",
        ["Active", "当前方案", "目前方案", "Активна"],
    ),
    (
        "rules.profile_applied",
        [
            "Applied setup: {0}",
            "已应用方案：{0}",
            "已套用方案：{0}",
            "Применена схема: {0}",
        ],
    ),
    (
        "rules.profile_confirm_title",
        [
            "Apply “{0}”?",
            "应用「{0}」？",
            "套用「{0}」？",
            "Применить «{0}»?",
        ],
    ),
    (
        "rules.profile_confirm_body",
        [
            "Preset rule-sets and default fallback switches will update. Your custom rules and manually added rule-sets will be kept.",
            "将更新预设规则集与默认兜底开关；你的自定义规则和手动添加的规则集将完全保留。",
            "將更新預設規則集與預設兜底開關；你的自訂規則與手動新增的規則集將完全保留。",
            "Обновятся только предустановленные наборы и правила по умолчанию. Ваши правила и добавленные вручную наборы сохранятся.",
        ],
    ),
    (
        "profile.daily",
        ["Recommended Daily", "日常推荐", "日常推薦", "Рекомендуемая"],
    ),
    (
        "profile.daily_desc",
        [
            "China direct, ads blocked, AI & YouTube with own node groups",
            "国内直连 + 拦截广告 + AI / YouTube 独立分组、Telegram / GitHub 分流",
            "中國大陸直連 + 攔截廣告 + AI / YouTube 獨立分組、Telegram / GitHub 分流",
            "Китай напрямую, блок рекламы, свои группы для AI и YouTube",
        ],
    ),
    (
        "profile.minimal",
        [
            "Minimal Bypass CN",
            "极简绕过大陆",
            "極簡繞過大陸",
            "Минимум (без Китая)",
        ],
    ),
    (
        "profile.minimal_desc",
        [
            "Only Chinese sites & IPs go direct; everything else uses proxy",
            "仅国内网站与 IP 直连，其余全部走代理，零额外规则集",
            "僅中國大陸網站與 IP 直連，其餘全部走代理，無額外規則集",
            "Только Китай напрямую, весь остальной трафик через прокси",
        ],
    ),
    (
        "profile.streaming",
        [
            "Streaming & Gaming",
            "流媒体与游戏",
            "串流與遊戲",
            "Стриминг и игры",
        ],
    ),
    (
        "profile.streaming_desc",
        [
            "Dedicated node groups for AI, YouTube, Netflix, Disney+, TikTok + Steam & Bilibili",
            "AI、YouTube、Netflix、Disney+、TikTok 独立选区，叠加 Steam 与哔哩哔哩分流",
            "AI、YouTube、Netflix、Disney+、TikTok 獨立選區，加上 Steam 與嗶哩嗶哩分流",
            "Свои группы для AI, YouTube, Netflix, Disney+, TikTok + Steam и Bilibili",
        ],
    ),
    (
        "profile.direct_first",
        ["Direct First", "直连优先", "直連優先", "Сначала напрямую"],
    ),
    (
        "profile.direct_first_desc",
        [
            "Direct by default; only overseas sites, AI, Google, GitHub, Telegram & YouTube use proxy",
            "其余流量默认直连，仅海外常用网站与 AI / Google / GitHub / Telegram / YouTube 走代理",
            "其餘流量預設直連，僅海外常用網站與 AI / Google / GitHub / Telegram / YouTube 走代理",
            "Напрямую по умолчанию; через прокси только зарубежные сервисы",
        ],
    ),
    // Step titles
    (
        "rules.step_custom",
        ["Custom rules", "自定义规则", "自訂規則", "Свои правила"],
    ),
    (
        "rules.step_custom_badge",
        [
            "Highest priority",
            "最高优先",
            "最高優先",
            "Высший приоритет",
        ],
    ),
    (
        "rules.step_sets",
        [
            "Routing rule-sets",
            "分流规则集",
            "分流規則集",
            "Наборы правил",
        ],
    ),
    (
        "rules.step_sets_badge",
        ["Matched in order", "按顺序匹配", "依序比對", "По порядку"],
    ),
    (
        "rules.step_fallback",
        ["Default fallback", "默认兜底", "預設兜底", "По умолчанию"],
    ),
    (
        "rules.step_fallback_badge",
        [
            "When nothing above matches",
            "未命中以上规则时",
            "未命中以上規則時",
            "Если ничего выше не подошло",
        ],
    ),
    (
        "rules.final_outbound",
        [
            "Unmatched traffic",
            "其余未匹配流量",
            "其餘未命中流量",
            "Остальной трафик",
        ],
    ),
    (
        "rules.final_outbound_desc",
        [
            "Where traffic goes after custom rules, rule-sets and built-in rules.",
            "经过自定义规则、规则集和内置规则后，仍未命中的流量去向。",
            "經過自訂規則、規則集與內建規則後，仍未命中的流量去向。",
            "Куда отправлять трафик, не попавший ни под одно правило.",
        ],
    ),
    (
        "rules.advanced",
        [
            "Advanced rule sources",
            "高级规则设置",
            "進階規則設定",
            "Дополнительные источники",
        ],
    ),
    (
        "rules.advanced_desc",
        [
            "Geosite / GeoIP download templates and proxy download toggle",
            "Geosite / GeoIP 下载模板与代理下载开关",
            "Geosite / GeoIP 下載範本與代理下載開關",
            "Шаблоны URL Geosite / GeoIP и загрузка через прокси",
        ],
    ),
    // Custom rules visual mode
    (
        "rules.mode_visual",
        ["Visual", "可视化", "視覺化", "Список"],
    ),
    ("rules.mode_text", ["Text", "文本", "文字", "Текст"]),
    (
        "rules.custom_empty",
        [
            "No custom rules yet",
            "还没有自定义规则",
            "還沒有自訂規則",
            "Своих правил пока нет",
        ],
    ),
    (
        "rules.custom_empty_hint",
        [
            "Add a site, app or IP above, or right-click any row on the Connections page.",
            "在上方快速添加网站、应用或 IP，或在「连接」页右键任意连接一键添加。",
            "在上方快速新增網站、應用程式或 IP，或在「連線」頁右鍵任意連線一鍵新增。",
            "Добавьте сайт, приложение или IP выше — или через ПКМ на странице «Соединения».",
        ],
    ),
    (
        "rules.quick_placeholder_domain",
        [
            "Site or URL, e.g. openai.com or https://…",
            "输入域名或粘贴网址，如 openai.com",
            "輸入網域或貼上網址，如 openai.com",
            "Домен или URL, напр. openai.com",
        ],
    ),
    (
        "rules.quick_placeholder_keyword",
        [
            "Keyword, e.g. google",
            "输入域名关键词，如 google",
            "輸入網域關鍵字，如 google",
            "Ключевое слово, напр. google",
        ],
    ),
    (
        "rules.quick_placeholder_process",
        [
            "App name, e.g. steam.exe",
            "输入应用进程名或点右侧选择文件",
            "輸入應用程式名稱或點右側選擇檔案",
            "Имя процесса, напр. steam.exe",
        ],
    ),
    (
        "rules.quick_placeholder_ip",
        [
            "IP or CIDR, e.g. 192.168.1.0/24",
            "输入 IP 或网段，如 192.168.1.0/24",
            "輸入 IP 或網段，如 192.168.1.0/24",
            "IP или CIDR, напр. 192.168.1.0/24",
        ],
    ),
    (
        "rules.quick_placeholder_port",
        [
            "Port, e.g. 443",
            "输入端口号，如 443",
            "輸入連接埠號，如 443",
            "Порт, напр. 443",
        ],
    ),
    (
        "rules.quick_placeholder_geo",
        [
            "Category or country code, e.g. netflix / cn",
            "输入分类或地区代码，如 netflix / cn",
            "輸入分類或地區代碼，如 netflix / cn",
            "Категория или код, напр. netflix / cn",
        ],
    ),
    (
        "rules.quick_placeholder_other",
        ["Match value", "输入匹配内容", "輸入比對內容", "Значение"],
    ),
    (
        "rules.pick_app",
        ["Pick app", "选应用", "選應用", "Выбрать"],
    ),
    (
        "rules.edit_custom_title",
        [
            "Edit custom rule",
            "编辑自定义规则",
            "編輯自訂規則",
            "Изменить правило",
        ],
    ),
    (
        "rules.custom_type",
        ["Match type", "匹配类型", "比對類型", "Тип"],
    ),
    (
        "rules.custom_value",
        ["Match value", "匹配内容", "比對內容", "Значение"],
    ),
    (
        "rules.custom_added",
        [
            "Custom rule added",
            "已添加自定义规则",
            "已新增自訂規則",
            "Правило добавлено",
        ],
    ),
    (
        "rules.custom_exists",
        [
            "This custom rule already exists",
            "这条自定义规则已经存在",
            "這條自訂規則已經存在",
            "Такое правило уже существует",
        ],
    ),
    (
        "kind.domain_suffix",
        [
            "Site (+ subdomains)",
            "网站 (含子域名)",
            "網站 (含子網域)",
            "Сайт (+ поддомены)",
        ],
    ),
    (
        "kind.domain",
        ["Exact domain", "精确域名", "精確網域", "Точный домен"],
    ),
    (
        "kind.domain_keyword",
        ["Keyword", "域名关键词", "網域關鍵字", "Ключевое слово"],
    ),
    (
        "kind.process_name",
        [
            "App / Process",
            "应用 / 进程",
            "應用程式 / 行程",
            "Приложение",
        ],
    ),
    (
        "kind.ip_cidr",
        ["IP / CIDR", "IP / 网段", "IP / 網段", "IP / подсеть"],
    ),
    ("kind.dst_port", ["Port", "目标端口", "目標連接埠", "Порт"]),
    (
        "kind.geosite",
        ["GeoSite", "GeoSite 分类", "GeoSite 分類", "GeoSite"],
    ),
    ("kind.geoip", ["GeoIP", "GeoIP 地区", "GeoIP 地區", "GeoIP"]),
    (
        "kind.rule_set",
        [
            "Rule-set URL",
            "规则集链接",
            "規則集連結",
            "URL набора правил",
        ],
    ),
    (
        "kind.domain_regex",
        ["Domain regex", "域名正则", "網域正則", "Рег. выражение"],
    ),
    (
        "kind.process_path",
        ["App path", "应用路径", "應用路徑", "Путь приложения"],
    ),
    (
        "kind.src_ip_cidr",
        ["Source IP", "来源 IP", "來源 IP", "Исходный IP"],
    ),
    (
        "kind.network",
        ["Protocol", "协议 (tcp/udp)", "協定 (tcp/udp)", "Протокол"],
    ),
    // Curated service library & rule-set row polish
    (
        "btn.service_library",
        [
            "Service library",
            "常用服务库",
            "常用服務庫",
            "Каталог сервисов",
        ],
    ),
    (
        "rules.library_title",
        [
            "Popular services",
            "常用服务库",
            "常用服務庫",
            "Популярные сервисы",
        ],
    ),
    (
        "rules.library_desc",
        [
            "Enable curated services with one click — no URLs to look up. Adjust targets or assign an independent node group anytime.",
            "一键勾选常用服务，无需手动找规则链接；启用后可随时修改去向或设为独立节点组。",
            "一鍵勾選常用服務，無需手動找規則連結；啟用後可隨時修改去向或設為獨立節點組。",
            "Включайте популярные сервисы в один клик — без поиска ссылок.",
        ],
    ),
    (
        "cat.ai_dev",
        [
            "AI & Developer",
            "AI 与开发",
            "AI 與開發",
            "AI и разработка",
        ],
    ),
    (
        "cat.streaming",
        [
            "Streaming & Media",
            "流媒体与影音",
            "串流與影音",
            "Стриминг и медиа",
        ],
    ),
    (
        "cat.social_gaming",
        [
            "Messaging & Gaming",
            "通讯与游戏",
            "通訊與遊戲",
            "Мессенджеры и игры",
        ],
    ),
    (
        "cat.domestic",
        [
            "China & Platforms",
            "国内与系统平台",
            "中國大陸與平台",
            "Китай и платформы",
        ],
    ),
    (
        "cat.general",
        [
            "General Routing",
            "通用分流",
            "通用分流",
            "Общая маршрутизация",
        ],
    ),
    (
        "svc.ai",
        ["AI Services", "AI 服务", "AI 服務", "AI-сервисы"],
    ),
    (
        "svc.ai_desc",
        [
            "OpenAI, ChatGPT, Claude, Gemini, Cursor, Grok…",
            "OpenAI、ChatGPT、Claude、Gemini、Cursor、Grok 等",
            "OpenAI、ChatGPT、Claude、Gemini、Cursor、Grok 等",
            "OpenAI, ChatGPT, Claude, Gemini, Cursor, Grok…",
        ],
    ),
    ("svc.github", ["GitHub", "GitHub", "GitHub", "GitHub"]),
    (
        "svc.github_desc",
        [
            "GitHub web, raw files and assets",
            "GitHub 网页、Raw 与资源域名",
            "GitHub 網頁、Raw 與資源網域",
            "GitHub, raw и ресурсы",
        ],
    ),
    ("svc.google", ["Google", "Google", "Google", "Google"]),
    (
        "svc.google_desc",
        [
            "Search, Gmail, Drive, APIs",
            "搜索、Gmail、云盘与服务",
            "搜尋、Gmail、雲端硬碟與服務",
            "Поиск, Gmail, Диск и API",
        ],
    ),
    ("svc.youtube", ["YouTube", "YouTube", "YouTube", "YouTube"]),
    (
        "svc.youtube_desc",
        [
            "YouTube video and CDN",
            "YouTube 视频与播放流",
            "YouTube 影片與串流",
            "Видео и CDN YouTube",
        ],
    ),
    ("svc.netflix", ["Netflix", "Netflix", "Netflix", "Netflix"]),
    (
        "svc.netflix_desc",
        [
            "Netflix streaming and Fast.com",
            "Netflix 流媒体与测速",
            "Netflix 串流與測速",
            "Стриминг Netflix и Fast.com",
        ],
    ),
    ("svc.disney", ["Disney+", "Disney+", "Disney+", "Disney+"]),
    (
        "svc.disney_desc",
        [
            "Disney+ streaming",
            "Disney+ 流媒体",
            "Disney+ 串流",
            "Стриминг Disney+",
        ],
    ),
    ("svc.spotify", ["Spotify", "Spotify", "Spotify", "Spotify"]),
    (
        "svc.spotify_desc",
        [
            "Spotify music streaming",
            "Spotify 音乐流媒体",
            "Spotify 音樂串流",
            "Музыка Spotify",
        ],
    ),
    ("svc.tiktok", ["TikTok", "TikTok", "TikTok", "TikTok"]),
    (
        "svc.tiktok_desc",
        [
            "TikTok international",
            "TikTok 国际版",
            "TikTok 國際版",
            "Международный TikTok",
        ],
    ),
    (
        "svc.telegram",
        ["Telegram", "Telegram", "Telegram", "Telegram"],
    ),
    (
        "svc.telegram_desc",
        [
            "Telegram messaging and media",
            "Telegram 通讯与媒体域名",
            "Telegram 通訊與媒體網域",
            "Мессенджер Telegram",
        ],
    ),
    ("svc.steam", ["Steam", "Steam", "Steam", "Steam"]),
    (
        "svc.steam_desc",
        [
            "Steam store, community and login",
            "Steam 商店、社区与登录",
            "Steam 商店、社群與登入",
            "Магазин и сообщество Steam",
        ],
    ),
    (
        "svc.bilibili",
        ["Bilibili", "哔哩哔哩", "嗶哩嗶哩", "Bilibili"],
    ),
    (
        "svc.bilibili_desc",
        [
            "Bilibili video (default direct)",
            "哔哩哔哩视频（默认直连）",
            "嗶哩嗶哩影片（預設直連）",
            "Видео Bilibili (напрямую)",
        ],
    ),
    (
        "svc.apple",
        [
            "Apple CN",
            "Apple 国内服务",
            "Apple 中國大陸服務",
            "Apple CN",
        ],
    ),
    (
        "svc.apple_desc",
        [
            "Apple China CDN & App Store (direct)",
            "Apple 国内 CDN 与商店（直连）",
            "Apple 中國大陸 CDN 與商店（直連）",
            "CDN и App Store Apple в Китае",
        ],
    ),
    (
        "svc.microsoft",
        [
            "Microsoft CN",
            "微软国内服务",
            "微軟中國大陸服務",
            "Microsoft CN",
        ],
    ),
    (
        "svc.microsoft_desc",
        [
            "Microsoft China CDN & Windows Update (direct)",
            "微软国内 CDN 与系统更新（直连）",
            "微軟中國大陸 CDN 與系統更新（直連）",
            "CDN и обновления Microsoft в Китае",
        ],
    ),
    (
        "svc.overseas",
        [
            "Overseas Sites",
            "海外常用网站",
            "海外常用網站",
            "Зарубежные сайты",
        ],
    ),
    (
        "svc.overseas_desc",
        [
            "Non-China sites (geosite-geolocation-!cn)",
            "常见海外网站合集（适用于直连优先方案）",
            "常見海外網站合集（適用於直連優先方案）",
            "Зарубежные сайты (geolocation-!cn)",
        ],
    ),
    (
        "rules.added_tag",
        ["Added", "已添加", "已新增", "Добавлено"],
    ),
    (
        "rules.own_group_option",
        [
            "Own node group (Proxies)",
            "独立节点组 (代理页选择)",
            "獨立節點組 (代理頁選擇)",
            "Своя группа узлов",
        ],
    ),
    (
        "rules.own_group_short",
        ["Own group", "独立节点组", "獨立節點組", "Своя группа"],
    ),
    (
        "rules.goto_proxies",
        ["Proxies →", "代理页 →", "代理頁 →", "К прокси →"],
    ),
    // Rule match tester
    (
        "btn.test_rules",
        ["Test match", "测试匹配", "測試比對", "Проверить"],
    ),
    (
        "rules.tester_placeholder",
        [
            "Test a domain, URL, IP or app (e.g. chatgpt.com, 1.1.1.1, steam.exe)",
            "输入域名、网址、IP 或应用名，立即查看命中哪条规则（如 chatgpt.com、steam.exe）",
            "輸入網域、網址、IP 或應用名稱，立即查看命中哪條規則（如 chatgpt.com、steam.exe）",
            "Введите домен, URL, IP или процесс (напр. chatgpt.com, steam.exe)",
        ],
    ),
    (
        "rules.match_private",
        [
            "Private / LAN IP",
            "局域网 / 私有 IP",
            "區域網路 / 私有 IP",
            "Локальный IP",
        ],
    ),
    (
        "rules.match_custom",
        [
            "① Custom rule #{0}",
            "① 自定义规则 #{0}",
            "① 自訂規則 #{0}",
            "① Своё правило #{0}",
        ],
    ),
    (
        "rules.match_ruleset",
        [
            "② Rule-set · {0}",
            "② 规则集 · {0}",
            "② 規則集 · {0}",
            "② Набор · {0}",
        ],
    ),
    (
        "rules.match_builtin",
        [
            "③ Built-in rule",
            "③ 内置规则",
            "③ 內建規則",
            "③ Встроенное правило",
        ],
    ),
    (
        "rules.match_fallback",
        [
            "③ Default fallback",
            "③ 默认兜底",
            "③ 預設兜底",
            "③ По умолчанию",
        ],
    ),
    (
        "rules.match_approx",
        [
            "Simulated for binary .srs",
            "含二进制 .srs 估算",
            "含二進位 .srs 估算",
            "Оценка для .srs",
        ],
    ),
    // Cross-page continuity: Proxies & Connections & Speed test cancel
    (
        "proxies.from_rule",
        [
            "From rule-set",
            "来自规则页",
            "來自規則頁",
            "Из набора правил",
        ],
    ),
    (
        "proxies.edit_in_rules",
        [
            "Manage in Rules →",
            "在规则页管理 →",
            "在規則頁管理 →",
            "Настроить в правилах →",
        ],
    ),
    (
        "btn.stop_speed",
        ["Stop test", "停止测速", "停止測速", "Остановить"],
    ),
    (
        "conn.route_to_group",
        [
            "Route to group",
            "指定节点组",
            "指定節點組",
            "Направить в группу",
        ],
    ),
    (
        "dash.manage_rules",
        [
            "Rules: {0} →",
            "分流方案：{0} →",
            "分流方案：{0} →",
            "Правила: {0} →",
        ],
    ),
    (
        "dash.rules_custom",
        ["{0} active", "{0} 条生效", "{0} 條生效", "активно: {0}"],
    ),
    // UI font selection
    (
        "set.ui_font",
        ["Interface font", "界面字体", "介面字體", "Шрифт интерфейса"],
    ),
    (
        "set.ui_font_desc",
        [
            "Primary interface typeface; applies immediately",
            "界面主字体，切换后立即生效",
            "介面主字體，切換後立即生效",
            "Основной шрифт интерфейса, применяется сразу",
        ],
    ),
    (
        "font.system",
        ["System default", "跟随系统", "跟隨系統", "Системный"],
    ),
    (
        "font.source_han_sans",
        ["Source Han Sans", "思源黑体", "思源黑體", "Source Han Sans"],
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
    // Custom rule groups & drag-and-drop
    (
        "proxies.from_custom_group",
        [
            "Custom rule group",
            "来自自定义分组",
            "來自自訂分組",
            "Группа своих правил",
        ],
    ),
    (
        "rules.new_group",
        ["New group", "新建分组", "新建分組", "Новая группа"],
    ),
    (
        "rules.rename_group",
        [
            "Rename group",
            "重命名分组",
            "重新命名分組",
            "Переименовать группу",
        ],
    ),
    (
        "rules.group_name",
        ["Group name", "分组名称", "分組名稱", "Название группы"],
    ),
    (
        "rules.group_name_placeholder",
        [
            "e.g. My AI, Work, Gaming",
            "例如：我的 AI、工作网站、游戏",
            "例如：我的 AI、工作網站、遊戲",
            "напр. Мой AI, Работа, Игры",
        ],
    ),
    (
        "rules.group_name_hint",
        [
            "This name is also shown on the Proxies page when set as an own node group.",
            "设为独立节点组时，将以此名称显示在「代理」页中。",
            "設為獨立節點組時，將以此名稱顯示在「代理」頁中。",
            "Это имя появится на странице прокси, если выбрана своя группа узлов.",
        ],
    ),
    (
        "rules.group_target",
        ["Routing target", "分组去向", "分組去向", "Куда направлять"],
    ),
    (
        "rules.group_target_hint",
        [
            "All rules dragged into this group follow this target. Own node group lets you pick a region or strategy on the Proxies page.",
            "拖入此分组的所有规则都将按此去向分流；选「独立节点组」可在代理页指定地区或自动选优策略。",
            "拖入此分組的所有規則都將依此去向分流；選「獨立節點組」可在代理頁指定地區或自動選優策略。",
            "Все правила в группе следуют этому действию. Своя группа позволяет выбрать регион и стратегию на странице прокси.",
        ],
    ),
    (
        "rules.group_count",
        ["{0} rules", "{0} 条", "{0} 條", "{0} прав."],
    ),
    (
        "rules.ungrouped",
        ["Ungrouped", "未分组", "未分組", "Без группы"],
    ),
    (
        "rules.ungrouped_hint",
        [
            "Standalone rules take priority over groups below",
            "单条规则，优先于下方分组",
            "單條規則，優先於下方分組",
            "Отдельные правила имеют приоритет над группами ниже",
        ],
    ),
    (
        "rules.ungrouped_drop_hint",
        [
            "Drag any rule here to move it out of a group (highest priority).",
            "将规则拖到此处可移出分组（最高优先级生效）。",
            "將規則拖到此處可移出分組（最高優先級生效）。",
            "Перетащите правило сюда, чтобы убрать его из группы (высший приоритет).",
        ],
    ),
    (
        "rules.group_drop_hint",
        [
            "Drag rules here, or select this group when adding above.",
            "将规则拖拽到此分组，或在上方快速添加时选择本分组。",
            "將規則拖曳到此分組，或在上方快速新增時選擇本分組。",
            "Перетащите правила сюда или выберите эту группу при добавлении выше.",
        ],
    ),
    (
        "rules.drag_hint",
        [
            "Drag to move into a group",
            "拖动以移动到分组",
            "拖曳以移動到分組",
            "Перетащите для переноса в группу",
        ],
    ),
    (
        "rules.moved_to_group",
        [
            "Moved rule to “{0}”",
            "已将规则移动到「{0}」",
            "已將規則移動到「{0}」",
            "Правило перенесено в «{0}»",
        ],
    ),
    (
        "rules.moved_ungrouped",
        [
            "Moved rule to Ungrouped",
            "已将规则移回「未分组」",
            "已將規則移回「未分組」",
            "Правило перенесено в «Без группы»",
        ],
    ),
    (
        "rules.delete_group_title",
        [
            "Delete group?",
            "删除分组？",
            "刪除分組？",
            "Удалить группу?",
        ],
    ),
    (
        "rules.delete_group_body",
        [
            "“{0}” will be deleted. All rules inside it will be safely moved back to Ungrouped.",
            "将删除分组「{0}」。分组内的所有规则会安全移回「未分组」，不会丢失。",
            "將刪除分組「{0}」。分組內的所有規則會安全移回「未分組」，不會遺失。",
            "Группа «{0}» будет удалена. Все правила внутри безопасно перенесутся в «Без группы».",
        ],
    ),
    (
        "rules.match_custom_group",
        [
            "① Custom group · {0}",
            "① 自定义分组 · {0}",
            "① 自訂分組 · {0}",
            "① Своя группа · {0}",
        ],
    ),
];

#[cfg(test)]
mod tests {
    #[test]
    fn table_is_complete_and_unique() {
        let mut seen = std::collections::HashSet::new();
        for (k, v) in super::TABLE {
            assert!(seen.insert(*k), "duplicate key {k}");
            for (i, s) in v.iter().enumerate() {
                assert!(!s.is_empty(), "{k}[{i}] is empty");
                let placeholders =
                    |s: &str| (0..5).filter(|n| s.contains(&format!("{{{n}}}"))).count();
                assert_eq!(
                    placeholders(v[0]),
                    placeholders(s),
                    "{k}[{i}] placeholders differ"
                );
            }
        }
    }
}
