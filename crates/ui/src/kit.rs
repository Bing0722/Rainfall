//! 材质解耦的基础组件库（从组件工坊精选移植至 Rainfall 主工程）。
//!
//! 所有组件仅消费 `cx.theme()` 与 [`theme::Palette`]，不硬编码裸色值、不绑定单一材质：
//! - [`surface_card`]：统一卡片外壳（纯色/云母保持静默微浮层，亚克力/液态玻璃自动附带镜面高光与折射渐变）
//! - [`apply_overlay_surface`] / [`apply_elevated_surface`]：为弹窗、抽屉、浮层与 Toast 注入 94%–97% 高密度磨砂，杜绝透穿
//! - [`styled_input`]：统一柔化 `Input` 底色与发丝边，消除外框突兀感
//! - [`StatusPill`] / [`MetricCard`] / [`StatusBanner`] / [`ShimmerHint`]：基于 `gpui-kit` 原生原语组合而成的业务呈现件

use crate::theme::{self, Palette, SurfaceTier};
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, App, Div, ElementId, FontWeight, Hsla, IntoElement,
    ParentElement as _, RenderOnce, SharedString, Styled as _, Window,
    assets::IconName as Glyph,
    component::{
        ActiveTheme as _, Icon, Sizable as _, h_flex, input::Input, shimmer::ShimmerText, tag::Tag,
        v_flex,
    },
    div,
    prelude::FluentBuilder as _,
    px,
};
use std::time::Duration;

/// 语义色调（严格与用户自定义 `accent` 解耦，状态色永远跟随语义）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Tone {
    #[default]
    Neutral,
    Accent,
    Success,
    Info,
    Warning,
    Danger,
}

/// 从当前主题解析语义色调的 `(前景文字色, 柔和底色)`。
pub fn tone_colors(tone: Tone, cx: &App) -> (Hsla, Hsla) {
    let t = cx.theme();
    let palette = cx.global::<Palette>();
    let tint_alpha = if palette.light { 0.11 } else { 0.16 };
    match tone {
        Tone::Neutral => (t.secondary_foreground, t.secondary),
        Tone::Accent => (t.primary, t.accent),
        Tone::Success => (t.success, t.success.opacity(tint_alpha)),
        Tone::Info => (t.info, t.info.opacity(tint_alpha)),
        Tone::Warning => (t.warning, t.warning.opacity(tint_alpha)),
        Tone::Danger => (t.danger, t.danger.opacity(tint_alpha)),
    }
}

/// 材质无关的内容卡片容器（`SurfaceTier::Card`）。
///
/// 在纯色 / 云母下呈现静默微浮层发丝边；切换至亚克力 / 液态玻璃时自动获得
/// 折射渐变、柔和环境投影与顶部 1 px 镜面高光线，无需在各业务页面分别判断材质。
pub fn surface_card(cx: &App) -> Div {
    let recipe = cx.global::<Palette>().surface(SurfaceTier::Card);
    v_flex()
        .relative()
        .overflow_hidden()
        .bg(recipe.bg)
        .border_1()
        .border_color(recipe.border)
        .rounded(recipe.radius)
        .shadow(recipe.shadows)
        .when_some(recipe.top_specular, |card, spec| {
            // 顶部 1 设备像素镜面内高光条，强化玻璃与亚克力切面层次。
            card.child(
                div()
                    .absolute()
                    .top_0()
                    .left_4()
                    .right_4()
                    .h(px(1.))
                    .bg(spec),
            )
        })
}

/// 将高可读性模态磨砂表面（`SurfaceTier::Overlay`）应用到 `Dialog`、`AlertDialog` 或浮层抽屉。
pub fn apply_overlay_surface<S: gpui_kit::Styled>(el: S, cx: &App) -> S {
    let recipe = cx.global::<Palette>().surface(SurfaceTier::Overlay);
    el.bg(recipe.bg)
        .border_1()
        .border_color(recipe.border)
        .rounded(recipe.radius)
        .shadow(recipe.shadows)
        .text_color(cx.theme().foreground)
}

/// 将高可读性轻浮层磨砂表面（`SurfaceTier::Elevated`）应用到 `Popover`、`Notification` 等非模态浮层。
pub fn apply_elevated_surface<S: gpui_kit::Styled>(el: S, cx: &App) -> S {
    let recipe = cx.global::<Palette>().surface(SurfaceTier::Elevated);
    el.bg(recipe.bg)
        .border_1()
        .border_color(recipe.border)
        .rounded(recipe.radius)
        .shadow(recipe.shadows)
        .text_color(cx.theme().foreground)
}

/// 为 `gpui-kit::Input` 注入柔和微凹底色与克制圆角，消除默认外边框的突兀方框感。
///
/// 配合 `theme.rs` 中的柔化 `c.input` 发丝边与 `theme.focus_ring = false`（聚焦改绘 1 px 清晰主题色边），
/// 在全部五种材质下都能自然融入顶栏、表单与卡片内部。
pub fn styled_input(input: Input, cx: &App) -> Input {
    let palette = cx.global::<Palette>();
    input
        .bg(palette.input_bg)
        .rounded(palette.control_radius)
        .shadow_none()
}

/// 在亚克力或液态玻璃材质下，于窗口根画布底层铺设柔和环境光晕，让半透明玻璃卡片产生真实的明暗折射层次。
///
/// 仅用于背景绘制，不拦截指针或焦点事件；纯色与云母材质下返回 `None`，零额外绘制开销。
pub fn ambient_backdrop(cx: &App) -> Option<AnyElement> {
    let palette = cx.global::<Palette>();
    if !palette.backdrop.has_ambient_glow() {
        return None;
    }
    Some(
        div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .top(px(-140.))
                    .left(px(-90.))
                    .size(px(460.))
                    .rounded_full()
                    .bg(palette.ambient_a),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(-180.))
                    .right(px(-110.))
                    .size(px(520.))
                    .rounded_full()
                    .bg(palette.ambient_b),
            )
            .into_any_element(),
    )
}

/// 基于原生 `gpui-kit::Tag` 封装的语义状态胶囊（图标/呼吸点 + 文字，绝不仅靠颜色区分状态）。
#[derive(IntoElement)]
pub struct StatusPill {
    id: ElementId,
    label: SharedString,
    tone: Tone,
    icon: Option<Glyph>,
    pulse: bool,
}

impl StatusPill {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            tone: Tone::Neutral,
            icon: None,
            pulse: false,
        }
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    pub fn icon(mut self, icon: Glyph) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn pulse(mut self, enable: bool) -> Self {
        self.pulse = enable;
        self
    }
}

impl RenderOnce for StatusPill {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let (fg, bg) = tone_colors(self.tone, cx);
        let dot = if self.pulse {
            div()
                .size_1p5()
                .rounded_full()
                .bg(fg)
                .with_animation(
                    (self.id, "pill-pulse"),
                    Animation::new(Duration::from_millis(1600)).repeat(),
                    |el, delta| {
                        let wave = (delta * std::f32::consts::TAU).sin() * 0.35 + 0.65;
                        el.opacity(wave)
                    },
                )
                .into_any_element()
        } else {
            div().size_1p5().rounded_full().bg(fg).into_any_element()
        };

        Tag::custom(bg, fg, fg.opacity(0.24))
            .small()
            .rounded_full()
            .px_2()
            .py_0p5()
            .font_weight(FontWeight::MEDIUM)
            .child(
                h_flex()
                    .gap_1p5()
                    .items_center()
                    .when(self.pulse || self.icon.is_none(), |row| row.child(dot))
                    .when_some(self.icon, |row, glyph| {
                        row.child(Icon::new(glyph).xsmall().text_color(fg))
                    })
                    .child(self.label),
            )
    }
}

/// 指标读数卡片：采用优化后的 Display 字体族与 `tnum` 等宽数字，保证实时刷新零横向跳动。
#[derive(IntoElement)]
pub struct MetricCard {
    label: SharedString,
    value: SharedString,
    accent: bool,
    footnote: Option<SharedString>,
}

impl MetricCard {
    pub fn new(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            accent: false,
            footnote: None,
        }
    }

    pub fn accent(mut self, enable: bool) -> Self {
        self.accent = enable;
        self
    }

    pub fn footnote(mut self, note: impl Into<SharedString>) -> Self {
        self.footnote = Some(note.into());
        self
    }
}

impl RenderOnce for MetricCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let palette = cx.global::<Palette>();
        let display_family = theme::display_font_family(cx);

        surface_card(cx)
            .flex_1()
            .min_w_0()
            .px_4()
            .py_3()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.secondary_foreground)
                    .child(self.label),
            )
            .child(
                div()
                    .font_family(display_family)
                    .text_2xl()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if self.accent {
                        theme.chart_1
                    } else {
                        palette.hero_number
                    })
                    .truncate()
                    .child(self.value),
            )
            .when_some(self.footnote, |card, note| {
                card.child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .truncate()
                        .child(note),
                )
            })
    }
}

/// 柔和语义提示条（用于持久错误、不可续传提示等，避免生硬高饱和纯色线框）。
#[derive(IntoElement)]
pub struct StatusBanner {
    tone: Tone,
    icon: Glyph,
    message: SharedString,
    action: Option<AnyElement>,
}

impl StatusBanner {
    pub fn new(tone: Tone, icon: Glyph, message: impl Into<SharedString>) -> Self {
        Self {
            tone,
            icon,
            message: message.into(),
            action: None,
        }
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }
}

impl RenderOnce for StatusBanner {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let (fg, bg) = tone_colors(self.tone, cx);
        let radius = cx.global::<Palette>().control_radius;

        v_flex()
            .gap_2()
            .px_3()
            .py_2()
            .rounded(radius)
            .bg(bg)
            .border_1()
            .border_color(fg.opacity(0.28))
            .child(
                h_flex()
                    .gap_2()
                    .items_start()
                    .text_xs()
                    .text_color(fg)
                    .child(div().pt_0p5().child(Icon::new(self.icon).xsmall()))
                    .child(div().flex_1().min_w_0().child(self.message)),
            )
            .when_some(self.action, |box_el, act| box_el.child(h_flex().child(act)))
    }
}

/// 基于原生 `gpui-kit::ShimmerText` 的柔和扫光提示文案，仅用于真实的异步等待态。
#[derive(IntoElement)]
pub struct ShimmerHint {
    text: SharedString,
}

impl ShimmerHint {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into() }
    }
}

impl RenderOnce for ShimmerHint {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        ShimmerText::new(self.text)
            .duration(Duration::from_millis(2200))
            .highlight_color(theme.chart_1)
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.muted_foreground)
    }
}
