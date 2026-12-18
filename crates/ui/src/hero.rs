//! Whisper-Surface card container and dual-card Hero & Live Velocity Band.

use super::{
    Glyph, Icon, Shell, copy as t, kit,
    list::{self, QueueSummary, StatusFilter},
    pages, theme,
};
use gpui_kit::{
    App, Context, Div, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window,
    component::{
        ActiveTheme as _, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        tooltip::Tooltip,
        v_flex,
    },
    div,
    prelude::FluentBuilder as _,
    px, rems,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RibbonSegment {
    Completed,
    Active,
    Pending,
    Failed,
}

/// Computes positive proportional weights for the Queue Composition Ribbon (`docs/05` §4.1).
pub(super) fn ribbon_weights(q: &QueueSummary) -> Vec<(RibbonSegment, f32)> {
    let parts = [
        (RibbonSegment::Completed, q.completed_bytes.max(0)),
        (RibbonSegment::Active, q.active_bytes.max(0)),
        (RibbonSegment::Pending, q.pending_bytes.max(0)),
        (RibbonSegment::Failed, q.failed_bytes.max(0)),
    ];
    let total: i128 = parts.iter().map(|(_, b)| i128::from(*b)).sum();
    if total <= 0 {
        return Vec::new();
    }
    parts
        .into_iter()
        .filter(|(_, b)| *b > 0)
        .map(|(kind, b)| (kind, (b as f64 / total as f64) as f32))
        .collect()
}

/// 统一材质解耦卡片外壳（委托至 `kit::surface_card`，随材质自动切换微浮层 / 亚克力 / 液态玻璃效果）。
pub(super) fn whisper_card(cx: &App) -> Div {
    kit::surface_card(cx)
}

impl Shell {
    pub(super) fn render_hero_band(
        &self,
        q: &QueueSummary,
        w: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let narrow = w.viewport_size().width < px(960.);
        let overview_card = self.render_transfer_overview_card(q, cx);
        let velocity_card = self.render_live_velocity_card(q, cx);

        if narrow {
            v_flex()
                .w_full()
                .flex_none()
                .gap_3()
                .child(overview_card)
                .child(velocity_card)
                .into_any_element()
        } else {
            h_flex()
                .w_full()
                .flex_none()
                .items_stretch()
                .gap_3p5()
                .child(overview_card.flex_grow(1.75).flex_basis(px(0.)).min_w_0())
                .child(velocity_card.flex_grow(1.0).flex_basis(px(0.)).min_w_0())
                .into_any_element()
        }
    }

    fn render_transfer_overview_card(&self, q: &QueueSummary, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let palette = *cx.global::<theme::Palette>();
        let display_family = theme::display_font_family(cx);
        let active = q.active_transfers > 0;
        let figure = if q.known_total_bytes > 0 {
            format!(
                "{} / {}",
                list::bytes(q.downloaded_bytes),
                list::bytes(q.known_total_bytes)
            )
        } else {
            list::bytes(q.downloaded_bytes)
        };
        let ribbon = ribbon_weights(q);
        let legend = [
            (StatusFilter::Active, theme.info, t::ACTIVE, q.counts[1]),
            (StatusFilter::Waiting, theme.yellow, t::QUEUED, q.counts[2]),
            (
                StatusFilter::Completed,
                theme.success,
                t::COMPLETED_LABEL,
                q.counts[3],
            ),
            (
                StatusFilter::Abnormal,
                theme.danger,
                t::ABNORMAL_LABEL,
                q.counts[4],
            ),
        ];
        let current_filter = self.table.read(cx).delegate().list.status_filter();

        whisper_card(cx)
            .px_4()
            .py_3()
            .justify_between()
            .gap_2()
            .child(
                h_flex()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.secondary_foreground)
                            .child(t::HERO_OVERVIEW),
                    )
                    .child(
                        kit::StatusPill::new(
                            "hero-active-pill",
                            if active {
                                t::active_count(q.active_transfers)
                            } else {
                                t::QUEUE_IDLE.to_owned()
                            },
                        )
                        .tone(if active {
                            kit::Tone::Success
                        } else {
                            kit::Tone::Neutral
                        })
                        .pulse(active),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .items_baseline()
                    .child(
                        div()
                            .font_family(display_family)
                            .text_2xl()
                            .line_height(rems(1.1))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(palette.hero_number)
                            .truncate()
                            .child(figure),
                    )
                    .when(q.unknown_tasks > 0, |row| {
                        row.child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(t::unknown_count(q.unknown_tasks)),
                        )
                    }),
            )
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        h_flex()
                            .w_full()
                            .h_1p5()
                            .rounded_full()
                            .overflow_hidden()
                            .bg(theme.muted)
                            // Documented 2px visual separation between ribbon categories (`docs/05` §4.1).
                            .gap(px(2.))
                            .children(ribbon.into_iter().map(|(seg, weight)| {
                                let color = match seg {
                                    RibbonSegment::Completed => theme.success,
                                    RibbonSegment::Active => theme.chart_1,
                                    RibbonSegment::Pending => palette.ribbon_pending,
                                    RibbonSegment::Failed => theme.danger,
                                };
                                div()
                                    .flex_grow(weight)
                                    .flex_basis(px(0.))
                                    .min_w(px(3.))
                                    .h_full()
                                    .bg(color)
                            })),
                    )
                    .child(h_flex().flex_wrap().gap_3().children(legend.map(
                        |(filter, dot_color, label, count)| {
                            let selected = current_filter == filter;
                            h_flex()
                                .id(("hero-legend", filter.index() as u64))
                                .gap_1p5()
                                .px_1p5()
                                .py_0p5()
                                .rounded_md()
                                .when(selected, |el| el.bg(theme.accent))
                                .hover(|el| el.bg(theme.table_hover))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let next =
                                        if this.table.read(cx).delegate().list.status_filter()
                                            == filter
                                        {
                                            StatusFilter::All
                                        } else {
                                            filter
                                        };
                                    this.set_status_filter(next, cx);
                                }))
                                .child(div().size_1p5().rounded_full().bg(dot_color))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.secondary_foreground)
                                        .child(format!("{label} {count}")),
                                )
                        },
                    ))),
            )
    }

    fn render_live_velocity_card(&self, q: &QueueSummary, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let palette = *cx.global::<theme::Palette>();
        let display_family = theme::display_font_family(cx);
        let history = self.effective_history(cx);
        let series = history.recent();
        let show_peak = self.pages.show_peak_velocity();
        let primary_rate = if show_peak {
            list::rate(series.peak_rate().max(q.total_speed))
        } else {
            list::rate(q.total_speed)
        };
        let secondary_text = if show_peak {
            format!("{} {} · {}", t::SPEED, list::rate(q.total_speed), t::RECENT)
        } else {
            format!(
                "{} {} · {}",
                t::PEAK,
                list::rate(series.peak_rate().max(q.total_speed)),
                t::RECENT
            )
        };
        let limit_label = cx.global::<pages::Limits>().rate();
        let limited = limit_label != t::UNLIMITED;

        whisper_card(cx)
            .px_4()
            .py_3()
            .justify_between()
            .gap_2()
            .child(
                h_flex()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.secondary_foreground)
                            .child(if show_peak { t::PEAK } else { t::HERO_VELOCITY }),
                    )
                    .child(
                        Button::new("hero-rate-limit")
                            .ghost()
                            .small()
                            .h_6()
                            .px_2()
                            .label(format!("{}: {limit_label}", t::LIMIT))
                            .when(limited, |b| b.text_color(theme.yellow))
                            .on_click(cx.listener(|this, _, w, cx| {
                                this.pages.set_section(pages::SECTION_DOWNLOADS);
                                this.navigate(2, w, cx);
                            })),
                    ),
            )
            .child(
                h_flex()
                    .gap_3()
                    .h_10()
                    .items_center()
                    .child(
                        h_flex()
                            .id("velocity-figure-toggle")
                            .gap_1p5()
                            .px_1()
                            .rounded_md()
                            .flex_none()
                            .min_w(rems(8.5))
                            .hover(|el| el.bg(theme.table_hover))
                            .tooltip(|w, cx| Tooltip::new(t::SWAP_VELOCITY).build(w, cx))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.pages.toggle_peak_velocity();
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .font_family(display_family)
                                    .text_2xl()
                                    .line_height(rems(1.1))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(palette.hero_number)
                                    .child(primary_rate),
                            )
                            .child(
                                Icon::new(Glyph::ArrowLeftRight)
                                    .xsmall()
                                    .text_color(theme.muted_foreground),
                            ),
                    )
                    .when(series.has_data(), |row| {
                        row.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .h_full()
                                .overflow_hidden()
                                .child(series.graph(true, cx)),
                        )
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .truncate()
                    .child(secondary_text),
            )
    }
}

pub(super) fn hero_fits_height(pages: &pages::Pages, viewport_rems: f32) -> bool {
    pages.show_overview(viewport_rems)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ribbon_weights_ignore_zero_buckets_and_sum_to_one() {
        let mut q = QueueSummary::default();
        assert!(ribbon_weights(&q).is_empty());

        q.completed_bytes = 500;
        q.active_bytes = 250;
        q.pending_bytes = 250;
        q.failed_bytes = 0;
        let weights = ribbon_weights(&q);
        assert_eq!(weights.len(), 3);
        assert_eq!(weights[0].0, RibbonSegment::Completed);
        assert!((weights[0].1 - 0.5).abs() < 1e-6);
        let sum: f32 = weights.iter().map(|(_, w)| *w).sum();
        assert!((sum - 1.0).abs() < 1e-5);
    }
}
