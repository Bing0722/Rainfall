pub const APP: &str = "Rainfall";
pub const SEARCH: &str = "搜索下载任务";
pub const DOWNLOADS: &str = "下载";
pub const PAGES: [&str; 3] = [DOWNLOADS, "统计", "设置"];
pub const APPEARANCE: &str = "外观";
pub const SCOPE: &str = "更改立即生效，仅在本次运行期间保留。";
pub const THEME: &str = "主题";
pub const THEMES: [&str; 3] = ["跟随系统", "浅色", "深色"];
pub const DENSITY: &str = "表格密度";
pub const DENSITIES: [&str; 3] = ["紧凑", "标准", "舒适"];
pub const OVERVIEW: &str = "概况带";
pub const MODES: [&str; 3] = ["自动", "始终显示", "隐藏"];
pub const RANGES: [&str; 4] = ["5 分钟", "30 分钟", "2 小时", "24 小时"];
pub fn no_samples(range: usize) -> String {
    format!("最近 {} 没有下载数据", RANGES[range])
}
pub const SHORTCUTS: &str = "快捷键";
pub const KEYS: [(&str, &str); 6] = [
    ("切换页面", "Ctrl+1 / 2 / 3"),
    ("上一页 / 下一页", "Ctrl+Shift+Tab / Ctrl+Tab"),
    (NEW, "Ctrl+N"),
    (SEARCH, "Ctrl+F"),
    ("切换详情窗格", "Ctrl+I"),
    ("设置", "Ctrl+,"),
];
pub const ACTIVE_COUNT: &str = "0 个进行中";
pub const TOTAL_SPEED: &str = "总速度 0 B/s";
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
pub const REMOVE: &str = "移除记录";
pub const DETAILS: &str = "详情窗格  Ctrl+I";
pub const EMPTY: &str = "还没有下载任务";
pub const CLEAR: &str = "清空搜索";
pub fn no_match(query: &str) -> String {
    format!("没有匹配“{query}”的任务")
}
pub const LOCAL: &str = "本机状态";
pub const ACTIVE: &str = "进行中";
pub const QUEUED: &str = "等待中";
pub const SPEED: &str = "总速度";
pub const LIMIT: &str = "限速";
pub const UNLIMITED: &str = "不限";
pub const NEW_TITLE: &str = "新建下载";
pub const URL: &str = "链接";
pub const SAVE: &str = "保存到";
pub const NAME: &str = "文件名";
pub const DEFAULT_DIR: &str = "系统下载目录";
pub const AUTO_NAME: &str = "使用链接中的文件名";
pub const DRAFT: &str = "下载服务尚未接入。关闭后可在本次会话中继续编辑草稿。";
pub const CLOSE: &str = "关闭";
pub const START: &str = "开始下载";
pub const INVALID_URL: &str = "请输入包含主机名的 HTTP 或 HTTPS 链接。";
