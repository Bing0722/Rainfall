//! 下载分流路由器与镜像站重写引擎（ADR-031）。
//!
//! 本模块保持完全纯函数化，不接触系统套接字或 UI，可在无窗口环境下穷举测试。
//! 核心管线：
//! 1. [`NetworkPolicy::resolve_candidates`]：根据原始 URL 与任务覆盖策略生成候选下载源队列（已启用镜像在前、原站兜底）；
//! 2. [`NetworkPolicy::decide_hop`]：对探测与每一次 3xx 重定向落点判定出口（直连 / 系统代理 / 手动代理）；
//! 3. [`NetworkPolicy::preview`]：供新建弹窗与设置页路线测试器在发起任何请求前实时预览最终路线。

use rainfall_domain::{RouteOverride, RouteTrace, RouteTransport};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// 内置国内高校与常见软件镜像直连域名组（覆盖清华、中科大等全部 `.edu.cn` 高校源、大厂镜像及 HF Mirror）。
pub const BUILTIN_DIRECT_MIRRORS: &[&str] = &[
    ".edu.cn",
    "mirrors.aliyun.com",
    "mirrors.cloud.tencent.com",
    "mirrors.huaweicloud.com",
    "mirrors.163.com",
    "mirrors.sohu.com",
    "hf-mirror.com",
    ".hf-mirror.com",
];

/// 内置 HuggingFace 域名组（含 302 重定向后的 `*.hf.co` / Xet CDN，见 ADR-014）。
pub const BUILTIN_PROXY_HUGGINGFACE: &[&str] =
    &["huggingface.co", ".huggingface.co", "hf.co", ".hf.co"];

/// 内置 GitHub 域名组（含 Releases 与 Raw 跳转后的 `*.githubusercontent.com` CDN）。
pub const BUILTIN_PROXY_GITHUB: &[&str] = &[
    "github.com",
    ".github.com",
    ".githubusercontent.com",
    ".githubassets.com",
];

/// 代理出口模式。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProxyMode {
    /// 跟随 Windows 系统代理设置（默认）。
    #[default]
    System,
    /// 全局强制直连，忽略系统代理与环境变量。
    Direct,
    /// 使用用户手动指定的 HTTP / HTTPS / SOCKS5 代理地址（严禁内嵌密码写盘）。
    Manual,
}

impl ProxyMode {
    pub fn index(self) -> usize {
        match self {
            Self::System => 0,
            Self::Direct => 1,
            Self::Manual => 2,
        }
    }

    pub fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Direct,
            2 => Self::Manual,
            _ => Self::System,
        }
    }
}

/// 分流默认策略（仅在代理可用时区分默认出口方向）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SplitMode {
    /// 默认直连，仅命中代理规则组或自定义代理列表的域名走代理（下载器推荐默认）。
    #[default]
    DirectByDefault,
    /// 默认走代理，命中直连规则组或自定义直连白名单的域名绕过代理。
    ProxyByDefault,
}

impl SplitMode {
    pub fn index(self) -> usize {
        match self {
            Self::DirectByDefault => 0,
            Self::ProxyByDefault => 1,
        }
    }

    pub fn from_index(index: usize) -> Self {
        match index {
            1 => Self::ProxyByDefault,
            _ => Self::DirectByDefault,
        }
    }
}

/// 镜像 URL 重写模式。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MirrorKind {
    /// 替换目标主机名（例如 `https://huggingface.co/...` → `https://hf-mirror.com/...`）。
    #[default]
    ReplaceHost,
    /// 前缀代理拼接（例如 `https://github.com/...` → `https://mirror.example.com/https://github.com/...`）。
    PrefixUrl,
}

/// 单条镜像站重写规则。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MirrorRule {
    pub name: String,
    pub enabled: bool,
    pub match_hosts: Vec<String>,
    #[serde(default)]
    pub path_prefixes: Vec<String>,
    pub kind: MirrorKind,
    pub target: String,
}

impl MirrorRule {
    /// 尝试按规则重写原始 URL；未启用、主机不匹配或目标非法时返回 `None`。
    pub fn rewrite(&self, origin: &Url) -> Option<Url> {
        if !self.enabled {
            return None;
        }
        // 安全铁律：携带凭据的链接绝不转发到第三方镜像站。
        if !origin.username().is_empty() || origin.password().is_some() {
            return None;
        }
        let host = origin.host_str()?;
        if !self
            .match_hosts
            .iter()
            .any(|rule| host_matches_rule(host, rule))
        {
            return None;
        }
        if !self.path_prefixes.is_empty()
            && !self
                .path_prefixes
                .iter()
                .any(|prefix| origin.path().starts_with(prefix.as_str()))
        {
            return None;
        }
        let target = self.target.trim();
        if target.is_empty() {
            return None;
        }
        let rewritten = match self.kind {
            MirrorKind::ReplaceHost => rewrite_replace_host(origin, target)?,
            MirrorKind::PrefixUrl => rewrite_prefix_url(origin, target)?,
        };
        (rewritten.as_str() != origin.as_str()).then_some(rewritten)
    }

    /// 校验单条镜像规则的目标格式（允许未启用时 `target` 留空）。
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.name.trim().is_empty() || self.name.len() > 64 {
            return Err("invalid mirror name");
        }
        if self.match_hosts.len() > 16 || self.path_prefixes.len() > 16 {
            return Err("too many mirror matchers");
        }
        let target = self.target.trim();
        if target.len() > 256 {
            return Err("mirror target too long");
        }
        if target.is_empty() {
            return if self.enabled {
                Err("enabled mirror requires a target")
            } else {
                Ok(())
            };
        }
        match self.kind {
            MirrorKind::ReplaceHost => validate_host_target(target),
            MirrorKind::PrefixUrl => validate_http_url_no_creds(target),
        }
    }
}

/// 内置镜像模板（默认均关闭，由用户按需显式开启或填写自建地址，绝不静默切换第三方源）。
pub fn default_mirror_rules() -> Vec<MirrorRule> {
    vec![
        MirrorRule {
            name: "HuggingFace 镜像".into(),
            enabled: false,
            match_hosts: vec!["huggingface.co".into()],
            path_prefixes: Vec::new(),
            kind: MirrorKind::ReplaceHost,
            target: "hf-mirror.com".into(),
        },
        MirrorRule {
            name: "GitHub 加速镜像".into(),
            enabled: false,
            match_hosts: vec!["github.com".into(), "raw.githubusercontent.com".into()],
            path_prefixes: Vec::new(),
            kind: MirrorKind::PrefixUrl,
            target: String::new(),
        },
    ]
}

fn default_true() -> bool {
    true
}

/// 全局网络代理、分流与镜像重写配置（嵌入 `Preferences` 持久化并实时同步至引擎）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkPolicy {
    pub proxy_mode: ProxyMode,
    pub proxy_url: String,
    pub split_mode: SplitMode,
    #[serde(default = "default_true")]
    pub builtin_direct_mirrors: bool,
    #[serde(default = "default_true")]
    pub builtin_proxy_huggingface: bool,
    #[serde(default = "default_true")]
    pub builtin_proxy_github: bool,
    pub direct_rules: Vec<String>,
    pub proxy_rules: Vec<String>,
    pub mirrors: Vec<MirrorRule>,
}

impl Default for NetworkPolicy {
    fn default() -> Self {
        Self {
            proxy_mode: ProxyMode::System,
            proxy_url: String::new(),
            split_mode: SplitMode::DirectByDefault,
            builtin_direct_mirrors: true,
            builtin_proxy_huggingface: true,
            builtin_proxy_github: true,
            direct_rules: Vec::new(),
            proxy_rules: Vec::new(),
            mirrors: default_mirror_rules(),
        }
    }
}

/// 经过镜像解析后的候选源项。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteCandidate {
    pub url: Url,
    pub mirror_name: Option<String>,
}

/// 单跳 HTTP 请求的出口裁决结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HopDecision {
    pub transport: RouteTransport,
    pub proxy_endpoint: Option<String>,
    pub reason: String,
}

impl NetworkPolicy {
    /// 校验整份网络与镜像策略，拒绝非法代理协议与内嵌明文密码（`AGENTS.md` §4.4 规则 18）。
    pub fn validate(&self) -> Result<(), &'static str> {
        let proxy = self.proxy_url.trim();
        if proxy.len() > 256 {
            return Err("proxy url too long");
        }
        if !proxy.is_empty() {
            validate_proxy_url(proxy)?;
        } else if self.proxy_mode == ProxyMode::Manual {
            return Err("manual proxy requires address");
        }
        if self.direct_rules.len() > 256 || self.proxy_rules.len() > 256 || self.mirrors.len() > 32
        {
            return Err("too many routing rules");
        }
        for rule in self.direct_rules.iter().chain(self.proxy_rules.iter()) {
            if rule.len() > 128 || rule.chars().any(char::is_control) {
                return Err("invalid domain rule");
            }
        }
        for mirror in &self.mirrors {
            mirror.validate()?;
        }
        Ok(())
    }

    /// 返回脱敏后的手动代理 `host:port`（绝不暴露用户信息）。
    pub fn sanitized_proxy_endpoint(&self) -> Option<String> {
        match self.proxy_mode {
            ProxyMode::Direct => None,
            ProxyMode::System => Some("系统代理".into()),
            ProxyMode::Manual => {
                let parsed = Url::parse(self.proxy_url.trim()).ok()?;
                let host = parsed.host_str()?;
                Some(match parsed.port() {
                    Some(port) => format!("{}://{host}:{port}", parsed.scheme()),
                    None => format!("{}://{host}", parsed.scheme()),
                })
            }
        }
    }

    /// 按原始 URL 与任务覆盖策略生成按优先级排序的候选源队列。
    ///
    /// - `RouteOverride::Auto`：依次附带所有命中的已启用镜像，末尾始终保留原始 URL 兜底；
    /// - `RouteOverride::Direct` / `RouteOverride::Proxy`：显式跳过镜像，直接请求原始 URL。
    pub fn resolve_candidates(
        &self,
        origin: &Url,
        task_override: RouteOverride,
    ) -> Vec<RouteCandidate> {
        let mut out = Vec::new();
        if task_override == RouteOverride::Auto {
            for rule in &self.mirrors {
                if let Some(rewritten) = rule.rewrite(origin)
                    && !out.iter().any(|c: &RouteCandidate| c.url == rewritten)
                {
                    out.push(RouteCandidate {
                        url: rewritten,
                        mirror_name: Some(rule.name.clone()),
                    });
                }
            }
        }
        out.push(RouteCandidate {
            url: origin.clone(),
            mirror_name: None,
        });
        out
    }

    /// 对单个请求落点 URL（含 3xx 重定向后的 CDN 地址）执行三层优先级分流裁决。
    pub fn decide_hop(&self, url: &Url, task_override: RouteOverride) -> HopDecision {
        // 1. 本地回环与内网私网强制直连保护（除非任务被显式强制代理，仍保持回环防死循环）。
        if is_loopback_host(url) {
            return HopDecision {
                transport: RouteTransport::Direct,
                proxy_endpoint: None,
                reason: "本机回环直连".into(),
            };
        }

        let proxy_transport = match self.proxy_mode {
            ProxyMode::Direct => None,
            ProxyMode::System => Some(RouteTransport::SystemProxy),
            ProxyMode::Manual if validate_proxy_url(self.proxy_url.trim()).is_ok() => {
                Some(RouteTransport::ManualProxy)
            }
            ProxyMode::Manual => None,
        };
        let endpoint = self.sanitized_proxy_endpoint();

        // 2. 任务级显式覆盖（对整条重定向链与后续分段具备粘性）。
        match task_override {
            RouteOverride::Direct => {
                return HopDecision {
                    transport: RouteTransport::Direct,
                    proxy_endpoint: None,
                    reason: "任务强制直连".into(),
                };
            }
            RouteOverride::Proxy => {
                return if let Some(transport) = proxy_transport {
                    HopDecision {
                        transport,
                        proxy_endpoint: endpoint,
                        reason: "任务强制代理".into(),
                    }
                } else {
                    HopDecision {
                        transport: RouteTransport::Direct,
                        proxy_endpoint: None,
                        reason: "未配置可用代理，已降级直连".into(),
                    }
                };
            }
            RouteOverride::Auto => {}
        }

        // 3. 局域网私有地址恒直连。
        if is_private_network_host(url) {
            return HopDecision {
                transport: RouteTransport::Direct,
                proxy_endpoint: None,
                reason: "内网地址直连".into(),
            };
        }

        // 4. 若全局模式为直连或无可用代理，直接走直连。
        let Some(transport) = proxy_transport else {
            return HopDecision {
                transport: RouteTransport::Direct,
                proxy_endpoint: None,
                reason: "全局直连模式".into(),
            };
        };

        let host = url.host_str().unwrap_or_default();

        // 5. 按分流模式顺序匹配规则（用户自定义规则优先于内置规则组）。
        match self.split_mode {
            SplitMode::DirectByDefault => {
                if let Some(rule) = self.match_direct_rule(host) {
                    return HopDecision {
                        transport: RouteTransport::Direct,
                        proxy_endpoint: None,
                        reason: format!("直连规则 {rule}"),
                    };
                }
                if let Some(rule) = self.match_proxy_rule(host) {
                    return HopDecision {
                        transport,
                        proxy_endpoint: endpoint,
                        reason: format!("代理规则 {rule}"),
                    };
                }
                HopDecision {
                    transport: RouteTransport::Direct,
                    proxy_endpoint: None,
                    reason: "默认直连策略".into(),
                }
            }
            SplitMode::ProxyByDefault => {
                if let Some(rule) = self.match_direct_rule(host) {
                    return HopDecision {
                        transport: RouteTransport::Direct,
                        proxy_endpoint: None,
                        reason: format!("直连白名单 {rule}"),
                    };
                }
                if let Some(rule) = self.match_proxy_rule(host) {
                    return HopDecision {
                        transport,
                        proxy_endpoint: endpoint,
                        reason: format!("代理规则 {rule}"),
                    };
                }
                HopDecision {
                    transport,
                    proxy_endpoint: endpoint,
                    reason: "默认代理策略".into(),
                }
            }
        }
    }

    /// 组装持久化与界面展示所需的 [`RouteTrace`]。
    pub fn build_trace(
        &self,
        candidate: &RouteCandidate,
        effective_url: &Url,
        hop: &HopDecision,
        mirror_fallback: bool,
    ) -> RouteTrace {
        let reason = if mirror_fallback {
            format!("镜像不可用已回退原站 · {}", hop.reason)
        } else if let Some(name) = &candidate.mirror_name {
            format!("{name} · {}", hop.reason)
        } else {
            hop.reason.clone()
        };
        RouteTrace {
            transport: hop.transport,
            mirror_name: candidate.mirror_name.clone(),
            source_url: candidate
                .mirror_name
                .as_ref()
                .map(|_| candidate.url.to_string()),
            effective_host: effective_url.host_str().map(str::to_owned),
            proxy_endpoint: hop.proxy_endpoint.clone(),
            reason,
            mirror_fallback,
        }
    }

    /// 不发起网络请求，按当前策略即时预判某个 URL 的首选下载路线。
    pub fn preview(&self, raw_url: &str, task_override: RouteOverride) -> Option<RouteTrace> {
        let url = Url::parse(raw_url.trim()).ok()?;
        if !matches!(url.scheme(), "http" | "https") || !url.has_host() {
            return None;
        }
        let candidates = self.resolve_candidates(&url, task_override);
        let first = candidates.first()?;
        let hop = self.decide_hop(&first.url, task_override);
        Some(self.build_trace(first, &first.url, &hop, false))
    }

    fn match_direct_rule(&self, host: &str) -> Option<String> {
        for rule in &self.direct_rules {
            if host_matches_rule(host, rule) {
                return Some(rule.trim().to_owned());
            }
        }
        if self.builtin_direct_mirrors {
            for &rule in BUILTIN_DIRECT_MIRRORS {
                if host_matches_rule(host, rule) {
                    return Some(rule.to_owned());
                }
            }
        }
        None
    }

    fn match_proxy_rule(&self, host: &str) -> Option<String> {
        for rule in &self.proxy_rules {
            if host_matches_rule(host, rule) {
                return Some(rule.trim().to_owned());
            }
        }
        if self.builtin_proxy_huggingface {
            for &rule in BUILTIN_PROXY_HUGGINGFACE {
                if host_matches_rule(host, rule) {
                    return Some(rule.to_owned());
                }
            }
        }
        if self.builtin_proxy_github {
            for &rule in BUILTIN_PROXY_GITHUB {
                if host_matches_rule(host, rule) {
                    return Some(rule.to_owned());
                }
            }
        }
        None
    }
}

/// 解析用户以逗号、分号、空格或换行分隔的域名规则列表并去重规范化。
pub fn parse_rule_list(input: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in input.split(|c: char| matches!(c, ',' | ';' | '\n' | '\r') || c.is_whitespace()) {
        let cleaned = raw.trim().trim_end_matches('.').to_ascii_lowercase();
        if !cleaned.is_empty() && !out.contains(&cleaned) {
            out.push(cleaned);
        }
    }
    out
}

/// 将域名规则列表格式化为单行易读文本供输入框编辑。
pub fn format_rule_list(rules: &[String]) -> String {
    rules.join(", ")
}

/// 校验手动代理地址：支持 `http`、`https`、`socks5`、`socks5h`，禁止内嵌明文凭据。
pub fn validate_proxy_url(raw: &str) -> Result<(), &'static str> {
    let url = Url::parse(raw.trim()).map_err(|_| "invalid proxy url")?;
    if !matches!(url.scheme(), "http" | "https" | "socks5" | "socks5h") || !url.has_host() {
        return Err("unsupported proxy scheme or missing host");
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("proxy credentials must not be stored in settings");
    }
    Ok(())
}

fn validate_http_url_no_creds(raw: &str) -> Result<(), &'static str> {
    let url = Url::parse(raw.trim()).map_err(|_| "invalid mirror url")?;
    if !matches!(url.scheme(), "http" | "https") || !url.has_host() {
        return Err("mirror url must use http or https");
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("mirror url must not embed credentials");
    }
    Ok(())
}

fn validate_host_target(raw: &str) -> Result<(), &'static str> {
    let trimmed = raw.trim();
    if trimmed.contains("://") {
        validate_http_url_no_creds(trimmed)
    } else {
        let probe = format!("https://{trimmed}");
        validate_http_url_no_creds(&probe)
    }
}

fn rewrite_replace_host(origin: &Url, target: &str) -> Option<Url> {
    let parsed_target = if target.contains("://") {
        Url::parse(target).ok()?
    } else {
        Url::parse(&format!("https://{target}")).ok()?
    };
    if !matches!(parsed_target.scheme(), "http" | "https")
        || !parsed_target.username().is_empty()
        || parsed_target.password().is_some()
    {
        return None;
    }
    let target_host = parsed_target.host_str()?;
    let mut next = origin.clone();
    if target.contains("://") {
        next.set_scheme(parsed_target.scheme()).ok()?;
    }
    next.set_host(Some(target_host)).ok()?;
    next.set_port(parsed_target.port()).ok()?;
    Some(next)
}

fn rewrite_prefix_url(origin: &Url, target: &str) -> Option<Url> {
    validate_http_url_no_creds(target).ok()?;
    let prefix = target.trim().trim_end_matches('/');
    Url::parse(&format!("{prefix}/{}", origin.as_str())).ok()
}

/// 域名后缀与精确匹配：支持 `*.edu.cn`、`.edu.cn` 或 `huggingface.co`（按 `.` 边界匹配，防子串误伤）。
pub fn host_matches_rule(host: &str, raw_rule: &str) -> bool {
    let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
    let rule = raw_rule.trim().trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() || rule.is_empty() {
        return false;
    }
    let suffix = rule
        .strip_prefix("*.")
        .or_else(|| rule.strip_prefix('.'))
        .unwrap_or(&rule);
    if suffix.is_empty() {
        return false;
    }
    host == suffix
        || (host.len() > suffix.len()
            && host.ends_with(suffix)
            && host.as_bytes()[host.len() - suffix.len() - 1] == b'.')
}

fn is_loopback_host(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    let lower = host.trim_end_matches('.').to_ascii_lowercase();
    if lower == "localhost" || lower.ends_with(".localhost") {
        return true;
    }
    parse_host_ip(host).is_some_and(|ip| ip.is_loopback())
}

fn is_private_network_host(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    let lower = host.trim_end_matches('.').to_ascii_lowercase();
    if lower.ends_with(".local") {
        return true;
    }
    match parse_host_ip(host) {
        Some(IpAddr::V4(v4)) => is_private_v4(v4),
        Some(IpAddr::V6(v6)) => is_private_v6(v6),
        None => false,
    }
}

fn parse_host_ip(host: &str) -> Option<IpAddr> {
    let trimmed = host.trim_start_matches('[').trim_end_matches(']');
    trimmed.parse::<IpAddr>().ok()
}

fn is_private_v4(ip: Ipv4Addr) -> bool {
    ip.is_private() || ip.is_link_local() || ip.is_loopback()
}

fn is_private_v6(ip: Ipv6Addr) -> bool {
    ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_policy_routes_tsinghua_direct_and_huggingface_with_cdn_via_proxy() {
        let policy = NetworkPolicy::default();

        let tuna = policy
            .preview(
                "https://mirrors.tuna.tsinghua.edu.cn/ubuntu-releases/24.04/ubuntu.iso",
                RouteOverride::Auto,
            )
            .unwrap();
        assert_eq!(tuna.transport, RouteTransport::Direct);
        assert!(!tuna.uses_mirror());

        let hf = policy
            .preview(
                "https://huggingface.co/Qwen/Qwen2.5-7B/resolve/main/model.safetensors",
                RouteOverride::Auto,
            )
            .unwrap();
        assert_eq!(hf.transport, RouteTransport::SystemProxy);
        assert!(!hf.uses_mirror());

        // 重定向后的 HF Xet CDN 落点必须同样命中代理规则，避免中途掉回直连。
        let cdn_url = Url::parse("https://cas-bridge.xethub.hf.co/xet-bridge-us/repo/abc").unwrap();
        let hop = policy.decide_hop(&cdn_url, RouteOverride::Auto);
        assert_eq!(hop.transport, RouteTransport::SystemProxy);

        // GitHub Release 跳转后的 objects.githubusercontent.com 同样命中代理。
        let gh_cdn =
            Url::parse("https://objects.githubusercontent.com/github-production-release-asset")
                .unwrap();
        assert_eq!(
            policy.decide_hop(&gh_cdn, RouteOverride::Auto).transport,
            RouteTransport::SystemProxy
        );
    }

    #[test]
    fn enabled_hf_mirror_rewrites_and_routes_direct_with_origin_proxy_fallback() {
        let mut policy = NetworkPolicy::default();
        policy.mirrors[0].enabled = true;

        let origin =
            Url::parse("https://huggingface.co/org/model/resolve/main/weights.bin?download=true")
                .unwrap();
        let candidates = policy.resolve_candidates(&origin, RouteOverride::Auto);
        assert_eq!(candidates.len(), 2);
        assert_eq!(
            candidates[0].url.as_str(),
            "https://hf-mirror.com/org/model/resolve/main/weights.bin?download=true"
        );
        assert_eq!(
            candidates[0].mirror_name.as_deref(),
            Some("HuggingFace 镜像")
        );
        // 镜像站命中内置直连规则，走直连跑满宽带。
        assert_eq!(
            policy
                .decide_hop(&candidates[0].url, RouteOverride::Auto)
                .transport,
            RouteTransport::Direct
        );
        // 第二个候选为原站兜底，命中代理规则自动走代理。
        assert_eq!(candidates[1].url, origin);
        assert_eq!(candidates[1].mirror_name, None);
        assert_eq!(
            policy
                .decide_hop(&candidates[1].url, RouteOverride::Auto)
                .transport,
            RouteTransport::SystemProxy
        );
    }

    #[test]
    fn github_prefix_mirror_and_task_override_work_as_specified() {
        let mut policy = NetworkPolicy::default();
        policy.mirrors[1].enabled = true;
        policy.mirrors[1].target = "https://gh.example.com/".into();

        let origin = Url::parse("https://github.com/org/app/releases/download/v1/app.zip").unwrap();
        let candidates = policy.resolve_candidates(&origin, RouteOverride::Auto);
        assert_eq!(candidates.len(), 2);
        assert_eq!(
            candidates[0].url.as_str(),
            "https://gh.example.com/https://github.com/org/app/releases/download/v1/app.zip"
        );

        // 任务显式覆盖为强制代理时跳过镜像并锁死代理出口。
        let forced = policy.resolve_candidates(&origin, RouteOverride::Proxy);
        assert_eq!(forced.len(), 1);
        assert_eq!(forced[0].url, origin);
        assert_eq!(
            policy.decide_hop(&origin, RouteOverride::Proxy).transport,
            RouteTransport::SystemProxy
        );

        // 任务显式覆盖为强制直连时跳过代理与镜像。
        let direct = policy.resolve_candidates(&origin, RouteOverride::Direct);
        assert_eq!(direct.len(), 1);
        assert_eq!(
            policy.decide_hop(&origin, RouteOverride::Direct).transport,
            RouteTransport::Direct
        );
    }

    #[test]
    fn proxy_by_default_still_bypasses_tsinghua_and_private_networks() {
        let policy = NetworkPolicy {
            split_mode: SplitMode::ProxyByDefault,
            ..NetworkPolicy::default()
        };
        let tuna = Url::parse("https://mirrors.tuna.tsinghua.edu.cn/a.tar.gz").unwrap();
        assert_eq!(
            policy.decide_hop(&tuna, RouteOverride::Auto).transport,
            RouteTransport::Direct
        );
        let lan = Url::parse("http://192.168.1.20:8080/pkg.bin").unwrap();
        assert_eq!(
            policy.decide_hop(&lan, RouteOverride::Auto).transport,
            RouteTransport::Direct
        );
        let foreign = Url::parse("https://downloads.example.org/file.bin").unwrap();
        assert_eq!(
            policy.decide_hop(&foreign, RouteOverride::Auto).transport,
            RouteTransport::SystemProxy
        );
    }

    #[test]
    fn rejects_embedded_proxy_credentials_and_host_substring_spoofing() {
        let mut policy = NetworkPolicy {
            proxy_mode: ProxyMode::Manual,
            proxy_url: "http://user:pass@127.0.0.1:7897".into(),
            ..NetworkPolicy::default()
        };
        assert!(policy.validate().is_err());

        policy.proxy_url = "socks5://127.0.0.1:7897".into();
        assert!(policy.validate().is_ok());

        // 防止 `evil-huggingface.co` 被 `huggingface.co` 误匹配。
        assert!(!host_matches_rule("evil-huggingface.co", "huggingface.co"));
        assert!(host_matches_rule("cdn.huggingface.co", "huggingface.co"));
        assert!(host_matches_rule(
            "mirrors.tuna.tsinghua.edu.cn",
            "*.edu.cn"
        ));
    }
}
