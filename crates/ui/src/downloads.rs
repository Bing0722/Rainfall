use super::*;
use component::progress::Progress;

pub(super) struct Downloads {
    pub(super) list: TaskList,
    loaded: bool,
    failed: bool,
    widths: [Pixels; 6],
}

fn panel_width(w: &Window) -> Pixels {
    // Keep the six columns visible before shrinking the panel to its minimum.
    let rem = w.rem_size();
    (w.viewport_size().width - rem * 53.5).clamp(rem * 12.5, rem * 20.)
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
    pub(super) fn new(window: &Window) -> Self {
        Self {
            list: TaskList::default(),
            loaded: false,
            failed: false,
            widths: widths(window.viewport_size().width, window.rem_size()),
        }
    }
}

impl TableDelegate for Downloads {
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
        match column {
            0 => h_flex()
                .gap_2()
                .overflow_hidden()
                .child(Icon::new(Glyph::File).small())
                .child(div().truncate().child(row.name().to_owned()))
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
                                    cx.theme().primary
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
                    .when(row.error().is_some(), |v| v.text_color(cx.theme().danger))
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

fn metrics(summary: (usize, usize, i64), cx: &App) -> [(Glyph, &'static str, String); 4] {
    [
        (Glyph::ArrowDownToLine, t::ACTIVE, summary.0.to_string()),
        (Glyph::ListOrdered, t::QUEUED, summary.1.to_string()),
        (Glyph::Activity, t::SPEED, list::rate(summary.2)),
        (
            Glyph::Gauge,
            t::LIMIT,
            cx.global::<pages::Limits>().rate().into(),
        ),
    ]
}

impl Shell {
    pub(super) fn resize(&mut self, w: &Window, cx: &mut Context<Self>) {
        let available = w.viewport_size().width
            - if self.details {
                panel_width(w)
            } else {
                Pixels::ZERO
            };
        self.table.update(cx, |table, cx| {
            table.delegate_mut().widths = widths(available, w.rem_size());
            table.refresh(cx);
            cx.notify();
        });
        cx.notify();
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
            .child(
                h_flex()
                    .h_10()
                    .mt_2()
                    .px_4()
                    .gap_2()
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
                            .label(
                                if selected
                                    .as_ref()
                                    .is_some_and(|r| r.can_resume() && r.needs_restart())
                                {
                                    t::RESTART
                                } else {
                                    t::RESUME
                                },
                            )
                            .tooltip(t::CONTROLS)
                            .disabled(
                                !self.ready || !selected.as_ref().is_some_and(Row::can_resume),
                            )
                            .on_click(cx.listener(|this, _, w, cx| this.command(false, w, cx))),
                    )
                    .child(
                        Button::new("remove")
                            .ghost()
                            .small()
                            .label(t::REMOVE)
                            .disabled(
                                !self.ready || !selected.as_ref().is_some_and(Row::can_remove),
                            )
                            .on_click(cx.listener(|this, _, w, cx| this.remove_record(w, cx))),
                    )
                    .child(div().flex_1())
                    .child(
                        Button::new("details")
                            .ghost()
                            .small()
                            .tooltip(t::DETAILS)
                            .accessibility_label(t::DETAILS)
                            .icon(Icon::new(if self.details {
                                Glyph::PanelRightClose
                            } else {
                                Glyph::PanelRightOpen
                            }))
                            .on_click(|_, w, cx| w.dispatch_action(Box::new(Details), cx)),
                    ),
            )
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
            .when(show, |view| {
                view.child(
                    h_flex()
                        .px_4()
                        .py_3()
                        .gap_3()
                        .children(metrics(summary, cx).map(|(icon, label, value)| {
                            v_flex()
                                .flex_1()
                                .gap_1()
                                .px_4()
                                .py_3()
                                .border_1()
                                .border_color(border)
                                .rounded_lg()
                                .bg(cx.theme().group_box)
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .text_color(muted)
                                        .text_xs()
                                        .child(Icon::new(icon).small())
                                        .child(label),
                                )
                                .child(
                                    div()
                                        .text_xl()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(value),
                                )
                        })),
                )
            })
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
                    )
                    .when(self.details, |view| {
                        view.child(
                            v_flex()
                                .id("details-body")
                                .overflow_y_scroll()
                                .w(panel_width(w))
                                .h_full()
                                .p_4()
                                .gap_4()
                                .border_l_1()
                                .border_color(border)
                                .bg(cx.theme().sidebar)
                                .when_some(selected.clone(), |v, row| {
                                    v.child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(row.name().to_owned()),
                                    )
                                    .child(t::state(row.state()))
                                    .when(row.can_retry_now(), |v| {
                                        v.child(
                                            Button::new("retry-now")
                                                .outline()
                                                .label(t::RETRY_NOW)
                                                .on_click(|_, w, cx| {
                                                    w.dispatch_action(Box::new(RetryNow), cx)
                                                }),
                                        )
                                    })
                                    .when(row.can_open(), |v| {
                                        v.child(
                                            Button::new("open-file")
                                                .outline()
                                                .label(t::OPEN_FILE)
                                                .on_click(|_, w, cx| {
                                                    w.dispatch_action(Box::new(OpenFile), cx)
                                                }),
                                        )
                                    })
                                    .when(row.target().is_some(), |v| {
                                        v.child(
                                            Button::new("reveal-file")
                                                .outline()
                                                .label(t::REVEAL)
                                                .on_click(|_, w, cx| {
                                                    w.dispatch_action(Box::new(RevealFile), cx)
                                                }),
                                        )
                                    })
                                    .child(list::bytes(row.downloaded()))
                                    .child(
                                        div().text_color(muted).child(
                                            row.path()
                                                .strip_prefix(r"\\?\")
                                                .unwrap_or(row.path())
                                                .to_owned(),
                                        ),
                                    )
                                    .when_some(
                                        row.error(),
                                        |v, code| {
                                            v.child(
                                                div()
                                                    .text_color(cx.theme().danger)
                                                    .child(t::failure(code)),
                                            )
                                        },
                                    )
                                })
                                .when(selected.is_none(), |v| {
                                    v.child(div().font_weight(FontWeight::SEMIBOLD).child(t::LOCAL))
                                        .children(metrics(summary, cx).map(|(_, label, value)| {
                                            h_flex()
                                                .justify_between()
                                                .child(div().text_color(muted).child(label))
                                                .child(value)
                                        }))
                                }),
                        )
                    }),
            )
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
    pub(super) fn remove_record(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.ready || self.pages.current != 0 || w.has_active_dialog(cx) {
            return;
        }
        let Some(row) = self.selected(cx).filter(Row::can_remove) else {
            return;
        };
        let weak = cx.weak_entity();
        w.open_alert_dialog(cx, move |alert, _, _| {
            let weak = weak.clone();
            let id = row.id();
            alert
                .title(t::remove_title(row.name()))
                .description(t::KEEP_FILE)
                .confirm()
                .ok_text(t::REMOVE)
                .cancel_text(t::CANCEL)
                .on_ok(move |_, _, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        if this
                            .selected(cx)
                            .is_some_and(|r| r.id() == id && r.can_remove())
                        {
                            this.fault = this.controller.remove(id).err();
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
    use super::widths;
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
