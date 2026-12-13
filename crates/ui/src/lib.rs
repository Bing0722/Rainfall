//! Desktop views and interaction.
mod copy;
mod downloads;
mod draft;
mod list;
mod pages;
pub use list::TaskList;
use rainfall_app::{Controller, Fault, Feed, Row, TaskState, Update};

use copy as t;
use gpui_kit::{
    assets::IconName as Glyph,
    component::{
        ActiveTheme, Disableable, Icon, Sizable, TitleBar, WindowExt,
        button::{Button, ButtonVariants},
        h_flex,
        input::{Input, InputEvent, InputState},
        tab::TabBar,
        table::{Column, DataTable, TableDelegate, TableEvent, TableState},
        v_flex,
    },
    prelude::FluentBuilder,
    *,
};

gpui_kit::actions!(
    rainfall,
    [
        NewDownload,
        Find,
        ClearSearch,
        Details,
        ToggleTransfer,
        ShowDownloads,
        Statistics,
        Settings,
        NextPage,
        PreviousPage
    ]
);

pub fn run(controller: Controller, feed: Feed) {
    gpui_kit::application()
        .with_assets(assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            component::set_locale("zh-CN");
            cx.bind_keys([
                KeyBinding::new("ctrl-n", NewDownload, Some("Rainfall")),
                KeyBinding::new("ctrl-f", Find, Some("Rainfall")),
                KeyBinding::new("escape", ClearSearch, Some("Rainfall")),
                KeyBinding::new("ctrl-i", Details, Some("Rainfall")),
                KeyBinding::new("space", ToggleTransfer, Some("DataTable")),
                KeyBinding::new("ctrl-1", ShowDownloads, Some("Rainfall")),
                KeyBinding::new("ctrl-2", Statistics, Some("Rainfall")),
                KeyBinding::new("ctrl-3", Settings, Some("Rainfall")),
                KeyBinding::new("ctrl-,", Settings, Some("Rainfall")),
                KeyBinding::new("ctrl-tab", NextPage, Some("Rainfall")),
                KeyBinding::new("ctrl-shift-tab", PreviousPage, Some("Rainfall")),
            ]);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
            // Windows requests initial bounds and the minimum client area in logical pixels.
            let bounds = Bounds::centered(None, size(px(1120.), px(740.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(900.), px(560.))),
                ..TitleBar::window_options()
            };
            gpui_kit::open_window(options, cx, move |window, cx| {
                window.set_window_title(t::APP);
                cx.new(|cx| Shell::new(window, cx, controller, feed))
            })
            .detach_and_log_err(cx);
        });
}

struct Shell {
    focus: FocusHandle,
    search: Entity<InputState>,
    table: Entity<TableState<downloads::Downloads>>,
    details: bool,
    draft: draft::Draft,
    pages: pages::Pages,
    controller: Controller,
    fault: Option<Fault>,
    ready: bool,
    _updates: Task<()>,
}

impl Shell {
    fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        controller: Controller,
        mut feed: Feed,
    ) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(t::SEARCH));
        let table = cx.new(|cx| {
            TableState::new(downloads::Downloads::new(window), window, cx).row_selectable(true)
        });
        cx.subscribe(&table, |_, _, _: &TableEvent, cx| cx.notify())
            .detach();
        let updates = cx.spawn_in(window, async move |this, cx| {
            while let Some(event) = feed.receive().await {
                if this
                    .update_in(cx, |this, w, cx| this.apply(event, w, cx))
                    .is_err()
                {
                    return;
                }
            }
            let _ = this.update(cx, |this, cx| {
                this.ready = false;
                this.fault.get_or_insert(Fault::Worker);
                cx.notify()
            });
        });
        cx.subscribe(&search, |this, input, event, cx| {
            if matches!(event, InputEvent::Change) {
                let query = input.read(cx).value();
                this.pages.current = 0;
                cx.notify();
                this.table.update(cx, |table, cx| {
                    let selected = table
                        .selected_row()
                        .and_then(|i| table.delegate().list.row(i))
                        .map(Row::id);
                    table.delegate_mut().list.filter(query.to_string());
                    downloads::select(table, selected, cx);
                    cx.notify();
                });
            }
        })
        .detach();
        cx.observe_window_bounds(window, |this, window, cx| this.resize(window, cx))
            .detach();
        cx.observe_window_appearance(window, |this, w, cx| this.pages.sync_theme(w, cx))
            .detach();
        Self {
            focus,
            search,
            table,
            details: false,
            draft: draft::Draft::new(window, cx, controller.clone()),
            controller,
            fault: None,
            ready: false,
            _updates: updates,
            pages: pages::Pages::default(),
        }
    }

    fn clear(&mut self, _: &ClearSearch, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |s, cx| s.set_value("", window, cx));
        self.focus.focus(window, cx);
    }

    fn toggle_details(&mut self, _: &Details, window: &mut Window, cx: &mut Context<Self>) {
        self.pages.current = 0;
        self.details = !self.details;
        self.resize(window, cx);
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let metrics = self.table.read(cx).delegate().list.summary();
        v_flex()
            .size_full()
            .key_context("Rainfall")
            .track_focus(&self.focus)
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .text_sm()
            .on_action(cx.listener(Self::clear))
            .on_action(cx.listener(Self::toggle_details))
            .on_action(cx.listener(|this, _: &ToggleTransfer, w, cx| this.toggle(w, cx)))
            .on_action(cx.listener(|this, _: &ShowDownloads, w, cx| this.navigate(0, w, cx)))
            .on_action(cx.listener(|this, _: &Statistics, w, cx| this.navigate(1, w, cx)))
            .on_action(cx.listener(|this, _: &Settings, w, cx| this.navigate(2, w, cx)))
            .on_action(cx.listener(|this, _: &NextPage, w, cx| {
                this.navigate((this.pages.current + 1) % t::PAGES.len(), w, cx)
            }))
            .on_action(cx.listener(|this, _: &PreviousPage, w, cx| {
                this.navigate(
                    (this.pages.current + t::PAGES.len() - 1) % t::PAGES.len(),
                    w,
                    cx,
                )
            }))
            .on_action(cx.listener(|this, _: &NewDownload, w, cx| {
                if this.ready {
                    this.draft.open(w, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &Find, w, cx| {
                this.pages.current = 0;
                this.search.focus_handle(cx).focus(w, cx);
                cx.notify();
            }))
            .child(
                TitleBar::new().h_12().child(
                    h_flex()
                        .flex_1()
                        .px_3()
                        .child(
                            h_flex()
                                .flex_1()
                                .gap_2()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(
                                    Icon::new(Glyph::CloudRain)
                                        .size_6()
                                        .text_color(cx.theme().link),
                                )
                                .child(t::APP),
                        )
                        .child(
                            div().w_80().child(
                                Input::new(&self.search)
                                    .small()
                                    .cleanable(true)
                                    .prefix(Icon::new(Glyph::Search).small().text_color(muted))
                                    .suffix(div().text_xs().text_color(muted).child("Ctrl+F")),
                            ),
                        )
                        .child(div().flex_1()),
                ),
            )
            .child(
                h_flex()
                    .px_4()
                    .h_10()
                    .border_b_1()
                    .border_color(border)
                    .child(
                        TabBar::new("navigation")
                            .underline()
                            .selected_index(self.pages.current)
                            .children(t::PAGES)
                            .on_click(cx.listener(|this, index: &usize, w, cx| {
                                this.navigate(*index, w, cx)
                            })),
                    ),
            )
            .child(match self.pages.current {
                1 => self.statistics(cx).into_any_element(),
                2 => self.settings(cx).into_any_element(),
                _ => self.downloads(window, cx).into_any_element(),
            })
            .child(
                h_flex()
                    .h_8()
                    .px_4()
                    .gap_4()
                    .border_t_1()
                    .border_color(border)
                    .text_xs()
                    .text_color(muted)
                    .child(concat!("v", env!("CARGO_PKG_VERSION")))
                    .child(t::active_count(metrics.0))
                    .child(t::total_speed(metrics.2))
                    .when_some(self.fault, |view, e| {
                        view.child(div().text_color(cx.theme().danger).child(t::fault(e)))
                    }),
            )
    }
}
