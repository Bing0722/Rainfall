use super::*;
use component::{Selectable, popover::Popover};

#[derive(Default)]
pub(super) struct Pages {
    pub(super) current: usize,
    theme: usize,
    backdrop: usize,
    density: usize,
    overview: usize,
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
        // Reserve chrome, the summary strip, scrollbar and eleven table lines.
        match self.overview {
            1 => true,
            2 => false,
            _ => height >= 18. + 11. * self.row_height(),
        }
    }
}

pub(super) fn release_link(status: Release) -> Option<component::link::Link> {
    if let Release::Available { url, version } = status {
        Some(
            component::link::Link::new("release-link")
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
        self.focus.focus(w, cx);
        cx.notify();
    }

    pub(super) fn quick_appearance_popover(&self, cx: &Context<Self>) -> impl IntoElement {
        let shell = cx.weak_entity();
        let theme_ix = self.pages.theme;
        let backdrop_ix = self.pages.backdrop;
        let density_ix = self.pages.density;
        let overview_ix = self.pages.overview;
        let speed_ix = cx.global::<Limits>().speed;

        Popover::new("quick-appearance-popover")
            .anchor(Anchor::TopRight)
            .trigger(
                Button::new("quick-appearance-btn")
                    .ghost()
                    .small()
                    .icon(Icon::new(Glyph::Settings))
                    .accessibility_label(t::QUICK_SETTINGS)
                    .tooltip(t::QUICK_SETTINGS),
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
                    .w_80()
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

    pub(super) fn statistics(&self, cx: &Context<Self>) -> impl IntoElement {
        let series = self.effective_history(cx).range(self.pages.range);
        v_flex()
            .flex_1()
            .min_h_0()
            .p_4()
            .child(
                h_flex()
                    .justify_between()
                    .child(div().font_weight(FontWeight::MEDIUM).child(t::NETWORK))
                    .child(
                        TabBar::new("range")
                            .segmented()
                            .small()
                            .children(t::RANGES)
                            .selected_index(self.pages.range)
                            .on_click(cx.listener(|this, index: &usize, _, cx| {
                                this.pages.range = *index;
                                cx.notify();
                            })),
                    ),
            )
            .when(!series.has_data(), |view| {
                view.child(
                    v_flex()
                        .flex_1()
                        .gap_3()
                        .items_center()
                        .justify_center()
                        .text_color(cx.theme().muted_foreground)
                        .child(Icon::new(Glyph::ChartLine).size_8())
                        .child(t::no_samples(self.pages.range)),
                )
            })
            .when(series.has_data(), |view| {
                view.child(
                    h_flex()
                        .py_4()
                        .children(series.readings().map(|(label, value)| {
                            v_flex()
                                .flex_1()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(label),
                                )
                                .child(
                                    div()
                                        .text_xl()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .when(label == t::CURRENT_RATE, |v| {
                                            v.text_color(cx.theme().chart_2)
                                        })
                                        .child(value),
                                )
                        })),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .child(series.graph(false, cx)),
                )
            })
    }
    fn choose_directory(&mut self, cx: &mut Context<Self>) {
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
                let _ = this.update(cx, |this, cx| {
                    this.controller
                        .configure(|p| p.directory = Some(path.to_owned()));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn settings(&self, cx: &Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let section = self.pages.section;
        let scope = if self.controller.settings_failed() {
            t::UNSAVED
        } else {
            t::SCOPE
        };
        let limits = *cx.global::<Limits>();
        let row = |label: &'static str| {
            h_flex()
                .h_12()
                .flex_shrink_0()
                .justify_between()
                .border_b_1()
                .border_color(border)
                .child(label)
        };
        h_flex()
            .flex_1()
            .min_h_0()
            .items_start()
            .child(
                v_flex()
                    .w_48()
                    .h_full()
                    .p_3()
                    .gap_1()
                    .border_r_1()
                    .border_color(border)
                    .bg(cx.theme().sidebar)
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
                v_flex()
                    .flex_1()
                    .id("settings-content")
                    .h_full()
                    .overflow_y_scroll()
                    .max_w(rems(48.))
                    .p_6()
                    .gap_2()
                    .child(
                        div().text_lg().font_weight(FontWeight::MEDIUM).child(
                            [t::APPEARANCE, t::DOWNLOADS, t::SHORTCUTS, t::UPDATES][section],
                        ),
                    )
                    .when(section == 1, |view| {
                        view.child(div().text_color(muted).text_sm().mb_3().child(scope))
                            .child(
                                row(t::DEFAULT_LOCATION).child(
                                    h_flex()
                                        .gap_2()
                                        .child(
                                            Button::new("reset-directory")
                                                .ghost()
                                                .small()
                                                .label(t::SYSTEM_DIR)
                                                .disabled(
                                                    self.controller
                                                        .preferences()
                                                        .directory
                                                        .is_none(),
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.controller
                                                        .configure(|p| p.directory = None);
                                                    cx.notify()
                                                })),
                                        )
                                        .child(
                                            Button::new("choose-directory")
                                                .outline()
                                                .small()
                                                .label(t::BROWSE)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.choose_directory(cx)
                                                })),
                                        ),
                                ),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(muted)
                                    .child(self.controller.downloads()),
                            )
                            .children(limits.controls().into_iter().map(
                                |(key, label, choices, index)| {
                                    row(label).child(
                                        TabBar::new(key)
                                            .segmented()
                                            .small()
                                            .children(choices.iter().copied())
                                            .selected_index(index)
                                            .on_click(cx.listener(
                                                move |this, i: &usize, _, cx| {
                                                    let mut updated = *cx.global::<Limits>();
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
                            ))
                    })
                    .when(section == 3, |view| {
                        let p = self.controller.preferences();
                        let address = self.repository.read(cx).value();
                        let changed = address.trim() != p.repository;
                        let status = self.controller.release();
                        let invalid =
                            !address.trim().is_empty() && !rainfall_app::valid_repository(&address);
                        let message = if invalid {
                            t::INVALID_REPO
                        } else if changed {
                            ""
                        } else {
                            match &status {
                                Release::Checking => t::CHECKING,
                                Release::Current => t::CURRENT,
                                Release::Failed => t::CHECK_FAILED,
                                Release::Unavailable => t::MISSING_RELEASE,
                                Release::Invalid => t::INVALID_REPO,
                                _ => "",
                            }
                        };
                        view.child(
                            div()
                                .text_color(muted)
                                .text_sm()
                                .mb_3()
                                .child(t::RELEASE_HINT),
                        )
                        .child(t::REPOSITORY)
                        .child(Input::new(&self.repository))
                        .child(
                            h_flex()
                                .gap_3()
                                .child(
                                    Button::new("check-release")
                                        .label(if changed && address.trim().is_empty() {
                                            t::CLEAR_REPO
                                        } else if changed {
                                            t::SAVE_CHECK
                                        } else {
                                            t::CHECK_NOW
                                        })
                                        .disabled(
                                            invalid
                                                || (!changed
                                                    && (address.trim().is_empty()
                                                        || status == Release::Checking)),
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.controller
                                                .check_updates(&this.repository.read(cx).value());
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(if invalid { cx.theme().danger } else { muted })
                                        .child(message),
                                ),
                        )
                        .child(
                            row(t::AUTO_CHECK).child(
                                TabBar::new("automatic")
                                    .segmented()
                                    .small()
                                    .children(t::AUTO_OPTIONS)
                                    .selected_index(usize::from(p.automatic))
                                    .on_click(cx.listener(|this, i: &usize, _, cx| {
                                        this.controller.configure(|p| p.automatic = *i == 1);
                                        cx.notify();
                                    })),
                            ),
                        )
                        .when(self.controller.settings_failed(), |v| v.child(t::UNSAVED))
                    })
                    .when(section == 2, |view| {
                        view.children(t::KEYS.map(|(label, keys)| {
                            row(label).child(div().text_color(muted).child(keys))
                        }))
                    })
                    .when(section == 0, |view| {
                        view.child(div().text_color(muted).text_sm().mb_3().child(scope))
                            .child(
                                row(t::THEME).child(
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
                                            theme::sync(&this.controller.preferences(), w, cx);
                                            cx.notify();
                                        })),
                                ),
                            )
                            .child(
                                row(t::DENSITY).child(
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
                                row(t::OVERVIEW).child(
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
                    }),
            )
    }
}

#[derive(Clone, Copy)]
pub(super) struct Limits {
    parallel: usize,
    connections: usize,
    retries: usize,
    speed: usize,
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
    use super::{Limits, Pages, t};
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
