//! 基于 `gpui-kit` 原生 `Notification` 栈的应用内 Toast 通知。
//!
//! 通知仅承载轻量异步操作回执（如复制链接、添加/完成任务、短码应用、更新检查结果），
//! 绝不替代任务行内与右侧抽屉中的持久错误展示（`docs/05` §10.2）。
//! 在亚克力与液态玻璃材质下通过 [`kit::apply_elevated_surface`] 注入高密度磨砂表面，
//! 确保通知浮在任务表或趋势图之上清晰不透穿。

use crate::{kit, theme};
use gpui_kit::{
    Anchor, App, SharedString, Window,
    component::{
        WindowExt as _,
        notification::{Notification, NotificationType},
    },
};

/// 六个可选显示方位，直接映射自 `Preferences::toast_placement`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum ToastPlacement {
    TopLeft,
    TopCenter,
    #[default]
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl ToastPlacement {
    pub fn from_index(index: usize) -> Self {
        match index {
            0 => Self::TopLeft,
            1 => Self::TopCenter,
            3 => Self::BottomLeft,
            4 => Self::BottomCenter,
            5 => Self::BottomRight,
            _ => Self::TopRight,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::TopLeft => 0,
            Self::TopCenter => 1,
            Self::TopRight => 2,
            Self::BottomLeft => 3,
            Self::BottomCenter => 4,
            Self::BottomRight => 5,
        }
    }

    pub fn anchor(self) -> Anchor {
        theme::toast_anchor(self.index())
    }
}

/// Toast 语义类型，决定前置图标与语义色彩。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum ToastKind {
    #[default]
    Info,
    Success,
    Warning,
    Error,
}

impl ToastKind {
    fn into_notification_type(self) -> NotificationType {
        match self {
            Self::Info => NotificationType::Info,
            Self::Success => NotificationType::Success,
            Self::Warning => NotificationType::Warning,
            Self::Error => NotificationType::Error,
        }
    }
}

/// 推送一条适配当前材质与高可读磨砂策略的原生 `gpui-kit` 应用内通知。
pub fn push(
    window: &mut Window,
    cx: &mut App,
    kind: ToastKind,
    placement: ToastPlacement,
    title: impl Into<SharedString>,
    message: impl Into<SharedString>,
) {
    let note = kit::apply_elevated_surface(
        Notification::new()
            .with_type(kind.into_notification_type())
            .title(title)
            .message(message)
            .placement(placement.anchor())
            .autohide(true),
        cx,
    );
    window.push_notification(note, cx);
}

/// 清空当前窗口所有可见通知。
pub fn clear(window: &mut Window, cx: &mut App) {
    window.clear_notifications(cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toast_placement_indices_round_trip_and_map_anchors() {
        let cases = [
            (0, ToastPlacement::TopLeft, Anchor::TopLeft),
            (1, ToastPlacement::TopCenter, Anchor::TopCenter),
            (2, ToastPlacement::TopRight, Anchor::TopRight),
            (3, ToastPlacement::BottomLeft, Anchor::BottomLeft),
            (4, ToastPlacement::BottomCenter, Anchor::BottomCenter),
            (5, ToastPlacement::BottomRight, Anchor::BottomRight),
        ];
        for (ix, expected, anchor) in cases {
            let parsed = ToastPlacement::from_index(ix);
            assert_eq!(parsed, expected);
            assert_eq!(parsed.index(), ix);
            assert_eq!(parsed.anchor(), anchor);
        }
        assert_eq!(ToastPlacement::from_index(99), ToastPlacement::TopRight);
    }
}
