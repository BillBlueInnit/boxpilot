//! English, Simplified Chinese, Traditional Chinese, Russian.
pub(super) static STRINGS: &[super::Entry] = &[
    // btn
    ("btn.add", ["Add", "添加", "新增", "Добавить"]),
    (
        "btn.add_node",
        ["Add node", "添加节点", "新增節點", "Добавить узел"],
    ),
    (
        "btn.add_ruleset",
        ["Add rule-set", "添加规则集", "新增規則集", "Добавить набор"],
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
    (
        "btn.apply_rules",
        ["Apply rules", "应用规则", "套用規則", "Применить"],
    ),
    ("btn.browse", ["Browse…", "浏览…", "瀏覽…", "Обзор…"]),
    ("btn.cancel", ["Cancel", "取消", "取消", "Отмена"]),
    ("btn.change_node", ["Change", "切换", "切換", "Сменить"]),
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
        "btn.check_updates",
        [
            "Check for updates",
            "检查更新",
            "檢查更新",
            "Проверить обновления",
        ],
    ),
    ("btn.close", ["Close", "关闭", "關閉", "Закрыть"]),
    (
        "btn.close_all",
        ["Close all", "全部断开", "全部中斷", "Закрыть все"],
    ),
    ("btn.connect", ["Connect", "连接", "連線", "Подключить"]),
    ("btn.copy", ["Copy", "复制", "複製", "Копировать"]),
    (
        "btn.copy_command",
        ["Copy command", "复制命令", "複製指令", "Копировать команду"],
    ),
    (
        "btn.copy_json",
        ["Copy JSON", "复制 JSON", "複製 JSON", "Копировать JSON"],
    ),
    ("btn.delete", ["Delete", "删除", "刪除", "Удалить"]),
    ("btn.disable", ["Disable", "停用", "停用", "Отключить"]),
    (
        "btn.disable_all",
        ["Disable all", "全部停用", "全部停用", "Отключить все"],
    ),
    (
        "btn.disconnect",
        ["Disconnect", "断开连接", "中斷連線", "Отключить"],
    ),
    ("btn.done", ["Done", "完成", "完成", "Готово"]),
    (
        "btn.download_core",
        ["Download core", "下载内核", "下載核心", "Скачать ядро"],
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
        "btn.downloading",
        ["Downloading…", "正在下载…", "正在下載…", "Загрузка…"],
    ),
    ("btn.enable", ["Enable", "启用", "啟用", "Включить"]),
    (
        "btn.enable_all",
        ["Enable all", "全部启用", "全部啟用", "Включить все"],
    ),
    ("btn.follow", ["Follow", "跟随", "跟隨", "Следить"]),
    ("btn.grant", ["Grant", "授权", "授權", "Разрешить"]),
    (
        "btn.grant_tun",
        ["Grant permission", "授权", "授權", "Разрешить"],
    ),
    ("btn.import", ["Import", "导入", "匯入", "Импорт"]),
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
        "btn.manage_list",
        ["Edit list", "编辑名单", "編輯名單", "Список"],
    ),
    ("btn.open", ["Open", "打开", "開啟", "Открыть"]),
    ("btn.paste", ["Paste", "粘贴", "貼上", "Вставить"]),
    (
        "btn.real_latency",
        ["Real latency", "真实延迟", "真實延遲", "Реальная задержка"],
    ),
    (
        "btn.record_start",
        ["Start recording", "开始记录", "開始記錄", "Начать запись"],
    ),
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
        "btn.reinstall",
        [
            "Reinstall latest",
            "重新安装最新版",
            "重新安裝最新版",
            "Переустановить",
        ],
    ),
    (
        "btn.release_notes",
        ["Release notes", "更新说明", "更新說明", "Что нового"],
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
        "btn.restart_admin",
        [
            "Restart as administrator",
            "以管理员身份重启",
            "以系統管理員身分重新啟動",
            "Перезапустить от администратора",
        ],
    ),
    (
        "btn.restart_admin_short",
        [
            "Restart as admin",
            "以管理员身份重启",
            "以系統管理員身分重新啟動",
            "Перезапуск от администратора",
        ],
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
    ("btn.save", ["Save", "保存", "儲存", "Сохранить"]),
    ("btn.select", ["Select", "选择", "選取", "Выбрать"]),
    (
        "btn.select_all",
        ["Select all", "全选", "全選", "Выбрать все"],
    ),
    (
        "btn.select_none",
        ["Clear selection", "取消全选", "取消全選", "Снять выбор"],
    ),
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
        "btn.speed_test",
        ["Speed test", "测速", "測速", "Тест скорости"],
    ),
    (
        "btn.stop_speed",
        ["Stop test", "停止测速", "停止測速", "Остановить"],
    ),
    (
        "btn.test_latency",
        ["Test latency", "测试延迟", "測試延遲", "Проверить задержку"],
    ),
    (
        "btn.test_rules",
        ["Test route", "路由测试", "路由測試", "Проверить маршрут"],
    ),
    ("btn.update", ["Update", "更新", "更新", "Обновить"]),
    (
        "btn.update_all",
        ["Update all", "全部更新", "全部更新", "Обновить все"],
    ),
    (
        "btn.update_now",
        ["Update now", "立即更新", "立即更新", "Обновить"],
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
        "btn.view_all",
        [
            "View all {0}",
            "查看全部 {0} 个",
            "檢視全部 {0} 個",
            "Показать все ({0})",
        ],
    ),
    // bulk
    (
        "bulk.delete_body",
        [
            "{0} items will be removed.",
            "将移除 {0} 个项目。",
            "將移除 {0} 個項目。",
            "Будет удалено элементов: {0}.",
        ],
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
        "bulk.selected",
        ["{0} selected", "已选 {0} 项", "已選 {0} 項", "Выбрано: {0}"],
    ),
    // chart
    (
        "chart.peak",
        ["peak {0}", "峰值 {0}", "峰值 {0}", "пик {0}"],
    ),
    ("chart.traffic", ["Traffic", "流量", "流量", "Трафик"]),
    // core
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
        "core.checking",
        [
            "Checking for updates…",
            "正在检查更新…",
            "正在檢查更新…",
            "Проверка обновлений…",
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
        "core.installed",
        ["Installed", "已安装", "已安裝", "Установлено"],
    ),
    (
        "core.installing",
        ["Installing…", "正在安装…", "正在安裝…", "Установка…"],
    ),
    (
        "core.not_installed",
        ["Not installed", "未安装", "未安裝", "Не установлено"],
    ),
    (
        "core.not_installed_long",
        [
            "Download the core to connect.",
            "下载内核后即可连接。",
            "下載核心後即可連線。",
            "Скачайте ядро для подключения.",
        ],
    ),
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
        "core.uptodate",
        [
            "Up to date ({0})",
            "已是最新 ({0})",
            "已是最新 ({0})",
            "Актуальная версия ({0})",
        ],
    ),
    // dash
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
        "dash.detail_running",
        [
            "{0} mode · {1} · {2}",
            "{0}模式 · {1} · {2}",
            "{0}模式 · {1} · {2}",
            "Режим «{0}» · {1} · {2}",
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
        "dash.no_nodes",
        [
            "Add a subscription or a local node to get started.",
            "请先添加订阅或本地节点。",
            "請先新增訂閱或本機節點。",
            "Добавьте подписку или локальный узел.",
        ],
    ),
    (
        "dash.now_using",
        ["Now using", "当前节点", "目前節點", "Сейчас используется"],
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
    (
        "dash.rules_custom",
        ["{0} active", "{0} 条生效", "{0} 條生效", "активно: {0}"],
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
        "dash.via_sysproxy",
        [
            "system proxy :{0}",
            "系统代理 :{0}",
            "系統代理 :{0}",
            "системный прокси :{0}",
        ],
    ),
    // err
    (
        "err.core_missing",
        [
            "The sing-box core is not installed. Download it in Settings.",
            "尚未安装 sing-box 内核，请在设置中下载。",
            "尚未安裝 sing-box 核心，請在設定中下載。",
            "Ядро sing-box не установлено. Скачайте его в настройках.",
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
        "err.tun_admin",
        [
            "TUN mode requires administrator rights.",
            "TUN 模式需要管理员权限。",
            "TUN 模式需要系統管理員權限。",
            "Для режима TUN нужны права администратора.",
        ],
    ),
    // mode
    ("mode.direct", ["Direct", "直连", "直連", "Напрямую"]),
    ("mode.global", ["Global", "全局", "全域", "Глобальный"]),
    ("mode.rule", ["Rule", "规则", "規則", "Правила"]),
    // nav
    (
        "nav.connections",
        ["Connections", "连接", "連線", "Соединения"],
    ),
    ("nav.dashboard", ["Dashboard", "仪表盘", "儀表板", "Обзор"]),
    ("nav.logs", ["Logs", "日志", "日誌", "Журнал"]),
    ("nav.proxies", ["Proxies", "代理", "代理", "Прокси"]),
    ("nav.rules", ["Rules", "规则", "規則", "Правила"]),
    ("nav.settings", ["Settings", "设置", "設定", "Настройки"]),
    (
        "nav.subscriptions",
        ["Subscriptions", "订阅", "訂閱", "Подписки"],
    ),
    // notice
    (
        "notice.core_download_failed",
        [
            "Core download failed: {0}",
            "内核下载失败：{0}",
            "核心下載失敗：{0}",
            "Не удалось скачать ядро: {0}",
        ],
    ),
    ("notice.core_exited", ["{0}", "{0}", "{0}", "{0}"]),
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
        "notice.save_failed",
        [
            "Saving failed: {0}",
            "保存失败：{0}",
            "儲存失敗：{0}",
            "Не удалось сохранить: {0}",
        ],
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
        "notice.state_recovery",
        [
            "Engine state was interrupted. Restart BoxPilot before saving.",
            "引擎状态更新中断，请重启 BoxPilot 后再保存。",
            "引擎狀態更新中斷，請重新啟動 BoxPilot 後再儲存。",
            "Обновление состояния прервано. Перезапустите BoxPilot перед сохранением.",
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
        "notice.sub_failed",
        ["{0}: {1}", "{0}：{1}", "{0}：{1}", "{0}: {1}"],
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
        "notice.update_available",
        [
            "BoxPilot {0} is available. Open Settings to update.",
            "BoxPilot {0} 已发布，可在设置中更新。",
            "BoxPilot {0} 已發佈，可在設定中更新。",
            "Доступна BoxPilot {0}. Обновите в настройках.",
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
    // quick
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
    ("quick.mode", ["Mode", "模式", "模式", "Режим"]),
    (
        "quick.mode_desc",
        [
            "Rule follows your routing policy. Global uses the proxy by default.",
            "规则模式根据规则选择出口，全局模式默认使用代理。",
            "規則模式依規則選擇出口，全域模式預設使用代理。",
            "В режиме правил выход зависит от правил. В глобальном режиме по умолчанию используется прокси.",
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
        "quick.title",
        [
            "Quick settings",
            "快捷设置",
            "快速設定",
            "Быстрые настройки",
        ],
    ),
    (
        "quick.tun",
        ["TUN mode", "TUN 模式", "TUN 模式", "Режим TUN"],
    ),
    (
        "quick.tun_desc",
        [
            "Route traffic through a virtual network adapter.",
            "通过虚拟网卡接管网络流量。",
            "透過虛擬網卡接管網路流量。",
            "Направлять трафик через виртуальный сетевой адаптер.",
        ],
    ),
    (
        "quick.tun_desc_admin",
        [
            "Use a virtual adapter. Administrator rights are required.",
            "通过虚拟网卡接管流量，需要管理员权限。",
            "透過虛擬網卡接管流量，需要系統管理員權限。",
            "Для виртуального адаптера нужны права администратора.",
        ],
    ),
    (
        "quick.tun_desc_grant",
        [
            "Use a virtual adapter. Authorize it with your password on first use.",
            "通过虚拟网卡接管流量，首次使用时需要输入密码授权。",
            "透過虛擬網卡接管流量，首次使用時需要輸入密碼授權。",
            "При первом включении виртуального адаптера потребуется пароль.",
        ],
    ),
    // stat
    (
        "stat.current",
        ["current speed", "当前速度", "目前速度", "текущая скорость"],
    ),
    ("stat.download", ["Download", "下载", "下載", "Загрузка"]),
    (
        "stat.from_subs",
        [
            "from {0} subscription(s)",
            "来自 {0} 个订阅",
            "來自 {0} 個訂閱",
            "подписок: {0}",
        ],
    ),
    ("stat.nodes", ["Nodes", "节点", "節點", "Узлы"]),
    (
        "stat.session",
        ["Session", "本次会话", "本次工作階段", "Сеанс"],
    ),
    ("stat.upload", ["Upload", "上传", "上傳", "Отдача"]),
    // status
    (
        "status.connected",
        ["Connected", "已连接", "已連線", "Подключено"],
    ),
    (
        "status.connecting",
        ["Connecting…", "正在连接…", "正在連線…", "Подключение…"],
    ),
    (
        "status.disconnected",
        ["Disconnected", "未连接", "未連線", "Отключено"],
    ),
    (
        "status.disconnecting",
        ["Disconnecting…", "正在断开…", "正在中斷…", "Отключение…"],
    ),
    ("status.error", ["Error", "错误", "錯誤", "Ошибка"]),
    (
        "status.failed",
        [
            "Connection failed",
            "连接失败",
            "連線失敗",
            "Ошибка подключения",
        ],
    ),
    // time
    ("time.ago", ["{0} ago", "{0}前", "{0}前", "{0} назад"]),
    ("time.d", ["{0}d", "{0} 天", "{0} 天", "{0} д"]),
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
    ("time.just_now", ["just now", "刚刚", "剛剛", "только что"]),
    ("time.m", ["{0}m", "{0} 分钟", "{0} 分鐘", "{0} мин"]),
    ("time.manual", ["manual", "手动", "手動", "вручную"]),
    ("time.s", ["{0}s", "{0} 秒", "{0} 秒", "{0} с"]),
    // tip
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
    ("tip.clear", ["Clear", "清空", "清除", "Очистить"]),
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
        "tip.copy_url",
        ["Copy URL", "复制链接", "複製連結", "Копировать ссылку"],
    ),
    ("tip.delete", ["Delete", "删除", "刪除", "Удалить"]),
    ("tip.edit", ["Edit", "编辑", "編輯", "Изменить"]),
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
    ("tip.enabled", ["Enabled", "启用", "啟用", "Включено"]),
    ("tip.move_down", ["Move down", "下移", "下移", "Ниже"]),
    ("tip.move_up", ["Move up", "上移", "上移", "Выше"]),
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
        "tip.paste",
        [
            "Add from a link or content on the clipboard",
            "从剪贴板中的链接或内容添加",
            "從剪貼簿中的連結或內容新增",
            "Добавить ссылку или текст из буфера обмена",
        ],
    ),
    (
        "tip.real_latency",
        [
            "Measure the time to open a new HTTPS connection through each visible node.",
            "逐个测试通过当前可见节点建立新 HTTPS 连接所需的时间。",
            "逐一測試透過目前可見節點建立新 HTTPS 連線所需的時間。",
            "Измерить время нового HTTPS-соединения через каждый показанный узел.",
        ],
    ),
    (
        "tip.record",
        [
            "Keep new log entries in memory. Turn this off to reduce memory use.",
            "将新日志保存在内存中。关闭后可减少内存占用。",
            "將新日誌保存在記憶體中。關閉後可減少記憶體用量。",
            "Хранить новые записи в памяти. Отключите для экономии памяти.",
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
        "tip.share",
        [
            "Copy share link",
            "复制分享链接",
            "複製分享連結",
            "Копировать ссылку узла",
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
        "tip.speed_test",
        [
            "Download speed and real latency of the nodes shown, one at a time (up to 20 MB each)",
            "逐个测试所显示节点的下载速度和真实延迟（每个最多 20 MB）",
            "逐一測試所顯示節點的下載速度和真實延遲（每個最多 20 MB）",
            "Скорость загрузки и реальная задержка показанных узлов по очереди (до 20 МБ на узел)",
        ],
    ),
    (
        "tip.update_now",
        ["Update now", "立即更新", "立即更新", "Обновить сейчас"],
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
    // tray
    ("tray.mode", ["Mode", "模式", "模式", "Режим"]),
    ("tray.quit", ["Quit", "退出", "結束", "Выход"]),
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
    // win
    ("win.close", ["Close", "关闭", "關閉", "Закрыть"]),
    (
        "win.maximize",
        ["Maximize", "最大化", "最大化", "Развернуть"],
    ),
    ("win.minimize", ["Minimize", "最小化", "最小化", "Свернуть"]),
    ("win.restore", ["Restore", "还原", "還原", "Восстановить"]),
];
