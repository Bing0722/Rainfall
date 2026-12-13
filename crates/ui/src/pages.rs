use super::*;
use component::{Selectable, Theme, ThemeMode};

#[derive(Default)]
pub(super) struct Pages {
    pub(super) current: usize,
    theme: usize,
    density: usize,
    overview: usize,
    range: usize,
    shortcuts: bool,
}

impl Pages {
    pub(super) fn sync_theme(&self, w: &mut Window, cx: &mut App) {
        match self.theme {
            1 => Theme::change(ThemeMode::Light, Some(w), cx),
            2 => Theme::change(ThemeMode::Dark, Some(w), cx),
            _ => Theme::sync_system_appearance(Some(w), cx),
        }
    }

    pub(super) fn row_height(&self) -> f32 {
        [1.875, 2., 2.5][self.density]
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

impl Shell {
    pub(super) fn navigate(&mut self, index: usize, w: &mut Window, cx: &mut Context<Self>) {
        self.pages.current = index;
        self.focus.focus(w, cx);
        cx.notify();
    }

    pub(super) fn statistics(&self, cx: &Context<Self>) -> impl IntoElement {
        v_flex()
            .flex_1()
            .min_h_0()
            .p_4()
            .child(
                h_flex()
                    .justify_between()
                    .child(div().font_weight(FontWeight::MEDIUM).child(t::SPEED))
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
            .child(
                v_flex()
                    .flex_1()
                    .gap_3()
                    .items_center()
                    .justify_center()
                    .text_color(cx.theme().muted_foreground)
                    .child(Icon::new(Glyph::ChartLine).size_8())
                    .child(t::no_samples(self.pages.range)),
            )
    }

    pub(super) fn settings(&self, cx: &Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let shortcuts = self.pages.shortcuts;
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
                            (false, "appearance", Glyph::SunMoon, t::APPEARANCE),
                            (true, "keys", Glyph::Keyboard, t::SHORTCUTS),
                        ]
                        .map(|(keys, id, icon, label)| {
                            Button::new(id)
                                .ghost()
                                .icon(Icon::new(icon))
                                .label(label)
                                .selected(keys == shortcuts)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.pages.shortcuts = keys;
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
                        div()
                            .text_lg()
                            .font_weight(FontWeight::MEDIUM)
                            .child(if shortcuts {
                                t::SHORTCUTS
                            } else {
                                t::APPEARANCE
                            }),
                    )
                    .when(shortcuts, |view| {
                        view.children(t::KEYS.map(|(label, keys)| {
                            row(label).child(div().text_color(muted).child(keys))
                        }))
                    })
                    .when(!shortcuts, |view| {
                        view.child(div().text_color(muted).text_sm().mb_3().child(t::SCOPE))
                            .child(
                                row(t::THEME).child(
                                    TabBar::new("theme")
                                        .segmented()
                                        .small()
                                        .children(t::THEMES)
                                        .selected_index(self.pages.theme)
                                        .on_click(cx.listener(|this, i: &usize, w, cx| {
                                            this.pages.theme = *i;
                                            this.pages.sync_theme(w, cx);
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
                                            cx.notify();
                                        })),
                                ),
                            )
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::Pages;
    #[test]
    fn overview_reserves_ten_rows_regardless_of_task_count() {
        let mut pages = Pages::default();
        assert!(!pages.show_overview(35.));
        assert!(pages.show_overview(42.));
        pages.density = 2;
        assert!(!pages.show_overview(42.));
        pages.overview = 1;
        assert!(pages.show_overview(35.));
        pages.overview = 2;
        assert!(!pages.show_overview(80.));
    }
}
