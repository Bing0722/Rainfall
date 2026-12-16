//! Desktop views and interaction.
mod command;
mod copy;
mod downloads;
mod draft;
mod list;
mod pages;
pub mod theme;
mod traffic;
pub use list::TaskList;
use rainfall_app::{Controller, Fault, Feed, Release, Row, TaskState, Update};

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
        FocusDownloads,
        PauseVisible,
        ResumeVisible,
        CopyAddress,
        OpenFile,
        RevealFile,
        RetryNow,
        RemoveRecord,
        QuitApplication,
        NewDownload,
        Find,
        ClearSearch,
        Details,
        ToggleTransfer,
        ShowDownloads,
        Statistics,
        Settings,
        NextPage,
        PreviousPage,
        FilterAll,
        FilterActive,
        FilterWaiting,
        FilterCompleted,
        FilterAbnormal
    ]
);

#[cfg(feature = "desktop-test")]
mod soak;
#[cfg(feature = "desktop-test")]
pub fn run_soak(seconds: u64) {
    let (controller, feed) = rainfall_app::desktop::fixture();
    launch(controller, feed, Some(seconds), false)
}

pub fn run(controller: Controller, feed: Feed) {
    launch(controller, feed, None, false)
}
#[cfg(feature = "desktop-test")]
pub fn run_transfer_probe(controller: Controller, feed: Feed) {
    launch(controller, feed, None, true)
}

fn launch(controller: Controller, feed: Feed, _seconds: Option<u64>, _exit_on_terminal: bool) {
    gpui_kit::application()
        .with_assets(assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            component::set_locale("zh-CN");
            cx.on_action(|_: &QuitApplication, cx| cx.quit());
            cx.bind_keys([
                KeyBinding::new("f6", FocusDownloads, Some("Rainfall")),
                KeyBinding::new("ctrl-shift-p", PauseVisible, Some("Rainfall")),
                KeyBinding::new("f5", ResumeVisible, Some("Rainfall")),
                KeyBinding::new("enter", OpenFile, Some("DataTable")),
                KeyBinding::new("ctrl-enter", RevealFile, Some("DataTable")),
                KeyBinding::new("ctrl-r", RetryNow, Some("DataTable")),
                KeyBinding::new("delete", RemoveRecord, Some("DataTable")),
                KeyBinding::new("ctrl-c", CopyAddress, Some("DataTable")),
                KeyBinding::new("ctrl-q", QuitApplication, None),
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
                KeyBinding::new("alt-1", FilterAll, Some("Rainfall")),
                KeyBinding::new("alt-2", FilterActive, Some("Rainfall")),
                KeyBinding::new("alt-3", FilterWaiting, Some("Rainfall")),
                KeyBinding::new("alt-4", FilterCompleted, Some("Rainfall")),
                KeyBinding::new("alt-5", FilterAbnormal, Some("Rainfall")),
            ]);
            use rainfall_app::desktop::{Action, Desktop};
            let rgb = cx.theme().link.to_rgb();
            let mut desktop = Desktop::new(
                feed,
                [t::APP, t::RESTORE, t::EXIT],
                [rgb.r, rgb.g, rgb.b].map(|c| (c * 255.).round() as u8),
            );
            cx.set_global(theme::Palette::default());
            cx.set_global(traffic::History::default());
            let p=controller.preferences();cx.set_global(pages::Limits::new(desktop.has_tray(),&p));
            if desktop.has_tray() && p.keep {
                cx.set_quit_mode(QuitMode::Explicit)
            }
            cx.spawn(async move |cx| {
                let mut current: Option<(AnyWindowHandle, Entity<Shell>)> = None;
                #[cfg(feature = "desktop-test")]
                let mut probe = _seconds.map(soak::Probe::new);
                let mut action = Action::Show;
                let mut failed = controller.settings_failed();
                let mut release = controller.release();
                let mut last_sample = std::time::Instant::now();
                loop {
                    #[cfg(feature = "desktop-test")]
                    if _exit_on_terminal && matches!(&action, Action::Update(Update::Changed {row, ..}) if matches!(row.state(), TaskState::Completed | TaskState::Failed)) {
                        action = Action::Exit;
                    }
                    match action {
                        Action::Refresh => {}
                        Action::Exit => {
                            cx.update(|cx| cx.quit());
                            break;
                        }
                        Action::Show => {
                            let active = current.as_ref().is_some_and(|(handle, _)| {
                                handle.update(cx, |_, w, _| w.activate_window()).is_ok()
                            });
                            if !active {
                                let initial = desktop.snapshot();
                                let controller = controller.clone();
                                let task = cx.update(|cx| {
                                    // Windows requests initial bounds and the minimum client area in logical pixels.
                                    let bounds =
                                        Bounds::centered(None, size(px(1120.), px(740.)), cx);
                                    let options = WindowOptions {
                                        window_bounds: Some(WindowBounds::Windowed(bounds)),
                                        window_min_size: Some(size(px(900.), px(560.))),
                                        ..TitleBar::window_options()
                                    };
                                    gpui_kit::open_window(options, cx, move |window, cx| {
                                        window.set_window_title(t::APP);
                                        let shell = cx.new(|cx| Shell::new(window, cx, controller));
                                        shell.update(cx, |shell, cx| {
                                            for event in initial {
                                                shell.apply(event, window, cx)
                                            }
                                        });
                                        shell
                                    })
                                });
                                match task.await {
                                    Ok(window) => current = Some(window),
                                    Err(e) => {
                                        eprintln!("app.ui window: {e}");
                                        cx.update(|cx| cx.quit());
                                        break;
                                    }
                                }
                            }
                        }
                        Action::Update(update) => {
                            if let Some((handle, shell)) = &current
                                && handle
                                    .update(cx, |_, w, cx| {
                                        shell.update(cx, |shell, cx| shell.apply(update, w, cx))
                                    })
                                    .is_err()
                            {
                                current = None
                            }
                        }
                    }
                    #[cfg(feature = "desktop-test")]
                    if let Some(probe) = &mut probe
                        && let Some(next) = probe.step(&current, &desktop, cx)
                    {
                        action = next;
                        continue;
                    }
                    let now = std::time::Instant::now();
                    let elapsed = now.duration_since(last_sample);
                    if elapsed >= traffic::PERIOD {
                        last_sample = now;
                        cx.update(|cx| {
                            let status = controller.release();
                            let changed = failed != controller.settings_failed() || status != release;
                            release = status;
                            failed = controller.settings_failed();
                            if (cx.global_mut::<traffic::History>().sample(now, elapsed, desktop.written_bytes()) || changed)
                                && let Some((_, shell)) = &current
                            {
                                shell.update(cx, |_, cx| cx.notify());
                            }
                        });
                    }
                    action = desktop
                        .next_action(
                            cx.background_executor()
                                .timer(traffic::PERIOD.saturating_sub(last_sample.elapsed())),
                        )
                        .await;
                }
            })
            .detach();
        });
}

struct Shell {
    focus: FocusHandle,
    repository: Entity<InputState>,
    search: Entity<InputState>,
    table: Entity<TableState<downloads::Downloads>>,
    draft: draft::Draft,
    pages: pages::Pages,
    controller: Controller,
    fault: Option<Fault>,
    ready: bool,
}

impl Shell {
    fn new(window: &mut Window, cx: &mut Context<Self>, controller: Controller) -> Self {
        let repository = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("https://github.com/owner/repo")
                .default_value(controller.preferences().repository)
        });
        cx.subscribe(&repository, |_, _, _: &InputEvent, cx| cx.notify())
            .detach();
        let prefs = controller.preferences();
        let pages = pages::Pages::restored(&prefs);
        theme::sync(&prefs, window, cx);
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(t::SEARCH));
        let shell = cx.weak_entity();
        let table = cx.new(|cx| {
            TableState::new(downloads::Downloads::new(window, shell), window, cx)
                .row_selectable(true)
        });
        cx.subscribe(&table, |_, table, event: &TableEvent, cx| {
            if let TableEvent::DoubleClickedRow(index) = event
                && let Some(row) = table.read(cx).delegate().list.row(*index)
            {
                downloads::open(row, false, cx)
            }
            cx.notify()
        })
        .detach();
        cx.subscribe_in(&search, window, |this, input, event, w, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.focus_downloads(w, cx);
            }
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
        cx.observe_window_appearance(window, |this, w, cx| {
            theme::sync(&this.controller.preferences(), w, cx)
        })
        .detach();
        Self {
            focus,
            repository,
            search,
            table,
            draft: draft::Draft::new(window, cx, controller.clone()),
            controller,
            fault: None,
            ready: false,

            pages,
        }
    }

    fn clear(&mut self, _: &ClearSearch, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |s, cx| s.set_value("", window, cx));
        self.focus.focus(window, cx);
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
            .font_features(theme::tabular())
            .text_sm()
            .on_action(cx.listener(|this, _: &FocusDownloads, w, cx| this.focus_downloads(w, cx)))
            .on_action(cx.listener(|this, _: &PauseVisible, w, cx| this.batch(true, w, cx)))
            .on_action(cx.listener(|this, _: &ResumeVisible, w, cx| this.batch(false, w, cx)))
            .on_action(cx.listener(|this, _: &CopyAddress, _, cx| {
                if let Some(row) = this.selected(cx) {
                    cx.write_to_clipboard(ClipboardItem::new_string(row.url().to_owned()))
                }
            }))
            .on_action(cx.listener(|this, _: &OpenFile, w, cx| {
                if let Some(row) = this.selected(cx) {
                    if row.can_open() {
                        downloads::open(&row, false, cx)
                    } else {
                        this.show_details(&Details, w, cx)
                    }
                }
            }))
            .on_action(cx.listener(|this, _: &RevealFile, _, cx| {
                if let Some(row) = this.selected(cx) {
                    downloads::open(&row, true, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &RetryNow, _, cx| {
                if let Some(row) = this.selected(cx).filter(Row::can_retry_now) {
                    this.fault = this.controller.resume(row.id(), false).err();
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &RemoveRecord, w, cx| this.remove_record(w, cx)))
            .on_action(cx.listener(Self::clear))
            .on_action(cx.listener(Self::show_details))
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
            .on_action(cx.listener(|this, _: &FilterAll, _, cx| {
                this.set_status_filter(list::StatusFilter::All, cx)
            }))
            .on_action(cx.listener(|this, _: &FilterActive, _, cx| {
                this.set_status_filter(list::StatusFilter::Active, cx)
            }))
            .on_action(cx.listener(|this, _: &FilterWaiting, _, cx| {
                this.set_status_filter(list::StatusFilter::Waiting, cx)
            }))
            .on_action(cx.listener(|this, _: &FilterCompleted, _, cx| {
                this.set_status_filter(list::StatusFilter::Completed, cx)
            }))
            .on_action(cx.listener(|this, _: &FilterAbnormal, _, cx| {
                this.set_status_filter(list::StatusFilter::Abnormal, cx)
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
                    .flex_none()
                    .gap_4()
                    .child(
                        TabBar::new("navigation")
                            .underline()
                            .w_48()
                            .flex_none()
                            .selected_index(self.pages.current)
                            .children(t::PAGES)
                            .on_click(cx.listener(|this, index: &usize, w, cx| {
                                this.navigate(*index, w, cx)
                            })),
                    )
                    .child(div().flex_1())
                    .when(self.pages.current == 0, |bar| {
                        bar.child(self.filter_pills(cx))
                            .child(self.download_controls(cx))
                    }),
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
                    .when_some(
                        pages::release_link(self.controller.release()),
                        |bar, link| bar.child(link),
                    )
                    .child(t::active_count(metrics.0))
                    .child(t::total_speed(metrics.2))
                    .when_some(self.fault, |view, e| {
                        view.child(div().text_color(cx.theme().danger).child(t::fault(e)))
                    }),
            )
    }
}
