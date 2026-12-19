use super::*;
use component::checkbox::Checkbox;
use std::{cell::Cell, rc::Rc};

#[derive(Clone)]
pub(super) struct Draft {
    table: Entity<TableState<downloads::Downloads>>,
    repeat: Rc<Cell<bool>>,
    url: Entity<InputState>,
    controller: Controller,
    priority: Rc<Cell<usize>>,
    immediate: Rc<Cell<bool>>,
    route_override: Rc<Cell<RouteOverride>>,
    pending: Rc<Cell<bool>>,
    error: Rc<Cell<Option<Fault>>>,
    directory: Entity<InputState>,
    name: Entity<InputState>,
}

impl Draft {
    pub(super) fn new(
        w: &mut Window,
        cx: &mut Context<Shell>,
        controller: Controller,
        table: Entity<TableState<downloads::Downloads>>,
    ) -> Self {
        let mut input = |placeholder: &'static str| {
            cx.new(|cx| InputState::new(w, cx).placeholder(placeholder))
        };
        let fields = Self {
            table,
            repeat: Rc::default(),
            url: input("https://"),
            directory: input(t::DEFAULT_DIR),
            name: input(t::AUTO_NAME),
            controller,
            priority: Rc::new(Cell::new(1)),
            immediate: Rc::new(Cell::new(true)),
            route_override: Rc::new(Cell::new(RouteOverride::Auto)),
            pending: Rc::default(),
            error: Rc::default(),
        };
        for input in [&fields.url, &fields.directory, &fields.name] {
            cx.subscribe_in(input, w, |this, _, event: &InputEvent, w, cx| {
                if matches!(event, InputEvent::PressEnter { .. })
                    && w.has_active_dialog(cx)
                    && has_http_host(&this.draft.url.read(cx).value())
                {
                    this.draft.submit(w, cx)
                }
                if matches!(event, InputEvent::Change) {
                    this.draft.repeat.set(false);
                    this.draft.error.set(None);
                    w.refresh();
                }
            })
            .detach();
        }
        fields
    }

    pub(super) fn finish(&self, fault: Option<Fault>, w: &mut Window, cx: &mut App) {
        if !self.pending.replace(false) {
            return;
        }
        self.error.set(fault);
        if fault.is_none() {
            w.close_dialog(cx);
            self.priority.set(1);
            self.route_override.set(RouteOverride::Auto);
            for input in [&self.url, &self.name, &self.directory] {
                input.update(cx, |s, cx| s.set_value("", w, cx));
            }
        }
        w.refresh();
    }

    fn submit(&self, w: &mut Window, cx: &mut App) {
        if (!self.repeat.get()
            && self
                .table
                .read(cx)
                .delegate()
                .list
                .contains_url(&self.url.read(cx).value()))
            || self.pending.replace(true)
        {
            return;
        }
        let result = self.controller.create_configured(
            &self.url.read(cx).value(),
            &self.directory.read(cx).value(),
            &self.name.read(cx).value(),
            self.immediate.get(),
            self.route_override.get(),
            t::PRIORITY_VALUES[self.priority.get()],
        );
        if let Err(e) = result {
            self.pending.set(false);
            self.error.set(Some(e));
        }
        w.refresh();
    }

    pub(super) fn open_prefilled(
        &self,
        url: &str,
        route: RouteOverride,
        w: &mut Window,
        cx: &mut App,
    ) {
        self.url.update(cx, |s, cx| s.set_value(url, w, cx));
        self.route_override.set(route);
        self.error.set(None);
        self.open(w, cx);
    }

    pub(super) fn open(&self, w: &mut Window, cx: &mut App) {
        if w.has_active_dialog(cx) {
            return;
        }
        self.repeat.set(false);
        let path = self.controller.downloads();
        self.directory.update(cx, |input, cx| {
            input.set_placeholder(
                if self.controller.preferences().classify {
                    t::AUTO_DIRECTORY.to_owned()
                } else if path.is_empty() {
                    t::DEFAULT_DIR.to_owned()
                } else {
                    path
                },
                w,
                cx,
            )
        });
        let fields = self.clone();
        let first = Cell::new(true);
        w.open_dialog(cx, move |dialog, w, cx| {
            if first.replace(false) {
                fields.url.focus_handle(cx).focus(w, cx);
            }
            let url = fields.url.read(cx).value();
            let duplicate = fields.table.read(cx).delegate().list.contains_url(&url);
            let repeat = fields.repeat.clone();
            let pending = fields.pending.get();
            let submit = fields.clone();
            let priority = fields.priority.clone();
            let immediate = fields.immediate.clone();
            let route_cell = fields.route_override.clone();
            let route_mode = route_cell.get();
            let route_preview = has_http_host(&url)
                .then(|| fields.controller.preview_route(&url, route_mode))
                .flatten();
            let muted = cx.theme().muted_foreground;
            kit::apply_overlay_surface(
                dialog
                    .close_button(!pending)
                    .keyboard(!pending)
                    .overlay_closable(!pending)
                    .title(t::NEW_TITLE)
                    .w(w.rem_size() * 36.),
                cx,
            )
            .child(
                v_flex()
                    .gap_4()
                    .child(field(t::URL, &fields.url, pending, cx).when(
                        !url.is_empty() && !has_http_host(&url),
                        |view| {
                            view.child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().danger)
                                    .child(t::INVALID_URL),
                            )
                        },
                    ))
                    .when(duplicate, |body| {
                        body.child(
                            Checkbox::new("allow-duplicate")
                                .label(t::DUPLICATE)
                                .checked(repeat.get())
                                .disabled(pending)
                                .on_change(move |checked, w, _| {
                                    repeat.set(*checked);
                                    w.refresh()
                                }),
                        )
                    })
                    .child(field(t::SAVE, &fields.directory, pending, cx).when(
                        fields.directory.read(cx).value().trim().is_empty() && has_http_host(&url),
                        |view| {
                            let path = fields.controller.destination(
                                &url,
                                "",
                                &fields.name.read(cx).value(),
                            );
                            view.when(fields.controller.preferences().classify, |view| {
                                view.child(
                                    div().text_xs().text_color(cx.theme().primary).child(path),
                                )
                            })
                        },
                    ))
                    .child(field(t::NAME, &fields.name, pending, cx))
                    .child(
                        v_flex()
                            .gap_2()
                            .child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(cx.theme().secondary_foreground)
                                            .child(t::ROUTE_LABEL),
                                    )
                                    .child(
                                        TabBar::new("draft-route-override")
                                            .segmented()
                                            .small()
                                            .children(t::ROUTE_OVERRIDE_SHORT)
                                            .selected_index(route_mode.index())
                                            .on_click(move |ix: &usize, w, _| {
                                                if !pending {
                                                    route_cell.set(RouteOverride::from_index(*ix));
                                                    w.refresh();
                                                }
                                            }),
                                    ),
                            )
                            .child(if let Some(trace) = route_preview {
                                let reason = trace.reason.clone();
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(
                                        kit::RouteBadge::new("draft-route-preview", trace)
                                            .origin_url(url.clone())
                                            .override_mode(route_mode)
                                            .predicted(true)
                                            .compact(false),
                                    )
                                    .when(!reason.is_empty(), |row| {
                                        row.child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_xs()
                                                .text_color(muted)
                                                .truncate()
                                                .child(reason),
                                        )
                                    })
                                    .into_any_element()
                            } else {
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(t::ROUTE_PREVIEW_EMPTY)
                                    .into_any_element()
                            }),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .text_xs()
                            .child(t::PRIORITY)
                            .child(
                                TabBar::new("draft-priority")
                                    .segmented()
                                    .small()
                                    .children(t::PRIORITIES)
                                    .selected_index(priority.get())
                                    .on_click(move |ix: &usize, w, _| {
                                        if !pending {
                                            priority.set(*ix);
                                            w.refresh()
                                        }
                                    }),
                            ),
                    )
                    .child(
                        Checkbox::new("immediate")
                            .label(t::IMMEDIATE)
                            .checked(immediate.get())
                            .disabled(pending)
                            .on_change(move |checked, w, _| {
                                immediate.set(*checked);
                                w.refresh()
                            }),
                    )
                    .when_some(fields.error.get(), |v, e| {
                        v.child(kit::StatusBanner::new(
                            kit::Tone::Danger,
                            Glyph::CircleAlert,
                            t::fault(e),
                        ))
                    }),
            )
            .footer(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("close")
                            .outline()
                            .disabled(pending)
                            .label(t::CLOSE)
                            .on_click(|_, w, cx| w.close_dialog(cx)),
                    )
                    .child(
                        Button::new("start")
                            .primary()
                            .loading(pending)
                            .disabled(
                                pending
                                    || (duplicate && !fields.repeat.get())
                                    || !has_http_host(&url),
                            )
                            .label(if fields.immediate.get() {
                                t::START
                            } else {
                                t::ADD
                            })
                            .on_click(move |_, w, cx| submit.submit(w, cx)),
                    ),
            )
        });
    }
}

pub(super) fn field(
    label: &'static str,
    input: &Entity<InputState>,
    pending: bool,
    cx: &App,
) -> Div {
    v_flex()
        .gap_1p5()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().secondary_foreground)
                .child(label),
        )
        .child(kit::styled_input(Input::new(input).disabled(pending), cx))
}

// Only an editing hint. The engine parses the URL before any request.
fn has_http_host(value: &str) -> bool {
    let Some((scheme, rest)) = value.trim().split_once("://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    (scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
        && !host.is_empty()
        && !host.starts_with(':')
        && !host.contains('@')
        && !host.contains(char::is_whitespace)
}

#[cfg(test)]
mod tests {
    #[test]
    fn detects_missing_host_and_wrong_scheme() {
        for url in [
            "https://",
            "https:///file",
            "file:///test",
            "http://:80",
            "https://a b",
        ] {
            assert!(!super::has_http_host(url));
        }
        assert!(super::has_http_host("HTTPS://example.org/a b"));
    }
}
