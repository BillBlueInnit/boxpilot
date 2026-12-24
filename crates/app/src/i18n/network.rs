//! English, Simplified Chinese, Traditional Chinese, Russian.
pub(super) static STRINGS: &[super::Entry] = &[
    // col
    ("col.down", ["↓ Speed", "↓ 速度", "↓ 速度", "↓ Скор."]),
    ("col.host", ["Host", "主机", "主機", "Хост"]),
    ("col.net", ["Net", "网络", "網路", "Сеть"]),
    ("col.outbound", ["Outbound", "出站", "出站", "Выход"]),
    ("col.process", ["Process", "进程", "程序", "Процесс"]),
    ("col.rule", ["Rule", "规则", "規則", "Правило"]),
    ("col.time", ["Time", "时长", "時長", "Время"]),
    ("col.up", ["↑ Speed", "↑ 速度", "↑ 速度", "↑ Скор."]),
    // conn
    (
        "conn.always_block",
        ["Always block", "始终拦截", "一律封鎖", "Всегда блокировать"],
    ),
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
        "conn.close",
        [
            "Close connection",
            "关闭连接",
            "關閉連線",
            "Закрыть соединение",
        ],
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
        "conn.copy_address",
        ["Copy address", "复制地址", "複製位址", "Копировать адрес"],
    ),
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
        "conn.match_site",
        [
            "{0} and its subdomains",
            "{0} 及其子域名",
            "{0} 及其子網域",
            "{0} и поддомены",
        ],
    ),
    (
        "conn.none",
        ["No connections", "没有连接", "沒有連線", "Нет соединений"],
    ),
    (
        "conn.none_hint",
        [
            "No active connections match the current view.",
            "当前没有符合条件的活动连接。",
            "目前沒有符合條件的使用中連線。",
            "В текущем представлении нет активных соединений.",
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
        "conn.route_to_group",
        [
            "Route to group",
            "指定节点组",
            "指定節點組",
            "Направить в группу",
        ],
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
        "conn.subtitle",
        [
            "{0} active · ↑ {1}  ↓ {2} total",
            "{0} 个活动连接 · 总计 ↑ {1}  ↓ {2}",
            "{0} 個活動連線 · 總計 ↑ {1}  ↓ {2}",
            "Активных: {0} · всего ↑ {1}  ↓ {2}",
        ],
    ),
    // logs
    (
        "logs.copied",
        [
            "Log line copied",
            "已复制日志行",
            "已複製日誌行",
            "Строка журнала скопирована",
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
    (
        "logs.search",
        ["Search logs", "搜索日志", "搜尋日誌", "Поиск в журнале"],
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
        "logs.subtitle",
        ["{0} lines", "{0} 行", "{0} 行", "строк: {0}"],
    ),
    // privacy
    (
        "privacy.add",
        ["Add app", "添加应用", "新增應用程式", "Добавить приложение"],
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
        "privacy.block_app",
        [
            "Block direct access for this app…",
            "禁止此应用直连…",
            "禁止此應用程式直連…",
            "Запретить приложению прямой доступ…",
        ],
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
        "privacy.browse_missing",
        [
            "Block direct access · Browse for missing app path…",
            "禁止应用直连 · 未获取路径，手动选择…",
            "禁止應用程式直連 · 未取得路徑，手動選取…",
            "Запретить прямой доступ · Указать путь к приложению…",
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
        "privacy.checked",
        [
            "Snapshot at {0} · routes may change",
            "{0} 检测快照 · 分流路径可能变化",
            "{0} 檢測快照 · 分流路徑可能改變",
            "Снимок в {0} · маршруты могут измениться",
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
        "privacy.confirm",
        [
            "Applies to every instance at this path, including LAN traffic. Other executables and system DNS are outside its scope. Restart the selected app after enabling.",
            "该路径下所有实例都会受限，包括局域网连接。其他 EXE 和系统 DNS 不在保护范围内。启用后请重启所选应用。",
            "該路徑下的所有執行個體都會受限，包括區域網路連線。其他 EXE 和系統 DNS 不在保護範圍內。啟用後請重新啟動所選程式。",
            "Ограничение затронет все экземпляры по этому пути, включая локальную сеть. Другие EXE и системный DNS не затрагиваются. Перезапустите выбранное приложение.",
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
        "privacy.enable",
        [
            "Allow loopback only",
            "仅允许本机回环",
            "僅允許本機回環",
            "Только loopback",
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
        "privacy.failed",
        [
            "Could not change app protection. Check the EXE path and administrator rights. {0}",
            "无法修改保护规则，请检查程序路径和管理员权限。{0}",
            "無法修改保護規則，請檢查程式路徑與管理員權限。{0}",
            "Не удалось изменить защиту. Проверьте путь к EXE и права администратора. {0}",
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
        "privacy.ips",
        [
            "IPv4  {0}    IPv6  {1}",
            "IPv4  {0}    IPv6  {1}",
            "IPv4  {0}    IPv6  {1}",
            "IPv4  {0}    IPv6  {1}",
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
        "privacy.offline",
        [
            "Start the core to check network paths.",
            "启动内核后可检测网络路径。",
            "啟動核心後可檢測網路路徑。",
            "Для диагностики запустите ядро.",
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
        "privacy.proxy_off",
        [
            "Windows system proxy is off or points elsewhere.",
            "Windows 系统代理未启用或指向其他地址。",
            "Windows 系統代理未啟用或指向其他位址。",
            "Системный прокси Windows отключён или указывает на другой адрес.",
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
        "privacy.relaxed",
        [
            "TUN strict routing is off or relaxed. Some traffic may go directly.",
            "TUN 严格路由已关闭或放宽，部分流量可能直连。",
            "TUN 嚴格路由已關閉或放寬，部分流量可能直連。",
            "Строгая маршрутизация TUN выключена или ослаблена. Возможны прямые подключения.",
        ],
    ),
    (
        "privacy.release",
        ["Remove protection", "解除保护", "解除保護", "Снять защиту"],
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
        "privacy.right_click",
        [
            "Right-click a connection to block direct access for its app.",
            "右键点击一条连接，选择“禁止此应用直连”。",
            "右鍵點選一條連線，選擇「禁止此應用程式直連」。",
            "Щёлкните правой кнопкой по подключению, чтобы запретить приложению прямой доступ.",
        ],
    ),
    (
        "privacy.run",
        ["Run check", "开始检测", "開始檢測", "Проверить"],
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
        "privacy.title",
        [
            "Network privacy",
            "网络隐私",
            "網路隱私",
            "Конфиденциальность сети",
        ],
    ),
    (
        "privacy.unavailable",
        ["Unavailable", "未测得", "未測得", "Нет данных"],
    ),
];
