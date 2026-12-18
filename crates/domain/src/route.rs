//! 下载路线覆盖偏好与实际传输路线快照（ADR-031）。
//!
//! 领域层仅保存结构化事实与单任务覆盖意图，不直接访问系统代理或网络资源；
//! 实际域名分流与镜像重写由 `rainfall_engine::transfer::routing` 计算。

use serde::{Deserialize, Serialize};

/// 单任务级下载路线覆盖策略（高于全局分流与镜像规则，对整条重定向链具备粘性）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum RouteOverride {
    /// 遵循全局镜像重写与域名分流规则（默认）。
    #[default]
    Auto = 0,
    /// 跳过镜像与代理，强制直连原始源站。
    Direct = 1,
    /// 跳过镜像，整条重定向链强制走代理访问原始源站。
    Proxy = 2,
}

impl RouteOverride {
    pub fn as_u8(self) -> u8 {
        self as u8
    }

    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Auto),
            1 => Some(Self::Direct),
            2 => Some(Self::Proxy),
            _ => None,
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Direct,
            2 => Self::Proxy,
            _ => Self::Auto,
        }
    }
}

/// 实际采用或预判的出口传输方式。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RouteTransport {
    /// 不经代理直接连接目标主机。
    #[default]
    Direct,
    /// 通过 Windows 系统代理出口。
    SystemProxy,
    /// 通过用户手动配置的 HTTP / SOCKS5 代理出口。
    ManualProxy,
}

/// 任务当前（或预判）的完整路线追踪快照，用于行内角标、悬停预览卡与详情抽屉。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteTrace {
    /// 出口传输方式（直连 / 系统代理 / 手动代理）。
    pub transport: RouteTransport,
    /// 命中的镜像规则名称；未经过镜像站时为 `None`。
    pub mirror_name: Option<String>,
    /// 实际请求入口 URL（经镜像重写后保存，确保断点续传锁定同一源站，不跨源混写）。
    pub source_url: Option<String>,
    /// 实际落点主机（镜像主机或重定向后的最终 CDN 主机，脱敏展示）。
    pub effective_host: Option<String>,
    /// 脱敏后的代理端点（如 `127.0.0.1:7897` 或 `系统代理`），绝不含密码。
    pub proxy_endpoint: Option<String>,
    /// 命中规则简述（例如 `直连规则 *.edu.cn`、`代理规则 huggingface.co`、`镜像失败已回退原站`）。
    pub reason: String,
    /// 是否在 0 字节首次探测期因镜像不可用而自动回退至原站。
    pub mirror_fallback: bool,
}

impl RouteTrace {
    pub fn uses_mirror(&self) -> bool {
        self.mirror_name.is_some()
    }

    pub fn uses_proxy(&self) -> bool {
        !matches!(self.transport, RouteTransport::Direct)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_override_round_trips_storage_codes() {
        for item in [
            RouteOverride::Auto,
            RouteOverride::Direct,
            RouteOverride::Proxy,
        ] {
            assert_eq!(RouteOverride::from_u8(item.as_u8()), Some(item));
            assert_eq!(RouteOverride::from_index(item.index()), item);
        }
        assert_eq!(RouteOverride::from_u8(3), None);
        assert_eq!(RouteOverride::from_index(99), RouteOverride::Auto);
    }
}
