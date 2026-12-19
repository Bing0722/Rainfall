//! Desktop views and interaction.
mod command;
mod copy;
mod downloads;
mod draft;
mod hero;
mod inspector;
mod intake;
pub mod kit;
mod list;
mod pages;
pub mod theme;
pub mod toast;
mod traffic;
mod update_ui;
pub use list::TaskList;
use rainfall_app::{
    Controller, Fault, Feed, REFRESH_INTERVALS, Release, RouteOverride, Row, TaskState, Update,
};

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
        PasteUrl,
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
                KeyBinding::new("ctrl-v", PasteUrl, Some("Rainfall && !Input")),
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
                let mut space=controller.space_warnings();
                let mut last_sample = std::time::Instant::now();
                let mut last_ui_tick = last_sample;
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
                                    Err(_) => {
                                        tracing::error!(name:"window_open_failed",target:"app.ui", "");
                                        cx.update(|cx| cx.quit());
                                        break;
                                    }
                                }
                            }
                        }
                        Action::Update(update) => {
                            let mut show=false;
                            if let Some((row,idle))=desktop.take_completion(){
                                match controller.preferences().completion{
                                    1 if row.can_open()=>cx.update(|cx|downloads::open(&row,true,cx)),
                                    2 if idle=>show=true,
                                    _=>{}
                                }
                            }
                            if let Some((handle, shell)) = &current
                                && handle
                                    .update(cx, |_, w, cx| {
                                        shell.update(cx, |shell, cx| shell.apply(update, w, cx))
                                    })
                                    .is_err()
                            {
                                current = None
                            }
                            if show{
                                action=Action::Show;
                                continue;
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
                    let mut sampled = false;
                    if elapsed >= traffic::PERIOD {
                        last_sample = now;
                        sampled = cx.update(|cx| {
                            cx.global_mut::<traffic::History>().sample(
                                now,
                                elapsed,
                                desktop.written_bytes(),
                            )
                        });
                    }
                    let mut refresh_period = std::time::Duration::from_millis(u64::from(
                        controller.preferences().refresh_ms,
                    ));
                    if release.is_downloading() {
                        refresh_period = refresh_period.min(std::time::Duration::from_millis(250));
                    }
                    if sampled || now.duration_since(last_ui_tick) >= refresh_period {
                        last_ui_tick = now;
                        cx.update(|cx| {
                            let status = controller.release();
                            let latest_space=controller.space_warnings();
                            let changed =
                                failed != controller.settings_failed() || status != release || latest_space != space;
                            space=latest_space;
                            release = status;
                            failed = controller.settings_failed();
                            if let Some((handle, shell)) = &current {
                                let _ = handle.update(cx, |_, w, cx| {
                                    if w.is_window_active() {
                                        shell.update(cx, |s, cx| s.poll_clipboard(w, cx));
                                    }
                                    if changed && w.has_active_dialog(cx) {
                                        // 同步刷新已打开的更新弹窗内的实时进度条与状态按钮。
                                        w.refresh();
                                    }
                                });
                                let frozen = shell.read(cx).is_refresh_frozen();
                                if changed || (sampled && !frozen) {
                                    shell.update(cx, |_, cx| cx.notify());
                                }
                            }
                        });
                    }
                    let next_sample = traffic::PERIOD.saturating_sub(last_sample.elapsed());
                    let next_tick = refresh_period.saturating_sub(last_ui_tick.elapsed());
                    action = desktop
                        .next_action(
                            cx.background_executor()
                                .timer(next_sample.min(next_tick).max(std::time::Duration::from_millis(50))),
                        )
                        .await;
                }
            })
            .detach();
        });
}

struct Shell {
    focus: FocusHandle,
    card_focus: FocusHandle,
    card_scroll: component::VirtualListScrollHandle,
    search: Entity<InputState>,
    table: Entity<TableState<downloads::Downloads>>,
    draft: draft::Draft,
    customizer: pages::Customizer,
    network: pages::NetworkEditor,
    pages: pages::Pages,
    controller: Controller,
    fault: Option<Fault>,
    ready: bool,
    refresh_paused: bool,
    ctrl_frozen: bool,
    frozen_history: Option<traffic::History>,
    deferred_updates: Vec<Update>,
    inspected_id: Option<i64>,
    /// 记录已处理或由本应用复制的剪贴板文本，避免重复弹窗打扰（ADR-032）。
    last_clipboard: Option<String>,
}

impl Shell {
    fn new(window: &mut Window, cx: &mut Context<Self>, controller: Controller) -> Self {
        let prefs = controller.preferences();
        let pages = pages::Pages::restored(&prefs);
        theme::sync(&prefs, window, cx);
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(t::SEARCH));
        let shell = cx.weak_entity();
        let table = cx.new(|cx| {
            TableState::new(
                downloads::Downloads::new(window, shell, controller.clone()),
                window,
                cx,
            )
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
            theme::sync(&this.controller.preferences(), w, cx);
            this.customizer.sync_from_active(w, cx);
        })
        .detach();
        cx.observe_window_activation(window, |this, w, cx| {
            if w.is_window_active() {
                this.poll_clipboard(w, cx);
            }
        })
        .detach();
        let initial_clipboard = cx.read_from_clipboard().and_then(|item| item.text());
        let customizer = pages::Customizer::new(window, cx);
        let network = pages::NetworkEditor::new(&prefs.network, window, cx);
        Self {
            focus,
            card_focus: cx.focus_handle(),
            card_scroll: component::VirtualListScrollHandle::new(),
            search,
            draft: draft::Draft::new(window, cx, controller.clone(), table.clone()),
            table,
            customizer,
            network,
            controller,
            fault: None,
            ready: false,
            refresh_paused: false,
            ctrl_frozen: false,
            frozen_history: None,
            deferred_updates: Vec::new(),
            inspected_id: None,
            last_clipboard: initial_clipboard,
            pages,
        }
    }

    /// 统一复制任务链接并同步记录到 `last_clipboard`，防止本应用复制的链接自我触发识别弹窗。
    pub(crate) fn copy_task_url(
        &mut self,
        url: &str,
        name: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.last_clipboard = Some(url.to_owned());
        cx.write_to_clipboard(ClipboardItem::new_string(url.to_owned()));
        self.notify_toast(
            w,
            cx,
            toast::ToastKind::Success,
            t::TOAST_COPIED_URL_TITLE,
            name.to_owned(),
        );
    }

    /// 检查剪贴板是否有尚未处理的新下载链接；仅在前台启用监听且无弹窗时自动弹出。
    fn poll_clipboard(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.ready
            || w.has_active_dialog(cx)
            || !self.controller.preferences().clipboard_monitor
        {
            return;
        }
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        if self.last_clipboard.as_deref() == Some(text.as_str()) {
            return;
        }
        self.last_clipboard = Some(text.clone());
        let list = &self.table.read(cx).delegate().list;
        let urls: Vec<String> = intake::extract_http_urls(&text)
            .into_iter()
            .filter(|url| !list.contains_url(url))
            .collect();
        if !urls.is_empty() {
            self.open_intake_dialog(intake::IntakeSource::Clipboard, urls, w, cx);
        }
    }

    fn handle_paste_url(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.ready || w.has_active_dialog(cx) {
            return;
        }
        let text = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap_or_default();
        self.last_clipboard = Some(text.clone());
        let urls = intake::extract_http_urls(&text);
        if urls.is_empty() {
            self.notify_toast(
                w,
                cx,
                toast::ToastKind::Info,
                t::INTAKE_PASTE_EMPTY_TITLE,
                t::INTAKE_PASTE_EMPTY_BODY,
            );
        } else {
            self.open_intake_dialog(intake::IntakeSource::Paste, urls, w, cx);
        }
    }

    fn handle_external_drop(
        &mut self,
        paths: &ExternalPaths,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.ready || w.has_active_dialog(cx) {
            return;
        }
        let dropped: Vec<std::path::PathBuf> = paths.paths().to_vec();
        if dropped.is_empty() {
            return;
        }
        let window = w.window_handle();
        let read_task = cx
            .background_executor()
            .spawn(async move { intake::extract_urls_from_paths(&dropped) });
        cx.spawn(async move |this, cx| {
            let urls = read_task.await;
            let _ = window.update(cx, |_, w, cx| {
                let _ = this.update(cx, |this, cx| {
                    if urls.is_empty() {
                        this.notify_toast(
                            w,
                            cx,
                            toast::ToastKind::Info,
                            t::INTAKE_DROP_EMPTY_TITLE,
                            t::INTAKE_DROP_EMPTY_BODY,
                        );
                    } else {
                        this.open_intake_dialog(intake::IntakeSource::DragDrop, urls, w, cx);
                    }
                });
            });
        })
        .detach();
    }

    pub(crate) fn notify_toast(
        &self,
        w: &mut Window,
        cx: &mut App,
        kind: toast::ToastKind,
        title: impl Into<SharedString>,
        message: impl Into<SharedString>,
    ) {
        let placement = toast::ToastPlacement::from_index(self.pages.toast_placement);
        toast::push(w, cx, kind, placement, title, message);
    }

    pub(crate) fn is_refresh_frozen(&self) -> bool {
        self.refresh_paused || self.ctrl_frozen
    }

    pub(crate) fn effective_history<'a>(&'a self, cx: &'a App) -> &'a traffic::History {
        self.frozen_history
            .as_ref()
            .unwrap_or_else(|| cx.global::<traffic::History>())
    }

    fn sync_freeze_state(&mut self, was_frozen: bool, w: &mut Window, cx: &mut Context<Self>) {
        let now_frozen = self.is_refresh_frozen();
        if !was_frozen && now_frozen {
            self.frozen_history = Some(cx.global::<traffic::History>().clone());
            cx.notify();
        } else if was_frozen && !now_frozen {
            self.frozen_history = None;
            self.flush_frozen_updates(w, cx);
            cx.notify();
        }
    }

    fn toggle_refresh_pause(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let was_frozen = self.is_refresh_frozen();
        self.refresh_paused = !self.refresh_paused;
        self.sync_freeze_state(was_frozen, w, cx);
    }

    fn cycle_refresh_interval(&mut self, cx: &mut Context<Self>) {
        let current = self.controller.preferences().refresh_ms;
        let ix = REFRESH_INTERVALS
            .iter()
            .position(|&ms| ms == current)
            .unwrap_or(1);
        let next = REFRESH_INTERVALS[(ix + 1) % REFRESH_INTERVALS.len()];
        self.controller.configure(|p| p.refresh_ms = next);
        cx.notify();
    }

    fn clear(&mut self, _: &ClearSearch, window: &mut Window, cx: &mut Context<Self>) {
        if self.inspected_id.is_some() {
            self.close_inspector(window, cx);
            return;
        }
        if self.pages.current == 0 && !self.table.read(cx).delegate().list.marked.is_empty() {
            self.mark_all(false, cx);
            return;
        }
        self.search.update(cx, |s, cx| s.set_value("", window, cx));
        self.focus.focus(window, cx);
    }

    fn render_header(&self, q: &list::QueueSummary, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let palette = *cx.global::<theme::Palette>();
        let muted = theme.muted_foreground;
        let active = q.active_transfers > 0;
        TitleBar::new().h_11().child(
            h_flex()
                .flex_1()
                .px_3()
                .gap_3()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, w, cx| {
                        if this.inspected_id.is_some() {
                            this.close_inspector(w, cx);
                        }
                    }),
                )
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_2()
                        .child(kit::app_mark(22., cx))
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(t::APP))
                        .child(div().size_1p5().flex_none().rounded_full().bg(if active {
                            palette.live_dot
                        } else {
                            theme.muted
                        }))
                        .when(active && q.total_speed > 0, |row| {
                            row.child(
                                div()
                                    .text_xs()
                                    .text_color(theme.secondary_foreground)
                                    .truncate()
                                    .child(list::rate(q.total_speed)),
                            )
                        }),
                )
                .child(
                    TabBar::new("main-navigation")
                        .segmented()
                        .small()
                        .flex_none()
                        .selected_index(self.pages.current)
                        .children(t::PAGES)
                        .on_click(
                            cx.listener(|this, index: &usize, w, cx| this.navigate(*index, w, cx)),
                        ),
                )
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .justify_end()
                        .gap_1p5()
                        .child(
                            div().w(rems(13.5)).min_w_0().child(kit::styled_input(
                                Input::new(&self.search)
                                    .small()
                                    .h_8()
                                    .cleanable(true)
                                    .prefix(Icon::new(Glyph::Search).xsmall().text_color(muted))
                                    .suffix(
                                        div()
                                            .px_1()
                                            .rounded_sm()
                                            .bg(theme.muted.opacity(0.60))
                                            .text_xs()
                                            .text_color(muted)
                                            .child("Ctrl+F"),
                                    ),
                                cx,
                            )),
                        )
                        .child(self.quick_appearance_popover(cx)),
                ),
        )
    }

    fn render_footer(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let border = theme.border;
        let edition = if self.controller.is_portable() {
            t::EDITION_PORTABLE
        } else {
            t::EDITION_STANDARD
        };
        let limit = cx.global::<pages::Limits>().rate();
        let frozen = self.is_refresh_frozen();
        let refresh_text = if frozen {
            t::REFRESH_PAUSED
        } else {
            t::refresh_every(self.controller.preferences().refresh_ms)
        };
        h_flex()
            .h_8()
            .flex_none()
            .px_5()
            .justify_between()
            .gap_3()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, w, cx| {
                    if this.inspected_id.is_some() {
                        this.close_inspector(w, cx);
                    }
                }),
            )
            .border_t_1()
            .border_color(border)
            .text_xs()
            .text_color(muted)
            .child(
                h_flex()
                    .min_w_0()
                    .items_center()
                    .gap_3()
                    .child(concat!("v", env!("CARGO_PKG_VERSION")))
                    .child(edition)
                    .child(t::global_limit_status(limit))
                    .when_some(self.render_footer_update_badge(cx), |bar, badge| {
                        bar.child(badge)
                    })
                    .when_some(self.fault, |view, e| {
                        view.child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_color(theme.danger)
                                .child(t::fault(e)),
                        )
                    }),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap_1()
                    .child(
                        Button::new("refresh-interval")
                            .ghost()
                            .small()
                            .h_6()
                            .px_2()
                            .label(refresh_text)
                            .when(frozen, |b| b.text_color(theme.warning))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.cycle_refresh_interval(cx);
                            })),
                    )
                    .child(
                        Button::new("toggle-refresh-pause")
                            .ghost()
                            .small()
                            .size_6()
                            .icon(
                                Icon::new(if frozen { Glyph::Play } else { Glyph::Pause }).xsmall(),
                            )
                            .accessibility_label(t::PAUSE_REFRESH_HINT)
                            .tooltip(t::PAUSE_REFRESH_HINT)
                            .on_click(cx.listener(|this, _, w, cx| {
                                this.toggle_refresh_pause(w, cx);
                            })),
                    ),
            )
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let q = self.table.read(cx).delegate().list.queue_summary();
        v_flex()
            .relative()
            .size_full()
            .key_context("Rainfall")
            .track_focus(&self.focus)
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .font(theme::ui_font(cx))
            .text_base()
            .line_height(rems(1.4))
            .drag_over::<ExternalPaths>(|style, _, _, cx| {
                style.border_2().border_color(cx.theme().primary)
            })
            .on_drop(cx.listener(|this, paths: &ExternalPaths, w, cx| {
                this.handle_external_drop(paths, w, cx);
            }))
            .children(kit::ambient_backdrop(cx))
            .on_modifiers_changed(cx.listener(|this, event: &ModifiersChangedEvent, w, cx| {
                let hold_ctrl = event.modifiers.control
                    && !event.modifiers.alt
                    && !event.modifiers.shift
                    && !event.modifiers.platform
                    && this.pages.current != 2;
                if this.ctrl_frozen != hold_ctrl {
                    let was_frozen = this.is_refresh_frozen();
                    this.ctrl_frozen = hold_ctrl;
                    this.sync_freeze_state(was_frozen, w, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &FocusDownloads, w, cx| this.focus_downloads(w, cx)))
            .on_action(cx.listener(|this, _: &PauseVisible, w, cx| this.batch(true, w, cx)))
            .on_action(cx.listener(|this, _: &ResumeVisible, w, cx| this.batch(false, w, cx)))
            .on_action(cx.listener(|this, _: &CopyAddress, w, cx| {
                if let Some(row) = this.selected(cx) {
                    this.copy_task_url(row.url(), row.name(), w, cx);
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
            .on_action(cx.listener(|this, _: &RemoveRecord, w, cx| this.remove_marked(w, cx)))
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
            .on_action(cx.listener(|this, _: &PasteUrl, w, cx| {
                this.handle_paste_url(w, cx);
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
            .child(self.render_header(&q, cx))
            .when(self.pages.current == 0, |shell| {
                shell.child(
                    h_flex()
                        .px_5()
                        .h_11()
                        .flex_none()
                        .items_center()
                        .justify_between()
                        .gap_4()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, w, cx| {
                                if this.inspected_id.is_some() {
                                    this.close_inspector(w, cx);
                                }
                            }),
                        )
                        .child(self.filter_pills(window, cx))
                        .child(self.download_controls(window, cx)),
                )
            })
            .when(self.pages.current == 1, |shell| {
                shell.child(self.statistics_subbar(cx))
            })
            .child(match self.pages.current {
                1 => self.statistics(window, cx).into_any_element(),
                2 => self.settings(window, cx).into_any_element(),
                _ => self.downloads(window, cx).into_any_element(),
            })
            .child(self.render_footer(cx))
    }
}
