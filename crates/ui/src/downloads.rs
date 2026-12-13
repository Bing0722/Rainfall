use super::*;

pub(super) struct Downloads {
    pub(super) query: SharedString,
    widths: [Pixels; 6],
}

const PANEL_REMS: f32 = 20.;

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
            query: SharedString::default(),
            widths: widths(window.viewport_size().width, window.rem_size()),
        }
    }
}

impl TableDelegate for Downloads {
    fn columns_count(&self, _: &App) -> usize {
        t::COLUMNS.len()
    }
    fn rows_count(&self, _: &App) -> usize {
        0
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
        _: usize,
        _: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        div()
    }
    fn render_empty(
        &mut self,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let empty = self.query.trim().is_empty();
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
                t::no_match(self.query.trim())
            }))
            .child(if empty {
                new_button("empty-new")
            } else {
                Button::new("clear")
                    .outline()
                    .label(t::CLEAR)
                    .on_click(|_, w, cx| w.dispatch_action(Box::new(ClearSearch), cx))
            })
    }
}

fn new_button(id: &'static str) -> Button {
    Button::new(id)
        .icon(Icon::new(Glyph::Plus))
        .label(t::NEW)
        .tooltip(t::NEW_HINT)
        .on_click(|_, w, cx| w.dispatch_action(Box::new(NewDownload), cx))
}

fn metrics() -> [(Glyph, &'static str, &'static str); 4] {
    [
        (Glyph::ArrowDownToLine, t::ACTIVE, "0"),
        (Glyph::ListOrdered, t::QUEUED, "0"),
        (Glyph::Activity, t::SPEED, "0 B/s"),
        (Glyph::Gauge, t::LIMIT, t::UNLIMITED),
    ]
}

impl Shell {
    pub(super) fn resize(&mut self, w: &Window, cx: &mut Context<Self>) {
        let available = w.viewport_size().width
            - if self.details {
                w.rem_size() * PANEL_REMS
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
                    .child(new_button("new").small())
                    .children(
                        [
                            ("pause", Glyph::Pause, t::PAUSE),
                            ("resume", Glyph::Play, t::RESUME),
                            ("remove", Glyph::Trash, t::REMOVE),
                        ]
                        .map(|(id, icon, label)| {
                            Button::new(id)
                                .ghost()
                                .small()
                                .icon(Icon::new(icon))
                                .label(label)
                                .disabled(true)
                        }),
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
            .when(show, |view| {
                view.child(h_flex().px_4().py_3().gap_3().children(metrics().map(
                    |(icon, label, value)| {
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
                    },
                )))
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
                                .w(rems(PANEL_REMS))
                                .h_full()
                                .p_4()
                                .gap_4()
                                .border_l_1()
                                .border_color(border)
                                .bg(cx.theme().sidebar)
                                .child(div().font_weight(FontWeight::SEMIBOLD).child(t::LOCAL))
                                .children(metrics().map(|(_, label, value)| {
                                    h_flex()
                                        .justify_between()
                                        .child(div().text_color(muted).child(label))
                                        .child(value)
                                })),
                        )
                    }),
            )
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
