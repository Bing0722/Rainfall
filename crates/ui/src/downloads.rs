use super::*;
use command::{ListAvailability, RowAvailability, RowCommand};
use component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenu, PopupMenuItem};
use component::progress::Progress;
use component::scroll::Scrollbar;
use component::tooltip::Tooltip;
use component::v_virtual_list;
use rainfall_app::Segment;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SegmentSpan {
    pub weight: f32,
    pub fill: f32,
    pub complete: bool,
}

/// Maps half-open byte intervals `[start, end)` to proportional slot weights
/// and committed fill ratios (`docs/05` §5.4).
pub(super) fn segment_spans(segments: &[Segment], total: i64) -> Vec<SegmentSpan> {
    if total <= 0 || segments.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(segments.len());
    for seg in segments {
        let Some(end) = seg.end else {
            return Vec::new();
        };
        let len = (end - seg.start).max(0);
        if len == 0 {
            continue;
        }
        let committed = (seg.committed_offset - seg.start).clamp(0, len);
        out.push(SegmentSpan {
            weight: (len as f64 / total as f64) as f32,
            fill: (committed as f64 / len as f64).clamp(0.0, 1.0) as f32,
            complete: committed >= len,
        });
    }
    out
}

pub(super) fn render_segmented_bar(row: &Row, tall: bool, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let state = row.state();
    let failed = row.error().is_some() || state == TaskState::Failed;
    let retrying = state == TaskState::WaitingRetry;
    let id = row.id() as u64;

    if let Some(0) = row.total() {
        let done = state == TaskState::Completed;
        return div()
            .w_full()
            .when(tall, |d| d.h_2p5())
            .when(!tall, |d| d.h_1p5())
            .rounded_full()
            .overflow_hidden()
            .bg(if done { theme.success } else { theme.muted })
            .into_any_element();
    }

    if let Some(total) = row.total().filter(|&n| n > 0) {
        let spans = segment_spans(row.segments(), total);
        if !spans.is_empty() {
            let state_text = t::state(state);
            return h_flex()
                .w_full()
                .when(tall, |d| d.h_2p5())
                .when(!tall, |d| d.h_1p5())
                .rounded_full()
                .overflow_hidden()
                // Documented 1-device-pixel physical segment gap (`docs/05` §5.4).
                .gap(px(1.))
                .children(
                    spans
                        .into_iter()
                        .zip(row.segments().iter())
                        .enumerate()
                        .map(|(ix, (span, seg))| {
                            let seg_len = seg.end.unwrap_or(seg.start) - seg.start;
                            let seg_done = (seg.committed_offset - seg.start).clamp(0, seg_len);
                            let tip_state = if span.complete {
                                t::SEG_DONE
                            } else if seg_done == 0 && state == TaskState::Queued {
                                t::SEG_IDLE
                            } else {
                                state_text
                            };
                            let tip = t::segment_tooltip(
                                ix,
                                &list::bytes(seg_done),
                                &list::bytes(seg_len),
                                tip_state,
                            );
                            let fill_color = if span.complete {
                                if state == TaskState::Completed {
                                    theme.success
                                } else {
                                    theme.chart_2
                                }
                            } else if failed {
                                theme.danger
                            } else if retrying {
                                theme.warning
                            } else {
                                theme.chart_1
                            };
                            div()
                                .id(("seg", (id << 8) | (ix as u64)))
                                .flex_grow(span.weight)
                                .flex_basis(px(0.))
                                .min_w(px(2.))
                                .h_full()
                                .bg(theme.muted)
                                .overflow_hidden()
                                .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
                                .when(span.fill > 0.0, |track| {
                                    track
                                        .child(div().h_full().w(relative(span.fill)).bg(fill_color))
                                })
                        }),
                )
                .into_any_element();
        }
    }

    Progress::new(("progress", id))
        .loading(row.percent().is_none() && state == TaskState::Downloading)
        .color(if failed { theme.danger } else { theme.chart_1 })
        .value(row.percent().unwrap_or_default() as f32)
        .into_any_element()
}

/// 手势由外壳持有，虚拟行滚出后也能继续。释放手势会取消尚未触发的长按。
pub(super) struct MarkGesture {
    last: i64,
    dragging: bool,
    _hold: Task<()>,
}

impl Shell {
    fn begin_mark(&mut self, id: i64, w: &Window, cx: &mut Context<Self>) {
        let window = w.window_handle();
        let hold = cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(300))
                .await;
            let _ = window.update(cx, |_, w, cx| {
                let _ = this.update(cx, |this, cx| {
                    if w.is_window_active() && !w.has_active_dialog(cx) {
                        this.extend_mark(id, true, cx);
                    } else {
                        this.mark_gesture = None;
                    }
                });
            });
        });
        self.mark_gesture = Some(MarkGesture {
            last: id,
            dragging: false,
            _hold: hold,
        });
    }

    fn extend_mark(&mut self, id: i64, held: bool, cx: &mut Context<Self>) {
        let Some(gesture) = self.mark_gesture.as_mut() else {
            return;
        };
        // 跨行即进入拖选；定时器迟到时不能把已移动的指针拉回起点。
        if held && gesture.dragging || !held && gesture.last == id {
            return;
        }
        let valid = self.table.update(cx, |table, cx| {
            let valid = table.delegate_mut().list.mark_span(gesture.last, id);
            if valid {
                cx.notify();
            }
            valid
        });
        if valid {
            gesture.last = id;
            gesture.dragging = true;
            cx.notify();
        } else {
            self.mark_gesture = None;
        }
    }

    fn end_mark(&mut self, cx: &mut Context<Self>) {
        // 让同一松键事件产生的 click 先看到拖选状态，避免反向取消刚勾选的任务。
        if self.mark_gesture.is_some() {
            let shell = cx.weak_entity();
            cx.defer(move |cx| {
                let _ = shell.update(cx, |this, _| this.mark_gesture = None);
            });
        }
    }

    fn toggle_mark(&mut self, id: i64, cx: &mut Context<Self>) {
        if self.mark_gesture.as_ref().is_some_and(|g| g.dragging) {
            return;
        }
        self.table.update(cx, |table, cx| {
            let list = &mut table.delegate_mut().list;
            if !list.marked.remove(&id) && list.position(id).is_some() {
                list.marked.insert(id);
            }
            cx.notify();
        });
        cx.notify();
    }
}

/// 表格和卡片使用同一套鼠标手势，空白占位行不绑定任务。
fn selectable_row(row: Stateful<Div>, shell: WeakEntity<Shell>, id: i64) -> Stateful<Div> {
    let down = shell.clone();
    let moving = shell.clone();
    row.on_mouse_down(MouseButton::Left, move |_, w, cx| {
        let _ = down.update(cx, |this, cx| this.begin_mark(id, w, cx));
    })
    .on_mouse_move(move |ev, _, cx| {
        if ev.pressed_button == Some(MouseButton::Left) {
            let _ = moving.update(cx, |this, cx| this.extend_mark(id, false, cx));
        }
    })
    .on_click(move |ev, _, cx| {
        if ev.modifiers().control {
            let _ = shell.update(cx, |this, cx| this.toggle_mark(id, cx));
        }
    })
}

/// 图标与复选框共用固定宽度，切换多选时文件名不会横移。
fn task_check(shell: WeakEntity<Shell>, id: i64, list: &TaskList, icon: Icon) -> impl IntoElement {
    let slot = h_flex().size_6().flex_none().justify_center();
    if list.marked.is_empty() {
        slot.child(
            Button::new(("select-task", id as u64))
                .small()
                .ghost()
                .icon(icon)
                .tooltip(t::MARK)
                .accessibility_label(t::MARK)
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    let _ = shell.update(cx, |this, cx| this.toggle_mark(id, cx));
                }),
        )
    } else {
        slot.child(
            component::checkbox::Checkbox::new(("mark-task", id as u64))
                .checked(list.marked.contains(&id))
                .accessibility_label(t::MARK)
                .on_change(move |_, _, cx| {
                    cx.stop_propagation();
                    let _ = shell.update(cx, |this, cx| this.toggle_mark(id, cx));
                }),
        )
    }
}

pub(super) struct Downloads {
    pub(super) list: TaskList,
    shell: WeakEntity<Shell>,
    controller: Controller,
    loaded: bool,
    failed: bool,
    widths: [Pixels; 6],
}

fn stage_table_width(viewport: Pixels, rem: Pixels) -> Pixels {
    // Stage uses `px_5()` (`2.5 rem` total horizontal gutter) + `2px` card border + `2px` slack
    // so fractional rounding never triggers horizontal table overflow.
    (viewport - rem * 2.5 - px(4.)).max(rem * 28.75)
}

fn widths(available: Pixels, rem: Pixels) -> [Pixels; 6] {
    let fixed = rem * 25.5;
    let flexible = (available - fixed).max(rem * 28.75);
    let name = flexible * (220. / 460.);
    [
        name,
        rem * 6.,
        flexible - name,
        rem * 6.5,
        rem * 5.,
        rem * 8.,
    ]
}

impl Downloads {
    pub(super) fn new(window: &Window, shell: WeakEntity<Shell>, controller: Controller) -> Self {
        let rem = window.rem_size();
        Self {
            list: TaskList::default(),
            shell,
            controller,
            loaded: false,
            failed: false,
            widths: widths(stage_table_width(window.viewport_size().width, rem), rem),
        }
    }
}

impl TableDelegate for Downloads {
    fn context_menu(
        &mut self,
        index: usize,
        menu: PopupMenu,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> PopupMenu {
        let Some(row) = self.list.row(index) else {
            return menu;
        };
        build_row_context_menu(row, &self.shell, menu)
    }

    fn columns_count(&self, _: &App) -> usize {
        t::COLUMNS.len()
    }
    fn rows_count(&self, _: &App) -> usize {
        self.list.count()
    }
    fn column(&self, index: usize, _: &App) -> Column {
        let (key, name) = t::COLUMNS[index];
        let col = Column::new(key, name)
            .width(self.widths[index])
            .resizable(false)
            .movable(false);
        match index {
            1 | 3 | 4 => col.text_right(),
            _ => col,
        }
    }
    fn render_th(
        &mut self,
        index: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        // 表头使用更轻量的次级前景色与 12px 中等字重，并通过列内边距拉大右对齐「大小」与左对齐「进度」的视觉间距。
        div()
            .w_full()
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(cx.theme().table_head_foreground)
            .map(|el| match index {
                0 => el.pl_2(),
                1 | 3 | 4 => el.pr_3(),
                2 => el.pl_3(),
                _ => el.pr_2(),
            })
            .child(t::COLUMNS[index].1)
    }
    fn render_tr(
        &mut self,
        ix: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> Stateful<Div> {
        let Some(row) = self.list.row(ix) else {
            return div().id(("empty-row", ix));
        };
        let id = row.id();
        selectable_row(div().id(("task-row", id as u64)), self.shell.clone(), id)
    }

    fn render_td(
        &mut self,
        i: usize,
        column: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let Some(row) = self.list.row(i) else {
            return div().into_any_element();
        };
        let text = |value: String, right_padded: bool| {
            div()
                .w_full()
                .when(right_padded, |el| el.pr_3())
                .truncate()
                .child(value)
                .into_any_element()
        };
        let id = row.id();
        match column {
            0 => {
                // 已有引擎实测路线时直接展示事实；尚未探测的任务按当前网络策略实时预判并标注「预计」。
                let route_info = row
                    .route()
                    .cloned()
                    .map(|trace| (trace, false))
                    .or_else(|| {
                        self.controller
                            .preview_route(row.url(), row.route_override())
                            .map(|trace| (trace, true))
                    });
                h_flex()
                    .pl_2()
                    .gap_2()
                    .items_center()
                    .overflow_hidden()
                    .w_full()
                    .child(task_check(
                        self.shell.clone(),
                        id,
                        &self.list,
                        Icon::new(Glyph::File)
                            .small()
                            .flex_none()
                            .text_color(cx.theme().secondary_foreground),
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(row.name().to_owned()),
                    )
                    .when_some(route_info, |cell, (trace, predicted)| {
                        cell.child(
                            kit::RouteBadge::new(("row-route", id as u64), trace)
                                .origin_url(row.url().to_owned())
                                .override_mode(row.route_override())
                                .predicted(predicted),
                        )
                    })
                    .into_any_element()
            }
            1 => text(
                row.total()
                    .map(list::bytes)
                    .unwrap_or_else(|| t::UNKNOWN.into()),
                true,
            ),
            2 => {
                let percent = row.percent();
                let done = percent
                    .map(|value| format!("{}%", value.floor() as u32))
                    .unwrap_or_else(|| list::bytes(row.downloaded()));
                h_flex()
                    .pl_3()
                    .gap_2()
                    .w_full()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(render_segmented_bar(row, false, cx)),
                    )
                    .child(
                        div()
                            .w_12()
                            .flex_none()
                            .text_right()
                            .text_xs()
                            .text_color(cx.theme().secondary_foreground)
                            .child(done),
                    )
                    .into_any_element()
            }
            3 => text(
                if row.speed() > 0 {
                    list::rate(row.speed())
                } else {
                    t::UNKNOWN.into()
                },
                true,
            ),
            4 => text(list::eta(row), true),
            _ => {
                use TaskState::*;
                let icon = match row.state() {
                    _ if row.local() != rainfall_app::LocalFile::Normal => Glyph::CircleAlert,
                    Queued => Glyph::Clock,
                    Probing => Glyph::Search,
                    Downloading => Glyph::ArrowDown,
                    Pausing | Paused => Glyph::Pause,
                    WaitingRetry => Glyph::RotateCw,
                    Verifying => Glyph::Shield,
                    Completed => Glyph::Check,
                    Failed => Glyph::CircleAlert,
                    Canceled => Glyph::X,
                };
                h_flex()
                    .w_full()
                    .pr_2()
                    .justify_between()
                    .gap_1()
                    .child(
                        h_flex()
                            .min_w_0()
                            .gap_1p5()
                            .when(row.state() == Downloading, |v| {
                                v.text_color(cx.theme().info)
                            })
                            .when(
                                row.state() == Completed
                                    && row.local() == rainfall_app::LocalFile::Normal,
                                |v| v.text_color(cx.theme().success),
                            )
                            .when(row.state() == WaitingRetry, |v| {
                                v.text_color(cx.theme().warning)
                            })
                            .when(row.state() == Queued, |v| v.text_color(cx.theme().yellow))
                            .when(row.state() == Verifying, |v| {
                                v.text_color(cx.theme().magenta)
                            })
                            .when(
                                row.error().is_some()
                                    || row.local() != rainfall_app::LocalFile::Normal,
                                |v| v.text_color(cx.theme().danger),
                            )
                            .child(Icon::new(icon).small())
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .child(self.list.status(i).unwrap_or_default()),
                            ),
                    )
                    .child(
                        div()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(
                                Button::new(("task-details", id as u64))
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(Glyph::Info))
                                    .tooltip(t::DETAIL_HINT)
                                    .accessibility_label(format!("{} · {}", t::DETAILS, row.name()))
                                    .on_click({
                                        let shell = self.shell.clone();
                                        move |_, w, cx| {
                                            cx.stop_propagation();
                                            let _ = shell.update(cx, |this, cx| {
                                                this.open_details(id, w, cx)
                                            });
                                        }
                                    }),
                            ),
                    )
                    .into_any_element()
            }
        }
    }
    fn render_empty(
        &mut self,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        render_empty_stage(
            self.loaded,
            self.failed,
            self.list.total_count() == 0,
            &self.list.query,
            &self.shell,
            cx,
        )
    }
}

fn render_empty_stage(
    loaded: bool,
    failed: bool,
    no_tasks: bool,
    query: &str,
    shell: &WeakEntity<Shell>,
    cx: &App,
) -> AnyElement {
    if !loaded {
        return h_flex()
            .size_full()
            .items_center()
            .justify_center()
            .child(if failed {
                div()
                    .text_color(cx.theme().danger)
                    .child(t::NO_DATABASE)
                    .into_any_element()
            } else {
                kit::ShimmerHint::new(t::LOADING).into_any_element()
            })
            .into_any_element();
    }
    let query_empty = query.is_empty();
    let shell = shell.clone();
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .gap_3()
        .pb_10()
        .text_color(cx.theme().muted_foreground)
        .child(
            Icon::new(if no_tasks {
                Glyph::Inbox
            } else {
                Glyph::Search
            })
            .size_8(),
        )
        .child(div().max_w_96().truncate().child(if no_tasks {
            t::EMPTY.to_owned()
        } else if !query_empty {
            t::no_match(query)
        } else {
            t::FILTER_EMPTY.to_owned()
        }))
        .child(if no_tasks {
            new_button("empty-new")
        } else if !query_empty {
            Button::new("clear")
                .outline()
                .px_3()
                .label(t::CLEAR)
                .on_click(|_, w, cx| w.dispatch_action(Box::new(ClearSearch), cx))
        } else {
            Button::new("reset-filter")
                .outline()
                .px_3()
                .label(t::SHOW_ALL)
                .on_click(move |_, _, cx| {
                    let _ = shell.update(cx, |this, cx| {
                        this.set_status_filter(list::StatusFilter::All, cx);
                    });
                })
        })
        .into_any_element()
}

/// 表格行与双行任务卡片共用的右键上下文菜单，确保操作可用性与路线策略严格一致。
fn build_row_context_menu(row: &Row, shell: &WeakEntity<Shell>, menu: PopupMenu) -> PopupMenu {
    let id = row.id();
    let avail = RowAvailability::evaluate(true, Some(row));
    let item = |label: &'static str, action: RowCommand| {
        let shell = shell.clone();
        PopupMenuItem::new(label)
            .disabled(!avail.enabled(action))
            .on_click(move |_, w, cx| {
                let shell = shell.clone();
                // Let the menu return focus before opening a confirmation dialog.
                w.defer(cx, move |w, cx| {
                    let _ = shell.update(cx, |this, cx| this.run_row_action(id, action, w, cx));
                });
            })
    };
    let current_route = row.route_override();
    let route_item = |label: &'static str, mode: RouteOverride| {
        let shell = shell.clone();
        PopupMenuItem::new(label)
            .checked(current_route == mode)
            .disabled(!avail.set_route)
            .on_click(move |_, w, cx| {
                let shell = shell.clone();
                w.defer(cx, move |w, cx| {
                    let _ = shell.update(cx, |this, cx| this.set_task_route(id, mode, w, cx));
                });
            })
    };
    use RowCommand::*;
    menu.item(item(t::PAUSE, Pause).icon(Icon::new(Glyph::Pause)))
        .item(item(avail.resume_label, Resume).icon(Icon::new(Glyph::Play)))
        .when(avail.retry, |m| {
            m.item(item(t::RETRY_NOW, Retry).icon(Icon::new(Glyph::RotateCw)))
        })
        .separator()
        .item(route_item(t::ROUTE_OVERRIDE_MENU[0], RouteOverride::Auto))
        .item(route_item(t::ROUTE_OVERRIDE_MENU[1], RouteOverride::Direct))
        .item(route_item(t::ROUTE_OVERRIDE_MENU[2], RouteOverride::Proxy))
        .separator()
        .item(item(t::OPEN_FILE, Open).icon(Icon::new(Glyph::File)))
        .item(item(t::REVEAL, Reveal))
        .item(item(t::COPY_URL, CopyUrl))
        .item(item(t::DETAILS, Details))
        .separator()
        .item(
            item(t::REMOVE, Remove)
                .icon(Icon::new(Glyph::Trash))
                .danger(),
        )
}

/// 根据密度档位返回双行任务卡片的固定虚拟插槽高度（所有卡片高度完全一致，供 `v_virtual_list` 精确视口裁剪）。
pub(super) fn card_slot_height(density: usize, rem: Pixels) -> Pixels {
    rem * [5.5, 6.1, 6.8][density.min(2)]
}

fn new_button(id: &'static str) -> Button {
    Button::new(id)
        .px_3()
        .icon(Icon::new(Glyph::Plus).small())
        .label(t::NEW)
        .tooltip(t::NEW_HINT)
        .on_click(|_, w, cx| w.dispatch_action(Box::new(NewDownload), cx))
}

impl Shell {
    pub(super) fn resize(&mut self, w: &Window, cx: &mut Context<Self>) {
        let rem = w.rem_size();
        let available = stage_table_width(w.viewport_size().width, rem);
        self.table.update(cx, |table, cx| {
            table.delegate_mut().widths = widths(available, rem);
            table.refresh(cx);
            cx.notify();
        });
        cx.notify();
    }

    pub(super) fn filter_pills(&self, w: &Window, cx: &Context<Self>) -> impl IntoElement {
        let compact = w.viewport_size().width < w.rem_size() * 58.;
        let delegate = self.table.read(cx).delegate();
        let active_ix = delegate.list.status_filter().index();
        let counts = delegate.list.queue_summary().counts;
        let labels = list::StatusFilter::ALL.map(|f| {
            let count = counts[f.index()];
            if (!compact && (count > 0 || f == list::StatusFilter::All))
                || (compact && (f.index() == active_ix || count > 0))
            {
                format!("{} {count}", f.label())
            } else {
                f.label().to_owned()
            }
        });
        kit::segmented("status-filter")
            .selected_index(active_ix)
            .children(labels)
            .on_click(cx.listener(|this, ix: &usize, _, cx| {
                this.set_status_filter(list::StatusFilter::from_index(*ix), cx);
            }))
    }

    pub(super) fn download_controls(&self, w: &Window, cx: &Context<Self>) -> impl IntoElement {
        let width = w.viewport_size().width;
        let rem = w.rem_size();
        let icon_only_secondary = width < rem * 68.;
        let icon_only_new = width < rem * 54.;
        let selected = self.selected(cx);
        let avail = RowAvailability::evaluate(self.ready, selected.as_ref());
        let list_avail =
            ListAvailability::evaluate(self.ready, &self.table.read(cx).delegate().list);
        let shell = cx.weak_entity();
        let list = &self.table.read(cx).delegate().list;
        let n = list.marked.len();
        if n > 0 {
            let pauses = list.marked_rows().filter(|r| r.can_pause()).count();
            let resumes = list
                .marked_rows()
                .filter(|r| r.can_resume() && !r.needs_restart())
                .count();
            let remove = list.marked_rows().all(Row::can_remove);
            return h_flex()
                .gap_1()
                .text_xs()
                .child(t::marked(n))
                .child(
                    Button::new("mark-all")
                        .small()
                        .ghost()
                        .label(t::SELECT_VISIBLE)
                        .disabled(n == list.count())
                        .on_click(cx.listener(|this, _, _, cx| this.mark_all(true, cx))),
                )
                .child(
                    Button::new("mark-pause")
                        .small()
                        .ghost()
                        .label(t::affected(t::PAUSE, pauses))
                        .disabled(pauses == 0 || !self.ready)
                        .on_click(cx.listener(|this, _, w, cx| this.batch(true, w, cx))),
                )
                .child(
                    Button::new("mark-resume")
                        .small()
                        .ghost()
                        .label(t::affected(t::RESUME, resumes))
                        .disabled(resumes == 0 || !self.ready)
                        .on_click(cx.listener(|this, _, w, cx| this.batch(false, w, cx))),
                )
                .child(
                    Button::new("mark-remove")
                        .small()
                        .ghost()
                        .label(t::REMOVE)
                        .disabled(!remove || !self.ready)
                        .on_click(cx.listener(|this, _, w, cx| this.remove_marked(w, cx))),
                )
                .child(
                    Button::new("unmark")
                        .small()
                        .ghost()
                        .label(t::UNMARK)
                        .on_click(cx.listener(|this, _, _, cx| this.mark_all(false, cx))),
                );
        }
        let downloads_dir = self.controller.downloads();
        // 1 rem = 13 px，工具栏按钮统一取 `h_8()`（26 px）并留足水平内边距，避免中文文字顶边。
        h_flex()
            .gap_1p5()
            .items_center()
            .child(
                Button::new("new")
                    .small()
                    .when(!icon_only_new, |b| b.px_3().label(t::NEW))
                    .icon(Icon::new(Glyph::Plus).small())
                    .accessibility_label(t::NEW)
                    .tooltip(t::NEW_HINT)
                    .disabled(!self.ready)
                    .on_click(|_, w, cx| w.dispatch_action(Box::new(NewDownload), cx)),
            )
            .child(
                Button::new("pause")
                    .ghost()
                    .small()
                    .when(!icon_only_secondary, |b| b.px_2p5().label(t::PAUSE))
                    .icon(Icon::new(Glyph::Pause).small())
                    .accessibility_label(t::PAUSE)
                    .tooltip(t::CONTROLS)
                    .disabled(!avail.pause)
                    .on_click(cx.listener(|this, _, w, cx| this.command(true, w, cx))),
            )
            .child(
                Button::new("resume")
                    .ghost()
                    .small()
                    .when(!icon_only_secondary, |b| {
                        b.px_2p5().label(avail.resume_label)
                    })
                    .icon(Icon::new(Glyph::Play).small())
                    .accessibility_label(avail.resume_label)
                    .tooltip(t::CONTROLS)
                    .disabled(!avail.resume)
                    .on_click(cx.listener(|this, _, w, cx| this.command(false, w, cx))),
            )
            .child(
                Button::new("remove")
                    .ghost()
                    .small()
                    .when(!icon_only_secondary, |b| b.px_2p5().label(t::REMOVE))
                    .icon(Icon::new(Glyph::Trash).small())
                    .accessibility_label(t::REMOVE)
                    .disabled(!avail.remove)
                    .on_click(cx.listener(|this, _, w, cx| this.remove_record(w, cx))),
            )
            .child(
                Button::new("more-actions")
                    .ghost()
                    .small()
                    .icon(Icon::new(Glyph::Ellipsis).small())
                    .accessibility_label(t::MORE_ACTIONS)
                    .tooltip(t::MORE_ACTIONS)
                    .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                        let all = shell.clone();
                        let s1 = shell.clone();
                        let s2 = shell.clone();
                        let s3 = shell.clone();
                        let s4 = shell.clone();
                        let dir = downloads_dir.clone();
                        menu.item(PopupMenuItem::new(t::SELECT_VISIBLE).on_click(
                            move |_, _, cx| {
                                let _ = all.update(cx, |this, cx| this.mark_all(true, cx));
                            },
                        ))
                        .item(
                            PopupMenuItem::new(t::PAUSE_ALL)
                                .icon(Icon::new(Glyph::Pause))
                                .disabled(!list_avail.pause_all)
                                .on_click(move |_, w, cx| {
                                    let _ = s1.update(cx, |this, cx| this.batch(true, w, cx));
                                }),
                        )
                        .item(
                            PopupMenuItem::new(t::RESUME_ALL)
                                .icon(Icon::new(Glyph::Play))
                                .disabled(!list_avail.resume_all)
                                .on_click(move |_, w, cx| {
                                    let _ = s2.update(cx, |this, cx| this.batch(false, w, cx));
                                }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new(t::OPEN_DOWNLOADS_DIR)
                                .disabled(dir.is_empty())
                                .on_click(move |_, _, cx| {
                                    if !dir.is_empty() {
                                        let clean = normalize_win_path(std::path::Path::new(&dir));
                                        cx.open_with_system(&clean);
                                    }
                                }),
                        )
                        .item(
                            PopupMenuItem::new(t::CLEAR_COMPLETED)
                                .icon(Icon::new(Glyph::Trash))
                                .disabled(!list_avail.clear_completed)
                                .on_click(move |_, w, cx| {
                                    let _ = s3.update(cx, |this, cx| this.clear_completed(w, cx));
                                }),
                        )
                        .separator()
                        .item(PopupMenuItem::new(t::SHORTCUTS).on_click(move |_, w, cx| {
                            let _ = s4.update(cx, |this, cx| {
                                this.pages.set_section(pages::SECTION_SHORTCUTS);
                                this.navigate(2, w, cx);
                            });
                        }))
                    }),
            )
    }

    pub(super) fn set_status_filter(&mut self, filter: list::StatusFilter, cx: &mut Context<Self>) {
        let selected = self.selected(cx).map(|r| r.id());
        self.table.update(cx, |table, cx| {
            table.delegate_mut().list.set_status_filter(filter);
            select(table, selected, cx);
            cx.notify();
        });
        cx.notify();
    }

    pub(super) fn downloads(&self, w: &Window, cx: &Context<Self>) -> impl IntoElement {
        let selected = self.selected(cx);
        let (q, show_empty_card, loaded, failed, no_tasks, query) = {
            let d = self.table.read(cx).delegate();
            (
                d.list.queue_summary(),
                d.loaded && d.list.count() == 0,
                d.loaded,
                d.failed,
                d.list.total_count() == 0,
                d.list.query.clone(),
            )
        };
        let list = &self.table.read(cx).delegate().list;
        let history = list.status_filter() == list::StatusFilter::Completed;
        let show = !history
            && hero::hero_fits_height(&self.pages, w.viewport_size().height / w.rem_size());
        v_flex()
            .relative()
            .flex_1()
            .min_h_0()
            .px_5()
            .pb_3()
            .gap_3()
            .when(show, |view| view.child(self.render_hero_band(&q, w, cx)))
            .when(history, |view| {
                view.child(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .justify_between()
                        .text_xs()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(t::HISTORY_TITLE),
                        )
                        .child(
                            kit::segmented("history-filter")
                                .children(t::HISTORY_FILTERS)
                                .selected_index(list.history_filter)
                                .on_click(cx.listener(|this, ix: &usize, _, cx| {
                                    let selected = this.selected(cx).map(|r| r.id());
                                    this.table.update(cx, |table, cx| {
                                        table.delegate_mut().list.set_history_filter(*ix);
                                        select(table, selected, cx);
                                        cx.notify()
                                    });
                                    cx.notify()
                                })),
                        )
                        .child(
                            h_flex()
                                .gap_1()
                                .child(
                                    Button::new("download-again")
                                        .outline()
                                        .small()
                                        .label(t::DOWNLOAD_AGAIN)
                                        .disabled(
                                            selected.is_none()
                                                || !list.marked.is_empty()
                                                || !self.ready,
                                        )
                                        .on_click(cx.listener(|this, _, w, cx| {
                                            if let Some(row) = this
                                                .selected(cx)
                                                .filter(|r| r.state() == TaskState::Completed)
                                            {
                                                this.draft.open_prefilled(
                                                    row.url(),
                                                    row.route_override(),
                                                    w,
                                                    cx,
                                                );
                                            }
                                        })),
                                )
                                .child(
                                    Button::new("clear-history")
                                        .ghost()
                                        .small()
                                        .label(t::CLEAR_HISTORY)
                                        .disabled(
                                            !self.ready
                                                || list.count() == 0
                                                || !list.marked.is_empty(),
                                        )
                                        .on_click(cx.listener(|this, _, w, cx| {
                                            this.clear_completed(w, cx)
                                        })),
                                ),
                        ),
                )
            })
            .when_some(
                t::space_warning(&self.controller.space_warnings()),
                |v, message| {
                    v.child(kit::StatusBanner::new(
                        kit::Tone::Warning,
                        Glyph::CircleAlert,
                        message,
                    ))
                },
            )
            .when_some(selected.as_ref().and_then(t::diagnosis), |v, e| {
                v.child(kit::StatusBanner::new(
                    kit::Tone::Danger,
                    Glyph::CircleAlert,
                    e,
                ))
            })
            .when(
                selected
                    .as_ref()
                    .is_some_and(|r| r.state() == TaskState::Downloading && !r.resumable()),
                |v| {
                    v.child(kit::StatusBanner::new(
                        kit::Tone::Warning,
                        Glyph::Info,
                        t::NON_RESUMABLE,
                    ))
                },
            )
            .child(
                hero::whisper_card(cx)
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .capture_any_mouse_up(cx.listener(|this, ev: &MouseUpEvent, _, cx| {
                        if ev.button == MouseButton::Left {
                            this.end_mark(cx);
                        }
                    }))
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.end_mark(cx)),
                    )
                    .child(if show_empty_card {
                        // 无可见任务时直接居中展示空态引导，避免空表上悬着一条孤立表头和底部滚动条。
                        render_empty_stage(loaded, failed, no_tasks, &query, &cx.weak_entity(), cx)
                    } else if self.pages.list_style == 1 {
                        self.render_card_list(w, cx)
                    } else {
                        div()
                            .id("downloads-table-stage")
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .on_hover(cx.listener(|this, hovered: &bool, w, cx| {
                                if !*hovered && w.has_active_dialog(cx) {
                                    return;
                                }
                                let selected = this.selected(cx).map(|r| r.id());
                                this.table.update(cx, |table, cx| {
                                    if table.delegate_mut().list.set_freeze_sort(*hovered) {
                                        select(table, selected, cx);
                                        cx.notify();
                                    }
                                });
                            }))
                            .child(
                                DataTable::new(&self.table)
                                    .accessibility_label(t::DOWNLOADS)
                                    .header_row_height(px(30.))
                                    .scrollbar_visible(true, false)
                                    .with_size(w.rem_size() * self.pages.row_height())
                                    .stripe(false)
                                    .bordered(false)
                                    .fixed_cols_border(false),
                            )
                            .into_any_element()
                    }),
            )
            .when_some(self.inspected_id, |stage, id| {
                stage
                    .child(
                        // 点击抽屉外部区域立即自动关闭详情抽屉，避免长期悬浮遮挡任务列表。
                        div()
                            .id("inspector-dismiss-backdrop")
                            .absolute()
                            .inset_0()
                            .bg(cx.theme().overlay.opacity(0.18))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, w, cx| this.close_inspector(w, cx)),
                            )
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(|this, _, w, cx| this.close_inspector(w, cx)),
                            ),
                    )
                    .child(self.render_inspector_drawer(id, cx))
            })
    }
}

pub(super) fn select(
    table: &mut TableState<Downloads>,
    id: Option<i64>,
    cx: &mut Context<TableState<Downloads>>,
) {
    let index = id.and_then(|id| table.delegate().list.position(id));
    if table.selected_row() != index {
        if let Some(index) = index {
            table.set_selected_row(index, cx)
        } else {
            table.clear_selection(cx)
        }
    }
}

impl Shell {
    pub(super) fn set_task_route(
        &mut self,
        id: i64,
        mode: RouteOverride,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.ready || w.has_active_dialog(cx) {
            return;
        }
        match self.controller.set_route_override(id, mode) {
            Ok(()) => {
                self.notify_toast(
                    w,
                    cx,
                    toast::ToastKind::Info,
                    t::TOAST_ROUTE_UPDATED_TITLE,
                    format!(
                        "{} · {}",
                        t::ROUTE_OVERRIDES[mode.index()],
                        t::ROUTE_RESUME_NOTE
                    ),
                );
            }
            Err(e) => self.fault = Some(e),
        }
        cx.notify();
    }

    pub(super) fn run_row_action(
        &mut self,
        id: i64,
        action: RowCommand,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.ready || self.pages.current != 0 || w.has_active_dialog(cx) {
            return;
        }
        let list = &self.table.read(cx).delegate().list;
        let Some(row) = list
            .position(id)
            .and_then(|i| list.row(i))
            .filter(|r| RowAvailability::evaluate(self.ready, Some(r)).enabled(action))
            .cloned()
        else {
            return;
        };
        self.table.update(cx, |table, cx| {
            select(table, Some(id), cx);
            table.focus_handle(cx).focus(w, cx);
        });
        match action {
            RowCommand::Pause => self.command(true, w, cx),
            RowCommand::Resume => self.command(false, w, cx),
            RowCommand::Retry => self.fault = self.controller.resume(id, false).err(),
            RowCommand::Open => open(&row, false, cx),
            RowCommand::Reveal => open(&row, true, cx),
            RowCommand::CopyUrl => {
                self.copy_task_url(row.url(), row.name(), w, cx);
            }
            RowCommand::Details => self.open_details(id, w, cx),
            RowCommand::Remove => self.remove_record(w, cx),
        }
        cx.notify();
    }

    pub(super) fn mark_all(&mut self, on: bool, cx: &mut Context<Self>) {
        self.table.update(cx, |table, cx| {
            table.delegate_mut().list.mark_all(on);
            cx.notify()
        });
        cx.notify()
    }
    pub(super) fn remove_marked(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.ready || self.pages.current != 0 || w.has_active_dialog(cx) {
            return;
        }
        let list = &self.table.read(cx).delegate().list;
        if list.marked.is_empty() {
            self.remove_record(w, cx);
            return;
        }
        if list.marked_rows().any(|r| !r.can_remove()) {
            return;
        }
        let ids = list.marked_rows().map(Row::id).collect();
        self.confirm_records(ids, false, w, cx)
    }
    fn confirm_records(
        &mut self,
        ids: Vec<i64>,
        history: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if ids.is_empty() {
            return;
        }
        let weak = cx.weak_entity();
        let ids = Rc::new(ids);
        w.open_alert_dialog(cx, move |alert, _, cx| {
            let weak = weak.clone();
            let ids = ids.clone();
            kit::apply_overlay_surface(
                alert
                    .title(t::remove_many(ids.len()))
                    .description(if history {
                        t::HISTORY_KEEP
                    } else {
                        t::RECORDS_ONLY
                    })
                    .confirm()
                    .ok_text(t::REMOVE_RECORDS)
                    .cancel_text(t::CANCEL)
                    .on_ok(move |_, _, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            if !this.ready {
                                return;
                            }
                            let list = &this.table.read(cx).delegate().list;
                            // 确认框打开期间状态可能变化；只处理原集合与当前可见集合的交集。
                            let requested: std::collections::HashSet<_> =
                                ids.iter().copied().collect();
                            for row in list.visible_rows() {
                                let id = row.id();
                                if requested.contains(&id)
                                    && row.can_remove()
                                    && (!history || row.state() == TaskState::Completed)
                                    && let Err(e) = this.controller.remove(id)
                                {
                                    this.fault = Some(e);
                                    break;
                                }
                            }
                            cx.notify();
                        });
                        true
                    }),
                cx,
            )
        });
    }
    pub(super) fn clear_completed(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.ready || w.has_active_dialog(cx) {
            return;
        }
        let ids: Vec<i64> = {
            let list = &self.table.read(cx).delegate().list;
            if !ListAvailability::evaluate(self.ready, list).clear_completed {
                return;
            }
            list.visible_rows()
                .filter(|r| r.state() == TaskState::Completed && r.can_remove())
                .map(Row::id)
                .collect()
        };
        self.confirm_records(ids, true, w, cx);
    }

    pub(super) fn remove_record(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.ready || self.pages.current != 0 || w.has_active_dialog(cx) {
            return;
        }
        let Some(row) = self.selected(cx).filter(Row::can_remove) else {
            return;
        };
        let weak = cx.weak_entity();
        let choice = std::rc::Rc::new(std::cell::Cell::new(false));
        let avail = RowAvailability::evaluate(self.ready, Some(&row));
        w.open_alert_dialog(cx, move |alert, _, cx| {
            let weak = weak.clone();
            let id = row.id();
            let delete = choice.get();
            let option = choice.clone();
            let confirmed = row.clone();
            let description = if delete {
                t::DELETE_INFO
            } else if row.target().is_some() && !avail.delete_file {
                t::ONLY_RECORD
            } else {
                t::KEEP_FILE
            };
            kit::apply_overlay_surface(
                alert
                    .title(t::remove_title(row.name()))
                    .description(v_flex().gap_3().child(description).when(
                        avail.delete_file,
                        |view| {
                            view.child(
                                component::checkbox::Checkbox::new("remove-file")
                                    .label(t::WITH_FILE)
                                    .checked(delete)
                                    .on_change(move |value, w, _| {
                                        option.set(*value);
                                        w.refresh()
                                    }),
                            )
                        },
                    ))
                    .confirm()
                    .ok_text(if delete { t::DELETE_FILE } else { t::REMOVE })
                    .when(delete, |alert| {
                        alert.ok_variant(component::button::ButtonVariant::Danger)
                    })
                    .cancel_text(t::CANCEL)
                    .on_ok(move |_, _, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            if let Some(current) =
                                this.selected(cx).filter(|r| r.id() == id && r.can_remove())
                            {
                                this.fault = if delete {
                                    if current.revision().0 != confirmed.revision().0
                                        || current.target() != confirmed.target()
                                    {
                                        Some(Fault::FileChanged)
                                    } else {
                                        this.controller.delete_file(&current).err()
                                    }
                                } else {
                                    this.controller.remove(id).err()
                                };
                                cx.notify();
                            }
                        });
                        true
                    }),
                cx,
            )
        });
    }

    /// 渲染无表头「双行虚拟任务卡片」列表：第一行文件名/路线/状态与快捷操作，第二行分段进度条与紧凑遥测数据。
    fn render_card_list(&self, w: &Window, cx: &Context<Self>) -> AnyElement {
        let count = self.table.read(cx).delegate().list.count();
        let slot_h = card_slot_height(self.pages.density, w.rem_size());
        let sizes = Rc::new(vec![size(px(0.), slot_h); count]);
        let shell = cx.weak_entity();
        div()
            .id("downloads-card-stage")
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .key_context("DataTable")
            .track_focus(&self.card_focus)
            .on_hover(cx.listener(|this, hovered: &bool, w, cx| {
                if !*hovered && w.has_active_dialog(cx) {
                    return;
                }
                let selected = this.selected(cx).map(|r| r.id());
                this.table.update(cx, |table, cx| {
                    if table.delegate_mut().list.set_freeze_sort(*hovered) {
                        select(table, selected, cx);
                        cx.notify();
                    }
                });
            }))
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                let count = this.table.read(cx).delegate().list.count();
                if count == 0 {
                    return;
                }
                let current = this.table.read(cx).selected_row();
                let next = match ev.keystroke.key.as_str() {
                    "up" => Some(current.map_or(0, |ix| ix.saturating_sub(1))),
                    "down" => Some(current.map_or(0, |ix| (ix + 1).min(count - 1))),
                    "home" => Some(0),
                    "end" => Some(count - 1),
                    _ => None,
                };
                if let Some(ix) = next {
                    this.table.update(cx, |table, cx| {
                        table.set_selected_row(ix, cx);
                    });
                    this.card_scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
                    cx.notify();
                }
            }))
            .child(
                v_virtual_list(
                    cx.entity(),
                    "downloads-card-list",
                    sizes,
                    move |this, visible_range, _, cx| {
                        let theme = cx.theme().clone();
                        let palette = *cx.global::<theme::Palette>();
                        let selected_ix = this.table.read(cx).selected_row();
                        let table = this.table.read(cx);
                        let list = &table.delegate().list;
                        let normal_bg = if palette.backdrop.has_ambient_glow() {
                            palette.surface(theme::SurfaceTier::Control).solid_bg
                        } else {
                            theme.group_box
                        };
                        let normal_border = theme.table_row_border;
                        visible_range
                            .map(|ix| {
                                let Some(row) = list.row(ix).cloned() else {
                                    return div().w_full().h(slot_h);
                                };
                                let id = row.id();
                                let is_selected = selected_ix == Some(ix);
                                let avail = RowAvailability::evaluate(this.ready, Some(&row));
                                let state = row.state();
                                let is_error = row.error().is_some()
                                    || row.local() != rainfall_app::LocalFile::Normal
                                    || state == TaskState::Failed;
                                let (tone, icon) = if is_error {
                                    (kit::Tone::Danger, Glyph::CircleAlert)
                                } else {
                                    match state {
                                        TaskState::Queued => (kit::Tone::Warning, Glyph::Clock),
                                        TaskState::Probing => (kit::Tone::Info, Glyph::Search),
                                        TaskState::Downloading => {
                                            (kit::Tone::Info, Glyph::ArrowDown)
                                        }
                                        TaskState::Pausing | TaskState::Paused => {
                                            (kit::Tone::Neutral, Glyph::Pause)
                                        }
                                        TaskState::WaitingRetry => {
                                            (kit::Tone::Warning, Glyph::RotateCw)
                                        }
                                        TaskState::Verifying => (kit::Tone::Accent, Glyph::Shield),
                                        TaskState::Completed => (kit::Tone::Success, Glyph::Check),
                                        TaskState::Failed => {
                                            (kit::Tone::Danger, Glyph::CircleAlert)
                                        }
                                        TaskState::Canceled => (kit::Tone::Neutral, Glyph::X),
                                    }
                                };
                                let (tone_fg, _) = kit::tone_colors(tone, cx);
                                let route_info =
                                    row.route().cloned().map(|trace| (trace, false)).or_else(
                                        || {
                                            this.controller
                                                .preview_route(row.url(), row.route_override())
                                                .map(|trace| (trace, true))
                                        },
                                    );
                                let total_str = row
                                    .total()
                                    .map(list::bytes)
                                    .unwrap_or_else(|| t::UNKNOWN.into());
                                let size_metric = if state == TaskState::Completed {
                                    total_str
                                } else {
                                    format!("{} / {total_str}", list::bytes(row.downloaded()))
                                };
                                let mut telemetry = vec![size_metric];
                                if row.speed() > 0 {
                                    telemetry.push(list::rate(row.speed()));
                                }
                                let eta = list::eta(&row);
                                if eta != t::UNKNOWN {
                                    telemetry.push(format!("{} {eta}", t::REMAINING));
                                }
                                let pct_str = row
                                    .percent()
                                    .map(|p| format!("{}%", p.floor() as u32))
                                    .unwrap_or_else(|| list::bytes(row.downloaded()));
                                let status_text = list.status(ix).unwrap_or_default();
                                let row_open = row.clone();
                                let row_reveal = row.clone();
                                let row_menu = row.clone();
                                let shell_menu = shell.clone();
                                let card = v_flex()
                                    .id(("task-card", id as u64))
                                    .map(|row| selectable_row(row, shell.clone(), id))
                                    .w_full()
                                    .h_full()
                                    .px_3p5()
                                    .py_2()
                                    .justify_between()
                                    .gap_1p5()
                                    .rounded(palette.control_radius)
                                    .border_1()
                                    .bg(if is_selected {
                                        theme.table_active
                                    } else {
                                        normal_bg
                                    })
                                    .border_color(if is_selected {
                                        theme.table_active_border
                                    } else {
                                        normal_border
                                    })
                                    .when(!is_selected, |el| el.hover(|s| s.bg(theme.table_hover)))
                                    .on_click(cx.listener(move |this, ev: &ClickEvent, w, cx| {
                                        this.table.update(cx, |table, cx| {
                                            table.set_selected_row(ix, cx);
                                        });
                                        this.card_focus.focus(w, cx);
                                        if ev.click_count() >= 2
                                            && !ev.modifiers().control
                                            && this.table.read(cx).delegate().list.marked.is_empty()
                                        {
                                            open(&row_open, false, cx);
                                        }
                                        cx.notify();
                                    }))
                                    .on_mouse_down(
                                        MouseButton::Right,
                                        cx.listener(move |this, _, w, cx| {
                                            this.table.update(cx, |table, cx| {
                                                table.set_selected_row(ix, cx);
                                            });
                                            this.card_focus.focus(w, cx);
                                            cx.notify();
                                        }),
                                    )
                                    .child(
                                        // 第一行：状态图标 + 文件名 + 路线角标 | 状态胶囊 + 快捷动作 + 详情
                                        h_flex()
                                            .w_full()
                                            .justify_between()
                                            .items_center()
                                            .gap_3()
                                            .child(
                                                h_flex()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(task_check(
                                                        shell.clone(),
                                                        id,
                                                        list,
                                                        Icon::new(icon)
                                                            .xsmall()
                                                            .text_color(tone_fg),
                                                    ))
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .truncate()
                                                            .child(row.name().to_owned()),
                                                    )
                                                    .when_some(
                                                        route_info,
                                                        |title_row, (trace, predicted)| {
                                                            title_row.child(
                                                                kit::RouteBadge::new(
                                                                    ("card-route", id as u64),
                                                                    trace,
                                                                )
                                                                .origin_url(row.url().to_owned())
                                                                .override_mode(row.route_override())
                                                                .predicted(predicted),
                                                            )
                                                        },
                                                    ),
                                            )
                                            .child(
                                                h_flex()
                                                    .flex_none()
                                                    .items_center()
                                                    .gap_1()
                                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                        cx.stop_propagation()
                                                    })
                                                    .child(
                                                        kit::StatusPill::new(
                                                            ("card-status", id as u64),
                                                            status_text,
                                                        )
                                                        .tone(tone)
                                                        .icon(icon)
                                                        .pulse(state == TaskState::Downloading),
                                                    )
                                                    .when(avail.pause, |bar| {
                                                        bar.child(
                                                            Button::new(("card-pause", id as u64))
                                                                .ghost()
                                                                .small()
                                                                .size_6()
                                                                .icon(
                                                                    Icon::new(Glyph::Pause)
                                                                        .xsmall(),
                                                                )
                                                                .accessibility_label(t::PAUSE)
                                                                .tooltip(t::PAUSE)
                                                                .on_click(cx.listener(
                                                                    move |this, _, w, cx| {
                                                                        cx.stop_propagation();
                                                                        this.run_row_action(
                                                                            id,
                                                                            RowCommand::Pause,
                                                                            w,
                                                                            cx,
                                                                        );
                                                                    },
                                                                )),
                                                        )
                                                    })
                                                    .when(avail.resume || avail.retry, |bar| {
                                                        let cmd = if avail.retry {
                                                            RowCommand::Retry
                                                        } else {
                                                            RowCommand::Resume
                                                        };
                                                        let label = if avail.retry {
                                                            t::RETRY_NOW
                                                        } else {
                                                            avail.resume_label
                                                        };
                                                        let btn_icon = if avail.retry {
                                                            Glyph::RotateCw
                                                        } else {
                                                            Glyph::Play
                                                        };
                                                        bar.child(
                                                            Button::new(("card-resume", id as u64))
                                                                .ghost()
                                                                .small()
                                                                .size_6()
                                                                .icon(Icon::new(btn_icon).xsmall())
                                                                .accessibility_label(label)
                                                                .tooltip(label)
                                                                .on_click(cx.listener(
                                                                    move |this, _, w, cx| {
                                                                        cx.stop_propagation();
                                                                        this.run_row_action(
                                                                            id, cmd, w, cx,
                                                                        );
                                                                    },
                                                                )),
                                                        )
                                                    })
                                                    .when(avail.reveal, |bar| {
                                                        bar.child(
                                                            Button::new(("card-reveal", id as u64))
                                                                .ghost()
                                                                .small()
                                                                .size_6()
                                                                .icon(
                                                                    Icon::new(Glyph::FolderOpen)
                                                                        .xsmall(),
                                                                )
                                                                .accessibility_label(t::REVEAL)
                                                                .tooltip(t::REVEAL)
                                                                .on_click(move |_, _, cx| {
                                                                    cx.stop_propagation();
                                                                    open(&row_reveal, true, cx);
                                                                }),
                                                        )
                                                    })
                                                    .child(
                                                        Button::new(("card-details", id as u64))
                                                            .ghost()
                                                            .small()
                                                            .size_6()
                                                            .icon(Icon::new(Glyph::Info).xsmall())
                                                            .accessibility_label(t::DETAILS)
                                                            .tooltip(t::DETAIL_HINT)
                                                            .on_click(cx.listener(
                                                                move |this, _, w, cx| {
                                                                    cx.stop_propagation();
                                                                    this.open_details(id, w, cx);
                                                                },
                                                            )),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        // 第二行：字节比例分段进度条 + 右侧等宽遥测数据
                                        h_flex()
                                            .w_full()
                                            .items_center()
                                            .gap_3()
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .child(render_segmented_bar(&row, false, cx)),
                                            )
                                            .child(
                                                h_flex()
                                                    .flex_none()
                                                    .items_center()
                                                    .gap_2p5()
                                                    .text_xs()
                                                    .text_color(theme.secondary_foreground)
                                                    .child(telemetry.join(" · "))
                                                    .child(
                                                        div()
                                                            .w_10()
                                                            .text_right()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(theme.foreground)
                                                            .child(pct_str),
                                                    ),
                                            ),
                                    )
                                    .context_menu(move |menu, _, _| {
                                        build_row_context_menu(&row_menu, &shell_menu, menu)
                                    });
                                div().w_full().h(slot_h).px_3().py_1().child(card)
                            })
                            .collect::<Vec<_>>()
                    },
                )
                .track_scroll(&self.card_scroll)
                .size_full(),
            )
            .child(Scrollbar::vertical(&self.card_scroll).viewport_from_layout())
            .into_any_element()
    }

    pub(super) fn focus_downloads(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if w.has_active_dialog(cx) {
            return;
        }
        self.pages.current = 0;
        if self.pages.list_style == 1 {
            let sel = self.table.update(cx, |table, cx| {
                if table.selected_row().is_none() && table.delegate().list.count() > 0 {
                    table.set_selected_row(0, cx);
                }
                table.selected_row()
            });
            if let Some(ix) = sel {
                self.card_scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
            }
            self.card_focus.focus(w, cx);
        } else {
            self.table.update(cx, |table, cx| {
                if table.selected_row().is_none() && table.delegate().list.count() > 0 {
                    table.set_selected_row(0, cx);
                    table.scroll_to_row(0, cx);
                }
                table.focus_handle(cx).focus(w, cx);
            });
        }
        cx.notify();
    }

    pub(super) fn batch(&mut self, pause: bool, w: &mut Window, cx: &mut Context<Self>) {
        if !self.ready || self.pages.current != 0 || w.has_active_dialog(cx) {
            return;
        }
        let list = &self.table.read(cx).delegate().list;
        if !list.marked.is_empty() {
            for row in list.marked_rows() {
                let result = if pause && row.can_pause() {
                    self.controller.pause(row.id())
                } else if !pause && row.can_resume() && !row.needs_restart() {
                    self.controller.resume(row.id(), false)
                } else {
                    continue;
                };
                if let Err(e) = result {
                    self.fault = Some(e);
                    break;
                }
            }
            cx.notify();
            return;
        }
        let avail = ListAvailability::evaluate(self.ready, list);
        if (pause && !avail.pause_all) || (!pause && !avail.resume_all) {
            return;
        }
        for row in list.visible_rows() {
            let result = if pause && row.can_pause() {
                self.controller.pause(row.id())
            } else if !pause && row.state() == TaskState::Paused && !row.needs_restart() {
                self.controller.resume(row.id(), false)
            } else {
                continue;
            };
            if let Err(e) = result {
                self.fault = Some(e);
                break;
            }
        }
        cx.notify()
    }

    pub(super) fn selected(&self, cx: &App) -> Option<Row> {
        let table = self.table.read(cx);
        table.delegate().list.row(table.selected_row()?).cloned()
    }

    pub(super) fn apply(&mut self, event: Update, w: &mut Window, cx: &mut Context<Self>) {
        if self.is_refresh_frozen()
            && matches!(
                &event,
                Update::Changed { created: false, .. } | Update::Speeds(_)
            )
        {
            self.deferred_updates.push(event);
            return;
        }
        self.apply_immediate(event, w, cx);
    }

    pub(super) fn flush_frozen_updates(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let pending = std::mem::take(&mut self.deferred_updates);
        for event in pending {
            self.apply_immediate(event, w, cx);
        }
    }

    fn apply_immediate(&mut self, event: Update, w: &mut Window, cx: &mut Context<Self>) {
        let mut id = self.selected(cx).map(|r| r.id());
        let mut created = false;
        let mut pending_toast: Option<(toast::ToastKind, &'static str, String)> = None;
        match &event {
            Update::Error(error) => {
                self.fault = Some(*error);
                self.draft.finish(Some(*error), w, cx);
                if !self.ready {
                    cx.set_quit_mode(QuitMode::LastWindowClosed);
                    self.table.update(cx, |table, cx| {
                        table.delegate_mut().failed = true;
                        cx.notify()
                    });
                }
                cx.notify();
                return;
            }
            Update::Loaded(_) => self.ready = true,
            Update::Changed { row, created: true } => {
                created = true;
                self.draft.finish(None, w, cx);
                self.pages.current = 0;
                self.clear(&ClearSearch, w, cx);
                id = Some(row.id());
                if self.ready {
                    pending_toast = Some((
                        toast::ToastKind::Success,
                        t::TOAST_ADDED_TITLE,
                        row.name().to_owned(),
                    ));
                }
            }
            Update::Changed {
                row,
                created: false,
            } if self.ready => {
                // 仅在状态真实迁入终态（完成/失败）时推送一次轻量通知，避免进度刷新反复弹窗；
                // 失败原因仍持久显示在任务行与右侧抽屉内（`docs/05` §10.2）。
                let prev = self
                    .table
                    .read(cx)
                    .delegate()
                    .list
                    .by_id(row.id())
                    .map(Row::state);
                if prev != Some(row.state()) {
                    match row.state() {
                        TaskState::Completed => {
                            pending_toast = Some((
                                toast::ToastKind::Success,
                                t::TOAST_COMPLETED_TITLE,
                                row.name().to_owned(),
                            ));
                        }
                        TaskState::Failed => {
                            let detail = row
                                .error()
                                .map(|code| format!("{} · {}", row.name(), t::failure(code)))
                                .unwrap_or_else(|| row.name().to_owned());
                            pending_toast =
                                Some((toast::ToastKind::Error, t::TOAST_FAILED_TITLE, detail));
                        }
                        _ => {}
                    }
                }
            }
            Update::Removed(removed_id) if self.inspected_id == Some(*removed_id) => {
                self.inspected_id = None;
            }
            _ => {}
        }
        self.table.update(cx, |table, cx| {
            table.delegate_mut().loaded = true;
            if created {
                table
                    .delegate_mut()
                    .list
                    .set_status_filter(list::StatusFilter::All);
                table.delegate_mut().list.filter(String::new())
            }
            table.delegate_mut().list.apply(event);
            select(table, id, cx);
            if created && let Some(index) = table.selected_row() {
                table.scroll_to_row(index, cx)
            }
            cx.notify();
        });
        if let Some((kind, title, message)) = pending_toast {
            self.notify_toast(w, cx, kind, title, message);
        }
        cx.notify();
    }

    pub(super) fn toggle(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let list = &self.table.read(cx).delegate().list;
        if !list.marked.is_empty() {
            let pause = list.marked_rows().any(Row::can_pause);
            self.batch(pause, w, cx);
            return;
        }
        self.command(
            self.selected(cx).as_ref().is_some_and(Row::can_pause),
            w,
            cx,
        )
    }

    pub(super) fn command(&mut self, pause: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.selected(cx) else { return };
        if !self.ready || w.has_active_dialog(cx) {
            return;
        }
        let id = row.id();
        if pause && row.can_pause() {
            self.fault = self.controller.pause(id).err();
        } else if !pause && row.can_resume() {
            if row.needs_restart() {
                let weak = cx.weak_entity();
                w.open_alert_dialog(cx, move |alert, _, cx| {
                    let weak = weak.clone();
                    kit::apply_overlay_surface(
                        alert
                            .title(t::restart_title(row.name()))
                            .description(t::RESTART_INFO)
                            .confirm()
                            .ok_text(t::RESTART)
                            .cancel_text(t::CANCEL)
                            .on_ok(move |_, _, cx| {
                                let _ = weak.update(cx, |this, cx| {
                                    if this
                                        .selected(cx)
                                        .is_some_and(|r| r.id() == id && r.can_resume())
                                    {
                                        this.fault = this.controller.resume(id, true).err();
                                        cx.notify()
                                    }
                                });
                                true
                            }),
                        cx,
                    )
                });
            } else {
                self.fault = self.controller.resume(id, false).err();
            }
        }
        cx.notify();
    }
}

/// 剥离 Windows 扩展长路径前缀（`\\?\` / `\\?\UNC\`），防止资源管理器与关联程序拒绝解析（ADR-032）。
pub(super) fn normalize_win_path(path: &std::path::Path) -> std::path::PathBuf {
    let raw = path.to_string_lossy();
    if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
        std::path::PathBuf::from(format!(r"\\{unc}"))
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        std::path::PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

/// 组装 Windows `explorer.exe` 的 `/select,"<path>"` 原始参数，避免空格与逗号被 CRT 二次转义。
#[cfg(any(windows, test))]
fn explorer_select_arg(path: &std::path::Path) -> String {
    let cleaned = path.to_string_lossy().replace('"', "");
    format!("/select,\"{cleaned}\"")
}

pub(super) fn open(row: &Row, reveal: bool, cx: &App) {
    if reveal {
        let target = row.target().map(normalize_win_path);
        let fallback_dir = normalize_win_path(std::path::Path::new(row.path()));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            // 文件存在性与进程启动放到后台执行器，避免阻塞 GPUI 主线程。
            cx.background_executor()
                .spawn(async move {
                    if let Some(file) = target.as_deref()
                        && file.exists()
                    {
                        let _ = std::process::Command::new("explorer.exe")
                            .raw_arg(explorer_select_arg(file))
                            .spawn();
                        return;
                    }
                    let dir = target
                        .as_deref()
                        .and_then(std::path::Path::parent)
                        .filter(|p| p.exists())
                        .map(std::path::Path::to_path_buf)
                        .or_else(|| fallback_dir.exists().then_some(fallback_dir));
                    if let Some(dir) = dir {
                        let _ = std::process::Command::new("explorer.exe").arg(dir).spawn();
                    }
                })
                .detach();
            return;
        }
        #[cfg(not(windows))]
        {
            if let Some(file) = target {
                cx.reveal_path(&file);
            } else if !fallback_dir.as_os_str().is_empty() {
                cx.open_with_system(&fallback_dir);
            }
            return;
        }
    }
    if let Some(path) = row.target()
        && row.can_open()
    {
        let clean = normalize_win_path(path);
        cx.open_with_system(&clean);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Segment, card_slot_height, explorer_select_arg, normalize_win_path, segment_spans, widths,
    };
    use gpui_kit::px;
    use std::path::{Path, PathBuf};

    #[test]
    fn normalizes_windows_verbatim_and_unc_paths_for_explorer_select() {
        assert_eq!(
            normalize_win_path(Path::new(r"\\?\D:\Downloads\My File.zip")),
            PathBuf::from(r"D:\Downloads\My File.zip")
        );
        assert_eq!(
            normalize_win_path(Path::new(r"\\?\UNC\nas\share\model.bin")),
            PathBuf::from(r"\\nas\share\model.bin")
        );
        assert_eq!(
            explorer_select_arg(Path::new(r"D:\Downloads\My File, v2.zip")),
            r#"/select,"D:\Downloads\My File, v2.zip""#
        );
    }
    #[test]
    fn fixed_columns_survive_narrow_layout() {
        let narrow = widths(px(580.), px(16.));
        let wide = widths(px(1120.), px(16.));
        assert_eq!(narrow[0], px(220.));
        assert_eq!(narrow[2], px(240.));
        assert_eq!(narrow[3], wide[3]);
        assert_eq!(wide.into_iter().sum::<gpui_kit::Pixels>(), px(1120.));
    }
    #[test]
    fn segmented_bar_maps_unequal_byte_ranges_proportionally() {
        let segs = [
            Segment {
                start: 0,
                end: Some(800),
                committed_offset: 200,
            },
            Segment {
                start: 800,
                end: Some(1000),
                committed_offset: 1000,
            },
        ];
        let spans = segment_spans(&segs, 1000);
        assert_eq!(spans.len(), 2);
        assert!((spans[0].weight - 0.8).abs() < 1e-6);
        assert!((spans[0].fill - 0.25).abs() < 1e-6);
        assert!(!spans[0].complete);
        assert!((spans[1].weight - 0.2).abs() < 1e-6);
        assert!((spans[1].fill - 1.0).abs() < 1e-6);
        assert!(spans[1].complete);
    }

    #[test]
    fn card_slot_height_scales_with_density() {
        let rem = px(13.);
        let compact = card_slot_height(0, rem);
        let normal = card_slot_height(1, rem);
        let cozy = card_slot_height(2, rem);
        assert!(compact < normal && normal < cozy);
        assert_eq!(card_slot_height(99, rem), cozy);
    }
}
