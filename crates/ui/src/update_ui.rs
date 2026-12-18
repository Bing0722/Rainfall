//! 左下角状态栏更新徽标（向上箭头 + 状态圆点 + 悬停说明预览）与高可读磨砂更新弹窗（ADR-032）。
//!
//! 所有状态均直接读取 `Controller::release()` 实时快照：
//! - 发现新版时在底栏左端呈现紧凑更新徽标，悬停展开 `SurfaceTier::Elevated` 磨砂预览卡；
//! - 点击打开更新详情弹窗，支持查看更新内容、切换「自动下载新版本」、手动触发或取消下载，
//!   以及在校验通过后执行安全关闭并重启安装。

use super::*;
use component::{
    checkbox::Checkbox, hover_card::HoverCard, link::Link, progress::Progress,
    scroll::ScrollableElement as _, tag::Tag,
};
use rainfall_app::{Release, ReleaseInfo, UpdateFailure};
use std::time::Duration;

/// 过滤发布说明中的哈希校验行，提取适合悬停卡精简预览的正文摘要。
pub(super) fn concise_release_notes(notes: &str, max_lines: usize) -> String {
    let lines: Vec<&str> = notes
        .lines()
        .map(str::trim)
        .filter(|line| {
            !line.is_empty() && {
                let lower = line
                    .trim_start_matches(['-', '*', ' '])
                    .to_ascii_lowercase();
                !lower.starts_with("zip sha-256:") && !lower.starts_with("rainfall.exe sha-256:")
            }
        })
        .take(max_lines)
        .collect();
    if lines.is_empty() {
        t::UPDATE_NO_NOTES.to_owned()
    } else {
        lines.join("\n")
    }
}

pub(super) fn update_failure_copy(reason: UpdateFailure) -> &'static str {
    match reason {
        UpdateFailure::Network => t::UPDATE_ERR_NETWORK,
        UpdateFailure::UntrustedSource => t::UPDATE_ERR_SOURCE,
        UpdateFailure::MissingDigest => t::UPDATE_ERR_DIGEST,
        UpdateFailure::ChecksumMismatch => t::UPDATE_ERR_CHECKSUM,
        UpdateFailure::InvalidPackage => t::UPDATE_ERR_PACKAGE,
        UpdateFailure::DiskWrite => t::UPDATE_ERR_DISK,
    }
}

fn download_percent(downloaded: u64, total: Option<u64>) -> Option<f32> {
    let total = total.filter(|&n| n > 0)?;
    Some(((downloaded as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32)
}

struct FooterBadgeMeta {
    tone: kit::Tone,
    icon: Glyph,
    label: String,
    card_title: String,
    pulse: bool,
}

fn classify_footer_badge(status: &Release) -> Option<FooterBadgeMeta> {
    match status {
        Release::Available(info) => Some(FooterBadgeMeta {
            tone: kit::Tone::Accent,
            icon: Glyph::ArrowUp,
            label: t::update_badge_available(&info.version),
            card_title: t::update_dialog_title(&info.version),
            pulse: true,
        }),
        Release::Downloading {
            info,
            downloaded,
            total,
        } => {
            let label = if let Some(pct) = download_percent(*downloaded, *total) {
                t::update_badge_downloading_pct(pct.floor() as u32)
            } else {
                t::update_badge_downloading_bytes(&list::bytes(*downloaded as i64))
            };
            Some(FooterBadgeMeta {
                tone: kit::Tone::Info,
                icon: Glyph::ArrowUp,
                label,
                card_title: t::update_dialog_title(&info.version),
                pulse: false,
            })
        }
        Release::Verifying(info) => Some(FooterBadgeMeta {
            tone: kit::Tone::Info,
            icon: Glyph::Shield,
            label: t::UPDATE_BADGE_VERIFYING.to_owned(),
            card_title: t::update_dialog_title(&info.version),
            pulse: false,
        }),
        Release::Ready { info, .. } => Some(FooterBadgeMeta {
            tone: kit::Tone::Success,
            icon: Glyph::ArrowUp,
            label: t::update_badge_ready(&info.version),
            card_title: t::update_ready_title(&info.version),
            pulse: true,
        }),
        Release::UpdateError { info, .. } => Some(FooterBadgeMeta {
            tone: kit::Tone::Danger,
            icon: Glyph::CircleAlert,
            label: t::UPDATE_BADGE_FAILED.to_owned(),
            card_title: t::update_dialog_title(&info.version),
            pulse: false,
        }),
        _ => None,
    }
}

impl Shell {
    /// 渲染主界面左下角状态栏中的更新徽标（带向上箭头、状态圆点与悬停更新内容预览）。
    pub(super) fn render_footer_update_badge(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let status = self.controller.release();
        let meta = classify_footer_badge(&status)?;
        let info = status.info()?.clone();
        let (fg, bg) = kit::tone_colors(meta.tone, cx);
        let summary = concise_release_notes(&info.notes, 4);
        let size_label = info.asset_size.map(|n| list::bytes(n as i64));
        let status_line = match &status {
            Release::Available(info) if info.can_auto_install() => t::UPDATE_HOVER_CLICK_DOWNLOAD,
            Release::Available(_) => t::UPDATE_HOVER_CLICK_MANUAL,
            Release::Downloading { .. } => t::UPDATE_HOVER_DOWNLOADING,
            Release::Verifying(_) => t::UPDATE_VERIFYING_HINT,
            Release::Ready { .. } => t::UPDATE_HOVER_CLICK_RESTART,
            Release::UpdateError { reason, .. } => update_failure_copy(*reason),
            _ => "",
        };

        let dot = if meta.pulse {
            div()
                .size_1p5()
                .rounded_full()
                .bg(fg)
                .with_animation(
                    "footer-update-pulse",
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

        let trigger = div()
            .id("footer-update-badge")
            .cursor_pointer()
            .on_click(cx.listener(|this, _, w, cx| {
                this.open_update_dialog(w, cx);
            }))
            .child(
                Tag::custom(bg, fg, fg.opacity(0.32))
                    .xsmall()
                    .rounded_full()
                    .px_2()
                    .font_weight(FontWeight::MEDIUM)
                    .child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .child(dot)
                            .child(Icon::new(meta.icon).xsmall().text_color(fg))
                            .child(meta.label),
                    ),
            );

        let badge = kit::apply_elevated_surface(
            HoverCard::new("footer-update-hover")
                .anchor(Anchor::BottomLeft)
                .open_delay(Duration::from_millis(180))
                .close_delay(Duration::from_millis(150))
                .trigger_style(StyleRefinement::default().flex_none())
                .trigger(trigger),
            cx,
        )
        .content(move |_, _, cx| {
            let theme = cx.theme();
            let muted = theme.muted_foreground;
            let border = theme.table_row_border;
            let (accent_fg, _) = kit::tone_colors(meta.tone, cx);
            v_flex()
                .w(rems(22.))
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
                                .child(Icon::new(meta.icon).small().text_color(accent_fg))
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.foreground)
                                        .truncate()
                                        .child(meta.card_title.clone()),
                                ),
                        )
                        .when_some(size_label.clone(), |hdr, size| {
                            hdr.child(div().flex_none().text_color(muted).child(size))
                        }),
                )
                .child(
                    div()
                        .pt_2()
                        .border_t_1()
                        .border_color(border)
                        .text_color(theme.secondary_foreground)
                        .child(summary.clone()),
                )
                .when(!status_line.is_empty(), |card| {
                    card.child(
                        div()
                            .pt_1()
                            .text_color(accent_fg)
                            .font_weight(FontWeight::MEDIUM)
                            .child(status_line),
                    )
                })
        });

        Some(badge.into_any_element())
    }

    /// 打开高可读磨砂「软件更新」弹窗，实时联动下载进度、自动下载勾选与关闭重启安装。
    pub(super) fn open_update_dialog(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if w.has_active_dialog(cx) {
            return;
        }
        let controller = self.controller.clone();
        let shell = cx.weak_entity();
        w.open_dialog(cx, move |dialog, w, cx| {
            let status = controller.release();
            let Some(info) = status.info().cloned() else {
                return kit::apply_overlay_surface(
                    dialog
                        .close_button(true)
                        .keyboard(true)
                        .overlay_closable(true)
                        .title(t::UPDATES)
                        .w(w.rem_size() * 32.),
                    cx,
                )
                .child(div().text_sm().child(t::CURRENT))
                .footer(
                    h_flex().justify_end().child(
                        Button::new("update-empty-close")
                            .outline()
                            .label(t::CLOSE)
                            .on_click(|_, w, cx| w.close_dialog(cx)),
                    ),
                );
            };

            let theme = cx.theme();
            let muted = theme.muted_foreground;
            let border = theme.table_row_border;
            let mono = theme.mono_font_family.clone();
            let auto_dl = controller.preferences().auto_download_update;
            let active_transfers = shell
                .upgrade()
                .map(|s| {
                    s.read(cx)
                        .table
                        .read(cx)
                        .delegate()
                        .list
                        .queue_summary()
                        .active_transfers
                })
                .unwrap_or(0);
            let can_auto = info.can_auto_install();
            let notes_text = if info.notes.trim().is_empty() {
                t::UPDATE_NO_NOTES.to_owned()
            } else {
                info.notes.clone()
            };
            let version_pair = format!("v{} → v{}", env!("CARGO_PKG_VERSION"), info.version);

            let ctrl_auto = controller.clone();
            let ctrl_dl = controller.clone();
            let ctrl_cancel = controller.clone();
            let ctrl_install = controller.clone();
            let shell_err = shell.clone();

            kit::apply_overlay_surface(
                dialog
                    .close_button(true)
                    .keyboard(true)
                    .overlay_closable(true)
                    .title(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(
                                Icon::new(Glyph::CircleArrowUp)
                                    .small()
                                    .text_color(theme.chart_1),
                            )
                            .child(t::update_dialog_title(&info.version)),
                    )
                    .w(w.rem_size() * 36.),
                cx,
            )
            .child(
                v_flex()
                    .gap_3p5()
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .bg(theme.secondary.opacity(0.45))
                            .border_1()
                            .border_color(border)
                            .child(kit::app_mark(28., cx))
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .truncate()
                                            .child(info.title.clone()),
                                    )
                                    .child(
                                        h_flex()
                                            .gap_2()
                                            .text_xs()
                                            .text_color(muted)
                                            .child(
                                                div().font_family(mono.clone()).child(version_pair),
                                            )
                                            .when_some(info.asset_size, |row, size| {
                                                row.child(list::bytes(size as i64))
                                            }),
                                    ),
                            )
                            .when(can_auto, |bar| {
                                bar.child(
                                    kit::StatusPill::new("update-sha-pill", t::UPDATE_SHA_VERIFIED)
                                        .tone(kit::Tone::Success)
                                        .icon(Glyph::Shield),
                                )
                            }),
                    )
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.secondary_foreground)
                                    .child(t::UPDATE_NOTES_HEADING),
                            )
                            .child(
                                div()
                                    .max_h(rems(11.))
                                    .overflow_hidden()
                                    .rounded_md()
                                    .border_1()
                                    .border_color(border)
                                    .bg(theme.secondary.opacity(0.30))
                                    .child(
                                        v_flex()
                                            .id("update-notes-scroll")
                                            .max_h(rems(11.))
                                            .overflow_y_scrollbar()
                                            .p_3()
                                            .text_xs()
                                            .text_color(theme.foreground)
                                            .child(notes_text),
                                    ),
                            ),
                    )
                    .when_some(
                        render_update_progress_panel(&status, active_transfers, cx),
                        |body, panel| body.child(panel),
                    )
                    .child(
                        Checkbox::new("update-auto-download-checkbox")
                            .label(t::UPDATE_AUTO_DOWNLOAD)
                            .checked(auto_dl)
                            .on_change(move |checked, w, _| {
                                ctrl_auto.set_auto_download_update(*checked);
                                w.refresh();
                            }),
                    ),
            )
            .footer(
                h_flex()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .child(
                        Link::new("update-dialog-release-page")
                            .href(info.page_url.clone())
                            .child(t::UPDATE_OPEN_PAGE),
                    )
                    .child(match &status {
                        Release::Available(avail) if avail.can_auto_install() => h_flex()
                            .gap_2()
                            .child(
                                Button::new("update-later")
                                    .outline()
                                    .label(t::UPDATE_LATER)
                                    .on_click(|_, w, cx| w.close_dialog(cx)),
                            )
                            .child(
                                Button::new("update-start-download")
                                    .primary()
                                    .icon(Icon::new(Glyph::Download))
                                    .label(t::UPDATE_DOWNLOAD_NOW)
                                    .on_click(move |_, w, _| {
                                        ctrl_dl.download_update();
                                        w.refresh();
                                    }),
                            )
                            .into_any_element(),
                        Release::Downloading { .. } => h_flex()
                            .gap_2()
                            .child(
                                Button::new("update-cancel-download")
                                    .outline()
                                    .label(t::UPDATE_CANCEL_DOWNLOAD)
                                    .on_click(move |_, w, _| {
                                        ctrl_cancel.cancel_update_download();
                                        w.refresh();
                                    }),
                            )
                            .child(
                                Button::new("update-background")
                                    .primary()
                                    .label(t::UPDATE_CONTINUE_BG)
                                    .on_click(|_, w, cx| w.close_dialog(cx)),
                            )
                            .into_any_element(),
                        Release::Verifying(_) => Button::new("update-verifying-bg")
                            .outline()
                            .label(t::UPDATE_CONTINUE_BG)
                            .on_click(|_, w, cx| w.close_dialog(cx))
                            .into_any_element(),
                        Release::Ready { .. } => h_flex()
                            .gap_2()
                            .child(
                                Button::new("update-install-later")
                                    .outline()
                                    .label(t::UPDATE_INSTALL_LATER)
                                    .on_click(|_, w, cx| w.close_dialog(cx)),
                            )
                            .child(
                                Button::new("update-restart-install")
                                    .primary()
                                    .icon(Icon::new(Glyph::RefreshCw))
                                    .label(t::UPDATE_RESTART_INSTALL)
                                    .on_click(move |_, w, cx| {
                                        match ctrl_install.prepare_install_update() {
                                            Ok(()) => {
                                                // 触发正常应用退出：main() 会依次执行 session.shutdown()、
                                                // 释放单实例锁，随后拉起外部原子替换重启脚本（ADR-032）。
                                                w.close_dialog(cx);
                                                cx.quit();
                                            }
                                            Err(reason) => {
                                                let _ = shell_err.update(cx, |this, cx| {
                                                    this.notify_toast(
                                                        w,
                                                        cx,
                                                        toast::ToastKind::Error,
                                                        t::UPDATE_BADGE_FAILED,
                                                        update_failure_copy(reason),
                                                    );
                                                });
                                            }
                                        }
                                    }),
                            )
                            .into_any_element(),
                        Release::UpdateError { .. } => h_flex()
                            .gap_2()
                            .child(
                                Button::new("update-err-close")
                                    .outline()
                                    .label(t::CLOSE)
                                    .on_click(|_, w, cx| w.close_dialog(cx)),
                            )
                            .child(
                                Button::new("update-retry-download")
                                    .primary()
                                    .icon(Icon::new(Glyph::RotateCw))
                                    .label(t::UPDATE_RETRY_DOWNLOAD)
                                    .on_click(move |_, w, _| {
                                        ctrl_dl.download_update();
                                        w.refresh();
                                    }),
                            )
                            .into_any_element(),
                        _ => Button::new("update-manual-close")
                            .outline()
                            .label(t::CLOSE)
                            .on_click(|_, w, cx| w.close_dialog(cx))
                            .into_any_element(),
                    }),
            )
        });
    }
}

fn render_update_progress_panel(
    status: &Release,
    active_transfers: usize,
    cx: &App,
) -> Option<AnyElement> {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    match status {
        Release::Available(info) if !info.can_auto_install() => Some(
            kit::StatusBanner::new(kit::Tone::Warning, Glyph::Info, t::UPDATE_MANUAL_ONLY_HINT)
                .into_any_element(),
        ),
        Release::Downloading {
            downloaded, total, ..
        } => {
            let pct = download_percent(*downloaded, *total);
            let done_s = list::bytes(*downloaded as i64);
            let detail = match (total, pct) {
                (Some(tot), Some(p)) => format!(
                    "{done_s} / {} ({}%)",
                    list::bytes(*tot as i64),
                    p.floor() as u32
                ),
                _ => done_s,
            };
            Some(
                v_flex()
                    .gap_1p5()
                    .child(
                        h_flex()
                            .justify_between()
                            .text_xs()
                            .child(div().text_color(muted).child(t::UPDATE_DOWNLOADING_LABEL))
                            .child(div().text_color(theme.foreground).child(detail)),
                    )
                    .child(
                        Progress::new("update-pkg-progress")
                            .loading(pct.is_none())
                            .color(theme.chart_1)
                            .value(pct.unwrap_or_default()),
                    )
                    .into_any_element(),
            )
        }
        Release::Verifying(_) => {
            Some(kit::ShimmerHint::new(t::UPDATE_VERIFYING_HINT).into_any_element())
        }
        Release::Ready { .. } => Some(
            v_flex()
                .gap_2()
                .child(kit::StatusBanner::new(
                    kit::Tone::Success,
                    Glyph::Check,
                    t::UPDATE_READY_BANNER,
                ))
                .when(active_transfers > 0, |col| {
                    col.child(kit::StatusBanner::new(
                        kit::Tone::Warning,
                        Glyph::Info,
                        t::update_active_warning(active_transfers),
                    ))
                })
                .into_any_element(),
        ),
        Release::UpdateError { reason, .. } => Some(
            kit::StatusBanner::new(
                kit::Tone::Danger,
                Glyph::CircleAlert,
                update_failure_copy(*reason),
            )
            .into_any_element(),
        ),
        _ => None,
    }
}

/// 生成设置页内联更新操作摘要所需文案。
pub(super) fn settings_update_action_label(status: &Release) -> Option<&'static str> {
    match status {
        Release::Available(info) if info.can_auto_install() => Some(t::UPDATE_OPEN_DIALOG),
        Release::Available(_) => Some(t::UPDATE_OPEN_DIALOG),
        Release::Downloading { .. } | Release::Verifying(_) => Some(t::UPDATE_VIEW_PROGRESS),
        Release::Ready { .. } => Some(t::UPDATE_RESTART_INSTALL),
        Release::UpdateError { .. } => Some(t::UPDATE_RETRY_DOWNLOAD),
        _ => None,
    }
}

pub(super) fn settings_update_summary(info: &ReleaseInfo, status: &Release) -> String {
    match status {
        Release::Downloading {
            downloaded, total, ..
        } => {
            if let Some(pct) = download_percent(*downloaded, *total) {
                format!(
                    "v{} · {} {}%",
                    info.version,
                    t::UPDATE_DOWNLOADING_LABEL,
                    pct.floor() as u32
                )
            } else {
                format!(
                    "v{} · {} {}",
                    info.version,
                    t::UPDATE_DOWNLOADING_LABEL,
                    list::bytes(*downloaded as i64)
                )
            }
        }
        Release::Verifying(_) => format!("v{} · {}", info.version, t::UPDATE_BADGE_VERIFYING),
        Release::Ready { .. } => t::update_ready_title(&info.version),
        Release::UpdateError { reason, .. } => {
            format!("v{} · {}", info.version, update_failure_copy(*reason))
        }
        _ => t::update_dialog_title(&info.version),
    }
}

#[cfg(test)]
mod tests {
    use super::{classify_footer_badge, concise_release_notes};
    use rainfall_app::{Release, ReleaseInfo};

    #[test]
    fn strips_hash_boilerplate_from_hover_release_notes_and_classifies_badges() {
        let notes = "新增下载分流与自动更新\n修复文件夹定位\n\n- ZIP SHA-256: aaaa\n- Rainfall.exe SHA-256: bbbb";
        assert_eq!(
            concise_release_notes(notes, 4),
            "新增下载分流与自动更新\n修复文件夹定位"
        );

        let info = ReleaseInfo {
            version: "0.7.0".into(),
            title: "Rainfall Lite v0.7.0".into(),
            notes: notes.into(),
            page_url: "https://github.com/Bing0722/Rainfall/releases/latest".into(),
            asset_name: Some("Rainfall-v0.7.0-windows-x64-lite.zip".into()),
            download_url: Some(
                "https://github.com/Bing0722/Rainfall/releases/download/v0.7.0/Rainfall-v0.7.0-windows-x64-lite.zip"
                    .into(),
            ),
            asset_size: Some(8_000_000),
            zip_sha256: Some("a".repeat(64)),
            exe_sha256: Some("b".repeat(64)),
        };

        assert!(classify_footer_badge(&Release::Current).is_none());
        let avail = classify_footer_badge(&Release::Available(info.clone())).unwrap();
        assert!(avail.label.contains("0.7.0"));
        assert!(avail.pulse);

        let ready = classify_footer_badge(&Release::Ready {
            info,
            staged_exe: std::path::PathBuf::from("Rainfall.exe"),
        })
        .unwrap();
        assert!(ready.label.contains("0.7.0"));
        assert!(ready.pulse);
    }
}
