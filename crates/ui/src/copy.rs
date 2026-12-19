pub const RESTORE: &str = "显示 Rainfall";
pub const EXIT: &str = "退出 Rainfall";
pub const APP: &str = "Rainfall";
pub const SEARCH: &str = "搜索下载任务";
pub const DOWNLOADS: &str = "下载";
pub const PAGES: [&str; 3] = [DOWNLOADS, "统计", "设置"];
pub const APPEARANCE: &str = "外观";
pub const THEME: &str = "主题";
pub const THEMES: [&str; 4] = ["跟随系统", "素瓷浅色", "曜石暗色", "经典岩青"];
pub const BACKDROP: &str = "窗口材质";
pub const BACKDROPS: [&str; 5] = ["纯色", "云母", "深云母", "亚克力", "液态玻璃"];
pub const TOAST_PLACEMENT: &str = "通知位置";
pub const TOAST_PLACEMENTS: [&str; 6] = ["左上", "顶中", "右上", "左下", "底中", "右下"];
pub const TEST_TOAST: &str = "示例通知";
pub const TEST_TOAST_TITLE: &str = "应用内通知预览";
pub const TEST_TOAST_BODY: &str =
    "浮层自动适配当前材质与高可读磨砂浓度，覆盖于任务表之上依然清晰。";
pub const TOAST_COPIED_URL_TITLE: &str = "已复制下载链接";
pub const TOAST_COPIED_CODE_TITLE: &str = "已复制主题短码";
pub const TOAST_APPLIED_CODE_TITLE: &str = "已应用主题短码";
pub const TOAST_RESET_PALETTE_TITLE: &str = "已恢复预设色板";
pub const TOAST_ADDED_TITLE: &str = "已添加下载任务";
pub const TOAST_COMPLETED_TITLE: &str = "下载完成";
pub const TOAST_FAILED_TITLE: &str = "下载中断";
pub const HISTORY_FILTERS: [&str; 6] = [
    "全部",
    "近 24 小时",
    "近 7 天",
    "近 30 天",
    "30 天前",
    "文件丢失",
];
pub const HISTORY_TITLE: &str = "下载历史";
pub const DOWNLOAD_AGAIN: &str = "重新下载…";
pub const CLEAR_HISTORY: &str = "清理当前结果…";
pub const HISTORY_KEEP: &str = "仅移除当前筛选结果中的已完成记录，保留本地文件。";
pub const TOAST_DIR_UPDATED_TITLE: &str = "默认下载目录已更新";
pub const TOAST_ROUTE_UPDATED_TITLE: &str = "已更新任务下载路线";
pub const ROUTE_DIRECT: &str = "直连";
pub const ROUTE_PROXY: &str = "代理";
pub const ROUTE_MIRROR_DIRECT: &str = "镜像·直连";
pub const ROUTE_MIRROR_PROXY: &str = "镜像·代理";
pub const ROUTE_FALLBACK_DIRECT: &str = "回退·直连";
pub const ROUTE_FALLBACK_PROXY: &str = "回退·代理";
pub const ROUTE_TITLE_DIRECT: &str = "直连传输";
pub const ROUTE_TITLE_PROXY: &str = "代理传输";
pub const ROUTE_TITLE_MIRROR_DIRECT: &str = "镜像加速 · 直连";
pub const ROUTE_TITLE_MIRROR_PROXY: &str = "镜像加速 · 代理";
pub const ROUTE_TITLE_FALLBACK_DIRECT: &str = "已回退原站 · 直连";
pub const ROUTE_TITLE_FALLBACK_PROXY: &str = "已回退原站 · 代理";
pub const ROUTE_PREDICTED_TAG: &str = "预计";
pub const ROUTE_OBSERVED_TAG: &str = "实测";
pub const ROUTE_LABEL: &str = "下载路线";
pub const ROUTE_TRANSPORT: &str = "出口方式";
pub const ROUTE_TRANSPORT_DIRECT: &str = "直连";
pub const ROUTE_TRANSPORT_SYSTEM: &str = "系统代理";
pub const ROUTE_TRANSPORT_MANUAL: &str = "手动代理";
pub const ROUTE_PROXY_ENDPOINT: &str = "代理端点";
pub const ROUTE_MIRROR_SOURCE: &str = "加速镜像";
pub const ROUTE_MIRROR_FALLBACK_NOTE: &str = "镜像不可用，已在 0 字节自动回退原站";
pub const ROUTE_ORIGIN_HOST: &str = "原始主机";
pub const ROUTE_EFFECTIVE_HOST: &str = "实际落点";
pub const ROUTE_MATCH_REASON: &str = "命中规则";
pub const ROUTE_OVERRIDE_LABEL: &str = "任务路线策略";
pub const ROUTE_OVERRIDES: [&str; 3] = ["自动分流", "强制直连", "强制代理"];
pub const ROUTE_OVERRIDE_SHORT: [&str; 3] = ["自动", "直连", "代理"];
pub const ROUTE_OVERRIDE_MENU: [&str; 3] = ["路线：自动分流", "路线：强制直连", "路线：强制代理"];
pub const ROUTE_PREVIEW_EMPTY: &str = "输入有效链接后自动预判下载路线";
pub const ROUTE_RESUME_NOTE: &str = "将在下次启动或继续下载时生效";
pub const NETWORK_SETTINGS: &str = "网络与镜像";
pub const NET_PROXY_CARD_TITLE: &str = "代理与分流策略";
pub const NET_PROXY_CARD_HINT: &str = "本机回环与局域网私网始终直连；代理凭据不写入配置文件。";
pub const NET_PROXY_MODE: &str = "代理出口";
pub const NET_PROXY_MODES: [&str; 3] = ["跟随系统", "全局直连", "手动代理"];
pub const NET_PROXY_URL: &str = "手动代理地址";
pub const NET_PROXY_URL_PLACEHOLDER: &str = "http://127.0.0.1:7897 或 socks5://127.0.0.1:7897";
pub const NET_PROXY_URL_HINT: &str =
    "支持 http / https / socks5 / socks5h 协议，禁止在地址中内嵌用户名或密码。";
pub const NET_APPLY: &str = "应用";
pub const NET_SAVE_RULES: &str = "保存规则";
pub const NET_SPLIT_MODE: &str = "默认分流方向";
pub const NET_SPLIT_MODES: [&str; 2] = ["默认直连（推荐）", "默认代理"];
pub const NET_SPLIT_HINT: &str = "默认直连：高校与国内镜像正常直连，仅命中代理规则的海外源走代理；默认代理：仅直连白名单绕过代理。";
pub const NET_BUILTIN_DIRECT_TITLE: &str = "国内高校与软件镜像直连";
pub const NET_BUILTIN_DIRECT_DESC: &str =
    "匹配 *.edu.cn、aliyun / tencent / huawei / 163 / sohu 与 hf-mirror.com";
pub const NET_BUILTIN_HF_TITLE: &str = "HuggingFace 域名组走代理";
pub const NET_BUILTIN_HF_DESC: &str = "匹配 huggingface.co、*.hf.co（含 302 跳转后的 CDN）";
pub const NET_BUILTIN_GH_TITLE: &str = "GitHub 域名组走代理";
pub const NET_BUILTIN_GH_DESC: &str =
    "匹配 github.com、*.githubusercontent.com、*.githubassets.com";
pub const NET_CUSTOM_DIRECT: &str = "自定义直连域名";
pub const NET_CUSTOM_DIRECT_PLACEHOLDER: &str = "逗号或空格分隔，如：*.edu.cn, mirrors.example.com";
pub const NET_CUSTOM_PROXY: &str = "自定义代理域名";
pub const NET_CUSTOM_PROXY_PLACEHOLDER: &str = "逗号或空格分隔，如：example.org, *.cdn.example.net";
pub const NET_MIRROR_CARD_TITLE: &str = "镜像站加速与 0 字节回退";
pub const NET_MIRROR_CARD_HINT: &str =
    "默认关闭，按需显式开启；镜像仅在 0 字节探测期自动回退原站，已落盘断点严格锁源。";
pub const NET_MIRROR_HF_NAME: &str = "HuggingFace 镜像";
pub const NET_MIRROR_HF_DESC: &str =
    "替换主机名（huggingface.co → 镜像主机），命中直连规则可免代理加速";
pub const NET_MIRROR_GH_NAME: &str = "GitHub 加速镜像";
pub const NET_MIRROR_GH_DESC: &str =
    "前缀拼接（github.com / raw.githubusercontent.com），请填写自建或可信地址";
pub const NET_MIRROR_GH_PLACEHOLDER: &str = "例如：https://mirror.example.com/";
pub const NET_TESTER_CARD_TITLE: &str = "实时下载路线测试器";
pub const NET_TESTER_CARD_HINT: &str =
    "不发起真实网络请求，按当前配置即时预判路线；悬停角标可查看完整规则与主机落点。";
pub const NET_TESTER_PLACEHOLDER: &str = "粘贴任意 HTTP / HTTPS 下载链接测试命中结果…";
pub const NET_TESTER_EXAMPLES: [(&str, &str); 3] = [
    (
        "清华镜像",
        "https://mirrors.tuna.tsinghua.edu.cn/ubuntu-releases/24.04/ubuntu.iso",
    ),
    (
        "HuggingFace",
        "https://huggingface.co/Qwen/Qwen2.5-7B/resolve/main/model.safetensors",
    ),
    (
        "GitHub Release",
        "https://github.com/rust-lang/rust/releases/download/1.86.0/rust.tar.gz",
    ),
];
pub const TOAST_NETWORK_SAVED_TITLE: &str = "网络与镜像策略已更新";
pub const TOAST_NETWORK_SAVED_BODY: &str = "新配置已立即同步至下载引擎并自动保存。";
pub const NET_ERR_PROXY_REQUIRED: &str =
    "手动代理模式需要填写有效的代理地址，例如 http://127.0.0.1:7897。";
pub const NET_ERR_PROXY_SCHEME: &str =
    "代理地址格式无效，仅支持 http / https / socks5 / socks5h 且须包含主机名。";
pub const NET_ERR_PROXY_CREDS: &str = "出于安全考虑，禁止在设置中保存包含用户名或密码的代理地址。";
pub const NET_ERR_MIRROR_TARGET_REQUIRED: &str =
    "开启该镜像前，请先填写有效的镜像主机名或前缀地址。";
pub const NET_ERR_MIRROR_URL: &str =
    "镜像地址格式无效，请使用不含用户名密码的 http:// 或 https:// 地址。";
pub const NET_ERR_GENERIC: &str = "网络与镜像配置无效，请检查输入格式后重试。";
pub const QUICK_SETTINGS: &str = "外观与限速速调";
pub const OPEN_FULL_SETTINGS: &str = "打开完整设置…";
pub const DENSITY: &str = "表格密度";
pub const DENSITIES: [&str; 3] = ["紧凑", "标准", "舒适"];
pub const LIST_STYLE: &str = "列表样式";
pub const LIST_STYLES: [&str; 2] = ["表格", "任务卡片"];
pub const OVERVIEW: &str = "概况带";
pub const MODES: [&str; 3] = ["自动", "始终显示", "隐藏"];
pub const RANGES: [&str; 4] = ["5 分钟", "30 分钟", "2 小时", "24 小时"];
pub fn no_samples(range: usize) -> String {
    format!("最近 {} 没有下载数据", RANGES[range])
}
pub const SHORTCUTS: &str = "快捷键";
pub const KEYS: [(&str, &str); 18] = [
    ("切换页面", "Ctrl+1 / 2 / 3"),
    ("上一页 / 下一页", "Ctrl+Shift+Tab / Ctrl+Tab"),
    ("按状态筛选任务", "Alt+1 .. 5"),
    (NEW, "Ctrl+N"),
    ("粘贴识别下载链接", "Ctrl+V"),
    (SEARCH, "Ctrl+F"),
    (DETAILS, "Ctrl+I"),
    ("设置", "Ctrl+,"),
    ("聚焦下载列表", "F6"),
    ("暂停可见任务", "Ctrl+Shift+P"),
    ("继续可续传的暂停任务", "F5"),
    ("临时冻结界面刷新", "按住 Ctrl"),
    (COPY_URL, "Ctrl+C"),
    (OPEN_FILE, "Enter"),
    (REVEAL, "Ctrl+Enter"),
    (RETRY_NOW, "Ctrl+R"),
    (REMOVE, "Del"),
    (EXIT, "Ctrl+Q"),
];

pub const COLUMNS: [(&str, &str); 6] = [
    ("name", "文件名"),
    ("size", "大小"),
    ("progress", "进度"),
    ("speed", "速度"),
    ("remaining", "剩余"),
    ("status", "状态"),
];
pub const NEW: &str = "新建下载…";
pub const NEW_HINT: &str = "新建下载…  Ctrl+N";
pub const PAUSE: &str = "暂停";
pub const RESUME: &str = "继续";
pub const PAUSE_ALL: &str = "全部暂停";
pub const RESUME_ALL: &str = "全部继续";
pub const OPEN_DOWNLOADS_DIR: &str = "打开默认下载目录";
pub const CLEAR_COMPLETED: &str = "清理已完成记录…";
pub const MORE_ACTIONS: &str = "更多操作";

pub const DETAILS: &str = "任务详情";
pub const DETAIL_HINT: &str = "展开或收起右侧任务详情抽屉  Ctrl+I";
pub const COPY_URL: &str = "复制链接";
pub const GONE: &str = "任务已移除";
pub const TRANSFERRED: &str = "已下载";
pub const CURRENT_RATE: &str = "下载速度";
pub const REMAINING: &str = "剩余时间";
pub const LOCATION: &str = "保存位置";
pub const SOURCE_URL: &str = "原始链接";
pub const RESUME_CAPABILITY: &str = "续传能力";
pub const RESUMABLE_YES: &str = "支持断点续传";
pub const RESUMABLE_NO: &str = "仅单流（不可续传）";
pub const VALIDATOR_LABEL: &str = "远端验证器";
pub const LOCAL_CHECK_LABEL: &str = "本地文件核验";
pub const LOCAL_NORMAL: &str = "文件完整正常";
pub const RETRY_COUNT_LABEL: &str = "已重试次数";
pub const SEGMENTS_HEADING: &str = "分段落盘账本";
pub const PROTOCOL_HEADING: &str = "传输与校验事实";
pub fn segment_range(ix: usize, start: &str, end: &str) -> String {
    format!("#{}  [{start} .. {end})", ix + 1)
}
pub const EMPTY: &str = "还没有下载任务";
pub const CLEAR: &str = "清空搜索";
pub fn no_match(query: &str) -> String {
    format!("没有匹配“{query}”的任务")
}

pub const ACTIVE: &str = "进行中";
pub const QUEUED: &str = "等待中";
pub const COMPLETED_LABEL: &str = "已完成";
pub const ABNORMAL_LABEL: &str = "异常";
pub const FILTER_ALL: &str = "全部";
pub const FILTER_EMPTY: &str = "当前筛选下没有下载任务";
pub const SHOW_ALL: &str = "查看全部任务";
pub const SPEED: &str = "总速度";
pub const LIMIT: &str = "限速";
pub const UNLIMITED: &str = "不限";
pub const NEW_TITLE: &str = "新建下载";
pub const URL: &str = "链接";
pub const SAVE: &str = "保存到";
pub const NAME: &str = "文件名";
pub const DEFAULT_DIR: &str = "系统下载目录";
pub const AUTO_NAME: &str = "使用链接中的文件名";

pub const CLOSE: &str = "关闭";
pub const START: &str = "开始下载";
pub const INVALID_URL: &str = "请输入包含主机名的 HTTP 或 HTTPS 链接。";

use rainfall_app::{Fault, TaskState};
pub const IMMEDIATE: &str = "立即开始";
pub const ADD: &str = "添加任务";
pub const LOADING: &str = "正在读取任务列表…";
pub const NO_DATABASE: &str = "无法读取任务列表，请检查下方提示。";
pub const RESTART: &str = "从头下载";
pub const RESTART_INFO: &str = "无法安全续传。将保留原文件，另建文件从头下载。";
pub const CANCEL: &str = "取消";
pub const NON_RESUMABLE: &str = "此文件不支持续传，暂停后将从头下载。";
pub const CONTROLS: &str = "暂停或继续  Space";
pub const UNKNOWN: &str = "—";
pub fn restart_title(name: &str) -> String {
    format!("重新下载「{name}」？")
}
pub fn active_count(n: usize) -> String {
    format!("{n} 个进行中")
}
pub const HERO_OVERVIEW: &str = "传输总览";
pub const HERO_VELOCITY: &str = "实时速率";
pub const QUEUE_IDLE: &str = "队列空闲";
pub const SWAP_VELOCITY: &str = "点击切换实时总速度与峰值速度";
pub fn unknown_count(n: usize) -> String {
    format!("+{n} 个未知大小")
}
pub const EDITION_PORTABLE: &str = "轻量版";
pub const EDITION_STANDARD: &str = "普通版";
pub const REFRESH_PAUSED: &str = "已暂停刷新";
pub const PAUSE_REFRESH_HINT: &str = "暂停或恢复界面刷新（按住 Ctrl 可临时冻结）";
pub fn refresh_every(ms: u16) -> &'static str {
    match ms {
        500 => "每 0.5 秒刷新",
        2000 => "每 2 秒刷新",
        _ => "每 1 秒刷新",
    }
}
pub fn global_limit_status(rate: &str) -> String {
    format!("{GLOBAL_RATE}：{rate}")
}
pub fn fault(f: Fault) -> &'static str {
    match f {
        Fault::Invalid => "请检查下载链接和完整的保存目录。",
        Fault::FileChanged => "文件已移动或修改，已保留记录。请核对保存位置后仅移除记录。",
        Fault::DeleteFile => "无法删除文件，已保留记录。请关闭占用文件的程序并检查权限。",
        Fault::Storage => "无法读写任务库，请检查磁盘空间和目录权限后重启。",
        Fault::Busy => "任务库已被占用，请切回已打开的 Rainfall 或从系统托盘还原。",
        Fault::Migration => "任务库升级失败，原库已保留。请检查磁盘后重试。",
        Fault::Newer => "任务库版本较新，请升级 Rainfall。",
        Fault::Worker => "下载服务已停止，请重启 Rainfall。",
        Fault::Full => "队列已满，操作未受理。请稍后重试。",
    }
}
pub fn status(row: &rainfall_app::Row) -> &'static str {
    use rainfall_app::LocalFile::*;
    match row.local() {
        Normal => state(row.state()),
        Missing => "文件不存在",
        Modified => "文件已修改",
        Unavailable => "无法检查文件",
    }
}
pub fn state(state: TaskState) -> &'static str {
    use TaskState::*;
    match state {
        Queued => QUEUED,
        Probing => "探测中",
        Downloading => "下载中",
        Pausing => "暂停中",
        Paused => "已暂停",
        WaitingRetry => "等待重试",
        Verifying => "校验中",
        Failed => "失败",
        Completed => "已完成",
        Canceled => "已取消",
    }
}
pub const DIAG_NETWORK: &str = "网络设置";
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recovery {
    Replace,
    Network,
    Directory,
    Retry,
}

/// 仅解释已知分类，未知错误和旧记录都不得将底层文本带到界面。
pub fn recovery(code: &str) -> Recovery {
    match code.rsplit(':').next().unwrap_or_default() {
        "auth" | "forbidden" | "missing" | "redirect" | "response" => Recovery::Replace,
        "proxy" | "connect" => Recovery::Network,
        "space" | "disk" | "permission" => Recovery::Directory,
        _ => Recovery::Retry,
    }
}

pub fn failure(code: &str) -> String {
    let (stop, reason) = code.split_once(':').unwrap_or(("", code));
    let prefix = match stop {
        "circuit" => "短时间内失败过多，已暂停重试。",
        "segment" => "同一分段连续失败，已停止重试。",
        "exhausted" => "自动重试次数已用完。",
        _ => "",
    };
    let advice = match reason {
        "forbidden" => "服务器拒绝访问，链接可能已过期。请获取新链接并替换。",
        "redirect" => "链接无效或跳转次数过多，请替换为直接下载链接。",
        "server" => "下载服务器暂时无法提供服务，请稍后重试。",
        "throttled" => "服务器限制了请求频率，请等待后再试。",
        "response" => "服务器返回的内容不符合下载要求，请更换直链。",
        "incomplete" => "数据传输提前中断，请检查网络后重试。",
        "connect" => "无法连接服务器，请检查网络与代理设置。",
        "permission" => "保存位置拒绝写入，请检查目录权限。",
        "circuit" | "segment" | "exhausted" => "自动重试已停止，请检查网络后重试。",
        "space" => "磁盘空间不足，请释放空间后重试。",
        "disk" => "无法写入文件，请检查保存目录和权限。",
        "changed" => "文件位置或内容已变化，请另建文件下载。",
        "restart" => "服务器无法续传此文件，请从头下载。",
        "missing" => "服务器找不到此文件，请替换下载链接。",
        "auth" => "服务器要求身份验证，请获取有访问权限的新链接。",
        "proxy" => "代理需要登录，请检查代理设置。",
        "http" => "服务器未返回预期内容，请稍后重试。",
        "timeout" => "连接超时，请检查网络后重试。",
        _ => "下载中断，请检查网络后重试。",
    };
    format!("{prefix}{advice}")
}
pub fn diagnosis(row: &rainfall_app::Row) -> Option<String> {
    let code = row.error()?;
    if row.can_retry_now() {
        let cause = match code {
            "server" => "服务器暂时不可用",
            "throttled" => "服务器限制了请求频率",
            "timeout" => "连接超时",
            "incomplete" => "传输提前中断",
            _ => "网络连接中断",
        };
        Some(format!(
            "{cause}，正在等待第 {} 次自动重试。",
            row.retries()
        ))
    } else {
        Some(failure(code))
    }
}
pub const PARALLEL: &str = "同时下载任务数";
pub const CONNECTIONS: &str = "每任务连接数";
pub const RETRIES: &str = "自动重试次数";
pub const GLOBAL_RATE: &str = "全局限速";
pub const CLOSE_MODE: &str = "关闭主窗口";
pub const CLOSE_MODES: [&str; 2] = ["退出", "收起到托盘"];
pub const RATE_OPTIONS: [&str; 6] = [
    UNLIMITED, "1 MB/s", "2 MB/s", "5 MB/s", "10 MB/s", "20 MB/s",
];
pub const NUMBERS: [&str; 10] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"];
pub const RETRY_OPTIONS: [&str; 6] = ["0", "1", "2", "3", "4", "5"];
pub const REMOVE: &str = "移除记录";
pub const WITH_FILE: &str = "同时删除文件";
pub const DELETE_FILE: &str = "删除文件";
pub const DELETE_INFO: &str = "将停止下载、移除记录并永久删除本地文件，无法恢复。";
pub const ONLY_RECORD: &str = "无法确认原文件，仅移除下载记录。";
pub const KEEP_FILE: &str = "将停止下载并移除这条记录，保留磁盘上的文件。";
pub fn remove_title(name: &str) -> String {
    format!("移除「{name}」的记录？")
}
pub const OPEN_FILE: &str = "打开文件";
pub const REVEAL: &str = "打开所在文件夹";
pub const RETRY_NOW: &str = "立即重试";
pub fn segment_tooltip(ix: usize, done: &str, len: &str, state: &str) -> String {
    format!("第 {} 段 · {done} / {len} · {state}", ix + 1)
}
pub const SEG_DONE: &str = "已完成";
pub const SEG_IDLE: &str = "待传输";

pub const PEAK: &str = "峰值速度";
pub const AVERAGE: &str = "平均速度";
pub const VOLUME: &str = "区间下载量";
pub const OUTCOMES: &str = "任务结果 · 按创建时间";
pub const PERIODS: [&str; 4] = ["全部", "近 24 小时", "近 7 天", "近 30 天"];
pub const OUTCOME_LABELS: [&str; 6] = [
    "保留任务",
    "已完成",
    "失败",
    "成功率",
    "完成文件总量",
    "平均文件大小",
];
pub const OUTCOME_HELP: &str = "成功率只统计已完成和失败的任务";
pub const NETWORK: &str = "下载流量";
pub const RECENT: &str = "近 60 秒";
pub const NOW: &str = "现在";
pub const SAMPLING: &str = "正在采集下载速度…";
pub const SAMPLING_POLICY: &str = "每秒单调时钟采样 · 最长保留 24 小时";
pub const CONCURRENCY_TITLE: &str = "并发活跃度";
pub const PER_TASK_AVERAGE: &str = "单任务均速";
pub const ACTIVE_SEGMENTS: &str = "活跃分段流";
pub const TOP_TRANSFERS_TITLE: &str = "流量归因排行";
pub const TOP_TRANSFERS_EMPTY: &str = "尚无已落盘的任务流量";
pub const UI_SCALE: &str = "界面缩放";
pub const SCALE_OPTIONS: [&str; 6] = ["80%", "90%", "100%", "110%", "125%", "150%"];
pub const SCALE_VALUES: [u8; 6] = [80, 90, 100, 110, 125, 150];
pub const BASE_FONT_SIZE: &str = "基准字号";
pub const FONT_SIZE_OPTIONS: [&str; 6] = ["12", "13", "14", "15", "16", "18"];
pub const FONT_SIZE_VALUES: [u8; 6] = [12, 13, 14, 15, 16, 18];
pub const REFRESH_RATE_LABEL: &str = "刷新频率";
pub const REFRESH_OPTIONS: [&str; 3] = ["0.5 秒", "1 秒", "2 秒"];
pub const PALETTE_CARD_TITLE: &str = "五种子派生色板与分享码";
pub const PALETTE_CARD_HINT: &str =
    "微调 5 个核心种子色自动派生表面、发丝线与图表色阶，支持导入 RF1 / TM1 / TM2 主题短码。";
pub const SEED_ACCENT: &str = "交互强调色";
pub const SEED_CHART: &str = "图表与分段色";
pub const SEED_BG: &str = "窗口主背景";
pub const SEED_TEXT: &str = "主前景色";
pub const SEED_MUTED: &str = "次要说明色";
pub const SEED_LABELS: [&str; 5] = [SEED_ACCENT, SEED_CHART, SEED_BG, SEED_TEXT, SEED_MUTED];
pub const RESET_SEED: &str = "重置";
pub const RESET_PALETTE: &str = "恢复预设色板";
pub const SHARE_CODE_LABEL: &str = "主题分享码";
pub const COPY_CODE: &str = "复制短码";
pub const APPLY_CODE: &str = "应用短码";
pub const CODE_UNSUPPORTED: &str = "不支持的短码版本，请使用 RF1、TM1 或 TM2 短码。";
pub const CODE_INVALID: &str = "短码格式无效，示例：RF1-B7EAD4-73BDF5-303438-EEF5FB-A3ADBB";
pub fn elapsed(seconds: u64) -> String {
    if seconds == 0 {
        return NOW.into();
    }
    format!(
        "-{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

pub const UNSAVED: &str = "设置无法保存，请检查 settings.json 的版本、内容和写入权限。";

pub const DEFAULT_LOCATION: &str = "默认下载目录";
pub const BROWSE: &str = "选择文件夹…";
pub const SYSTEM_DIR: &str = "恢复默认";

pub const CLIPBOARD_MONITOR: &str = "自动识别剪贴板链接";
pub const INTAKE_TITLE_CLIPBOARD: &str = "从剪贴板识别到下载链接";
pub const INTAKE_TITLE_PASTE: &str = "粘贴识别到下载链接";
pub const INTAKE_TITLE_DROP: &str = "从拖放文件识别到下载链接";
pub const INTAKE_IGNORE: &str = "忽略";
pub const INTAKE_EDIT_DETAILS: &str = "编辑详情…";
pub const INTAKE_DROP_EMPTY_TITLE: &str = "未识别到可下载链接";
pub const INTAKE_DROP_EMPTY_BODY: &str = "拖放支持含 HTTP/HTTPS 链接的 .url 快捷方式或 .txt 文本文件；网页链接可直接复制或按 Ctrl+V 识别。";
pub const INTAKE_PASTE_EMPTY_TITLE: &str = "剪贴板中没有有效下载链接";
pub const INTAKE_PASTE_EMPTY_BODY: &str = "请先复制以 http:// 或 https:// 开头的下载链接。";
pub fn intake_batch_summary(n: usize) -> String {
    format!("共识别到 {n} 条下载链接，将统一保存到下方目录：")
}
pub fn intake_start_batch(n: usize) -> String {
    format!("全部开始下载 ({n})")
}

pub const UPDATES: &str = "更新";
pub const REPOSITORY: &str = "GitHub 仓库地址";
pub const RELEASE_HINT: &str =
    "仅从 Rainfall 官方 GitHub 正式版通道获取更新，并强制核验 SHA-256 完整性。";
pub const AUTO_CHECK: &str = "启动时自动检查";
pub const UPDATE_AUTO_DOWNLOAD: &str = "发现新版后自动下载更新";
pub const AUTO_OPTIONS: [&str; 2] = ["关闭", "开启"];
pub const CHECK_NOW: &str = "检查更新";
pub const CHECKING: &str = "正在检查更新…";
pub const CURRENT: &str = "已是最新版本";
pub const MISSING_RELEASE: &str = "暂未找到 Rainfall 正式版。";
pub const CHECK_FAILED: &str = "无法检查更新，请检查网络和发布标签后重试。";
pub fn update_badge_available(version: &str) -> String {
    format!("发现 v{version}")
}
pub fn update_badge_downloading_pct(pct: u32) -> String {
    format!("更新中 {pct}%")
}
pub fn update_badge_downloading_bytes(bytes: &str) -> String {
    format!("更新中 {bytes}")
}
pub fn update_badge_ready(version: &str) -> String {
    format!("重启更新 v{version}")
}
pub const UPDATE_BADGE_VERIFYING: &str = "校验更新…";
pub const UPDATE_BADGE_FAILED: &str = "更新失败";
pub fn update_dialog_title(version: &str) -> String {
    format!("发现新版本 v{version}")
}
pub fn update_ready_title(version: &str) -> String {
    format!("v{version} 已校验就绪")
}
pub const UPDATE_NOTES_HEADING: &str = "更新内容";
pub const UPDATE_NO_NOTES: &str = "此正式版本未附带额外更新说明。";
pub const UPDATE_SHA_VERIFIED: &str = "SHA-256 校验";
pub const UPDATE_HOVER_CLICK_DOWNLOAD: &str = "点击查看更新说明并手动下载";
pub const UPDATE_HOVER_CLICK_MANUAL: &str = "点击查看更新说明与官方发布页";
pub const UPDATE_HOVER_DOWNLOADING: &str = "正在后台下载更新包，点击查看进度";
pub const UPDATE_HOVER_CLICK_RESTART: &str = "点击安全关闭并重启安装新版本";
pub const UPDATE_OPEN_PAGE: &str = "打开发布页";
pub const UPDATE_OPEN_DIALOG: &str = "查看并更新…";
pub const UPDATE_VIEW_PROGRESS: &str = "查看进度…";
pub const UPDATE_DOWNLOAD_NOW: &str = "立即下载更新";
pub const UPDATE_CANCEL_DOWNLOAD: &str = "取消下载";
pub const UPDATE_CONTINUE_BG: &str = "后台继续";
pub const UPDATE_LATER: &str = "暂不更新";
pub const UPDATE_INSTALL_LATER: &str = "稍后安装";
pub const UPDATE_RESTART_INSTALL: &str = "关闭并重启安装";
pub const UPDATE_RETRY_DOWNLOAD: &str = "重新下载";
pub const UPDATE_DOWNLOADING_LABEL: &str = "正在下载更新包";
pub const UPDATE_VERIFYING_HINT: &str = "正在校验 SHA-256 摘要并解压验证安装包…";
pub const UPDATE_READY_BANNER: &str =
    "更新包已通过 SHA-256 与可执行文件完整性校验，重启后自动完成替换并清理旧备份。";
pub const UPDATE_MANUAL_ONLY_HINT: &str =
    "该版本未附带应用内校验摘要，请前往 GitHub 官方发布页手动下载安装。";
pub fn update_active_warning(n: usize) -> String {
    format!(
        "当前有 {n} 个正在进行的下载任务，关闭安装前将自动安全暂停并保存进度，重启后可继续断点续传。"
    )
}
pub const UPDATE_ERR_NETWORK: &str = "更新包下载中断，请检查网络或代理设置后重试。";
pub const UPDATE_ERR_SOURCE: &str = "下载地址不属于 Rainfall 官方发布域，已拒绝下载。";
pub const UPDATE_ERR_DIGEST: &str = "该版本缺少可信 SHA-256 摘要，请前往发布页手动下载。";
pub const UPDATE_ERR_CHECKSUM: &str = "安装包 SHA-256 校验未通过，已自动丢弃，请重试。";
pub const UPDATE_ERR_PACKAGE: &str = "更新压缩包结构异常或包含未预期文件，已中止安装。";
pub const UPDATE_ERR_DISK: &str = "无法写入临时更新文件，请检查磁盘空间与目录权限。";

pub const TASK_RATE: &str = "任务限速（MB/s）";
pub const TASK_RATES: [&str; 6] = ["不限", "1", "2", "5", "10", "20"];

pub const PRIORITY: &str = "下载优先级";
pub const PRIORITIES: [&str; 3] = ["低", "普通", "高"];
pub const PRIORITY_VALUES: [rainfall_app::Priority; 3] = [
    rainfall_app::Priority::Low,
    rainfall_app::Priority::Normal,
    rainfall_app::Priority::High,
];

pub const DUPLICATE: &str = "已有相同链接，仍要重复下载";
pub fn duplicate_count(n: usize) -> String {
    format!("默认跳过 {n} 个已有链接，勾选后重复下载")
}

pub const CHECK_HASH: &str = "校验 SHA-256…";
pub const HASH_EXPECTED: &str = "可信来源提供的 SHA-256";
pub const HASH_FORMAT: &str = "请输入 64 位十六进制摘要";
pub const HASH_START: &str = "开始校验";
pub const HASH_MATCH: &str = "校验通过，文件与预期摘要一致。";
pub const HASH_MISMATCH: &str = "摘要不一致，请核对来源，暂勿打开文件。";
pub const HASH_UNAVAILABLE: &str = "无法读取文件或文件已变化，请检查保存位置。";

pub const REPLACE_URL: &str = "替换下载链接…";
pub const NEW_URL: &str = "新的下载链接";
pub const REPLACE_HELP: &str =
    "保存后请手动继续。仅同源同路径且强 ETag 与长度一致时可尝试续传，否则需从头另存。";
pub const SAVE_URL: &str = "保存链接";

pub const COMPLETION: &str = "下载完成后";
pub const COMPLETION_OPTIONS: [&str; 3] = ["无操作", "定位文件", "队列结束时显示窗口"];
pub const CLASSIFY: &str = "按文件类型自动分类";
pub const CLASSIFIED_BATCH: &str = "按文件类型分别保存到默认目录下";

pub const AUTO_DIRECTORY: &str = "留空自动分类，填写目录可指定位置";

pub fn space_warning(warnings: &[rainfall_app::SpaceWarning]) -> Option<String> {
    let first = warnings.first()?;
    let mut text = if let Some(free) = first.available
        && first.required == 0
        && first.unknown > 0
    {
        format!(
            "磁盘空间偏低 · {} 所在卷仅剩 {}，请留意后续下载",
            first.directory,
            super::list::bytes(free)
        )
    } else if let Some(free) = first.available {
        format!(
            "磁盘空间预警 · {} 所在卷可用 {}，队列预计还需 {}（另留 5% 余量）",
            first.directory,
            super::list::bytes(free),
            super::list::bytes(first.required)
        )
    } else {
        format!(
            "无法查询 {} 的剩余空间，请检查磁盘连接与目录权限",
            first.directory
        )
    };
    if first.unknown > 0 {
        text.push_str(&format!("，另有 {} 项大小未知", first.unknown));
    }
    if warnings.len() > 1 {
        text.push_str(&format!("。另有 {} 处空间风险", warnings.len() - 1));
    }
    text.push('。');
    Some(text)
}
pub const SELECT_VISIBLE: &str = "全选当前列表";
pub const UNMARK: &str = "取消勾选";
pub const MARK: &str = "勾选任务";
pub const REMOVE_RECORDS: &str = "移除记录";
pub const RECORDS_ONLY: &str = "只移除记录，保留本地文件。进行中的任务将停止。";
pub fn marked(n: usize) -> String {
    format!("已选 {n}")
}
pub fn affected(label: &str, n: usize) -> String {
    format!("{label} {n}")
}
pub fn remove_many(n: usize) -> String {
    format!("移除 {n} 条任务记录？")
}
pub const RUN_RATE: &str = "本次平均速度";
pub const RUN_REQUESTS: &str = "数据请求";
pub const RUN_WAITS: &str = "累计等待占比";
pub const RUN_HINT: &str = "传输分析";
pub fn request_counts(requests: u64, peak: u64) -> String {
    format!("{requests} 次 · 峰值 {peak} 路读取")
}

/// 分母是各读取者累计等待时间，并发时可能超过实际传输时长。
pub fn wait_summary(network: u128, quota: u128, writer: u128) -> (String, &'static str) {
    let total = network + quota + writer;
    if total == 0 {
        return (String::from("采样中或传输时间较短"), "样本不足");
    }
    let n = (network * 100 + total / 2) / total;
    let q = (quota * 100 + total / 2) / total;
    let w = (writer * 100 + total / 2) / total;
    let hint = if total < 500_000_000 {
        "样本不足"
    } else if q >= 60 {
        "限速等待较多，可检查限速设置"
    } else if w >= 60 {
        "写入等待较多，可检查磁盘负载"
    } else if n >= 60 {
        "网络等待较多，可检查线路或源站"
    } else {
        "等待较分散"
    };
    (format!("网络 {n}% · 限速 {q}% · 写入 {w}%"), hint)
}

#[cfg(test)]
mod diagnosis_tests {
    #[test]
    fn separates_network_quota_and_writer_waits() {
        let second = 1_000_000_000;
        assert!(super::wait_summary(1, 0, 0).0.contains("100%"));
        assert_eq!(super::wait_summary(1, 0, 0).1, "样本不足");
        assert!(super::wait_summary(second, 0, 0).1.starts_with("网络"));
        assert!(super::wait_summary(0, second, 0).1.starts_with("限速"));
        assert!(super::wait_summary(0, 0, second).1.starts_with("写入"));
    }
    #[test]
    fn advice_is_local_and_specific() {
        use super::{Recovery, failure, recovery};
        assert_eq!(recovery("forbidden"), Recovery::Replace);
        assert_eq!(recovery("proxy"), Recovery::Network);
        assert_eq!(recovery("permission"), Recovery::Directory);
        assert!(failure("exhausted:server").contains("服务器"));
        assert!(!failure("opaque?token=secret").contains("secret"));
    }
}
