//! Right-hand non-modal Task Inspector Drawer (`docs/05` §6 & ADR-026).
//!
//! Floats over the right edge of the Downloads stage without occluding the left
//! table: users can scroll, filter, and switch rows while the drawer updates
//! in place by `TaskId`. Pressing `Esc` dismisses the drawer first and restores
//! keyboard focus to the task table.

use super::{
    Details, Glyph, Icon, RouteOverride, Row, Shell, TaskState, command::RowAvailability,
    copy as t, downloads, kit, list, theme,
};
use gpui_kit::{
    Anchor, Animation, AnimationExt as _, App, Context, Focusable as _, FontWeight,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Styled as _, Window,
    component::{
        ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        scroll::ScrollableElement as _,
        v_flex,
    },
    div,
    prelude::FluentBuilder as _,
    px, rems,
};
use rainfall_app::LocalFile;
use std::time::Duration;

/// 将盘符或 UNC 前缀与首个名称放在一起，避免排版器在冒号后提前折行。
/// 切片保留原分隔符，不向路径中插入可能被复制的不可见字符。
fn path_parts(path: &str) -> impl Iterator<Item = &str> {
    let prefix = path
        .strip_prefix(r"\\")
        .or_else(|| path.get(1..3).filter(|s| *s == r":\").map(|_| &path[3..]));
    let rest = prefix.unwrap_or(path);
    let first_end = rest
        .find('\\')
        .map_or(path.len(), |i| path.len() - rest.len() + i + 1);
    std::iter::once(&path[..first_end]).chain(path[first_end..].split_inclusive('\\'))
}

pub(super) fn detail_percent(percent: f64) -> String {
    format!("{:.1}%", (percent * 10.).floor() / 10.)
}

/// Strips query parameters and credentials from a URL before displaying in the inspector
/// (`AGENTS.md` §4.3 rule 17 & `docs/05` §14).
pub(super) fn redact_url(raw: &str) -> String {
    let base = raw.split(['?', '#']).next().unwrap_or(raw);
    let cleaned = if let Some((scheme, rest)) = base.split_once("://")
        && let Some((_, host_and_path)) = rest.split_once('@')
    {
        format!("{scheme}://{host_and_path}")
    } else {
        base.to_owned()
    };
    if base.len() < raw.len() {
        format!("{cleaned}?…")
    } else {
        cleaned
    }
}

fn meta_row(label: &'static str, value: String, mono: bool, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let mono_family = theme.mono_font_family.clone();
    h_flex()
        .w_full()
        .gap_3()
        .items_start()
        .text_xs()
        .child(
            div()
                .w_24()
                .flex_none()
                .text_color(theme.muted_foreground)
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(theme.foreground)
                .when(mono, |el| el.font_family(mono_family))
                .child(value),
        )
}

impl Shell {
    pub(super) fn show_details(&mut self, _: &Details, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(row) = self.selected(cx) {
            let id = row.id();
            if self.inspected_id == Some(id) {
                self.close_inspector(w, cx);
            } else {
                self.open_details(id, w, cx);
            }
        }
    }

    pub(super) fn open_details(&mut self, id: i64, w: &mut Window, cx: &mut Context<Self>) {
        if self.pages.current != 0
            || w.has_active_dialog(cx)
            || self.table.read(cx).delegate().list.position(id).is_none()
        {
            return;
        }
        self.table.update(cx, |table, cx| {
            downloads::select(table, Some(id), cx);
            table.focus_handle(cx).focus(w, cx);
        });
        self.inspected_id = Some(id);
        cx.notify();
    }

    pub(super) fn close_inspector(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.inspected_id.take().is_some() {
            if self.pages.current == 0 {
                self.table.read(cx).focus_handle(cx).focus(w, cx);
            } else {
                self.focus.focus(w, cx);
            }
            cx.notify();
        }
    }

    pub(super) fn render_inspector_drawer(&self, id: i64, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let palette = *cx.global::<theme::Palette>();
        let overlay_recipe = palette.surface(theme::SurfaceTier::Overlay);
        let border = theme.border;
        let muted = theme.muted_foreground;
        let row_opt = self.table.read(cx).delegate().list.by_id(id).cloned();

        let drawer = kit::apply_overlay_surface(
            v_flex()
                .id("task-inspector-drawer")
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                .absolute()
                .top_0()
                .right_5()
                .bottom_3()
                .w(rems(26.))
                .max_w(rems(30.))
                .overflow_hidden(),
            cx,
        )
        .when_some(overlay_recipe.top_specular, |panel, spec| {
            panel.child(
                div()
                    .absolute()
                    .top_0()
                    .left_4()
                    .right_4()
                    .h(px(1.))
                    .bg(spec),
            )
        });

        let Some(row) = row_opt else {
            return drawer
                .child(
                    h_flex()
                        .px_4()
                        .py_3()
                        .justify_between()
                        .border_b_1()
                        .border_color(border)
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(t::DETAILS))
                        .child(
                            Button::new("close-gone-inspector")
                                .ghost()
                                .small()
                                .size_6()
                                .icon(Icon::new(Glyph::X).xsmall())
                                .accessibility_label(t::CLOSE)
                                .on_click(cx.listener(|this, _, w, cx| {
                                    this.close_inspector(w, cx);
                                })),
                        ),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .text_color(muted)
                        .child(t::GONE),
                )
                .into_any_element();
        };

        let avail = RowAvailability::evaluate(self.ready, Some(&row));
        let progress = row.percent();
        let total_str = row
            .total()
            .map(list::bytes)
            .unwrap_or_else(|| t::UNKNOWN.into());
        let speed_str = if row.speed() > 0 {
            list::rate(row.speed())
        } else {
            t::UNKNOWN.into()
        };
        let status_label = t::status(&row);
        let clean_path = downloads::normalize_win_path(std::path::Path::new(row.path()))
            .display()
            .to_string();
        let raw_url = row.url().to_owned();
        let row_name = row.name().to_owned();
        let display_url = redact_url(&raw_url);
        let (status_tone, status_icon) =
            if row.error().is_some() || row.local() != LocalFile::Normal {
                (kit::Tone::Danger, Glyph::CircleAlert)
            } else {
                match row.state() {
                    TaskState::Completed => (kit::Tone::Success, Glyph::Check),
                    TaskState::Downloading => (kit::Tone::Info, Glyph::ArrowDown),
                    TaskState::Probing => (kit::Tone::Info, Glyph::Search),
                    TaskState::WaitingRetry => (kit::Tone::Warning, Glyph::RotateCw),
                    TaskState::Queued => (kit::Tone::Warning, Glyph::Clock),
                    TaskState::Verifying => (kit::Tone::Accent, Glyph::Shield),
                    TaskState::Pausing | TaskState::Paused => (kit::Tone::Neutral, Glyph::Pause),
                    TaskState::Failed => (kit::Tone::Danger, Glyph::CircleAlert),
                    TaskState::Canceled => (kit::Tone::Neutral, Glyph::X),
                }
            };
        let local_text = match row.local() {
            LocalFile::Normal => t::LOCAL_NORMAL,
            _ => status_label,
        };
        let validator_str = row
            .validator()
            .map(|v| {
                if v.len() > 44 {
                    format!("{}…", &v[..44])
                } else {
                    v.to_owned()
                }
            })
            .unwrap_or_else(|| t::UNKNOWN.into());
        let open_row = row.clone();
        let reveal_row = row.clone();
        let path_reveal_row = row.clone();
        let route_override = row.route_override();
        let route_info = row
            .route()
            .cloned()
            .map(|trace| (trace, false))
            .or_else(|| {
                self.controller
                    .preview_route(&raw_url, route_override)
                    .map(|trace| (trace, true))
            });
        let origin_host = kit::extract_host(&raw_url);
        let effective_host = route_info.as_ref().and_then(|(trace, _)| {
            trace
                .effective_host
                .as_ref()
                .filter(|eff| trace.uses_mirror() || origin_host.as_deref() != Some(eff.as_str()))
                .cloned()
        });
        let route_reason = route_info
            .as_ref()
            .map(|(trace, _)| trace.reason.clone())
            .filter(|s| !s.is_empty());

        let segments = row.segments();
        let segment_rows: Vec<_> = segments
            .iter()
            .enumerate()
            .map(|(ix, seg)| {
                let start_s = list::bytes(seg.start);
                let end_s = seg
                    .end
                    .map(list::bytes)
                    .unwrap_or_else(|| t::UNKNOWN.into());
                let done = (seg.committed_offset - seg.start).max(0);
                let ratio = match seg.end {
                    Some(end) if end > seg.start => {
                        let len = end - seg.start;
                        format!(
                            "{} / {} ({}%)",
                            list::bytes(done),
                            list::bytes(len),
                            ((done as f64 / len as f64) * 100.0).floor() as u32
                        )
                    }
                    _ => list::bytes(done),
                };
                h_flex()
                    .key_context("InspectorSegment")
                    .justify_between()
                    .gap_2()
                    .py_1()
                    .border_b_1()
                    .border_color(theme.table_row_border)
                    .text_xs()
                    .child(
                        div()
                            .text_color(theme.secondary_foreground)
                            .child(t::segment_range(ix, &start_s, &end_s)),
                    )
                    .child(div().text_color(theme.foreground).child(ratio))
            })
            .collect();

        drawer
            .child(
                // 1. Header Identity
                h_flex()
                    .px_4()
                    .py_3()
                    .gap_2p5()
                    .items_start()
                    .justify_between()
                    .border_b_1()
                    .border_color(border)
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_2()
                            .items_start()
                            .child(Icon::new(Glyph::File).size_5().text_color(theme.chart_1))
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(row.name().to_owned()),
                                    )
                                    .child(
                                        h_flex().pt_0p5().child(
                                            kit::StatusPill::new(
                                                ("insp-status-pill", id as u64),
                                                status_label,
                                            )
                                            .tone(status_tone)
                                            .icon(status_icon)
                                            .pulse(row.state() == TaskState::Downloading),
                                        ),
                                    ),
                            ),
                    )
                    .child(
                        Button::new("close-inspector")
                            .ghost()
                            .small()
                            .size_6()
                            .icon(Icon::new(Glyph::X).xsmall())
                            .accessibility_label(t::CLOSE)
                            .tooltip(t::CLOSE)
                            .on_click(cx.listener(|this, _, w, cx| {
                                this.close_inspector(w, cx);
                            })),
                    ),
            )
            .child(
                // 2. Scrollable Body: Diagnostic Banner + Progress + Segment Ledger + Metadata
                div().flex_1().min_h_0().overflow_hidden().child(
                    v_flex()
                        .id("inspector-scroll-body")
                        .size_full()
                        .overflow_y_scrollbar()
                        .px_4()
                        .py_3()
                        .gap_3p5()
                        .when_some(t::diagnosis(&row), |body, message| {
                            let action = t::recovery(row.error().unwrap_or_default());
                            let banner = kit::StatusBanner::new(
                                kit::Tone::Danger,
                                Glyph::CircleAlert,
                                message,
                            );
                            let banner = if avail.resume && action == t::Recovery::Replace {
                                let target = row.clone();
                                let controller = self.controller.clone();
                                banner.action(
                                    Button::new("diagnose-url")
                                        .outline()
                                        .small()
                                        .label(t::REPLACE_URL)
                                        .on_click(move |_, w, cx| {
                                            open_replace_dialog(
                                                controller.clone(),
                                                target.clone(),
                                                w,
                                                cx,
                                            )
                                        }),
                                )
                            } else if avail.resume && action == t::Recovery::Network {
                                banner.action(
                                    Button::new("diagnose-network")
                                        .outline()
                                        .small()
                                        .label(t::DIAG_NETWORK)
                                        .on_click(cx.listener(|this, _, w, cx| {
                                            this.pages.set_section(super::pages::SECTION_NETWORK);
                                            this.navigate(2, w, cx)
                                        })),
                                )
                            } else if avail.reveal && action == t::Recovery::Directory {
                                let target = row.clone();
                                banner.action(
                                    Button::new("diagnose-dir")
                                        .outline()
                                        .small()
                                        .label(t::REVEAL)
                                        .on_click(move |_, _, cx| {
                                            downloads::open(&target, true, cx)
                                        }),
                                )
                            } else if avail.resume {
                                banner.action(
                                    Button::new("inspector-recover")
                                        .outline()
                                        .small()
                                        .h_7()
                                        .px_2p5()
                                        .icon(Icon::new(Glyph::Play).xsmall())
                                        .label(avail.resume_label)
                                        .on_click(
                                            cx.listener(|this, _, w, cx| {
                                                this.command(false, w, cx)
                                            }),
                                        ),
                                )
                            } else {
                                banner
                            };
                            body.child(banner)
                        })
                        .when(
                            row.state() == TaskState::Downloading && !row.resumable(),
                            |body| {
                                body.child(kit::StatusBanner::new(
                                    kit::Tone::Warning,
                                    Glyph::Info,
                                    t::NON_RESUMABLE,
                                ))
                            },
                        )
                        .child(
                            v_flex()
                                .gap_2()
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .text_xs()
                                        .child(div().text_color(muted).child(format!(
                                            "{} {} / {total_str}",
                                            t::TRANSFERRED,
                                            list::bytes(row.downloaded())
                                        )))
                                        .when_some(progress, |hdr, p| {
                                            hdr.child(
                                                div()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(detail_percent(p)),
                                            )
                                        }),
                                )
                                .child(downloads::render_segmented_bar(&row, true, cx))
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .text_xs()
                                        .text_color(muted)
                                        .child(format!("{} {speed_str}", t::CURRENT_RATE))
                                        .child(format!("{} {}", t::REMAINING, list::eta(&row))),
                                ),
                        )
                        .when_some(self.controller.transfer_stats(&row), |body, stats| {
                            let (waits, hint) = t::wait_summary(
                                stats.network.as_nanos(),
                                stats.quota.as_nanos(),
                                stats.writer.as_nanos(),
                            );
                            body.child(
                                v_flex()
                                    .gap_1()
                                    .pt_2()
                                    .border_t_1()
                                    .border_color(border)
                                    .child(meta_row(
                                        t::RUN_RATE,
                                        list::rate(stats.average),
                                        true,
                                        cx,
                                    ))
                                    .child(meta_row(
                                        t::RUN_REQUESTS,
                                        t::request_counts(stats.requests, stats.peak),
                                        false,
                                        cx,
                                    ))
                                    .child(meta_row(t::RUN_WAITS, waits, false, cx))
                                    .child(meta_row(t::RUN_HINT, hint.into(), false, cx)),
                            )
                        })
                        .when(!segment_rows.is_empty(), |body| {
                            body.child(
                                v_flex()
                                    .gap_1()
                                    .pt_2()
                                    .border_t_1()
                                    .border_color(border)
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.secondary_foreground)
                                            .child(format!(
                                                "{} ({})",
                                                t::SEGMENTS_HEADING,
                                                segment_rows.len()
                                            )),
                                    )
                                    .children(segment_rows),
                            )
                        })
                        .child(
                            v_flex()
                                .gap_2()
                                .pt_2()
                                .border_t_1()
                                .border_color(border)
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.secondary_foreground)
                                        .child(t::PROTOCOL_HEADING),
                                )
                                .when_some(route_info, |section, (trace, predicted)| {
                                    section.child(
                                        h_flex()
                                            .w_full()
                                            .gap_3()
                                            .items_center()
                                            .text_xs()
                                            .child(
                                                div()
                                                    .w_24()
                                                    .flex_none()
                                                    .text_color(muted)
                                                    .child(t::ROUTE_LABEL),
                                            )
                                            .child(
                                                kit::RouteBadge::new(
                                                    ("insp-route", id as u64),
                                                    trace,
                                                )
                                                .origin_url(raw_url.clone())
                                                .override_mode(route_override)
                                                .predicted(predicted)
                                                .compact(false)
                                                .anchor(Anchor::TopRight),
                                            ),
                                    )
                                })
                                .when_some(route_reason, |section, reason| {
                                    section.child(meta_row(
                                        t::ROUTE_MATCH_REASON,
                                        reason,
                                        false,
                                        cx,
                                    ))
                                })
                                .when_some(effective_host, |section, host| {
                                    section.child(meta_row(t::ROUTE_EFFECTIVE_HOST, host, true, cx))
                                })
                                .child(
                                    h_flex()
                                        .w_full()
                                        .gap_3()
                                        .items_center()
                                        .text_xs()
                                        .child(
                                            div()
                                                .w_24()
                                                .flex_none()
                                                .text_color(muted)
                                                .child(t::ROUTE_OVERRIDE_LABEL),
                                        )
                                        .child(if avail.set_route {
                                            kit::segmented(("insp-route-override", id as u64))
                                                .children(t::ROUTE_OVERRIDE_SHORT)
                                                .selected_index(route_override.index())
                                                .on_click(cx.listener(
                                                    move |this, ix: &usize, w, cx| {
                                                        this.set_task_route(
                                                            id,
                                                            RouteOverride::from_index(*ix),
                                                            w,
                                                            cx,
                                                        );
                                                    },
                                                ))
                                                .into_any_element()
                                        } else {
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_color(theme.foreground)
                                                .child(t::ROUTE_OVERRIDES[route_override.index()])
                                                .into_any_element()
                                        }),
                                )
                                .when(avail.configure, |section| {
                                    section.child(
                                        h_flex()
                                            .justify_between()
                                            .text_xs()
                                            .child(t::PRIORITY)
                                            .child(
                                                kit::segmented(("task-priority", id as u64))
                                                    .children(t::PRIORITIES)
                                                    .selected_index(
                                                        t::PRIORITY_VALUES
                                                            .iter()
                                                            .position(|p| *p == row.priority())
                                                            .unwrap_or(1),
                                                    )
                                                    .on_click(cx.listener(
                                                        move |this, ix: &usize, _, cx| {
                                                            this.fault = this
                                                                .controller
                                                                .set_priority(
                                                                    id,
                                                                    t::PRIORITY_VALUES[*ix],
                                                                )
                                                                .err();
                                                            cx.notify()
                                                        },
                                                    )),
                                            ),
                                    )
                                })
                                .when(avail.configure, |section| {
                                    section.child(
                                        v_flex().gap_1().text_xs().child(t::TASK_RATE).child(
                                            kit::segmented(("task-rate", id as u64))
                                                .children(t::TASK_RATES)
                                                .selected_index(
                                                    rainfall_app::RATES
                                                        .iter()
                                                        .position(|r| *r == row.rate_limit())
                                                        .unwrap_or_default(),
                                                )
                                                .on_click(cx.listener(
                                                    move |this, ix: &usize, _, cx| {
                                                        this.fault = this
                                                            .controller
                                                            .set_rate(
                                                                Some(id),
                                                                rainfall_app::RATES[*ix],
                                                            )
                                                            .err();
                                                        cx.notify();
                                                    },
                                                )),
                                        ),
                                    )
                                })
                                .child(meta_row(
                                    t::RESUME_CAPABILITY,
                                    if row.resumable() {
                                        t::RESUMABLE_YES.into()
                                    } else {
                                        t::RESUMABLE_NO.into()
                                    },
                                    false,
                                    cx,
                                ))
                                .child(meta_row(t::VALIDATOR_LABEL, validator_str, true, cx))
                                .child(meta_row(t::LOCAL_CHECK_LABEL, local_text.into(), false, cx))
                                .child(meta_row(
                                    t::RETRY_COUNT_LABEL,
                                    row.retries().to_string(),
                                    false,
                                    cx,
                                ))
                                .child(
                                    h_flex()
                                        .w_full()
                                        .gap_3()
                                        .items_start()
                                        .text_xs()
                                        .child(
                                            div()
                                                .w_24()
                                                .flex_none()
                                                .text_color(muted)
                                                .child(t::LOCATION),
                                        )
                                        .child(
                                            h_flex()
                                                .flex_1()
                                                .min_w_0()
                                                .gap_1()
                                                .items_start()
                                                .child(
                                                    h_flex()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .flex_wrap()
                                                        .items_start()
                                                        .text_color(theme.foreground)
                                                        .font_family(theme.mono_font_family.clone())
                                                        .children(path_parts(&clean_path).map(
                                                            |part| {
                                                                div()
                                                                    .max_w_full()
                                                                    .child(part.to_owned())
                                                            },
                                                        )),
                                                )
                                                .when(avail.reveal, |slot| {
                                                    slot.child(
                                                        Button::new((
                                                            "insp-path-reveal",
                                                            id as u64,
                                                        ))
                                                        .ghost()
                                                        .small()
                                                        .size_6()
                                                        .icon(Icon::new(Glyph::FolderOpen).xsmall())
                                                        .tooltip(t::REVEAL)
                                                        .accessibility_label(t::REVEAL)
                                                        .on_click(move |_, _, cx| {
                                                            downloads::open(
                                                                &path_reveal_row,
                                                                true,
                                                                cx,
                                                            );
                                                        }),
                                                    )
                                                }),
                                        ),
                                )
                                .child(meta_row(t::SOURCE_URL, display_url, true, cx))
                                .when(
                                    avail.resume
                                        && !row.error().is_some_and(|e| {
                                            t::recovery(e) == t::Recovery::Replace
                                        }),
                                    |section| {
                                        let target = row.clone();
                                        let controller = self.controller.clone();
                                        section.child(
                                            Button::new(("replace-url", id as u64))
                                                .outline()
                                                .small()
                                                .label(t::REPLACE_URL)
                                                .on_click(move |_, w, cx| {
                                                    open_replace_dialog(
                                                        controller.clone(),
                                                        target.clone(),
                                                        w,
                                                        cx,
                                                    );
                                                }),
                                        )
                                    },
                                )
                                .when(avail.open, |section| {
                                    let target = row.clone();
                                    section.child(
                                        Button::new(("check-sha256", id as u64))
                                            .outline()
                                            .small()
                                            .label(t::CHECK_HASH)
                                            .on_click(move |_, w, cx| {
                                                open_hash_dialog(target.clone(), w, cx)
                                            }),
                                    )
                                }),
                        ),
                ),
            )
            .child(
                // 3. Centralized Command Footer
                h_flex()
                    .px_4()
                    .py_2p5()
                    .gap_1p5()
                    .flex_wrap()
                    .justify_between()
                    .border_t_1()
                    .border_color(border)
                    .child(
                        h_flex()
                            .gap_1p5()
                            .when(avail.pause, |bar| {
                                bar.child(
                                    Button::new("insp-pause")
                                        .outline()
                                        .small()
                                        .h_7()
                                        .px_2p5()
                                        .icon(Icon::new(Glyph::Pause).xsmall())
                                        .label(t::PAUSE)
                                        .on_click(
                                            cx.listener(|this, _, w, cx| this.command(true, w, cx)),
                                        ),
                                )
                            })
                            .when(avail.resume, |bar| {
                                bar.child(
                                    Button::new("insp-resume")
                                        .outline()
                                        .small()
                                        .h_7()
                                        .px_2p5()
                                        .icon(Icon::new(Glyph::Play).xsmall())
                                        .label(avail.resume_label)
                                        .on_click(
                                            cx.listener(|this, _, w, cx| {
                                                this.command(false, w, cx)
                                            }),
                                        ),
                                )
                            })
                            .when(avail.retry, |bar| {
                                bar.child(
                                    Button::new("insp-retry")
                                        .outline()
                                        .small()
                                        .h_7()
                                        .px_2p5()
                                        .icon(Icon::new(Glyph::RotateCw).xsmall())
                                        .label(t::RETRY_NOW)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if this
                                                .table
                                                .read(cx)
                                                .delegate()
                                                .list
                                                .by_id(id)
                                                .is_some_and(Row::can_retry_now)
                                            {
                                                this.fault =
                                                    this.controller.resume(id, false).err();
                                                cx.notify();
                                            }
                                        })),
                                )
                            })
                            .when(avail.open, |bar| {
                                bar.child(
                                    Button::new("insp-open")
                                        .outline()
                                        .small()
                                        .h_7()
                                        .px_2p5()
                                        .icon(Icon::new(Glyph::File).xsmall())
                                        .label(t::OPEN_FILE)
                                        .on_click(move |_, _, cx| {
                                            downloads::open(&open_row, false, cx)
                                        }),
                                )
                            })
                            .when(avail.reveal, |bar| {
                                bar.child(
                                    Button::new("insp-reveal")
                                        .outline()
                                        .small()
                                        .h_7()
                                        .px_2p5()
                                        .icon(Icon::new(Glyph::FolderOpen).xsmall())
                                        .label(t::REVEAL)
                                        .on_click(move |_, _, cx| {
                                            downloads::open(&reveal_row, true, cx)
                                        }),
                                )
                            }),
                    )
                    .child(
                        h_flex()
                            .gap_1()
                            .child(
                                Button::new("insp-copy-url")
                                    .ghost()
                                    .small()
                                    .h_7()
                                    .px_2p5()
                                    .disabled(!avail.copy_url)
                                    .label(t::COPY_URL)
                                    .on_click(cx.listener(move |this, _, w, cx| {
                                        this.copy_task_url(&raw_url, &row_name, w, cx);
                                    })),
                            )
                            .child(
                                Button::new("insp-remove")
                                    .ghost()
                                    .small()
                                    .size_7()
                                    .icon(Icon::new(Glyph::Trash).xsmall())
                                    .disabled(!avail.remove)
                                    .accessibility_label(t::REMOVE)
                                    .tooltip(t::REMOVE)
                                    .on_click(
                                        cx.listener(|this, _, w, cx| this.remove_record(w, cx)),
                                    ),
                            ),
                    ),
            )
            .with_animation(
                "inspector-slide",
                Animation::new(Duration::from_millis(160)),
                |el, delta| el.right(px(20. * delta)),
            )
            .into_any_element()
    }
}

fn open_replace_dialog(
    controller: rainfall_app::Controller,
    row: Row,
    w: &mut Window,
    cx: &mut App,
) {
    use gpui_kit::{AppContext as _, component::input::InputState};
    use std::{cell::Cell, rc::Rc};
    let input = cx.new(|cx| InputState::new(w, cx).placeholder("https://"));
    let error = Rc::new(Cell::new(None));
    let first = Cell::new(true);
    w.open_dialog(cx, move |dialog, w, cx| {
        if first.replace(false) {
            input.focus_handle(cx).focus(w, cx);
        }
        let field = input.clone();
        let target = row.clone();
        let control = controller.clone();
        let fault = error.clone();
        kit::apply_overlay_surface(dialog.title(t::REPLACE_URL).w(w.rem_size() * 36.), cx)
            .child(
                v_flex()
                    .gap_3()
                    .child(div().truncate().child(row.name().to_owned()))
                    .child(super::draft::field(t::NEW_URL, &input, false, cx))
                    .child(div().text_sm().child(t::REPLACE_HELP))
                    .when_some(error.get(), |v, e| {
                        v.child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().danger)
                                .child(t::fault(e)),
                        )
                    }),
            )
            .footer(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .child(
                        Button::new("cancel-replace")
                            .outline()
                            .label(t::CLOSE)
                            .on_click(|_, w, cx| w.close_dialog(cx)),
                    )
                    .child(
                        Button::new("save-url")
                            .primary()
                            .label(t::SAVE_URL)
                            .on_click(move |_, w, cx| {
                                match control.replace_url(&target, &field.read(cx).value()) {
                                    Ok(()) => w.close_dialog(cx),
                                    Err(e) => {
                                        fault.set(Some(e));
                                        w.refresh()
                                    }
                                }
                            }),
                    ),
            )
    });
}

/// 结果只属于本次弹窗与输入的摘要；关闭后后台回执不能覆盖其他任务。
fn open_hash_dialog(row: Row, w: &mut Window, cx: &mut App) {
    use gpui_kit::{AppContext as _, component::input::InputState};
    use std::{cell::Cell, rc::Rc};
    let input = cx.new(|cx| InputState::new(w, cx).placeholder(t::HASH_FORMAT));
    let busy = Rc::new(Cell::new(false));
    let message = Rc::new(Cell::new(None::<&'static str>));
    let first = Cell::new(true);
    w.open_dialog(cx, move |dialog, w, cx| {
        if first.replace(false) {
            input.focus_handle(cx).focus(w, cx);
        }
        let pending = busy.get();
        let field = input.clone();
        let target = row.clone();
        let progress = busy.clone();
        let result = message.clone();
        kit::apply_overlay_surface(dialog.title(t::CHECK_HASH).w(w.rem_size() * 36.), cx)
            .child(
                v_flex()
                    .gap_3()
                    .child(div().truncate().child(row.name().to_owned()))
                    .child(super::draft::field(
                        t::HASH_EXPECTED,
                        &input,
                        pending || message.get().is_some_and(|m| m != t::HASH_FORMAT),
                        cx,
                    ))
                    .when_some(message.get(), |v, msg| v.child(div().text_sm().child(msg))),
            )
            .footer(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .child(
                        Button::new("close-hash")
                            .outline()
                            .label(t::CLOSE)
                            .on_click(|_, w, cx| w.close_dialog(cx)),
                    )
                    .when(message.get().is_none_or(|m| m == t::HASH_FORMAT), |bar| {
                        bar.child(
                            Button::new("start-hash")
                                .primary()
                                .loading(pending)
                                .disabled(pending)
                                .label(t::HASH_START)
                                .on_click(move |_, w, cx| {
                                    let value = field.read(cx).value().to_string();
                                    if value.trim().len() != 64
                                        || !value.trim().bytes().all(|b| b.is_ascii_hexdigit())
                                    {
                                        result.set(Some(t::HASH_FORMAT));
                                        w.refresh();
                                        return;
                                    }
                                    if progress.replace(true) {
                                        return;
                                    }
                                    result.set(None);
                                    w.refresh();
                                    let target = target.clone();
                                    let work = cx
                                        .background_executor()
                                        .spawn(async move { target.verify_sha256(&value) });
                                    let done = progress.clone();
                                    let output = result.clone();
                                    w.spawn(cx, async move |cx| {
                                        let msg = match work.await {
                                            Ok(true) => t::HASH_MATCH,
                                            Ok(false) => t::HASH_MISMATCH,
                                            Err(_) => t::HASH_UNAVAILABLE,
                                        };
                                        let _ = cx.update(|w, _| {
                                            done.set(false);
                                            output.set(Some(msg));
                                            w.refresh()
                                        });
                                    })
                                    .detach();
                                }),
                        )
                    }),
            )
    });
}

#[cfg(test)]
mod tests {
    use super::{detail_percent, path_parts, redact_url};

    #[test]
    fn path_wraps_between_names_without_losing_separators() {
        let path = r"C:\Users\Bing\Downloads\镜像 2026.iso";
        assert_eq!(
            path_parts(path).collect::<Vec<_>>(),
            [r"C:\Users\", r"Bing\", r"Downloads\", "镜像 2026.iso"]
        );
        for path in [r"\\server\share\文件", r"C:\镜像.iso", "文件名"] {
            assert_eq!(path_parts(path).collect::<String>(), path);
        }
    }

    #[test]
    fn detail_does_not_round_unfinished_download_to_complete() {
        assert_eq!(detail_percent(99.999), "99.9%");
        assert_eq!(detail_percent(100.), "100.0%");
    }

    #[test]
    fn redacts_query_tokens_and_userinfo_from_displayed_urls() {
        assert_eq!(
            redact_url("https://user:secret@cdn.example.org/weights.bin?sig=abc123#frag"),
            "https://cdn.example.org/weights.bin?…"
        );
        assert_eq!(
            redact_url("https://example.org/ubuntu.iso"),
            "https://example.org/ubuntu.iso"
        );
    }
}
