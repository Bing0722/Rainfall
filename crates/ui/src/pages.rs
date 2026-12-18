use super::*;
use component::{
    Selectable,
    color_picker::{ColorPicker, ColorPickerEvent, ColorPickerState},
    kbd::Kbd,
    popover::Popover,
    scroll::ScrollableElement as _,
};

#[derive(Default)]
pub(super) struct Pages {
    pub(super) current: usize,
    theme: usize,
    backdrop: usize,
    density: usize,
    overview: usize,
    pub(super) toast_placement: usize,
    range: usize,
    section: usize,
    peak_velocity: bool,
}

impl Pages {
    pub(super) fn restored(p: &rainfall_app::Preferences) -> Self {
        Self {
            theme: p.theme,
            backdrop: p.backdrop,
            density: p.density,
            overview: p.overview,
            toast_placement: p.toast_placement,
            ..Self::default()
        }
    }

    pub(super) fn row_height(&self) -> f32 {
        [2.0, 2.375, 2.875][self.density]
    }
    pub(super) fn set_section(&mut self, section: usize) {
        self.section = section;
    }
    pub(super) fn show_peak_velocity(&self) -> bool {
        self.peak_velocity
    }
    pub(super) fn toggle_peak_velocity(&mut self) {
        self.peak_velocity = !self.peak_velocity;
    }

    pub(super) fn show_overview(&self, height: f32) -> bool {
        // Reserve chrome, the hero band, scrollbar and at least ten virtual table rows.
        match self.overview {
            1 => true,
            2 => false,
            _ => height >= 18. + 11. * self.row_height(),
        }
    }
}

/// Retained 5-seed color pickers and `RF1` share-code editor for the Appearance page.
pub(super) struct Customizer {
    pickers: [Entity<ColorPickerState>; 5],
    code_input: Entity<InputState>,
    code_error: Option<theme::CodeError>,
}

fn seed_array(seeds: theme::Seeds) -> [theme::Rgb; 5] {
    [seeds.accent, seeds.chart, seeds.bg, seeds.text, seeds.muted]
}

fn seeds_from_array(c: [theme::Rgb; 5]) -> theme::Seeds {
    theme::Seeds {
        accent: c[0],
        chart: c[1],
        bg: c[2],
        text: c[3],
        muted: c[4],
    }
}

impl Customizer {
    pub(super) fn new(w: &mut Window, cx: &mut Context<Shell>) -> Self {
        let current = cx.global::<theme::Palette>().seeds;
        let colors = seed_array(current);
        let pickers = std::array::from_fn(|ix| {
            let picker =
                cx.new(|cx| ColorPickerState::new(w, cx).default_value(colors[ix].to_hsla()));
            cx.subscribe_in(
                &picker,
                w,
                move |this, _, event: &ColorPickerEvent, w, cx| {
                    let ColorPickerEvent::Change(Some(hsla)) = event else {
                        return;
                    };
                    let mut arr = seed_array(cx.global::<theme::Palette>().seeds);
                    arr[ix] = theme::Rgb::from_hsla(*hsla);
                    let next = seeds_from_array(arr);
                    this.apply_custom_seeds(next, w, cx);
                },
            )
            .detach();
            picker
        });
        let code_input = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder("RF1-B7EAD4-73BDF5-303438-EEF5FB-A3ADBB")
                .default_value(current.encode_code())
        });
        cx.subscribe(&code_input, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) && this.customizer.code_error.take().is_some() {
                cx.notify();
            }
        })
        .detach();
        Self {
            pickers,
            code_input,
            code_error: None,
        }
    }

    pub(super) fn sync_from_active(&mut self, w: &mut Window, cx: &mut App) {
        let seeds = cx.global::<theme::Palette>().seeds;
        for (picker, rgb) in self.pickers.iter().zip(seed_array(seeds)) {
            picker.update(cx, |s, cx| s.set_value(rgb.to_hsla(), w, cx));
        }
        let code = seeds.encode_code();
        self.code_input.update(cx, |s, cx| s.set_value(code, w, cx));
        self.code_error = None;
    }
}

/// 设置页与底栏可能同时可见，两个入口共享检查结果但各自保留交互状态。
pub(super) fn release_link(id: &'static str, status: Release) -> Option<component::link::Link> {
    if let Release::Available { url, version } = status {
        Some(
            component::link::Link::new(id)
                .href(url)
                .child(t::available(&version)),
        )
    } else {
        None
    }
}

impl Shell {
    pub(super) fn navigate(&mut self, index: usize, w: &mut Window, cx: &mut Context<Self>) {
        self.pages.current = index;
        if index == 2 && self.ctrl_frozen {
            let was_frozen = self.is_refresh_frozen();
            self.ctrl_frozen = false;
            self.sync_freeze_state(was_frozen, w, cx);
        }
        self.focus.focus(w, cx);
        cx.notify();
    }

    pub(super) fn apply_custom_seeds(
        &mut self,
        seeds: theme::Seeds,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let code = seeds.encode_code();
        self.controller.configure(|p| p.palette = Some(code));
        theme::sync(&self.controller.preferences(), w, cx);
        self.customizer.sync_from_active(w, cx);
        cx.notify();
    }

    pub(super) fn reset_single_seed(&mut self, ix: usize, w: &mut Window, cx: &mut Context<Self>) {
        let system_dark = matches!(
            w.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        let base =
            seed_array(theme::Preset::from_preference(self.pages.theme, system_dark).seeds());
        let mut current = seed_array(cx.global::<theme::Palette>().seeds);
        current[ix] = base[ix];
        if current == base {
            self.reset_custom_palette(w, cx);
        } else {
            self.apply_custom_seeds(seeds_from_array(current), w, cx);
        }
    }

    pub(super) fn reset_custom_palette(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.controller.configure(|p| p.palette = None);
        theme::sync(&self.controller.preferences(), w, cx);
        self.customizer.sync_from_active(w, cx);
        self.notify_toast(
            w,
            cx,
            toast::ToastKind::Info,
            t::TOAST_RESET_PALETTE_TITLE,
            t::THEMES[self.pages.theme],
        );
        cx.notify();
    }

    pub(super) fn import_share_code(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let raw = self.customizer.code_input.read(cx).value().to_string();
        match theme::Seeds::decode_code(&raw) {
            Ok(seeds) => {
                let code = seeds.encode_code();
                self.apply_custom_seeds(seeds, w, cx);
                self.notify_toast(
                    w,
                    cx,
                    toast::ToastKind::Success,
                    t::TOAST_APPLIED_CODE_TITLE,
                    code,
                );
            }
            Err(err) => {
                self.customizer.code_error = Some(err);
                cx.notify();
            }
        }
    }

    pub(super) fn quick_appearance_popover(&self, cx: &Context<Self>) -> impl IntoElement {
        let shell = cx.weak_entity();
        let theme_ix = self.pages.theme;
        let backdrop_ix = self.pages.backdrop;
        let density_ix = self.pages.density;
        let overview_ix = self.pages.overview;
        let speed_ix = cx.global::<Limits>().speed;

        kit::apply_elevated_surface(
            Popover::new("quick-appearance-popover")
                .anchor(Anchor::TopRight)
                .arrow(true)
                .trigger(
                    Button::new("quick-appearance-btn")
                        .ghost()
                        .small()
                        .icon(Icon::new(Glyph::Settings))
                        .accessibility_label(t::QUICK_SETTINGS)
                        .tooltip(t::QUICK_SETTINGS),
                ),
            cx,
        )
        .content(move |_, _, cx| {
            let muted = cx.theme().muted_foreground;
            let border = cx.theme().border;
            let s_theme = shell.clone();
            let s_backdrop = shell.clone();
            let s_density = shell.clone();
            let s_overview = shell.clone();
            let s_speed = shell.clone();
            let s_open = shell.clone();
            let group = |label: &'static str, control: AnyElement| {
                v_flex()
                    .gap_1p5()
                    .child(div().text_xs().text_color(muted).child(label))
                    .child(control)
            };
            v_flex()
                .w(rems(24.))
                .p_3()
                .gap_3()
                .text_sm()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(t::QUICK_SETTINGS),
                )
                .child(group(
                    t::THEME,
                    TabBar::new("quick-theme")
                        .segmented()
                        .xsmall()
                        .children(t::THEMES)
                        .selected_index(theme_ix)
                        .on_click(move |ix: &usize, w, cx| {
                            let i = *ix;
                            let _ = s_theme.update(cx, |this, cx| {
                                this.pages.theme = i;
                                this.controller.configure(|p| {
                                    p.theme = i;
                                    p.palette = None;
                                });
                                theme::sync(&this.controller.preferences(), w, cx);
                                this.customizer.sync_from_active(w, cx);
                                cx.notify();
                            });
                        })
                        .into_any_element(),
                ))
                .child(group(
                    t::BACKDROP,
                    TabBar::new("quick-backdrop")
                        .segmented()
                        .xsmall()
                        .children(t::BACKDROPS)
                        .selected_index(backdrop_ix)
                        .on_click(move |ix: &usize, w, cx| {
                            let i = *ix;
                            let _ = s_backdrop.update(cx, |this, cx| {
                                this.pages.backdrop = i;
                                this.controller.configure(|p| p.backdrop = i);
                                theme::sync(&this.controller.preferences(), w, cx);
                                cx.notify();
                            });
                        })
                        .into_any_element(),
                ))
                .child(group(
                    t::DENSITY,
                    TabBar::new("quick-density")
                        .segmented()
                        .xsmall()
                        .children(t::DENSITIES)
                        .selected_index(density_ix)
                        .on_click(move |ix: &usize, _, cx| {
                            let i = *ix;
                            let _ = s_density.update(cx, |this, cx| {
                                this.pages.density = i;
                                this.controller.configure(|p| p.density = i);
                                cx.notify();
                            });
                        })
                        .into_any_element(),
                ))
                .child(group(
                    t::OVERVIEW,
                    TabBar::new("quick-overview")
                        .segmented()
                        .xsmall()
                        .children(t::MODES)
                        .selected_index(overview_ix)
                        .on_click(move |ix: &usize, _, cx| {
                            let i = *ix;
                            let _ = s_overview.update(cx, |this, cx| {
                                this.pages.overview = i;
                                this.controller.configure(|p| p.overview = i);
                                cx.notify();
                            });
                        })
                        .into_any_element(),
                ))
                .child(group(
                    t::GLOBAL_RATE,
                    TabBar::new("quick-speed")
                        .segmented()
                        .xsmall()
                        .children(t::RATE_OPTIONS)
                        .selected_index(speed_ix)
                        .on_click(move |ix: &usize, _, cx| {
                            let i = *ix;
                            let _ = s_speed.update(cx, |this, cx| {
                                let mut updated = *cx.global::<Limits>();
                                let res = updated.change("speed", i, &this.controller, cx);
                                if res.is_ok() {
                                    cx.set_global(updated);
                                }
                                this.fault = res.err();
                                cx.notify();
                            });
                        })
                        .into_any_element(),
                ))
                .child(
                    div().pt_2().border_t_1().border_color(border).child(
                        Button::new("quick-open-settings")
                            .ghost()
                            .small()
                            .w_full()
                            .label(t::OPEN_FULL_SETTINGS)
                            .on_click(move |_, w, cx| {
                                let _ = s_open.update(cx, |this, cx| {
                                    this.pages.set_section(0);
                                    this.navigate(2, w, cx);
                                });
                            }),
                    ),
                )
        })
    }

    pub(super) fn statistics_subbar(&self, cx: &Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        h_flex()
            .px_5()
            .h_9()
            .flex_none()
            .justify_between()
            .gap_4()
            .child(
                TabBar::new("stats-range")
                    .segmented()
                    .small()
                    .children(t::RANGES)
                    .selected_index(self.pages.range)
                    .on_click(cx.listener(|this, index: &usize, _, cx| {
                        this.pages.range = *index;
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(if self.is_refresh_frozen() {
                        cx.theme().warning
                    } else {
                        muted
                    })
                    .child(if self.is_refresh_frozen() {
                        t::REFRESH_PAUSED
                    } else {
                        t::SAMPLING_POLICY
                    }),
            )
    }

    pub(super) fn statistics(&self, w: &Window, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let palette = *cx.global::<theme::Palette>();
        let display_family = theme::display_font_family(cx);
        let muted = theme.muted_foreground;
        let series = self.effective_history(cx).range(self.pages.range);
        let narrow = w.viewport_size().width < px(960.);
        let list_ref = &self.table.read(cx).delegate().list;
        let q = list_ref.queue_summary();
        let active_segs = list_ref.active_segment_count();
        let top_rows = list_ref.top_transfers(5);
        let max_top = top_rows.first().map(|r| r.downloaded().max(1)).unwrap_or(1);
        let per_task_avg = if q.active_transfers > 0 {
            q.total_speed / (q.active_transfers as i64)
        } else {
            0
        };

        let concurrency_card = hero::whisper_card(cx)
            .px_4()
            .py_3()
            .gap_3()
            .child(
                h_flex()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.secondary_foreground)
                            .child(t::CONCURRENCY_TITLE),
                    )
                    .child(
                        kit::StatusPill::new(
                            "stats-active-pill",
                            if q.active_transfers > 0 {
                                t::active_count(q.active_transfers)
                            } else {
                                t::QUEUE_IDLE.to_owned()
                            },
                        )
                        .tone(if q.active_transfers > 0 {
                            kit::Tone::Success
                        } else {
                            kit::Tone::Neutral
                        })
                        .pulse(q.active_transfers > 0),
                    ),
            )
            .child(
                h_flex().gap_4().children(
                    [
                        (t::ACTIVE, q.active_transfers.to_string()),
                        (t::QUEUED, q.queued.to_string()),
                        (t::ACTIVE_SEGMENTS, active_segs.to_string()),
                        (t::PER_TASK_AVERAGE, list::rate(per_task_avg)),
                    ]
                    .map(|(label, val)| {
                        let df = display_family.clone();
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(div().text_xs().text_color(muted).child(label))
                            .child(
                                div()
                                    .font_family(df)
                                    .text_lg()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(palette.hero_number)
                                    .truncate()
                                    .child(val),
                            )
                    }),
                ),
            );

        let attribution_card = hero::whisper_card(cx)
            .px_4()
            .py_3()
            .gap_2()
            .child(
                h_flex()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.secondary_foreground)
                            .child(t::TOP_TRANSFERS_TITLE),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(list::bytes(q.downloaded_bytes)),
                    ),
            )
            .when(top_rows.is_empty(), |card| {
                card.child(
                    div()
                        .py_4()
                        .text_xs()
                        .text_color(muted)
                        .child(t::TOP_TRANSFERS_EMPTY),
                )
            })
            .children(top_rows.into_iter().map(|row| {
                let id = row.id();
                let done = row.downloaded();
                let share = (done as f64 / max_top as f64).clamp(0.04, 1.0) as f32;
                let completed = row.state() == TaskState::Completed;
                v_flex()
                    .id(("top-transfer", id as u64))
                    .gap_1()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .hover(|el| el.bg(theme.table_hover))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.jump_to_task(id, w, cx);
                    }))
                    .child(
                        h_flex()
                            .justify_between()
                            .gap_2()
                            .text_xs()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .child(row.name().to_owned()),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_color(theme.secondary_foreground)
                                    .child(list::bytes(done)),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .h_1()
                            .rounded_full()
                            .overflow_hidden()
                            .bg(theme.muted)
                            .child(div().h_full().w(relative(share)).bg(if completed {
                                theme.success
                            } else {
                                theme.chart_1
                            })),
                    )
            }));

        v_flex()
            .id("statistics-stage")
            .flex_1()
            .min_h_0()
            .overflow_y_scrollbar()
            .px_5()
            .pb_3()
            .gap_3()
            .child(
                // Band 1: 4 Equal-Width Hero Metric Cards
                h_flex()
                    .w_full()
                    .flex_none()
                    .gap_3()
                    .children(series.readings().map(|(label, value)| {
                        kit::MetricCard::new(label, value)
                            .accent(label == t::CURRENT_RATE && series.has_data())
                    })),
            )
            .child(
                // Band 2: Main Velocity Area Trend Card
                hero::whisper_card(cx)
                    .flex_1()
                    .min_h(rems(15.))
                    .px_4()
                    .py_3()
                    .gap_2()
                    .child(
                        h_flex()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.secondary_foreground)
                                    .child(t::NETWORK),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(t::RANGES[self.pages.range]),
                            ),
                    )
                    .when(!series.has_data(), |card| {
                        card.child(
                            v_flex()
                                .flex_1()
                                .gap_2()
                                .items_center()
                                .justify_center()
                                .text_color(muted)
                                .child(Icon::new(Glyph::ChartLine).size_7())
                                .child(t::no_samples(self.pages.range)),
                        )
                    })
                    .when(series.has_data(), |card| {
                        card.child(
                            div()
                                .flex_1()
                                .min_h_0()
                                .w_full()
                                .child(series.graph(false, cx)),
                        )
                    }),
            )
            .child(
                // Band 3: Concurrency & Top Transfers Attribution
                if narrow {
                    v_flex()
                        .w_full()
                        .flex_none()
                        .gap_3()
                        .child(concurrency_card)
                        .child(attribution_card)
                        .into_any_element()
                } else {
                    h_flex()
                        .w_full()
                        .flex_none()
                        .items_stretch()
                        .gap_3p5()
                        .child(concurrency_card.flex_1().min_w_0())
                        .child(attribution_card.flex_1().min_w_0())
                        .into_any_element()
                },
            )
    }

    fn jump_to_task(&mut self, id: i64, w: &mut Window, cx: &mut Context<Self>) {
        self.pages.current = 0;
        self.table.update(cx, |table, cx| {
            if table.delegate().list.position(id).is_none() {
                table
                    .delegate_mut()
                    .list
                    .set_status_filter(list::StatusFilter::All);
                table.delegate_mut().list.filter(String::new());
            }
            downloads::select(table, Some(id), cx);
            if let Some(ix) = table.selected_row() {
                table.scroll_to_row(ix, cx);
            }
            table.focus_handle(cx).focus(w, cx);
            cx.notify();
        });
        cx.notify();
    }

    fn choose_directory(&mut self, w: &Window, cx: &mut Context<Self>) {
        let window = w.window_handle();
        let selection = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = selection.await
                && let Some(path) = paths
                    .first()
                    .filter(|p| p.is_absolute())
                    .and_then(|p| p.to_str())
            {
                let chosen = path.to_owned();
                let _ = this.update(cx, |this, cx| {
                    this.controller
                        .configure(|p| p.directory = Some(chosen.clone()));
                    let placement = toast::ToastPlacement::from_index(this.pages.toast_placement);
                    let _ = window.update(cx, |_, w, cx| {
                        toast::push(
                            w,
                            cx,
                            toast::ToastKind::Success,
                            placement,
                            t::TOAST_DIR_UPDATED_TITLE,
                            chosen,
                        );
                    });
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn settings(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let border = theme.border;
        let row_divider = theme.table_row_border;
        let muted = theme.muted_foreground;
        let mono_family = theme.mono_font_family.clone();
        let section = self.pages.section;
        let prefs = self.controller.preferences();
        let scope = if self.controller.settings_failed() {
            t::UNSAVED
        } else {
            t::SCOPE
        };
        let limits = *cx.global::<Limits>();
        let row = move |label: &'static str, last: bool| {
            h_flex()
                .min_h_11()
                .py_2()
                .gap_3()
                .flex_shrink_0()
                .justify_between()
                .when(!last, |r| r.border_b_1().border_color(row_divider))
                .child(label)
        };

        let scale_ix = t::SCALE_VALUES
            .iter()
            .position(|&v| v == prefs.scale)
            .unwrap_or(2);
        let font_ix = t::FONT_SIZE_VALUES
            .iter()
            .position(|&v| v == prefs.font_size)
            .unwrap_or(1);
        let refresh_ix = REFRESH_INTERVALS
            .iter()
            .position(|&v| v == prefs.refresh_ms)
            .unwrap_or(1);
        let active_seeds = seed_array(cx.global::<theme::Palette>().seeds);
        let has_custom_palette = prefs.palette.is_some();

        h_flex()
            .flex_1()
            .min_h_0()
            .items_stretch()
            .child(
                v_flex()
                    .w_48()
                    .h_full()
                    .p_3()
                    .gap_1()
                    .border_r_1()
                    .border_color(border)
                    .bg(theme.sidebar)
                    .children(
                        [
                            (0, "appearance", Glyph::SunMoon, t::APPEARANCE),
                            (1, "transfer", Glyph::Gauge, t::DOWNLOADS),
                            (2, "keys", Glyph::Keyboard, t::SHORTCUTS),
                            (3, "updates", Glyph::RotateCw, t::UPDATES),
                        ]
                        .map(|(keys, id, icon, label)| {
                            Button::new(id)
                                .ghost()
                                .icon(Icon::new(icon))
                                .label(label)
                                .selected(keys == section)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.pages.section = keys;
                                    cx.notify();
                                }))
                        }),
                    ),
            )
            .child(
                div().flex_1().min_w_0().h_full().overflow_hidden().child(
                    v_flex()
                        .id("settings-content")
                        .size_full()
                        .overflow_y_scrollbar()
                        .p_6()
                        .gap_4()
                        .child(
                            v_flex()
                                .max_w(rems(50.))
                                .gap_1()
                                .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(
                                    [t::APPEARANCE, t::DOWNLOADS, t::SHORTCUTS, t::UPDATES]
                                        [section],
                                ))
                                .when(section != 2, |hdr| {
                                    hdr.child(div().text_color(muted).text_xs().child(scope))
                                }),
                        )
                        .when(section == 0, |view| {
                            let code_err_msg = self.customizer.code_error.map(|e| match e {
                                theme::CodeError::UnsupportedVersion => t::CODE_UNSUPPORTED,
                                theme::CodeError::InvalidFormat => t::CODE_INVALID,
                            });
                            view.child(
                                hero::whisper_card(cx)
                                    .max_w(rems(50.))
                                    .px_4()
                                    .py_1()
                                    .child(
                                        row(t::THEME, false).child(
                                            TabBar::new("theme")
                                                .segmented()
                                                .small()
                                                .children(t::THEMES)
                                                .selected_index(self.pages.theme)
                                                .on_click(cx.listener(|this, i: &usize, w, cx| {
                                                    this.pages.theme = *i;
                                                    this.controller.configure(|p| {
                                                        p.theme = *i;
                                                        p.palette = None;
                                                    });
                                                    theme::sync(
                                                        &this.controller.preferences(),
                                                        w,
                                                        cx,
                                                    );
                                                    this.customizer.sync_from_active(w, cx);
                                                    cx.notify();
                                                })),
                                        ),
                                    )
                                    .child(
                                        row(t::BACKDROP, false).child(
                                            TabBar::new("backdrop")
                                                .segmented()
                                                .small()
                                                .children(t::BACKDROPS)
                                                .selected_index(self.pages.backdrop)
                                                .on_click(cx.listener(|this, i: &usize, w, cx| {
                                                    this.pages.backdrop = *i;
                                                    this.controller.configure(|p| p.backdrop = *i);
                                                    theme::sync(
                                                        &this.controller.preferences(),
                                                        w,
                                                        cx,
                                                    );
                                                    cx.notify();
                                                })),
                                        ),
                                    )
                                    .child(
                                        row(t::UI_SCALE, false).child(
                                            TabBar::new("ui-scale")
                                                .segmented()
                                                .small()
                                                .children(t::SCALE_OPTIONS)
                                                .selected_index(scale_ix)
                                                .on_click(cx.listener(|this, i: &usize, w, cx| {
                                                    let scale = t::SCALE_VALUES[*i];
                                                    this.controller.configure(|p| p.scale = scale);
                                                    theme::sync(
                                                        &this.controller.preferences(),
                                                        w,
                                                        cx,
                                                    );
                                                    this.resize(w, cx);
                                                })),
                                        ),
                                    )
                                    .child(
                                        row(t::BASE_FONT_SIZE, false).child(
                                            TabBar::new("base-font-size")
                                                .segmented()
                                                .small()
                                                .children(t::FONT_SIZE_OPTIONS)
                                                .selected_index(font_ix)
                                                .on_click(cx.listener(|this, i: &usize, w, cx| {
                                                    let fs = t::FONT_SIZE_VALUES[*i];
                                                    this.controller.configure(|p| p.font_size = fs);
                                                    theme::sync(
                                                        &this.controller.preferences(),
                                                        w,
                                                        cx,
                                                    );
                                                    this.resize(w, cx);
                                                })),
                                        ),
                                    )
                                    .child(
                                        row(t::DENSITY, false).child(
                                            TabBar::new("density")
                                                .segmented()
                                                .small()
                                                .children(t::DENSITIES)
                                                .selected_index(self.pages.density)
                                                .on_click(cx.listener(|this, i: &usize, _, cx| {
                                                    this.pages.density = *i;
                                                    this.controller.configure(|p| p.density = *i);
                                                    cx.notify();
                                                })),
                                        ),
                                    )
                                    .child(
                                        row(t::OVERVIEW, false).child(
                                            TabBar::new("overview")
                                                .segmented()
                                                .small()
                                                .children(t::MODES)
                                                .selected_index(self.pages.overview)
                                                .on_click(cx.listener(|this, i: &usize, _, cx| {
                                                    this.pages.overview = *i;
                                                    this.controller.configure(|p| p.overview = *i);
                                                    cx.notify();
                                                })),
                                        ),
                                    )
                                    .child(
                                        row(t::REFRESH_RATE_LABEL, false).child(
                                            TabBar::new("refresh-rate")
                                                .segmented()
                                                .small()
                                                .children(t::REFRESH_OPTIONS)
                                                .selected_index(refresh_ix)
                                                .on_click(cx.listener(|this, i: &usize, _, cx| {
                                                    let ms = REFRESH_INTERVALS[*i];
                                                    this.controller
                                                        .configure(|p| p.refresh_ms = ms);
                                                    cx.notify();
                                                })),
                                        ),
                                    )
                                    .child(
                                        row(t::TOAST_PLACEMENT, true).child(
                                            h_flex()
                                                .gap_2()
                                                .child(
                                                    TabBar::new("toast-placement")
                                                        .segmented()
                                                        .small()
                                                        .children(t::TOAST_PLACEMENTS)
                                                        .selected_index(self.pages.toast_placement)
                                                        .on_click(cx.listener(
                                                            |this, i: &usize, w, cx| {
                                                                this.pages.toast_placement = *i;
                                                                this.controller.configure(|p| {
                                                                    p.toast_placement = *i
                                                                });
                                                                theme::sync(
                                                                    &this.controller.preferences(),
                                                                    w,
                                                                    cx,
                                                                );
                                                                cx.notify();
                                                            },
                                                        )),
                                                )
                                                .child(
                                                    Button::new("test-toast")
                                                        .outline()
                                                        .small()
                                                        .label(t::TEST_TOAST)
                                                        .on_click(cx.listener(|this, _, w, cx| {
                                                            this.notify_toast(
                                                                w,
                                                                cx,
                                                                toast::ToastKind::Info,
                                                                t::TEST_TOAST_TITLE,
                                                                t::TEST_TOAST_BODY,
                                                            );
                                                        })),
                                                ),
                                        ),
                                    ),
                            )
                            .child(
                                // 5-Seed Palette Customizer & RF1 Share Code Card
                                hero::whisper_card(cx)
                                    .max_w(rems(50.))
                                    .px_4()
                                    .py_3()
                                    .gap_3()
                                    .child(
                                        h_flex()
                                            .justify_between()
                                            .gap_2()
                                            .child(
                                                v_flex()
                                                    .gap_0p5()
                                                    .child(
                                                        div()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .child(t::PALETTE_CARD_TITLE),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(muted)
                                                            .child(t::PALETTE_CARD_HINT),
                                                    ),
                                            )
                                            .child(
                                                Button::new("reset-all-seeds")
                                                    .outline()
                                                    .xsmall()
                                                    .disabled(!has_custom_palette)
                                                    .label(t::RESET_PALETTE)
                                                    .on_click(cx.listener(|this, _, w, cx| {
                                                        this.reset_custom_palette(w, cx);
                                                    })),
                                            ),
                                    )
                                    .child(v_flex().children(
                                        t::SEED_LABELS.into_iter().enumerate().map(
                                            |(ix, label)| {
                                                let hex = active_seeds[ix].to_hash_hex();
                                                let picker = &self.customizer.pickers[ix];
                                                let mf = mono_family.clone();
                                                row(label, ix == 4).child(
                                                    h_flex()
                                                        .gap_2()
                                                        .child(
                                                            div()
                                                                .font_family(mf)
                                                                .text_xs()
                                                                .text_color(muted)
                                                                .child(hex),
                                                        )
                                                        .child(
                                                            ColorPicker::new(picker)
                                                                .small()
                                                                .accessibility_label(label),
                                                        )
                                                        .child(
                                                            Button::new(("reset-seed", ix as u64))
                                                                .ghost()
                                                                .xsmall()
                                                                .label(t::RESET_SEED)
                                                                .on_click(cx.listener(
                                                                    move |this, _, w, cx| {
                                                                        this.reset_single_seed(
                                                                            ix, w, cx,
                                                                        );
                                                                    },
                                                                )),
                                                        ),
                                                )
                                            },
                                        ),
                                    ))
                                    .child(
                                        v_flex()
                                            .gap_2()
                                            .pt_2()
                                            .border_t_1()
                                            .border_color(row_divider)
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(muted)
                                                    .child(t::SHARE_CODE_LABEL),
                                            )
                                            .child(
                                                h_flex()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .font_family(mono_family.clone())
                                                            .child(kit::styled_input(
                                                                Input::new(
                                                                    &self.customizer.code_input,
                                                                )
                                                                .small(),
                                                                cx,
                                                            )),
                                                    )
                                                    .child(
                                                        Button::new("apply-share-code")
                                                            .outline()
                                                            .small()
                                                            .label(t::APPLY_CODE)
                                                            .on_click(cx.listener(
                                                                |this, _, w, cx| {
                                                                    this.import_share_code(w, cx);
                                                                },
                                                            )),
                                                    )
                                                    .child(
                                                        Button::new("copy-share-code")
                                                            .ghost()
                                                            .small()
                                                            .label(t::COPY_CODE)
                                                            .on_click(cx.listener(
                                                                |this, _, w, cx| {
                                                                    let code = cx
                                                                        .global::<theme::Palette>()
                                                                        .seeds
                                                                        .encode_code();
                                                                    cx.write_to_clipboard(
                                                                        ClipboardItem::new_string(
                                                                            code.clone(),
                                                                        ),
                                                                    );
                                                                    this.notify_toast(
                                                                        w,
                                                                        cx,
                                                                        toast::ToastKind::Success,
                                                                        t::TOAST_COPIED_CODE_TITLE,
                                                                        code,
                                                                    );
                                                                },
                                                            )),
                                                    ),
                                            )
                                            .when_some(code_err_msg, |v, msg| {
                                                v.child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(theme.danger)
                                                        .child(msg),
                                                )
                                            }),
                                    ),
                            )
                        })
                        .when(section == 1, |view| {
                            let controls = limits.controls();
                            let last_ix = controls.len().saturating_sub(1);
                            view.child(
                                hero::whisper_card(cx)
                                    .max_w(rems(50.))
                                    .px_4()
                                    .py_2()
                                    .child(
                                        v_flex()
                                            .py_2()
                                            .gap_1p5()
                                            .border_b_1()
                                            .border_color(row_divider)
                                            .child(
                                                h_flex()
                                                    .justify_between()
                                                    .child(t::DEFAULT_LOCATION)
                                                    .child(
                                                        h_flex()
                                                            .gap_2()
                                                            .child(
                                                                Button::new("reset-directory")
                                                                    .ghost()
                                                                    .small()
                                                                    .label(t::SYSTEM_DIR)
                                                                    .disabled(
                                                                        prefs.directory.is_none(),
                                                                    )
                                                                    .on_click(cx.listener(
                                                                        |this, _, _, cx| {
                                                                            this.controller
                                                                                .configure(|p| {
                                                                                    p.directory =
                                                                                        None
                                                                                });
                                                                            cx.notify()
                                                                        },
                                                                    )),
                                                            )
                                                            .child(
                                                                Button::new("choose-directory")
                                                                    .outline()
                                                                    .small()
                                                                    .label(t::BROWSE)
                                                                    .on_click(cx.listener(
                                                                        |this, _, w, cx| {
                                                                            this.choose_directory(
                                                                                w, cx,
                                                                            )
                                                                        },
                                                                    )),
                                                            ),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .font_family(mono_family.clone())
                                                    .text_xs()
                                                    .text_color(muted)
                                                    .child(self.controller.downloads()),
                                            ),
                                    )
                                    .children(controls.into_iter().enumerate().map(
                                        |(c_ix, (key, label, choices, index))| {
                                            row(label, c_ix == last_ix).child(
                                                TabBar::new(key)
                                                    .segmented()
                                                    .small()
                                                    .children(choices.iter().copied())
                                                    .selected_index(index)
                                                    .on_click(cx.listener(
                                                        move |this, i: &usize, _, cx| {
                                                            let mut updated =
                                                                *cx.global::<Limits>();
                                                            let result = updated.change(
                                                                key,
                                                                *i,
                                                                &this.controller,
                                                                cx,
                                                            );
                                                            if result.is_ok() {
                                                                cx.set_global(updated)
                                                            }
                                                            this.fault = result.err();
                                                            cx.notify();
                                                        },
                                                    )),
                                            )
                                        },
                                    )),
                            )
                        })
                        .when(section == 2, |view| {
                            let total = t::KEYS.len();
                            view.child(
                                hero::whisper_card(cx)
                                    .max_w(rems(50.))
                                    .px_4()
                                    .py_1()
                                    .children(t::KEYS.into_iter().enumerate().map(
                                        |(ix, (label, keys))| {
                                            row(label, ix + 1 == total)
                                                .child(Kbd::label(keys).outline())
                                        },
                                    )),
                            )
                        })
                        .when(section == 3, |view| {
                            let status = self.controller.release();
                            let message = match &status {
                                Release::Checking => t::CHECKING,
                                Release::Current => t::CURRENT,
                                Release::Failed => t::CHECK_FAILED,
                                Release::Unavailable => t::MISSING_RELEASE,
                                _ => "",
                            };
                            view.child(
                                hero::whisper_card(cx)
                                    .max_w(rems(50.))
                                    .px_4()
                                    .py_3()
                                    .gap_3()
                                    .child(div().text_color(muted).text_xs().child(t::RELEASE_HINT))
                                    .child(
                                        v_flex()
                                            .gap_1p5()
                                            .child(div().text_xs().child(t::REPOSITORY))
                                            .child(
                                                component::link::Link::new("project-repository")
                                                    .href(rainfall_app::REPOSITORY)
                                                    .child(rainfall_app::REPOSITORY),
                                            ),
                                    )
                                    .child(
                                        h_flex()
                                            .gap_3()
                                            .child(
                                                Button::new("check-release")
                                                    .small()
                                                    .label(t::CHECK_NOW)
                                                    .disabled(status == Release::Checking)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.controller.check_updates();
                                                        cx.notify();
                                                    })),
                                            )
                                            .when(status == Release::Checking, |row| {
                                                row.child(kit::ShimmerHint::new(t::CHECKING))
                                            })
                                            .when(
                                                status != Release::Checking && !message.is_empty(),
                                                |row| {
                                                    row.child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(muted)
                                                            .child(message),
                                                    )
                                                },
                                            )
                                            .when_some(
                                                release_link("settings-release-link", status),
                                                |row, link| row.child(link),
                                            ),
                                    )
                                    .child(
                                        div().pt_2().border_t_1().border_color(row_divider).child(
                                            row(t::AUTO_CHECK, true).child(
                                                TabBar::new("automatic")
                                                    .segmented()
                                                    .small()
                                                    .children(t::AUTO_OPTIONS)
                                                    .selected_index(usize::from(prefs.automatic))
                                                    .on_click(cx.listener(
                                                        |this, i: &usize, _, cx| {
                                                            this.controller.configure(|p| {
                                                                p.automatic = *i == 1
                                                            });
                                                            cx.notify();
                                                        },
                                                    )),
                                            ),
                                        ),
                                    ),
                            )
                        }),
                ),
            )
    }
}

#[derive(Clone, Copy)]
pub(super) struct Limits {
    parallel: usize,
    connections: usize,
    retries: usize,
    pub(super) speed: usize,
    tray: bool,
    keep: bool,
}
impl Global for Limits {}
type Control = (&'static str, &'static str, &'static [&'static str], usize);
impl Limits {
    pub fn new(tray: bool, p: &rainfall_app::Preferences) -> Self {
        Self {
            parallel: p.parallel - 1,
            connections: usize::from(p.connections) - 1,
            retries: usize::from(p.retries),
            speed: rainfall_app::RATES
                .iter()
                .position(|r| *r == p.rate)
                .unwrap_or_default(),
            tray,
            keep: p.keep,
        }
    }
    pub fn rate(self) -> &'static str {
        t::RATE_OPTIONS[self.speed]
    }
    fn controls(self) -> Vec<Control> {
        let mut controls: Vec<Control> = vec![
            ("parallel", t::PARALLEL, &t::NUMBERS, self.parallel),
            (
                "connections",
                t::CONNECTIONS,
                &t::NUMBERS[..6],
                self.connections,
            ),
            ("retries", t::RETRIES, &t::RETRY_OPTIONS, self.retries),
            ("speed", t::GLOBAL_RATE, &t::RATE_OPTIONS, self.speed),
        ];
        if self.tray {
            controls.push((
                "close",
                t::CLOSE_MODE,
                &t::CLOSE_MODES,
                usize::from(self.keep),
            ))
        }
        controls
    }
    fn change(
        &mut self,
        key: &str,
        i: usize,
        control: &Controller,
        cx: &mut App,
    ) -> Result<(), Fault> {
        match key {
            "parallel" => {
                control.set_parallel(i as u8 + 1)?;
                self.parallel = i
            }
            "connections" => {
                control.set_connections(i as u8 + 1)?;
                self.connections = i
            }
            "retries" => {
                control.set_retries(i as u8)?;
                self.retries = i
            }
            "speed" => {
                control.set_rate(None, rainfall_app::RATES[i])?;
                self.speed = i
            }
            "close" => {
                self.keep = i == 1;
                cx.set_quit_mode(if self.keep {
                    QuitMode::Explicit
                } else {
                    QuitMode::LastWindowClosed
                })
            }
            _ => return Err(Fault::Invalid),
        }
        control.configure(|p| {
            p.parallel = self.parallel + 1;
            p.connections = (self.connections + 1) as u8;
            p.retries = self.retries as u8;
            p.rate = rainfall_app::RATES[self.speed];
            p.keep = self.keep;
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Limits, Pages, Release, release_link, t};

    #[test]
    fn release_link_requires_an_available_update() {
        let id = "settings-release-link";
        assert!(release_link(id, Release::Current).is_none());
        assert!(release_link(id, Release::Unavailable).is_none());
        assert!(
            release_link(
                id,
                Release::Available {
                    version: "1.0.0".into(),
                    url: format!("{}/releases/latest", rainfall_app::REPOSITORY),
                }
            )
            .is_some()
        );
    }
    #[test]
    fn overview_reserves_ten_rows_regardless_of_task_count() {
        let mut pages = Pages::default();
        assert!(!pages.show_overview(35.));
        assert!(pages.show_overview(42.));
        pages.density = 2;
        assert!(!pages.show_overview(46.));
        pages.overview = 1;
        assert!(pages.show_overview(35.));
        pages.overview = 2;
        assert!(!pages.show_overview(80.));
    }
    #[test]
    fn download_defaults_match_engine_and_hide_unavailable_tray() {
        let controls = Limits::new(false, &Default::default()).controls();
        assert_eq!(controls.len(), 4);
        let values: Vec<_> = controls
            .iter()
            .map(|(_, _, choices, index)| choices[*index])
            .collect();
        assert_eq!(values, ["3", "4", "5", t::UNLIMITED]);
        assert_eq!(Limits::new(true, &Default::default()).controls().len(), 5);
    }
}
