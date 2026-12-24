//! English, Simplified Chinese, Traditional Chinese, Russian.
pub(super) static STRINGS: &[super::Entry] = &[
    // acl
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
        "acl.imported",
        [
            "Imported {0} rule-sets",
            "已导入 {0} 个规则集",
            "已匯入 {0} 個規則集",
            "Импортировано наборов: {0}",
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
        "acl.title",
        [
            "Import ACL4SSR / subconverter config",
            "导入 ACL4SSR / subconverter 配置",
            "匯入 ACL4SSR / subconverter 設定",
            "Импорт конфигурации ACL4SSR / subconverter",
        ],
    ),
    // cat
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
        "cat.social_gaming",
        [
            "Messaging & Gaming",
            "通讯与游戏",
            "通訊與遊戲",
            "Мессенджеры и игры",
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
    // kind
    (
        "kind.domain",
        ["Exact domain", "精确域名", "精確網域", "Точный домен"],
    ),
    (
        "kind.domain_keyword",
        ["Keyword", "域名关键词", "網域關鍵字", "Ключевое слово"],
    ),
    (
        "kind.domain_regex",
        ["Domain regex", "域名正则", "網域正則", "Рег. выражение"],
    ),
    (
        "kind.domain_suffix",
        [
            "Domain & subdomains",
            "域名及子域名",
            "網域及子網域",
            "Домен и поддомены",
        ],
    ),
    ("kind.dst_port", ["Port", "目标端口", "目標連接埠", "Порт"]),
    ("kind.geoip", ["GeoIP", "GeoIP 地区", "GeoIP 地區", "GeoIP"]),
    (
        "kind.geosite",
        ["GeoSite", "GeoSite 分类", "GeoSite 分類", "GeoSite"],
    ),
    (
        "kind.ip_cidr",
        ["IP / CIDR", "IP / 网段", "IP / 網段", "IP / подсеть"],
    ),
    (
        "kind.network",
        ["Protocol", "协议 (tcp/udp)", "協定 (tcp/udp)", "Протокол"],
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
        "kind.process_path",
        ["App path", "应用路径", "應用路徑", "Путь приложения"],
    ),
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
        "kind.src_ip_cidr",
        ["Source IP", "来源 IP", "來源 IP", "Исходный IP"],
    ),
    // profile
    (
        "profile.daily",
        ["Recommended Daily", "日常推荐", "日常推薦", "Рекомендуемая"],
    ),
    (
        "profile.daily_desc",
        [
            "China direct, ads blocked, AI & YouTube with own node groups",
            "国内直连、拦截广告，AI 和 YouTube 独立选节点。",
            "中國大陸直連 + 攔截廣告 + AI / YouTube 獨立分組、Telegram / GitHub 分流",
            "Китай напрямую, блок рекламы, свои группы для AI и YouTube",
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
            "国内网站与 IP 直连，其他流量默认走代理。",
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
            "AI 和流媒体独立分组，另含 Steam 与哔哩哔哩。",
            "AI、YouTube、Netflix、Disney+、TikTok 獨立選區，加上 Steam 與嗶哩嗶哩分流",
            "Свои группы для AI, YouTube, Netflix, Disney+, TikTok + Steam и Bilibili",
        ],
    ),
    // route
    (
        "route.add",
        ["Add rule", "添加规则", "新增規則", "Добавить правило"],
    ),
    (
        "route.all",
        ["Match all", "满足全部条件", "符合全部條件", "Все условия"],
    ),
    (
        "route.any",
        ["Match any", "满足任一条件", "符合任一條件", "Любое условие"],
    ),
    (
        "route.applied",
        [
            "Routing saved",
            "分流配置已保存",
            "分流設定已儲存",
            "Маршрутизация сохранена",
        ],
    ),
    (
        "route.automatic",
        [
            "Default automatic group",
            "全局自动选择",
            "全域自動選擇",
            "Общая автоматическая группа",
        ],
    ),
    (
        "route.back_rules",
        ["Back to rules", "返回规则", "返回規則", "К правилам"],
    ),
    (
        "route.bad_match",
        [
            "Complete each condition and check its format.",
            "请补全条件，并检查输入格式。",
            "請補齊條件，並檢查輸入格式。",
            "Заполните все условия и проверьте формат.",
        ],
    ),
    (
        "route.bad_name",
        [
            "Enter a pool name of 1–48 characters.",
            "请输入 1 到 48 个字符的节点池名称。",
            "請輸入 1 到 48 個字元的節點池名稱。",
            "Введите имя пула длиной от 1 до 48 символов.",
        ],
    ),
    (
        "route.base",
        ["Base profile", "基础方案", "基礎方案", "Профиль"],
    ),
    (
        "route.builtin",
        [
            "Built-in rules active",
            "内置规则可用",
            "內建規則可用",
            "Встроенные правила доступны",
        ],
    ),
    (
        "route.condition",
        ["Add condition", "添加条件", "新增條件", "Добавить условие"],
    ),
    (
        "route.conflict",
        [
            "This node is already used by another rule. Choose a different node or edit that rule first.",
            "其他规则正在使用此节点。请选择其他节点，或先修改已有规则。",
            "其他規則正在使用此節點。請選擇其他節點，或先修改現有規則。",
            "Узел уже используется. Выберите другой или измените связанное правило.",
        ],
    ),
    (
        "route.create_pool",
        ["New pool", "新建节点池", "新增節點池", "Новый пул"],
    ),
    (
        "route.custom_summary",
        [
            "Open to choose a preset or adjust built-in rules.",
            "选择预设或调整内置规则。",
            "選擇預設或調整內建規則。",
            "Выберите профиль или измените встроенные правила.",
        ],
    ),
    ("route.customized", ["Custom", "自定义", "自訂", "Свой"]),
    (
        "route.duplicate",
        [
            "This name is taken. Select the existing pool or choose another name.",
            "名称已被占用，请选择已有节点池或更换名称。",
            "名稱已被使用，請選取現有節點池或更換名稱。",
            "Выберите существующий пул или укажите другое имя.",
        ],
    ),
    ("route.edit", ["Edit", "编辑", "編輯", "Изменить"]),
    (
        "route.edit_rule",
        ["Edit rule", "编辑规则", "編輯規則", "Изменить правило"],
    ),
    (
        "route.eligible",
        [
            "{0} eligible nodes",
            "{0} 个候选节点",
            "{0} 個候選節點",
            "Доступно узлов: {0}",
        ],
    ),
    (
        "route.empty",
        [
            "Add nodes to use a proxy. You can already route directly or block traffic.",
            "添加节点后即可使用代理。目前可选直连或拦截。",
            "新增節點後即可使用代理。目前可選直連或封鎖。",
            "Для прокси добавьте узлы. Уже доступны прямое подключение и блокировка.",
        ],
    ),
    (
        "route.fallback",
        ["Default route", "默认出口", "預設出口", "По умолчанию"],
    ),
    (
        "route.filter",
        ["Filter nodes", "条件筛选", "條件篩選", "По условиям"],
    ),
    (
        "route.fixed",
        ["Fixed node", "固定节点", "固定節點", "Фиксированный узел"],
    ),
    (
        "route.gemini_full",
        [
            "Gemini + AI Studio + API",
            "Gemini、AI Studio 和 API",
            "Gemini、AI Studio 和 API",
            "Gemini, AI Studio и API",
        ],
    ),
    (
        "route.gemini_web",
        [
            "Gemini web",
            "Gemini 网页",
            "Gemini 網頁",
            "Веб-версия Gemini",
        ],
    ),
    ("route.group", ["Group", "规则组", "規則群組", "Группа"]),
    (
        "route.groups",
        [
            "Groups & text",
            "分组与文本",
            "群組與文字",
            "Группы и текст",
        ],
    ),
    (
        "route.inactive",
        [
            "Switch to Rule mode to apply these rules.",
            "切换到规则模式后，这些规则才会生效。",
            "切換到規則模式後，這些規則才會生效。",
            "Переключитесь в режим правил, чтобы применить их.",
        ],
    ),
    (
        "route.intro",
        [
            "The first matching rule applies.",
            "按顺序匹配，以首条命中的规则为准",
            "依序比對，以第一條符合的規則為準",
            "Действует первое совпадение",
        ],
    ),
    (
        "route.invalid",
        [
            "Check the conditions and select an available node.",
            "请检查匹配条件和候选节点。",
            "請檢查匹配條件和候選節點。",
            "Проверьте условия и узлы.",
        ],
    ),
    (
        "route.isolated",
        [
            "Preview · Local port 127.0.0.1:{0} · System proxy and TUN disabled",
            "预览版 · 本地端口 127.0.0.1:{0} · 系统代理和 TUN 已禁用",
            "預覽版 · 本機連接埠 127.0.0.1:{0} · 系統代理及 TUN 已停用",
            "Предпросмотр · 127.0.0.1:{0} · Системный прокси и TUN отключены",
        ],
    ),
    (
        "route.keyword",
        [
            "Node name contains",
            "按节点名称筛选",
            "依節點名稱篩選",
            "Имя содержит",
        ],
    ),
    (
        "route.limit",
        [
            "Filters apply together. If no eligible node remains, matching traffic is blocked.",
            "筛选条件同时生效。没有符合条件的节点时，命中的连接将被拦截。",
            "節點須符合所有篩選條件。沒有符合的節點時，會封鎖匹配的連線。",
            "Действуют все фильтры сразу. Если подходящих узлов нет, соединения блокируются.",
        ],
    ),
    (
        "route.manage",
        ["Node pools", "节点池", "節點池", "Пулы узлов"],
    ),
    (
        "route.manual",
        ["Select nodes", "手动指定", "手動指定", "Выбрать вручную"],
    ),
    (
        "route.missing",
        [
            "No eligible nodes",
            "无可用候选节点",
            "無可用候選節點",
            "Нет доступных узлов",
        ],
    ),
    (
        "route.only",
        [
            "Reserve for this rule",
            "仅供此规则使用",
            "僅供此規則使用",
            "Только для этого правила",
        ],
    ),
    (
        "route.only_hint",
        [
            "Other rules and groups skip this node. If it is removed, matching connections are blocked.",
            "其他规则和分组会排除此节点。节点被移除后，命中的连接将被拦截。",
            "其他規則和群組會排除此節點。移除節點後，符合的連線會遭封鎖。",
            "Другие правила и группы исключат этот узел. После его удаления подходящие соединения блокируются.",
        ],
    ),
    (
        "route.pick_method",
        ["Node selection", "选点策略", "選點策略", "Выбор узла"],
    ),
    (
        "route.pick_service",
        ["Choose service", "选择服务", "選擇服務", "Выберите сервис"],
    ),
    (
        "route.pool",
        [
            "Custom pool",
            "自定义节点池",
            "自訂節點池",
            "Настроить пул…",
        ],
    ),
    (
        "route.pool_busy",
        [
            "Reassign linked rules before deleting this pool.",
            "请先为关联规则更换出口，再删除节点池。",
            "請先變更關聯規則的出口，再刪除節點池。",
            "Перед удалением пула смените выход у связанных правил.",
        ],
    ),
    (
        "route.pool_name",
        [
            "Pool name (optional, for reuse)",
            "节点池名称（选填，方便复用）",
            "節點池名稱（選填，方便重用）",
            "Имя пула для повторного использования",
        ],
    ),
    (
        "route.pool_title",
        [
            "Pool name",
            "输入节点池名称",
            "輸入節點池名稱",
            "Название пула",
        ],
    ),
    (
        "route.pool_usage",
        [
            "Name the pool, then choose it as the exit for one or more rules.",
            "命名后，可在多条规则的出口菜单中选择这个节点池。",
            "為節點池命名後，就能在多條規則的出口選單中選用它。",
            "Дайте пулу имя. Затем его можно выбрать в качестве выхода для нескольких правил.",
        ],
    ),
    (
        "route.priority",
        ["My rules", "我的规则", "我的規則", "Мои правила"],
    ),
    (
        "route.protocols",
        ["All protocols", "全部协议", "全部協定", "Все протоколы"],
    ),
    (
        "route.remove",
        [
            "Delete this rule?",
            "删除这条规则？",
            "刪除此規則？",
            "Удалить это правило?",
        ],
    ),
    (
        "route.remove_pool",
        [
            "Delete this node pool?",
            "删除这个节点池？",
            "刪除此節點池？",
            "Удалить этот пул?",
        ],
    ),
    ("route.reserved", ["Reserved", "专用", "專用", "Выделенный"]),
    (
        "route.save_error",
        [
            "Could not save the rule. Check the data folder and try again.",
            "无法保存规则，请检查数据目录的写入权限后重试。",
            "無法儲存規則，請檢查資料目錄的寫入權限後重試。",
            "Не удалось сохранить правило. Проверьте доступ к папке данных и повторите попытку.",
        ],
    ),
    (
        "route.save_pool",
        ["Create pool", "创建节点池", "建立節點池", "Создать пул"],
    ),
    ("route.saved_pool", ["Pool", "节点池", "節點池", "Пул"]),
    ("route.service", ["Service", "服务", "服務", "Сервис"]),
    (
        "route.service_count",
        [
            "{0} enabled · {1}",
            "已启用 {0} 项 · {1}",
            "已啟用 {0} 項 · {1}",
            "Активно: {0} · {1}",
        ],
    ),
    (
        "route.service_hint",
        [
            "Choose a service or import a rule set from a file or URL.",
            "从服务库选择服务，或通过文件和链接导入规则集。",
            "從服務庫選擇服務，或透過檔案和連結匯入規則集。",
            "Выберите сервис или импортируйте набор из файла или по ссылке.",
        ],
    ),
    (
        "route.services",
        [
            "Services & rule sets",
            "服务与规则集",
            "服務與規則集",
            "Сервисы и наборы",
        ],
    ),
    (
        "route.sources",
        ["All subscriptions", "全部来源", "全部來源", "Все источники"],
    ),
    (
        "route.unavailable",
        [
            "Destination unavailable",
            "出口不可用",
            "出口無法使用",
            "Выход недоступен",
        ],
    ),
    (
        "route.unmatched",
        [
            "Used when no rule matches",
            "仅在没有规则命中时使用",
            "僅在沒有規則符合時使用",
            "Если нет совпадений",
        ],
    ),
    (
        "route.used",
        [
            "Used by {0} rules",
            "已关联 {0} 条规则",
            "已關聯 {0} 條規則",
            "Правил с этим пулом: {0}",
        ],
    ),
    // rules
    (
        "rules.added_tag",
        ["Added", "已添加", "已新增", "Добавлено"],
    ),
    (
        "rules.advanced",
        [
            "Rule sources",
            "规则源设置",
            "規則來源設定",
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
    (
        "rules.applied",
        [
            "Rules applied",
            "规则已应用",
            "已套用規則",
            "Правила применены",
        ],
    ),
    (
        "rules.block_ads",
        ["Block ads", "拦截广告", "攔截廣告", "Блокировать рекламу"],
    ),
    (
        "rules.block_ads_desc",
        [
            "Block domains in the geosite-category-ads-all list.",
            "拦截广告规则集中的域名。",
            "封鎖廣告規則集中的網域。",
            "Блокировать домены из списка geosite-category-ads-all.",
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
        "rules.count",
        ["{0} rules", "{0} 条规则", "{0} 條規則", "правил: {0}"],
    ),
    (
        "rules.custom_empty_hint",
        [
            "Create a group to share an exit or use Text to import rules in bulk.",
            "新建规则组可让多条规则共用出口。切换到文本模式可批量导入。",
            "建立規則群組可讓多條規則共用出口。切換至文字模式可批次匯入。",
            "Создайте группу с общим выходом или откройте текстовый режим для импорта.",
        ],
    ),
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
        "rules.custom_help",
        [
            "One per line: TYPE,VALUE,TARGET. Types: DOMAIN, DOMAIN-SUFFIX, DOMAIN-KEYWORD, DOMAIN-REGEX, IP-CIDR, SRC-IP-CIDR, PROCESS-NAME, PROCESS-PATH, DST-PORT, NETWORK, GEOSITE, GEOIP, RULE-SET (URL). TARGET: proxy, direct, reject or a group/node name. Use | for several values.",
            "每行一条：类型,值,目标。类型：DOMAIN、DOMAIN-SUFFIX、DOMAIN-KEYWORD、DOMAIN-REGEX、IP-CIDR、SRC-IP-CIDR、PROCESS-NAME、PROCESS-PATH、DST-PORT、NETWORK、GEOSITE、GEOIP、RULE-SET（链接）。目标：proxy、direct、reject 或分组/节点名称。多个值用 | 分隔。",
            "每行一條：類型,值,目標。類型：DOMAIN、DOMAIN-SUFFIX、DOMAIN-KEYWORD、DOMAIN-REGEX、IP-CIDR、SRC-IP-CIDR、PROCESS-NAME、PROCESS-PATH、DST-PORT、NETWORK、GEOSITE、GEOIP、RULE-SET（連結）。目標：proxy、direct、reject 或群組/節點名稱。多個值以 | 分隔。",
            "По одному в строке: ТИП,ЗНАЧЕНИЕ,ЦЕЛЬ. Типы: DOMAIN, DOMAIN-SUFFIX, DOMAIN-KEYWORD, DOMAIN-REGEX, IP-CIDR, SRC-IP-CIDR, PROCESS-NAME, PROCESS-PATH, DST-PORT, NETWORK, GEOSITE, GEOIP, RULE-SET (ссылка). ЦЕЛЬ: proxy, direct, reject или имя группы/узла. Несколько значений — через |.",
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
        "rules.delete_body",
        [
            "“{0}” will be removed.",
            "将移除“{0}”。",
            "將移除「{0}」。",
            "«{0}» будет удалён.",
        ],
    ),
    (
        "rules.delete_group_body",
        [
            "Delete “{0}”? Its rules will move to Ungrouped.",
            "删除「{0}」后，组内规则将移至「未分组」。",
            "刪除「{0}」後，群組內的規則會移至「未分組」。",
            "Удалить «{0}»? Правила перейдут в раздел «Без группы».",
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
        "rules.delete_title",
        [
            "Delete rule-set?",
            "删除规则集？",
            "刪除規則集？",
            "Удалить набор правил?",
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
        "rules.edit_cached",
        [
            "Opened the downloaded copy. Saves apply at once and last until its next download.",
            "已打开下载的副本。保存后立即生效，直到下次下载更新。",
            "已開啟下載的副本。儲存後立即生效，直到下次下載更新。",
            "Открыта загруженная копия. Изменения действуют сразу — до следующей загрузки.",
        ],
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
        "rules.edit_local",
        [
            "Opened in your text editor. Each save is applied automatically.",
            "已在文本编辑器中打开。每次保存都会自动生效。",
            "已在文字編輯器中開啟。每次儲存都會自動套用。",
            "Открыто в текстовом редакторе. Каждое сохранение применяется сразу.",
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
    (
        "rules.err_source",
        [
            "Enter a URL or an existing file",
            "请输入链接或已存在的文件路径",
            "請輸入連結或已存在的檔案路徑",
            "Укажите ссылку или существующий файл",
        ],
    ),
    ("rules.format", ["Format", "格式", "格式", "Формат"]),
    (
        "rules.format_auto",
        ["Auto detect", "自动识别", "自動識別", "Автоопределение"],
    ),
    (
        "rules.geoip_url",
        ["GeoIP URL", "GeoIP 地址", "GeoIP 網址", "URL GeoIP"],
    ),
    (
        "rules.geosite_url",
        ["Geosite URL", "Geosite 地址", "Geosite 網址", "URL geosite"],
    ),
    (
        "rules.goto_proxies",
        ["Proxies →", "代理页 →", "代理頁 →", "К прокси →"],
    ),
    (
        "rules.group_count",
        ["{0} rules", "{0} 条", "{0} 條", "{0} прав."],
    ),
    (
        "rules.group_drop_hint",
        [
            "Drag a text rule here to use this group’s exit.",
            "将文本规则拖到这里，使用本组的出口。",
            "將文字規則拖曳至此以使用此群組的出口。",
            "Перетащите сюда правило из списка, чтобы использовать выход группы.",
        ],
    ),
    (
        "rules.group_name",
        ["Group name", "分组名称", "分組名稱", "Название группы"],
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
        "rules.group_name_placeholder",
        [
            "Enter a group name",
            "输入分组名称",
            "輸入群組名稱",
            "Введите имя группы",
        ],
    ),
    (
        "rules.group_target",
        ["Group exit", "分组出口", "群組出口", "Выход группы"],
    ),
    (
        "rules.group_target_hint",
        [
            "Rules in this group share an exit. An independent group can select its own nodes.",
            "组内规则共用一个出口。启用独立节点组后，可单独设置选点策略。",
            "群組內的規則共用出口。啟用獨立節點群組後，可單獨設定選取策略。",
            "Все правила группы используют один выход. Для собственной группы узлов можно задать стратегию выбора.",
        ],
    ),
    (
        "rules.library_desc",
        [
            "Choose services to add to Rules. You can then change each exit or assign a node group.",
            "选择需要分流的服务，再为每项服务指定出口或独立节点组。",
            "選取要分流的服務，再為各項服務指定出口或獨立節點群組。",
            "Выберите сервисы, затем задайте каждому выход или отдельную группу узлов.",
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
        "rules.match_approx",
        [
            "Estimated match",
            "估算结果",
            "估計結果",
            "Примерная оценка",
        ],
    ),
    (
        "rules.match_builtin",
        [
            "Built-in rule",
            "内置规则",
            "內建規則",
            "Встроенное правило",
        ],
    ),
    (
        "rules.match_custom",
        [
            "Custom rule #{0}",
            "自定义规则 #{0}",
            "自訂規則 #{0}",
            "Своё правило #{0}",
        ],
    ),
    (
        "rules.match_custom_group",
        [
            "Custom group · {0}",
            "自定义分组 · {0}",
            "自訂分組 · {0}",
            "Своя группа · {0}",
        ],
    ),
    (
        "rules.match_fallback",
        [
            "Default route",
            "默认出口",
            "預設出口",
            "Выход по умолчанию",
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
        "rules.match_ruleset",
        [
            "Rule-set · {0}",
            "规则集 · {0}",
            "規則集 · {0}",
            "Набор · {0}",
        ],
    ),
    ("rules.mode_text", ["Text", "文本", "文字", "Текст"]),
    (
        "rules.mode_visual",
        ["Visual", "可视化", "視覺化", "Список"],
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
        "rules.name_hint",
        [
            "Rule set name",
            "输入规则集名称",
            "輸入規則集名稱",
            "Название набора правил",
        ],
    ),
    (
        "rules.new_group",
        ["New group", "新建分组", "新建分組", "Новая группа"],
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
        "rules.own_group_option",
        [
            "Own node group",
            "独立节点组",
            "獨立節點群組",
            "Своя группа узлов",
        ],
    ),
    (
        "rules.pick_app",
        ["Pick app", "选应用", "選應用", "Выбрать"],
    ),
    (
        "rules.pipeline_subtitle",
        [
            "Custom rules → Imported sets → Service presets → Default exit",
            "自定义规则 → 手动导入的规则集 → 服务预设 → 默认出口",
            "自訂規則 → 匯入的規則集 → 服務預設 → 預設出口",
            "Свои правила → Импортированные наборы → Сервисы → Выход по умолчанию",
        ],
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
        "rules.profile_confirm_body",
        [
            "Preset rule-sets and default fallback switches will update. Your custom rules and manually added rule-sets will be kept.",
            "这会替换方案内的规则集，更新国内直连、广告拦截和默认出口。自定义规则、节点池和手动添加的规则集会保留。",
            "將更新預設規則集與預設兜底開關；你的自訂規則與手動新增的規則集將完全保留。",
            "Обновятся только предустановленные наборы и правила по умолчанию. Ваши правила и добавленные вручную наборы сохранятся.",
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
        "rules.profiles_hint",
        [
            "Switch presets anytime — your custom rules and manually added rule-sets stay untouched.",
            "切换方案会调整基础分流，保留自定义规则、节点池和手动添加的规则集。",
            "隨時一鍵切換預設，不會影響你的自訂規則和手動新增的規則集。",
            "Переключайте в один клик — ваши правила и добавленные вручную наборы не затрагиваются.",
        ],
    ),
    (
        "rules.quick_placeholder_domain",
        [
            "Domain or URL",
            "输入域名或粘贴网址",
            "輸入網域或貼上網址",
            "Домен или URL",
        ],
    ),
    (
        "rules.quick_placeholder_geo",
        [
            "Category or country code",
            "输入分类或地区代码",
            "輸入分類或地區代碼",
            "Категория или код",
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
        "rules.quick_placeholder_keyword",
        [
            "Domain keyword",
            "输入域名关键词",
            "輸入網域關鍵字",
            "Ключевое слово",
        ],
    ),
    (
        "rules.quick_placeholder_other",
        ["Match value", "输入匹配内容", "輸入比對內容", "Значение"],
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
        "rules.quick_placeholder_process",
        ["Process name", "输入进程名", "輸入行程名稱", "Имя процесса"],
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
    ("rules.source", ["Source", "来源", "來源", "Источник"]),
    (
        "rules.source_hint",
        [
            "URL or local file path",
            "输入链接或本地文件路径",
            "輸入連結或本機檔案路徑",
            "URL или путь к файлу",
        ],
    ),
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
        "rules.template_desc",
        [
            "BoxPilot replaces {name} with the rule-set name.",
            "下载时会将 {name} 替换为规则集名称。",
            "下載時會將 {name} 替換為規則集名稱。",
            "При скачивании {name} заменяется именем набора.",
        ],
    ),
    (
        "rules.tester_placeholder",
        [
            "Test a domain, URL, IP or app (e.g. chatgpt.com, 1.1.1.1, steam.exe)",
            "输入域名、网址、IP 或进程名",
            "輸入網域、網址、IP 或應用名稱，立即查看命中哪條規則（如 chatgpt.com、steam.exe）",
            "Введите домен, URL, IP или процесс (напр. chatgpt.com, steam.exe)",
        ],
    ),
    (
        "rules.ungrouped",
        ["Ungrouped", "未分组", "未分組", "Без группы"],
    ),
    (
        "rules.ungrouped_drop_hint",
        [
            "Drop here to remove a rule from its group.",
            "拖到这里即可将规则移出分组。",
            "拖曳至此即可將規則移出群組。",
            "Перетащите сюда, чтобы убрать правило из группы.",
        ],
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
    // svc
    (
        "svc.ai",
        ["AI Services", "AI 服务", "AI 服務", "AI-сервисы"],
    ),
    (
        "svc.ai_desc",
        [
            "ChatGPT, Claude, Gemini, Antigravity, Cursor, Grok…",
            "ChatGPT、Claude、Gemini、Antigravity、Cursor、Grok 等",
            "ChatGPT、Claude、Gemini、Antigravity、Cursor、Grok 等",
            "ChatGPT, Claude, Gemini, Antigravity, Cursor, Grok…",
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
    // target
    ("target.direct", ["Direct", "直连", "直連", "Напрямую"]),
    ("target.proxy", ["Proxy", "代理", "代理", "Прокси"]),
    ("target.reject", ["Reject", "拦截", "攔截", "Блокировать"]),
];
