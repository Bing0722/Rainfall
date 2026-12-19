//! 剪贴板自动识别、快捷键粘贴与拖放链接文件识别（ADR-032）。
//!
//! - 纯函数 [`extract_http_urls`] 与 [`extract_urls_from_paths`] 不依赖窗口或网络，
//!   可在无 GUI 单元测试中完整验证；
//! - 弹窗使用 `kit::apply_overlay_surface` 高可读磨砂表面，展示实时 `RouteBadge`
//!   与 3 档单任务路线覆盖，支持单条「立即下载 / 编辑详情…」及多条批量添加。

use super::*;
use component::scroll::ScrollableElement as _;
use std::{
    cell::Cell,
    fs,
    path::{Path, PathBuf},
    rc::Rc,
};

/// 单次识别批量上限，防止误粘贴或拖入超大文本阻塞弹窗与调度队列。
const MAX_INTAKE_URLS: usize = 32;
/// 拖入链接文件的单文件读取上限（1 MiB）。
const MAX_DROP_FILE_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum IntakeSource {
    Clipboard,
    Paste,
    DragDrop,
}

impl IntakeSource {
    fn title(self) -> &'static str {
        match self {
            Self::Clipboard => t::INTAKE_TITLE_CLIPBOARD,
            Self::Paste => t::INTAKE_TITLE_PASTE,
            Self::DragDrop => t::INTAKE_TITLE_DROP,
        }
    }

    fn icon(self) -> Glyph {
        match self {
            Self::Clipboard | Self::Paste => Glyph::Clipboard,
            Self::DragDrop => Glyph::FileUp,
        }
    }
}

/// 从任意文本中提取去重后的合法 HTTP / HTTPS 链接，自动清理周边标点与包裹符号。
pub(super) fn extract_http_urls(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let lower = text.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut cursor = 0usize;

    while cursor < bytes.len() && out.len() < MAX_INTAKE_URLS {
        let next_http = lower[cursor..].find("http://").map(|i| cursor + i);
        let next_https = lower[cursor..].find("https://").map(|i| cursor + i);
        let start = match (next_http, next_https) {
            (Some(a), Some(b)) => a.min(b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => break,
        };

        let rest = &text[start..];
        let end_rel = rest
            .find(|c: char| {
                c.is_whitespace()
                    || matches!(
                        c,
                        '"' | '\''
                            | '<'
                            | '>'
                            | '`'
                            | '（'
                            | '）'
                            | '【'
                            | '】'
                            | '《'
                            | '》'
                            | '「'
                            | '」'
                            | '，'
                            | '。'
                            | '；'
                            | '！'
                            | '？'
                    )
            })
            .unwrap_or(rest.len());
        let raw_token = &rest[..end_rel];
        cursor = start + end_rel.max(7);

        let candidate = trim_trailing_delimiters(raw_token);
        if is_valid_download_url(candidate)
            && !out.iter().any(|seen: &String| {
                rainfall_app::download_key(seen) == rainfall_app::download_key(candidate)
            })
        {
            out.push(candidate.to_owned());
        }
    }

    out
}

fn trim_trailing_delimiters(mut s: &str) -> &str {
    loop {
        let trimmed = s.trim_end_matches(['.', ',', ';', ':', '!', '?', ']', '}']);
        // 仅当右括号未在 URL 内部配对时裁剪（保留 Wikipedia 等含平衡括号的合法链接）。
        let trimmed = if let Some(without_paren) = trimmed.strip_suffix(')') {
            let opens = without_paren.chars().filter(|&c| c == '(').count();
            let closes = without_paren.chars().filter(|&c| c == ')').count();
            if closes >= opens {
                without_paren
            } else {
                trimmed
            }
        } else {
            trimmed
        };
        if trimmed.len() == s.len() {
            return trimmed;
        }
        s = trimmed;
    }
}

/// 校验是否为含有效主机名且无内嵌凭据的 HTTP / HTTPS 链接。
fn is_valid_download_url(value: &str) -> bool {
    let Some((scheme, rest)) = value.split_once("://") else {
        return false;
    };
    if !(scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")) {
        return false;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.is_empty()
        || authority.contains('@')
        || authority.contains(char::is_whitespace)
        || authority.starts_with(':')
    {
        return false;
    }
    let host = if authority.starts_with('[') {
        authority
            .split_once(']')
            .map(|(h, _)| h.trim_start_matches('['))
            .unwrap_or_default()
    } else {
        authority.split(':').next().unwrap_or_default()
    };
    !host.is_empty()
        && (host.contains('.') || host.eq_ignore_ascii_case("localhost") || host.contains(':'))
}

/// 解析拖入的 `.url`、`.webloc` 与纯文本链接文件中的 HTTP / HTTPS 链接（限 1 MiB）。
pub(super) fn extract_urls_from_paths(paths: &[PathBuf]) -> Vec<String> {
    let mut out = Vec::new();
    for path in paths {
        if out.len() >= MAX_INTAKE_URLS {
            break;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        let ext = ext.to_ascii_lowercase();
        if !matches!(
            ext.as_str(),
            "url" | "webloc" | "txt" | "urls" | "lst" | "md" | "csv"
        ) {
            continue;
        }
        let Ok(meta) = fs::metadata(path) else {
            continue;
        };
        if !meta.is_file() || meta.len() > MAX_DROP_FILE_BYTES {
            continue;
        }
        let Ok(bytes) = fs::read(path) else {
            continue;
        };
        let content = String::from_utf8_lossy(&bytes);
        let found = if ext == "url" {
            parse_windows_url_shortcut(&content)
        } else {
            extract_http_urls(&content)
        };
        for url in found {
            if out.len() >= MAX_INTAKE_URLS {
                break;
            }
            if !out.iter().any(|seen: &String| {
                rainfall_app::download_key(seen) == rainfall_app::download_key(&url)
            }) {
                out.push(url);
            }
        }
    }
    out
}

fn parse_windows_url_shortcut(content: &str) -> Vec<String> {
    let mut urls = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some((key, value)) = trimmed.split_once('=')
            && key.trim().eq_ignore_ascii_case("url")
        {
            for url in extract_http_urls(value.trim()) {
                if !urls.iter().any(|seen: &String| {
                    rainfall_app::download_key(seen) == rainfall_app::download_key(&url)
                }) {
                    urls.push(url);
                }
            }
        }
    }
    if urls.is_empty() {
        extract_http_urls(content)
    } else {
        urls
    }
}

/// 从链接路径尾段推断易读文件名，供识别弹窗展示预览。
pub(super) fn infer_filename(url: &str) -> String {
    let without_query = url.split(['?', '#']).next().unwrap_or(url);
    if let Some((_, rest)) = without_query.split_once("://")
        && let Some((_, path)) = rest.split_once('/')
        && let Some(leaf) = path.rsplit('/').find(|seg| !seg.is_empty())
    {
        return leaf.to_owned();
    }
    kit::extract_host(url).unwrap_or_else(|| t::AUTO_NAME.to_owned())
}

impl Shell {
    /// 打开高可读磨砂「识别到下载链接」确认弹窗（支持单条快速下载/编辑与多条批量添加）。
    pub(super) fn open_intake_dialog(
        &mut self,
        source: IntakeSource,
        urls: Vec<String>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.ready || urls.is_empty() || w.has_active_dialog(cx) {
            return;
        }
        let controller = self.controller.clone();
        let draft = self.draft.clone();
        let shell = cx.weak_entity();
        let table = self.table.clone();
        let repeat = Rc::new(Cell::new(false));
        let route_override = Rc::new(Cell::new(RouteOverride::Auto));
        let save_dir = if urls.len() == 1 {
            downloads::normalize_win_path(Path::new(&controller.destination(&urls[0], "", "")))
                .display()
                .to_string()
        } else if controller.preferences().classify {
            t::CLASSIFIED_BATCH.to_owned()
        } else {
            controller.downloads()
        };

        w.open_dialog(cx, move |dialog, w, cx| {
            let theme = cx.theme();
            let muted = theme.muted_foreground;
            let border = theme.table_row_border;
            let mono = theme.mono_font_family.clone();
            let route_mode = route_override.get();
            let route_cell = route_override.clone();
            let list = &table.read(cx).delegate().list;
            let urls_for_submit: Vec<_> = urls
                .iter()
                .filter(|u| repeat.get() || !list.contains_url(u))
                .cloned()
                .collect();
            let count = urls_for_submit.len();
            let duplicates = urls.iter().filter(|u| list.contains_url(u)).count();
            let include = repeat.clone();
            let ctrl_submit = controller.clone();
            let shell_submit = shell.clone();
            let is_single = urls.len() == 1;

            let single_edit_url = urls.first().cloned().unwrap_or_default();
            let draft_edit = draft.clone();

            kit::apply_overlay_surface(
                dialog
                    .close_button(true)
                    .keyboard(true)
                    .overlay_closable(true)
                    .title(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(Icon::new(source.icon()).small().text_color(theme.chart_1))
                            .child(source.title()),
                    )
                    .w(w.rem_size() * 38.),
                cx,
            )
            .child(
                v_flex()
                    .gap_3p5()
                    .when(duplicates > 0, |body| {
                        body.child(
                            component::checkbox::Checkbox::new("repeat-intake")
                                .label(t::duplicate_count(duplicates))
                                .checked(include.get())
                                .on_change(move |checked, w, _| {
                                    include.set(*checked);
                                    w.refresh()
                                }),
                        )
                    })
                    .when(is_single, |body| {
                        let url = &urls[0];
                        let name = infer_filename(url);
                        let trace = controller.preview_route(url, route_mode);
                        body.child(
                            v_flex()
                                .gap_1()
                                .p_3()
                                .rounded_md()
                                .bg(theme.secondary.opacity(0.45))
                                .border_1()
                                .border_color(border)
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .child(
                                            Icon::new(Glyph::Link)
                                                .xsmall()
                                                .text_color(theme.chart_1),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .truncate()
                                                .child(name),
                                        ),
                                )
                                .child(
                                    div()
                                        .font_family(mono.clone())
                                        .text_xs()
                                        .text_color(muted)
                                        .child(url.clone()),
                                ),
                        )
                        .when_some(trace, |col, tr| {
                            let reason = tr.reason.clone();
                            col.child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(
                                        kit::RouteBadge::new("intake-route-preview", tr)
                                            .origin_url(url.clone())
                                            .override_mode(route_mode)
                                            .predicted(true)
                                            .compact(false),
                                    )
                                    .when(!reason.is_empty(), |r| {
                                        r.child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_xs()
                                                .text_color(muted)
                                                .truncate()
                                                .child(reason),
                                        )
                                    }),
                            )
                        })
                    })
                    .when(!is_single, |body| {
                        let count = urls.len();
                        let mono_list = mono.clone();
                        body.child(
                            div()
                                .text_xs()
                                .text_color(theme.secondary_foreground)
                                .child(t::intake_batch_summary(count)),
                        )
                        .child(
                            div()
                                .max_h(rems(13.))
                                .overflow_hidden()
                                .rounded_md()
                                .border_1()
                                .border_color(border)
                                .child(
                                    v_flex()
                                        .id("intake-batch-list")
                                        .max_h(rems(13.))
                                        .overflow_y_scrollbar()
                                        .children(urls.iter().enumerate().map(|(ix, url)| {
                                            let name = infer_filename(url);
                                            let host = kit::extract_host(url)
                                                .unwrap_or_else(|| url.clone());
                                            let trace = controller.preview_route(url, route_mode);
                                            h_flex()
                                                .px_3()
                                                .py_2()
                                                .gap_2()
                                                .items_center()
                                                .when(ix + 1 < count, |row| {
                                                    row.border_b_1().border_color(border)
                                                })
                                                .child(
                                                    v_flex()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .gap_0p5()
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .truncate()
                                                                .child(name),
                                                        )
                                                        .child(
                                                            div()
                                                                .font_family(mono_list.clone())
                                                                .text_xs()
                                                                .text_color(muted)
                                                                .truncate()
                                                                .child(host),
                                                        ),
                                                )
                                                .when_some(trace, |row, tr| {
                                                    row.child(
                                                        kit::RouteBadge::new(
                                                            ("intake-item-route", ix as u64),
                                                            tr,
                                                        )
                                                        .origin_url(url.clone())
                                                        .override_mode(route_mode)
                                                        .predicted(true),
                                                    )
                                                })
                                        })),
                                ),
                        )
                    })
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.secondary_foreground)
                                    .child(t::ROUTE_LABEL),
                            )
                            .child(
                                TabBar::new("intake-route-override")
                                    .segmented()
                                    .small()
                                    .children(t::ROUTE_OVERRIDE_SHORT)
                                    .selected_index(route_mode.index())
                                    .on_click(move |ix: &usize, w, _| {
                                        route_cell.set(RouteOverride::from_index(*ix));
                                        w.refresh();
                                    }),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .text_xs()
                            .child(div().flex_none().text_color(muted).child(t::SAVE))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .font_family(mono)
                                    .text_color(theme.secondary_foreground)
                                    .truncate()
                                    .child(save_dir.clone()),
                            ),
                    ),
            )
            .footer(
                h_flex()
                    .justify_between()
                    .gap_2()
                    .child(
                        Button::new("intake-ignore")
                            .ghost()
                            .label(t::INTAKE_IGNORE)
                            .on_click(|_, w, cx| w.close_dialog(cx)),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .when(is_single, |bar| {
                                bar.child(
                                    Button::new("intake-edit")
                                        .outline()
                                        .label(t::INTAKE_EDIT_DETAILS)
                                        .on_click(move |_, w, cx| {
                                            w.close_dialog(cx);
                                            let url = single_edit_url.clone();
                                            let draft = draft_edit.clone();
                                            w.defer(cx, move |w, cx| {
                                                draft.open_prefilled(&url, route_mode, w, cx);
                                            });
                                        }),
                                )
                            })
                            .child(
                                Button::new("intake-start")
                                    .disabled(count == 0)
                                    .primary()
                                    .label(if is_single {
                                        t::START.to_owned()
                                    } else {
                                        t::intake_start_batch(count)
                                    })
                                    .on_click(move |_, w, cx| {
                                        let mut failed = None;
                                        for url in &urls_for_submit {
                                            if let Err(err) = ctrl_submit
                                                .create_with_route(url, "", "", true, route_mode)
                                            {
                                                failed = Some(err);
                                                break;
                                            }
                                        }
                                        w.close_dialog(cx);
                                        if let Some(err) = failed {
                                            let _ = shell_submit.update(cx, |this, cx| {
                                                this.fault = Some(err);
                                                cx.notify();
                                            });
                                        }
                                    }),
                            ),
                    ),
            )
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{extract_http_urls, extract_urls_from_paths, infer_filename};
    use std::fs;

    #[test]
    fn extracts_deduplicated_urls_from_mixed_text_and_ignores_credentials() {
        let sample = "下载镜像：https://mirrors.tuna.tsinghua.edu.cn/ubuntu.iso，\n\
                      [模型](https://huggingface.co/Qwen/model(v1).bin)\n\
                      重复 https://mirrors.tuna.tsinghua.edu.cn/ubuntu.iso\n\
                      忽略凭据 https://user:secret@example.com/private.zip\n\
                      无效 http://not-a-host";
        let urls = extract_http_urls(sample);
        assert_eq!(
            urls,
            vec![
                "https://mirrors.tuna.tsinghua.edu.cn/ubuntu.iso",
                "https://huggingface.co/Qwen/model(v1).bin",
            ]
        );
        assert_eq!(
            infer_filename("https://huggingface.co/Qwen/model.safetensors?download=true"),
            "model.safetensors"
        );
    }

    #[test]
    fn extracts_urls_from_dropped_url_shortcut_webloc_and_text_files() {
        let dir = std::env::temp_dir().join(format!("rainfall-intake-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let shortcut = dir.join("release.url");
        let list = dir.join("batch.txt");
        let webloc = dir.join("model.webloc");
        let ignored = dir.join("binary.bin");
        fs::write(
            &shortcut,
            "[InternetShortcut]\r\nURL=https://github.com/Bing0722/Rainfall/releases/latest\r\n",
        )
        .unwrap();
        fs::write(
            &list,
            "https://mirrors.tuna.tsinghua.edu.cn/a.iso\nhttps://github.com/Bing0722/Rainfall/releases/latest\n",
        )
        .unwrap();
        fs::write(
            &webloc,
            "<plist><dict><key>URL</key><string>https://huggingface.co/a/b.gguf</string></dict></plist>",
        )
        .unwrap();
        fs::write(&ignored, "https://ignored.example.com/file.bin").unwrap();

        let urls = extract_urls_from_paths(&[shortcut, list, webloc, ignored]);
        assert_eq!(
            urls,
            vec![
                "https://github.com/Bing0722/Rainfall/releases/latest",
                "https://mirrors.tuna.tsinghua.edu.cn/a.iso",
                "https://huggingface.co/a/b.gguf",
            ]
        );

        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn intake_merges_fragment_variants() {
        assert_eq!(
            extract_http_urls(
                "https://EXAMPLE.org:443/a#foo https://example.org/a#bar https://example.org/a?q"
            )
            .len(),
            2
        );
    }
}
