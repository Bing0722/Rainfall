//! 材质解耦的基础组件库（从组件工坊精选移植至 Rainfall 主工程）。
//!
//! 所有组件仅消费 `cx.theme()` 与 [`theme::Palette`]，不硬编码裸色值、不绑定单一材质：
//! - [`surface_card`]：统一卡片外壳（纯色/云母保持静默微浮层，亚克力/液态玻璃自动附带镜面高光与折射渐变）
//! - [`apply_overlay_surface`] / [`apply_elevated_surface`]：为弹窗、抽屉、浮层与 Toast 注入 94%–97% 高密度磨砂，杜绝透穿
//! - [`styled_input`]：统一柔化 `Input` 底色与发丝边，消除外框突兀感
//! - [`StatusPill`] / [`MetricCard`] / [`StatusBanner`] / [`ShimmerHint`]：基于 `gpui-kit` 原生原语组合而成的业务呈现件

use crate::{
    copy as t,
    theme::{self, Palette, SurfaceTier},
};
use gpui_kit::{
    Anchor, Animation, AnimationExt as _, AnyElement, App, BoxShadow, Div, ElementId, FontWeight,
    Hsla, IntoElement, ParentElement as _, RenderOnce, SharedString, StyleRefinement, Styled as _,
    Window,
    assets::IconName as Glyph,
    component::{
        ActiveTheme as _, Icon, Sizable as _, h_flex, hover_card::HoverCard, input::Input,
        shimmer::ShimmerText, switch::Switch, tab::TabBar, tag::Tag, v_flex,
    },
    div, linear_color_stop, linear_gradient, point,
    prelude::FluentBuilder as _,
    px, rems,
};
use rainfall_app::{RouteOverride, RouteTrace, RouteTransport};
use std::time::Duration;

/// 下载与统计共用副栏，避免右侧命令或说明文字改变筛选器和内容区的起点。
pub(super) fn page_toolbar() -> Div {
    h_flex()
        .px_5()
        .h_9()
        .flex_none()
        .items_center()
        .justify_between()
        .gap_4()
}

/// 导航、筛选和表单共用尺寸，选中状态与稳定 ID 仍由各自视图管理。
pub(super) fn segmented(id: impl Into<ElementId>) -> TabBar {
    TabBar::new(id).segmented().small()
}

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
            // 顶部 1 设备像素柔和镜面内高光条，贴合圆角边缘而不刺眼。
            card.child(
                div()
                    .absolute()
                    .top_0()
                    .left_3()
                    .right_3()
                    .h(px(1.))
                    .bg(spec.opacity(0.8)),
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
        .small()
        .bg(palette.input_bg)
        .rounded(palette.control_radius)
        .shadow_none()
}

/// 统一配色的开关控件：采用主题派生的饱和激活底槽配纯白滑块，避免深色主题下与浅色主强调色叠成白块。
pub fn styled_switch(id: impl Into<ElementId>, checked: bool, cx: &App) -> Switch {
    Switch::new(id)
        .small()
        .checked(checked)
        .color(cx.global::<Palette>().switch_checked)
}

/// 现代高光流体渐变品牌徽标：电光蓝至天青对角渐变超椭圆底座配白色极简标志，用于顶栏、更新卡片与弹窗。
pub fn app_mark(size_px: f32, cx: &App) -> impl IntoElement {
    let palette = *cx.global::<Palette>();
    let radius = px((size_px * 0.27).round());
    let icon_size = px((size_px * 0.56).round());
    h_flex()
        .size(px(size_px))
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(radius)
        .border_1()
        .border_color(palette.brand_rim)
        .bg(linear_gradient(
            135.,
            linear_color_stop(palette.brand_end, 0.0),
            linear_color_stop(palette.brand_start, 1.0),
        ))
        .shadow(vec![
            BoxShadow {
                color: palette.brand_rim,
                offset: point(px(0.), px(1.)),
                blur_radius: px(1.),
                spread_radius: px(0.),
                inset: true,
            },
            BoxShadow {
                color: palette.brand_glow,
                offset: point(px(0.), px(3.)),
                blur_radius: px(10.),
                spread_radius: px(-2.),
                inset: false,
            },
        ])
        .child(
            Icon::new(Glyph::CloudRain)
                .with_size(icon_size)
                .text_color(palette.brand_glyph),
        )
}

/// 在亚克力或液态玻璃材质下，于窗口根画布底层铺设满幅斜向光学天光晕染，彻底避免几何圆斑硬边，
/// 让系统 DWM 模糊与卡片内高光折射自然衔接；纯色与云母材质下返回 `None`，零额外绘制开销。
pub fn ambient_backdrop(cx: &App) -> Option<AnyElement> {
    let palette = cx.global::<Palette>();
    if !palette.backdrop.has_ambient_glow() {
        return None;
    }
    Some(
        div()
            .absolute()
            .inset_0()
            .bg(linear_gradient(
                135.,
                linear_color_stop(palette.ambient_a, 0.0),
                linear_color_stop(palette.ambient_b, 1.0),
            ))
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

/// 脱敏提取 URL 中的 `host[:port]`，严禁暴露用户名、密码或查询参数（ADR-031）。
pub(crate) fn extract_host(raw: &str) -> Option<String> {
    let (_, rest) = raw.trim().split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host_port = authority
        .rsplit_once('@')
        .map_or(authority, |(_, right)| right);
    (!host_port.is_empty()).then(|| host_port.to_owned())
}

/// 路线徽章的视觉语义分类（同时提供图标、文字与色调，绝不仅靠颜色区分状态）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RouteVisual {
    tone: Tone,
    icon: Glyph,
    badge_label: &'static str,
    card_title: &'static str,
}

fn classify_route(trace: &RouteTrace) -> RouteVisual {
    match (
        trace.uses_mirror(),
        trace.mirror_fallback,
        trace.uses_proxy(),
    ) {
        (true, _, false) => RouteVisual {
            tone: Tone::Accent,
            icon: Glyph::Sparkles,
            badge_label: t::ROUTE_MIRROR_DIRECT,
            card_title: t::ROUTE_TITLE_MIRROR_DIRECT,
        },
        (true, _, true) => RouteVisual {
            tone: Tone::Info,
            icon: Glyph::Sparkles,
            badge_label: t::ROUTE_MIRROR_PROXY,
            card_title: t::ROUTE_TITLE_MIRROR_PROXY,
        },
        (false, true, true) => RouteVisual {
            tone: Tone::Warning,
            icon: Glyph::Waypoints,
            badge_label: t::ROUTE_FALLBACK_PROXY,
            card_title: t::ROUTE_TITLE_FALLBACK_PROXY,
        },
        (false, true, false) => RouteVisual {
            tone: Tone::Warning,
            icon: Glyph::Zap,
            badge_label: t::ROUTE_FALLBACK_DIRECT,
            card_title: t::ROUTE_TITLE_FALLBACK_DIRECT,
        },
        (false, false, false) => RouteVisual {
            tone: Tone::Success,
            icon: Glyph::Zap,
            badge_label: t::ROUTE_DIRECT,
            card_title: t::ROUTE_TITLE_DIRECT,
        },
        (false, false, true) => RouteVisual {
            tone: Tone::Info,
            icon: Glyph::Globe,
            badge_label: t::ROUTE_PROXY,
            card_title: t::ROUTE_TITLE_PROXY,
        },
    }
}

fn transport_label(transport: RouteTransport) -> &'static str {
    match transport {
        RouteTransport::Direct => t::ROUTE_TRANSPORT_DIRECT,
        RouteTransport::SystemProxy => t::ROUTE_TRANSPORT_SYSTEM,
        RouteTransport::ManualProxy => t::ROUTE_TRANSPORT_MANUAL,
    }
}

/// 下载路线角标与高可读磨砂悬停预览卡（ADR-031）。
///
/// - 触发器为紧凑图标+短文案胶囊（直连 / 代理 / 镜像·直连 / 镜像·代理 / 回退），
///   放在表格文件名列时不挤压主标题，也不吞噬行选择点击；
/// - 悬停 180 ms 后展开 `SurfaceTier::Elevated` 高密度磨砂 `HoverCard`，
///   完整展示出口方式、脱敏代理端点、镜像名称、原始与实际主机、命中规则与回退状态。
#[derive(IntoElement)]
pub struct RouteBadge {
    id: ElementId,
    trace: RouteTrace,
    origin_url: Option<SharedString>,
    override_mode: RouteOverride,
    predicted: bool,
    compact: bool,
    anchor: Anchor,
}

impl RouteBadge {
    pub fn new(id: impl Into<ElementId>, trace: RouteTrace) -> Self {
        Self {
            id: id.into(),
            trace,
            origin_url: None,
            override_mode: RouteOverride::Auto,
            predicted: false,
            compact: true,
            anchor: Anchor::TopLeft,
        }
    }

    pub fn origin_url(mut self, url: impl Into<SharedString>) -> Self {
        self.origin_url = Some(url.into());
        self
    }

    pub fn override_mode(mut self, mode: RouteOverride) -> Self {
        self.override_mode = mode;
        self
    }

    pub fn predicted(mut self, predicted: bool) -> Self {
        self.predicted = predicted;
        self
    }

    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    pub fn anchor(mut self, anchor: Anchor) -> Self {
        self.anchor = anchor;
        self
    }
}

impl RenderOnce for RouteBadge {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let visual = classify_route(&self.trace);
        let (fg, bg) = tone_colors(visual.tone, cx);
        let border_color = if self.predicted {
            fg.opacity(0.20)
        } else {
            fg.opacity(0.32)
        };
        let pill_bg = if self.predicted { bg.opacity(0.72) } else { bg };

        let pill = Tag::custom(pill_bg, fg, border_color)
            .when(self.compact, |tag| tag.xsmall().px_1p5())
            .when(!self.compact, |tag| tag.small().px_2())
            .rounded_full()
            .font_weight(FontWeight::MEDIUM)
            .child(
                h_flex()
                    .gap_1()
                    .items_center()
                    .child(Icon::new(visual.icon).xsmall().text_color(fg))
                    .child(visual.badge_label),
            );

        let trace = self.trace;
        let origin_host = self.origin_url.as_deref().and_then(extract_host);
        let override_mode = self.override_mode;
        let predicted = self.predicted;

        apply_elevated_surface(
            HoverCard::new(self.id)
                .anchor(self.anchor)
                .open_delay(Duration::from_millis(180))
                .close_delay(Duration::from_millis(150))
                // 固定触发容器不参与压缩，防止列表单元格宽度变化时角标被压扁。
                .trigger_style(StyleRefinement::default().flex_none())
                .trigger(pill),
            cx,
        )
        .content(move |_, _, cx| {
            let theme = cx.theme();
            let mono_family = theme.mono_font_family.clone();
            let muted = theme.muted_foreground;
            let row_border = theme.table_row_border;
            let (accent_fg, _) = tone_colors(visual.tone, cx);
            let (warn_fg, warn_bg) = tone_colors(Tone::Warning, cx);
            let (tag_fg, tag_bg) = tone_colors(
                if predicted {
                    Tone::Neutral
                } else {
                    Tone::Success
                },
                cx,
            );
            let show_effective = trace.effective_host.as_ref().is_some_and(|eff| {
                trace.uses_mirror() || origin_host.as_deref() != Some(eff.as_str())
            });
            let proxy_endpoint = trace
                .uses_proxy()
                .then(|| trace.proxy_endpoint.clone())
                .flatten();

            let kv_row = move |label: &'static str, value: String, mono: bool| {
                let mf = mono_family.clone();
                h_flex()
                    .w_full()
                    .gap_2()
                    .items_start()
                    .justify_between()
                    .text_xs()
                    .child(div().flex_none().text_color(muted).child(label))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_right()
                            .text_color(theme.foreground)
                            .when(mono, |el| el.font_family(mf))
                            .truncate()
                            .child(value),
                    )
            };

            v_flex()
                .w(rems(20.))
                .p_3()
                .gap_2()
                .text_xs()
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .gap_2()
                        .child(
                            h_flex()
                                .min_w_0()
                                .gap_1p5()
                                .items_center()
                                .child(Icon::new(visual.icon).small().text_color(accent_fg))
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.foreground)
                                        .truncate()
                                        .child(visual.card_title),
                                ),
                        )
                        .child(
                            Tag::custom(tag_bg, tag_fg, tag_fg.opacity(0.24))
                                .xsmall()
                                .rounded_full()
                                .px_1p5()
                                .child(if predicted {
                                    t::ROUTE_PREDICTED_TAG
                                } else {
                                    t::ROUTE_OBSERVED_TAG
                                }),
                        ),
                )
                .when(trace.mirror_fallback, |card| {
                    card.child(
                        h_flex()
                            .gap_1p5()
                            .items_start()
                            .px_2()
                            .py_1p5()
                            .rounded_md()
                            .bg(warn_bg)
                            .border_1()
                            .border_color(warn_fg.opacity(0.28))
                            .text_color(warn_fg)
                            .child(div().pt_0p5().child(Icon::new(Glyph::Info).xsmall()))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(t::ROUTE_MIRROR_FALLBACK_NOTE),
                            ),
                    )
                })
                .child(
                    v_flex()
                        .gap_1p5()
                        .pt_2()
                        .border_t_1()
                        .border_color(row_border)
                        .child(kv_row(
                            t::ROUTE_TRANSPORT,
                            transport_label(trace.transport).to_owned(),
                            false,
                        ))
                        .when_some(proxy_endpoint, |rows, ep| {
                            rows.child(kv_row(t::ROUTE_PROXY_ENDPOINT, ep, true))
                        })
                        .when_some(trace.mirror_name.clone(), |rows, mirror| {
                            rows.child(kv_row(t::ROUTE_MIRROR_SOURCE, mirror, false))
                        })
                        .when_some(origin_host.clone(), |rows, host| {
                            rows.child(kv_row(t::ROUTE_ORIGIN_HOST, host, true))
                        })
                        .when(show_effective, |rows| {
                            rows.when_some(trace.effective_host.clone(), |r, host| {
                                r.child(kv_row(t::ROUTE_EFFECTIVE_HOST, host, true))
                            })
                        })
                        .when(!trace.reason.is_empty(), |rows| {
                            rows.child(kv_row(t::ROUTE_MATCH_REASON, trace.reason.clone(), false))
                        })
                        .when(override_mode != RouteOverride::Auto, |rows| {
                            rows.child(kv_row(
                                t::ROUTE_OVERRIDE_LABEL,
                                t::ROUTE_OVERRIDES[override_mode.index()].to_owned(),
                                false,
                            ))
                        }),
                )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Tone, classify_route, extract_host};
    use crate::copy as t;
    use rainfall_app::{RouteTrace, RouteTransport};

    #[test]
    fn extracts_sanitized_host_without_credentials_or_query() {
        assert_eq!(
            extract_host("https://user:pass@huggingface.co/model/weights.bin?token=abc"),
            Some("huggingface.co".to_owned())
        );
        assert_eq!(
            extract_host("http://127.0.0.1:8080/file.iso#frag"),
            Some("127.0.0.1:8080".to_owned())
        );
        assert_eq!(extract_host("not-a-url"), None);
    }

    #[test]
    fn classifies_direct_proxy_mirror_and_fallback_badges() {
        let direct = classify_route(&RouteTrace {
            transport: RouteTransport::Direct,
            ..Default::default()
        });
        assert_eq!(direct.badge_label, t::ROUTE_DIRECT);
        assert_eq!(direct.tone, Tone::Success);

        let proxy = classify_route(&RouteTrace {
            transport: RouteTransport::ManualProxy,
            ..Default::default()
        });
        assert_eq!(proxy.badge_label, t::ROUTE_PROXY);
        assert_eq!(proxy.tone, Tone::Info);

        let mirror_direct = classify_route(&RouteTrace {
            transport: RouteTransport::Direct,
            mirror_name: Some("HuggingFace 镜像".into()),
            ..Default::default()
        });
        assert_eq!(mirror_direct.badge_label, t::ROUTE_MIRROR_DIRECT);
        assert_eq!(mirror_direct.tone, Tone::Accent);

        let fallback_proxy = classify_route(&RouteTrace {
            transport: RouteTransport::SystemProxy,
            mirror_fallback: true,
            ..Default::default()
        });
        assert_eq!(fallback_proxy.badge_label, t::ROUTE_FALLBACK_PROXY);
        assert_eq!(fallback_proxy.tone, Tone::Warning);
    }
}
