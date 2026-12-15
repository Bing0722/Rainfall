use super::*;
use component::menu::{PopupMenu, PopupMenuItem};
use component::progress::Progress;

pub(super) struct Downloads {
    pub(super) list: TaskList,
    shell: WeakEntity<Shell>,
    loaded: bool,
    failed: bool,
    widths: [Pixels; 6],
}

fn widths(available: Pixels, rem: Pixels) -> [Pixels; 6] {
    let fixed = rem * 24.75;
    let flexible = (available - fixed).max(rem * 28.75);
    let name = flexible * (220. / 460.);
    [
        name,
        rem * 6.,
        flexible - name,
        rem * 6.5,
        rem * 5.,
        rem * 7.25,
    ]
}

impl Downloads {
    pub(super) fn new(window: &Window, shell: WeakEntity<Shell>) -> Self {
        Self {
            list: TaskList::default(),
            shell,
            loaded: false,
            failed: false,
            widths: widths(window.viewport_size().width, window.rem_size()),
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
        let id = row.id();
        let item = |label: &'static str, action: RowAction| {
            let shell = self.shell.clone();
            PopupMenuItem::new(label)
                .disabled(!action.enabled(row))
                .on_click(move |_, w, cx| {
                    let shell = shell.clone();
                    // Let the menu return focus before opening a confirmation dialog.
                    w.defer(cx, move |w, cx| {
                        let _ = shell.update(cx, |this, cx| this.run_row_action(id, action, w, cx));
                    });
                })
        };
        use RowAction::*;
        menu.item(item(t::PAUSE, Pause).icon(Icon::new(Glyph::Pause)))
            .item(item(resume_label(row), Resume).icon(Icon::new(Glyph::Play)))
            .when(row.can_retry_now(), |m| {
                m.item(item(t::RETRY_NOW, Retry).icon(Icon::new(Glyph::RotateCw)))
            })
            .separator()
            .item(item(t::OPEN_FILE, Open).icon(Icon::new(Glyph::File)))
            .item(item(t::REVEAL, Reveal))
            .item(item(t::COPY_URL, Copy))
            .item(item(t::DETAILS, Details))
            .separator()
            .item(
                item(t::REMOVE, Remove)
                    .icon(Icon::new(Glyph::Trash))
                    .danger(),
            )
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
            0 => col.fixed_left(),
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
        div()
            .w_full()
            .text_color(cx.theme().foreground)
            .child(t::COLUMNS[index].1)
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
        let text = |value: String| div().w_full().truncate().child(value).into_any_element();
        let id = row.id();
        match column {
            0 => h_flex()
                .gap_2()
                .overflow_hidden()
                .w_full()
                .child(Icon::new(Glyph::File).small())
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(row.name().to_owned()),
                )
                .child(
                    Button::new(("task-details", id as u64))
                        .ghost()
                        .small()
                        .icon(Icon::new(Glyph::CircleAlert))
                        .tooltip(t::DETAIL_HINT)
                        .accessibility_label(format!("{} · {}", t::DETAILS, row.name()))
                        .on_click({
                            let shell = self.shell.clone();
                            move |_, w, cx| {
                                cx.stop_propagation();
                                let _ = shell.update(cx, |this, cx| this.open_details(id, w, cx));
                            }
                        }),
                )
                .into_any_element(),
            1 => text(
                row.total()
                    .map(list::bytes)
                    .unwrap_or_else(|| t::UNKNOWN.into()),
            ),
            2 => {
                let percent = row.percent();
                let done = percent
                    .map(|value| format!("{}%", value.floor() as u32))
                    .unwrap_or_else(|| list::bytes(row.downloaded()));
                h_flex()
                    .gap_2()
                    .w_full()
                    .child(
                        div().flex_1().child(
                            Progress::new(("progress", row.id() as u64))
                                .loading(percent.is_none() && row.state() == TaskState::Downloading)
                                .color(if row.error().is_some() {
                                    cx.theme().danger
                                } else {
                                    cx.theme().chart_2
                                })
                                .value(percent.unwrap_or_default() as f32),
                        ),
                    )
                    .child(done)
                    .into_any_element()
            }
            3 => text(if row.speed() > 0 {
                list::rate(row.speed())
            } else {
                t::UNKNOWN.into()
            }),
            4 => text(list::eta(row)),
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
                    .gap_1()
                    .when(row.state() == Downloading, |v| {
                        v.text_color(cx.theme().chart_2)
                    })
                    .when(
                        row.error().is_some() || row.local() != rainfall_app::LocalFile::Normal,
                        |v| v.text_color(cx.theme().danger),
                    )
                    .child(Icon::new(icon).small())
                    .child(self.list.status(i).unwrap_or_default())
                    .into_any_element()
            }
        }
    }
    fn render_empty(
        &mut self,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        if !self.loaded {
            return h_flex()
                .size_full()
                .justify_center()
                .child(if self.failed {
                    t::NO_DATABASE
                } else {
                    t::LOADING
                })
                .into_any_element();
        }
        let empty = self.list.query.is_empty();
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap_3()
            .pb_10()
            .text_color(cx.theme().muted_foreground)
            .child(Icon::new(if empty { Glyph::Inbox } else { Glyph::Search }).size_8())
            .child(div().max_w_96().truncate().child(if empty {
                t::EMPTY.to_owned()
            } else {
                t::no_match(&self.list.query)
            }))
            .child(if empty {
                new_button("empty-new")
            } else {
                Button::new("clear")
                    .outline()
                    .label(t::CLEAR)
                    .on_click(|_, w, cx| w.dispatch_action(Box::new(ClearSearch), cx))
            })
            .into_any_element()
    }
}

fn new_button(id: &'static str) -> Button {
    Button::new(id)
        .icon(Icon::new(Glyph::Plus))
        .label(t::NEW)
        .tooltip(t::NEW_HINT)
        .on_click(|_, w, cx| w.dispatch_action(Box::new(NewDownload), cx))
}

fn overview(summary: (usize, usize, i64), cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let series = cx.global::<traffic::History>().recent();
    let metrics = [
        (theme.cyan, t::ACTIVE, summary.0.to_string()),
        (theme.yellow, t::QUEUED, summary.1.to_string()),
        (theme.chart_2, t::SPEED, list::rate(summary.2)),
        (
            theme.green,
            t::LIMIT,
            cx.global::<pages::Limits>().rate().into(),
        ),
    ];
    h_flex()
        .mx_4()
        .my_2()
        .flex_none()
        .items_stretch()
        .border_1()
        .border_color(theme.border)
        .rounded_lg()
        .bg(theme.group_box)
        .children(metrics.map(|(color, label, value)| {
            let speed = label == t::SPEED;
            let plot = speed && series.has_data();
            v_flex()
                .flex_1()
                .min_w_0()
                .when(speed, |v| v.flex_grow(2.))
                .when(label != t::ACTIVE, |v| {
                    v.border_l_1().border_color(theme.border)
                })
                .gap_1()
                .px_4()
                .py_2()
                .child(
                    h_flex()
                        .gap_2()
                        .text_color(theme.muted_foreground)
                        .text_xs()
                        .child(div().size_1p5().flex_none().rounded_full().bg(color))
                        .child(label)
                        .when(plot, |v| v.child(div().flex_1()).child(t::RECENT)),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .h_8()
                        .child(
                            div()
                                .flex_none()
                                .text_2xl()
                                .when(speed, |v| v.min_w(rems(9.)))
                                .child(value),
                        )
                        .when(plot, |v| {
                            v.child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .overflow_hidden()
                                    .child(series.graph(true, cx)),
                            )
                        }),
                )
        }))
}

impl Shell {
    pub(super) fn resize(&mut self, w: &Window, cx: &mut Context<Self>) {
        let available = w.viewport_size().width;
        self.table.update(cx, |table, cx| {
            table.delegate_mut().widths = widths(available, w.rem_size());
            table.refresh(cx);
            cx.notify();
        });
        cx.notify();
    }

    pub(super) fn download_controls(&self, cx: &Context<Self>) -> impl IntoElement {
        let selected = self.selected(cx);
        h_flex()
            .gap_1()
            .child(new_button("new").small().disabled(!self.ready))
            .child(
                Button::new("pause")
                    .ghost()
                    .small()
                    .icon(Icon::new(Glyph::Pause))
                    .label(t::PAUSE)
                    .tooltip(t::CONTROLS)
                    .disabled(!self.ready || !selected.as_ref().is_some_and(Row::can_pause))
                    .on_click(cx.listener(|this, _, w, cx| this.command(true, w, cx))),
            )
            .child(
                Button::new("resume")
                    .ghost()
                    .small()
                    .icon(Icon::new(Glyph::Play))
                    .label(selected.as_ref().map_or(t::RESUME, resume_label))
                    .tooltip(t::CONTROLS)
                    .disabled(!self.ready || !selected.as_ref().is_some_and(Row::can_resume))
                    .on_click(cx.listener(|this, _, w, cx| this.command(false, w, cx))),
            )
            .child(
                Button::new("remove")
                    .ghost()
                    .small()
                    .icon(Icon::new(Glyph::Trash))
                    .label(t::REMOVE)
                    .disabled(!self.ready || !selected.as_ref().is_some_and(Row::can_remove))
                    .on_click(cx.listener(|this, _, w, cx| this.remove_record(w, cx))),
            )
    }

    pub(super) fn downloads(&self, w: &Window, cx: &Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let selected = self.selected(cx);
        let summary = self.table.read(cx).delegate().list.summary();
        let muted = cx.theme().muted_foreground;
        let show = self
            .pages
            .show_overview(w.viewport_size().height / w.rem_size());
        v_flex()
            .flex_1()
            .min_h_0()
            .when_some(selected.as_ref().and_then(Row::error), |v, e| {
                v.child(
                    div()
                        .px_4()
                        .text_color(cx.theme().danger)
                        .child(t::failure(e)),
                )
            })
            .when(
                selected
                    .as_ref()
                    .is_some_and(|r| r.state() == TaskState::Downloading && !r.resumable()),
                |v| v.child(div().px_4().text_color(muted).child(t::NON_RESUMABLE)),
            )
            .when(show, |view| view.child(overview(summary, cx)))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .border_t_1()
                    .border_color(border)
                    .child(
                        div().flex_1().min_w_0().h_full().child(
                            DataTable::new(&self.table)
                                .accessibility_label(t::DOWNLOADS)
                                .with_size(w.rem_size() * self.pages.row_height())
                                .stripe(false)
                                .bordered(false)
                                .fixed_cols_border(false),
                        ),
                    ),
            )
    }
}

fn detail_percent(percent: f64) -> String {
    format!("{:.1}%", (percent * 10.).floor() / 10.)
}

fn detail_field(label: &'static str, value: String, cx: &App) -> impl IntoElement {
    h_flex()
        .w_full()
        .gap_3()
        .items_start()
        .child(
            div()
                .w_20()
                .flex_none()
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(div().flex_1().min_w_0().child(value))
}

impl Shell {
    pub(super) fn show_details(&mut self, _: &Details, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(row) = self.selected(cx) {
            self.open_details(row.id(), w, cx);
        }
    }

    fn open_details(&mut self, id: i64, w: &mut Window, cx: &mut Context<Self>) {
        if self.pages.current != 0
            || w.has_active_dialog(cx)
            || self.table.read(cx).delegate().list.position(id).is_none()
        {
            return;
        }
        self.table.update(cx, |table, cx| {
            select(table, Some(id), cx);
            table.focus_handle(cx).focus(w, cx);
        });
        let table = self.table.clone();
        let shell = cx.weak_entity();
        w.open_dialog(cx, move |dialog, w, cx| {
            let dialog = dialog.title(t::DETAILS).w(w.rem_size() * 34.);
            let Some(row) = table.read(cx).delegate().list.by_id(id) else {
                return dialog.child(t::GONE);
            };
            let progress = row.percent();
            let total = row
                .total()
                .map(list::bytes)
                .unwrap_or_else(|| t::UNKNOWN.into());
            let speed = if row.speed() > 0 {
                list::rate(row.speed())
            } else {
                t::UNKNOWN.into()
            };
            let muted = cx.theme().muted_foreground;
            let status = t::status(row);
            let path = row
                .path()
                .strip_prefix(r"\\?\")
                .unwrap_or(row.path())
                .to_owned();
            let url = row.url().to_owned();
            let current = row.clone();
            let reveal = row.clone();
            let shell = shell.clone();
            dialog
                .child(
                    v_flex()
                        .gap_3()
                        .text_sm()
                        .child(
                            div()
                                .text_lg()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(row.name().to_owned()),
                        )
                        .child(
                            v_flex()
                                .gap_2()
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .child(status)
                                        .when_some(progress, |v, p| v.child(detail_percent(p))),
                                )
                                .child(
                                    Progress::new(("detail-progress", id as u64))
                                        .loading(
                                            progress.is_none()
                                                && row.state() == TaskState::Downloading,
                                        )
                                        .value(progress.unwrap_or_default() as f32),
                                ),
                        )
                        .child(
                            v_flex()
                                .gap_2()
                                .child(detail_field(
                                    t::TRANSFERRED,
                                    format!("{} / {total}", list::bytes(row.downloaded())),
                                    cx,
                                ))
                                .child(detail_field(t::CURRENT_RATE, speed, cx))
                                .child(detail_field(t::REMAINING, list::eta(row), cx)),
                        )
                        .child(
                            div()
                                .border_t_1()
                                .border_color(cx.theme().border)
                                .pt_3()
                                .child(detail_field(t::LOCATION, path, cx)),
                        )
                        .when_some(row.error(), |v, code| {
                            v.child(div().text_color(cx.theme().danger).child(t::failure(code)))
                        })
                        .when(
                            row.state() == TaskState::Downloading && !row.resumable(),
                            |v| v.child(div().text_color(muted).child(t::NON_RESUMABLE)),
                        ),
                )
                .footer(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .child(
                            Button::new("copy-address")
                                .ghost()
                                .label(t::COPY_URL)
                                .on_click(move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(url.clone()))
                                }),
                        )
                        .child(div().flex_1())
                        .when(row.target().is_some(), |v| {
                            v.child(
                                Button::new("reveal-file")
                                    .outline()
                                    .label(t::REVEAL)
                                    .on_click(move |_, _, cx| open(&reveal, true, cx)),
                            )
                        })
                        .when(row.can_open(), |v| {
                            v.child(
                                Button::new("open-file")
                                    .outline()
                                    .label(t::OPEN_FILE)
                                    .on_click(move |_, _, cx| open(&current, false, cx)),
                            )
                        })
                        .when(row.can_retry_now(), |v| {
                            v.child(
                                Button::new("retry-now")
                                    .outline()
                                    .label(t::RETRY_NOW)
                                    .on_click(move |_, w, cx| {
                                        let _ = shell.update(cx, |this, cx| {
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
                                                w.close_dialog(cx);
                                                cx.notify();
                                            }
                                        });
                                    }),
                            )
                        })
                        .child(
                            Button::new("close-details")
                                .label(t::CLOSE)
                                .on_click(|_, w, cx| w.close_dialog(cx)),
                        ),
                )
        });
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

fn resume_label(row: &Row) -> &'static str {
    if row.can_resume() && row.needs_restart() {
        t::RESTART
    } else {
        t::RESUME
    }
}

#[derive(Clone, Copy)]
enum RowAction {
    Pause,
    Resume,
    Retry,
    Open,
    Reveal,
    Copy,
    Details,
    Remove,
}

impl RowAction {
    fn enabled(self, row: &Row) -> bool {
        match self {
            Self::Pause => row.can_pause(),
            Self::Resume => row.can_resume(),
            Self::Retry => row.can_retry_now(),
            Self::Open => row.can_open(),
            Self::Reveal => row.target().is_some(),
            Self::Copy => !row.url().is_empty(),
            Self::Details => true,
            Self::Remove => row.can_remove(),
        }
    }
}

impl Shell {
    fn run_row_action(
        &mut self,
        id: i64,
        action: RowAction,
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
            .filter(|r| action.enabled(r))
            .cloned()
        else {
            return;
        };
        self.table.update(cx, |table, cx| {
            select(table, Some(id), cx);
            table.focus_handle(cx).focus(w, cx);
        });
        match action {
            RowAction::Pause => self.command(true, w, cx),
            RowAction::Resume => self.command(false, w, cx),
            RowAction::Retry => self.fault = self.controller.resume(id, false).err(),
            RowAction::Open => open(&row, false, cx),
            RowAction::Reveal => open(&row, true, cx),
            RowAction::Copy => {
                cx.write_to_clipboard(ClipboardItem::new_string(row.url().to_owned()))
            }
            RowAction::Details => self.open_details(id, w, cx),
            RowAction::Remove => self.remove_record(w, cx),
        }
        cx.notify();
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
        w.open_alert_dialog(cx, move |alert, _, _| {
            let weak = weak.clone();
            let id = row.id();
            let delete = choice.get();
            let option = choice.clone();
            let confirmed = row.clone();
            let description = if delete {
                t::DELETE_INFO
            } else if row.target().is_some() && !row.can_delete_file() {
                t::ONLY_RECORD
            } else {
                t::KEEP_FILE
            };
            alert
                .title(t::remove_title(row.name()))
                .description(v_flex().gap_3().child(description).when(
                    row.can_delete_file(),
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
                })
        });
    }

    pub(super) fn focus_downloads(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if w.has_active_dialog(cx) {
            return;
        }
        self.pages.current = 0;
        self.table.update(cx, |table, cx| {
            if table.selected_row().is_none() && table.delegate().list.count() > 0 {
                table.set_selected_row(0, cx);
                table.scroll_to_row(0, cx);
            }
            table.focus_handle(cx).focus(w, cx);
        });
        cx.notify();
    }

    pub(super) fn batch(&mut self, pause: bool, w: &mut Window, cx: &mut Context<Self>) {
        if !self.ready || self.pages.current != 0 || w.has_active_dialog(cx) {
            return;
        }
        let list = &self.table.read(cx).delegate().list;
        for row in (0..list.count()).filter_map(|i| list.row(i)) {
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
        let mut id = self.selected(cx).map(|r| r.id());
        let mut created = false;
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
            }
            _ => {}
        }
        self.table.update(cx, |table, cx| {
            table.delegate_mut().loaded = true;
            if created {
                table.delegate_mut().list.filter(String::new())
            }
            table.delegate_mut().list.apply(event);
            select(table, id, cx);
            if created && let Some(index) = table.selected_row() {
                table.scroll_to_row(index, cx)
            }
            cx.notify();
        });
        cx.notify();
    }

    pub(super) fn toggle(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.command(
            self.selected(cx).as_ref().is_some_and(Row::can_pause),
            w,
            cx,
        )
    }

    fn command(&mut self, pause: bool, w: &mut Window, cx: &mut Context<Self>) {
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
                w.open_alert_dialog(cx, move |alert, _, _| {
                    let weak = weak.clone();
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
                        })
                });
            } else {
                self.fault = self.controller.resume(id, false).err();
            }
        }
        cx.notify();
    }
}

pub(super) fn open(row: &Row, reveal: bool, cx: &App) {
    if let Some(path) = row.target() {
        if reveal {
            cx.reveal_path(path)
        } else if row.can_open() {
            cx.open_with_system(path)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{detail_percent, widths};
    #[test]
    fn detail_does_not_round_unfinished_download_to_complete() {
        assert_eq!(detail_percent(99.999), "99.9%");
        assert_eq!(detail_percent(100.), "100.0%");
    }
    use gpui_kit::px;
    #[test]
    fn fixed_columns_survive_narrow_layout() {
        let narrow = widths(px(580.), px(16.));
        let wide = widths(px(1120.), px(16.));
        assert_eq!(narrow[0], px(220.));
        assert_eq!(narrow[2], px(240.));
        assert_eq!(narrow[3], wide[3]);
        assert_eq!(wide.into_iter().sum::<gpui_kit::Pixels>(), px(1120.));
    }
}
