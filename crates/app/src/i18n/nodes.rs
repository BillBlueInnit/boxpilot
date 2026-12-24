//! English, Simplified Chinese, Traditional Chinese, Russian.
pub(super) static STRINGS: &[super::Entry] = &[
    // auto
    (
        "auto.bandwidth",
        ["Most bandwidth", "带宽优先", "頻寬優先", "Макс. скорость"],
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
        "auto.exclude",
        [
            "Exclude from automatic selection in this group",
            "从本组自动选点中排除",
            "從此群組的自動選取中排除",
            "Исключить из автовыбора в этой группе",
        ],
    ),
    (
        "auto.exclude_short",
        ["Exclude", "排除", "排除", "Исключить"],
    ),
    (
        "auto.excluded",
        ["Excluded", "已排除", "已排除", "Исключён"],
    ),
    (
        "auto.include",
        [
            "Allow automatic selection in this group",
            "允许本组自动选择此节点",
            "允許此群組自動選取這個節點",
            "Вернуть в автовыбор этой группы",
        ],
    ),
    (
        "auto.last",
        [
            "Keep at least one node available for automatic selection.",
            "本组至少要保留一个可自动选择的节点。",
            "請為此群組保留至少一個可自動選取的節點。",
            "Оставьте хотя бы один узел для автовыбора.",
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
        "auto.ordered_hint",
        [
            "Use the first available node in the list. Switch back when it recovers.",
            "使用列表中第一个可用节点，优先节点恢复后自动切回。",
            "使用清單中第一個可用節點，優先節點恢復後自動切回。",
            "Использовать первый доступный узел и возвращаться к нему после восстановления.",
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
        "auto.quickest_hint",
        [
            "Switch when another node responds noticeably faster. Existing connections stay open.",
            "其他节点明显更快时才切换，保留已建立的连接。",
            "其他節點明顯更快時才切換，保留已建立的連線。",
            "Переходить на другой узел при заметном выигрыше в задержке. Текущие соединения сохраняются.",
        ],
    ),
    (
        "auto.region_any",
        ["All regions", "全部地区", "全部地區", "Все регионы"],
    ),
    (
        "auto.steady",
        ["Stay steady", "稳定优先", "穩定優先", "Стабильность"],
    ),
    (
        "auto.steady_hint",
        [
            "Keep the current node until it fails or becomes much slower.",
            "仅在当前节点失效或明显变慢时切换。",
            "僅在目前節點失效或明顯變慢時切換。",
            "Менять узел только при сбое или заметном замедлении.",
        ],
    ),
    // editor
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
        "editor.edit_title",
        [
            "Edit subscription",
            "编辑订阅",
            "編輯訂閱",
            "Изменить подписку",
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
        "editor.err_interval",
        [
            "The update interval must be a number of hours",
            "更新间隔必须是小时数",
            "更新間隔必須是小時數",
            "Интервал должен быть числом часов",
        ],
    ),
    (
        "editor.err_url",
        [
            "Enter an HTTP or HTTPS subscription URL.",
            "请输入以 http:// 或 https:// 开头的订阅链接。",
            "請輸入以 http:// 或 https:// 開頭的訂閱連結。",
            "Введите URL подписки с http:// или https://.",
        ],
    ),
    (
        "editor.exclude",
        [
            "Exclude by name (regex)",
            "排除匹配的节点（正则）",
            "排除符合的節點（正規表示式）",
            "Исключить по имени (рег. выражение)",
        ],
    ),
    (
        "editor.include",
        [
            "Include by name (regex)",
            "保留匹配的节点（正则）",
            "保留符合的節點（正規表示式）",
            "Включить по имени (рег. выражение)",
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
            "Set to 0 to disable scheduled updates.",
            "设为 0 可关闭定时更新。",
            "設為 0 可關閉定時更新。",
            "Укажите 0 для отключения плановых обновлений.",
        ],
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
        "editor.paste",
        ["Paste content", "粘贴内容", "貼上內容", "Вставить текст"],
    ),
    (
        "editor.remote",
        ["Remote URL", "远程链接", "遠端連結", "Ссылка"],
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
    (
        "editor.via",
        ["Download via", "下载方式", "下載方式", "Загружать через"],
    ),
    (
        "editor.via_hint",
        [
            "Auto tries the proxy first, then a direct connection.",
            "自动模式优先使用代理，失败后尝试直连。",
            "自動模式優先使用代理，失敗後嘗試直連。",
            "Автоматический режим сначала использует прокси, при ошибке подключается напрямую.",
        ],
    ),
    // geo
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
        "geo.from_name",
        [
            "Location from the node name",
            "位置来自节点名称",
            "位置來自節點名稱",
            "Расположение по названию узла",
        ],
    ),
    // group
    ("group.auto", ["Auto", "自动选择", "自動選擇", "Авто"]),
    ("group.direct", ["Direct", "直连", "直連", "Напрямую"]),
    ("group.proxy", ["Proxy", "节点选择", "節點選擇", "Прокси"]),
    // latency
    ("latency.timeout", ["timeout", "超时", "逾時", "тайм-аут"]),
    // local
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
        "local.delete_body",
        [
            "\"{0}\" will be removed from Local nodes.",
            "将从本地节点中移除“{0}”。",
            "將從本機節點中移除「{0}」。",
            "«{0}» будет удалён из локальных узлов.",
        ],
    ),
    (
        "local.delete_title",
        ["Delete node?", "删除节点？", "刪除節點？", "Удалить узел?"],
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
        "local.hint",
        [
            "Paste one node link per line, or a Clash or sing-box node list.",
            "每行粘贴一个节点链接，也可粘贴 Clash 或 sing-box 节点列表。",
            "每行貼上一個節點連結，也可貼上 Clash 或 sing-box 節點清單。",
            "Вставьте по одной ссылке на строку или список узлов Clash либо sing-box.",
        ],
    ),
    (
        "local.links",
        ["Share links", "分享链接", "分享連結", "Ссылки"],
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
        "local.title",
        ["Local nodes", "本地节点", "本機節點", "Локальные узлы"],
    ),
    // meta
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
        "meta.due_now",
        ["due now", "即将更新", "即將更新", "обновится сейчас"],
    ),
    (
        "meta.every",
        ["every {0}", "每 {0}", "每 {0}", "каждые {0}"],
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
        "meta.nodes",
        ["{0} nodes", "{0} 个节点", "{0} 個節點", "узлов: {0}"],
    ),
    (
        "meta.on_startup",
        ["on startup", "启动时更新", "啟動時更新", "при запуске"],
    ),
    (
        "meta.updated",
        ["updated {0}", "{0}更新", "{0}更新", "обновлено {0}"],
    ),
    // proxies
    (
        "proxies.current",
        ["current: {0}", "当前：{0}", "目前：{0}", "текущий: {0}"],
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
        "proxies.filter",
        ["Filter nodes", "筛选节点", "篩選節點", "Фильтр узлов"],
    ),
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
        "proxies.from_rule",
        [
            "From rule-set",
            "来自规则页",
            "來自規則頁",
            "Из набора правил",
        ],
    ),
    ("proxies.group", ["group", "分组", "群組", "группа"]),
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
        "proxies.not_connected",
        ["Not connected", "未连接", "未連線", "Нет подключения"],
    ),
    (
        "proxies.not_connected_hint",
        [
            "Connect to switch nodes and run tests.",
            "连接后可切换节点、查看分组并测试延迟。",
            "連線後可切換節點、查看群組並測試延遲。",
            "Подключитесь, чтобы выбирать узлы и проверять задержку.",
        ],
    ),
    (
        "proxies.selector",
        ["Manual selection", "手动选择", "手動選擇", "Ручной выбор"],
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
        "proxies.urltest",
        [
            "Auto select (lowest latency)",
            "自动选择（延迟最低）",
            "自動選擇（延遲最低）",
            "Автовыбор (мин. задержка)",
        ],
    ),
    // share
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
        "share.failed",
        [
            "Can't share",
            "无法分享",
            "無法分享",
            "Не удалось поделиться",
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
        "share.skipped",
        [
            " ({0} skipped: no link format)",
            "（跳过 {0} 个：无链接格式）",
            "（略過 {0} 個：無連結格式）",
            " (пропущено {0}: нет формата ссылки)",
        ],
    ),
    // subs
    (
        "subs.clipboard_empty",
        [
            "The clipboard is empty",
            "剪贴板为空",
            "剪貼簿是空的",
            "Буфер обмена пуст",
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
        "subs.delete_title",
        [
            "Delete subscription?",
            "删除订阅？",
            "刪除訂閱？",
            "Удалить подписку?",
        ],
    ),
    (
        "subs.empty_hint",
        [
            "Add a subscription URL or paste node links, Clash YAML or sing-box JSON.",
            "添加订阅链接，或粘贴节点分享链接、Clash YAML 或 sing-box JSON。",
            "新增訂閱連結，或貼上節點分享連結、Clash YAML 或 sing-box JSON。",
            "Добавьте URL подписки или вставьте ссылки на узлы, Clash YAML или sing-box JSON.",
        ],
    ),
    (
        "subs.empty_title",
        ["No subscriptions", "没有订阅", "沒有訂閱", "Нет подписок"],
    ),
    ("subs.local", ["Local", "本地", "本機", "Локальная"]),
    (
        "subs.never_updated",
        ["never updated", "从未更新", "從未更新", "не обновлялась"],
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
        "subs.none_yet",
        [
            "No subscriptions yet.",
            "还没有订阅。",
            "尚無訂閱。",
            "Подписок пока нет.",
        ],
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
        "subs.recovery",
        [
            "Recovery required",
            "需要恢复",
            "需要還原",
            "Требуется восстановление",
        ],
    ),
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
        "subs.untitled",
        ["Untitled", "未命名", "未命名", "Без названия"],
    ),
    (
        "subs.update_failed",
        ["Update failed", "更新失败", "更新失敗", "Ошибка обновления"],
    ),
    (
        "subs.updating",
        ["Updating…", "正在更新…", "正在更新…", "Обновление…"],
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
    // usage
    ("usage.expired", ["expired", "已过期", "已過期", "истекла"]),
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
    // via
    ("via.auto", ["Auto", "自动", "自動", "Авто"]),
    ("via.direct", ["Direct", "直连", "直連", "Напрямую"]),
    ("via.proxy", ["Proxy", "代理", "代理", "Через прокси"]),
];
