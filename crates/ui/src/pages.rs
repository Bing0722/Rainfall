use super::*;
use component::{
    color_picker::{ColorPicker, ColorPickerEvent, ColorPickerState},
    kbd::Kbd,
    popover::Popover,
    scroll::ScrollableElement as _,
};
use rainfall_app::{
    MirrorKind, MirrorRule, NetworkPolicy, ProxyMode, SplitMode, format_rule_list, parse_rule_list,
};

pub(super) const SECTION_APPEARANCE: usize = 0;
pub(super) const SECTION_DOWNLOADS: usize = 1;
pub(super) const SECTION_NETWORK: usize = 2;
pub(super) const SECTION_SHORTCUTS: usize = 3;
pub(super) const SECTION_UPDATES: usize = 4;

/// 限制阅读宽度，缩放或小窗口时为点击遮罩留出空间。
fn console_size(view: Size<Pixels>, rem: Pixels, maximized: bool) -> Size<Pixels> {
    let (width, height) = if maximized { (68., 50.) } else { (64., 46.) };
    size(
        (view.width - rem * 3.).max(px(0.)).min(rem * width),
        (view.height - rem * 3.).max(px(0.)).min(rem * height),
    )
}

#[derive(Default)]
pub(super) struct Pages {
    pub(super) current: usize,
    theme: usize,
    backdrop: usize,
    pub(super) density: usize,
    pub(super) list_style: usize,
    overview: usize,
    pub(super) toast_placement: usize,
    range: usize,
    outcome_period: usize,
    section: usize,
    peak_velocity: bool,
}

impl Pages {
    pub(super) fn restored(p: &rainfall_app::Preferences) -> Self {
        Self {
            theme: p.theme,
            backdrop: p.backdrop,
            density: p.density,
            list_style: p.list_style,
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

/// 网络与镜像设置页的输入状态与实时路线测试草稿（ADR-031）。
pub(super) struct NetworkEditor {
    proxy_mode_draft: ProxyMode,
    proxy_input: Entity<InputState>,
    direct_rules_input: Entity<InputState>,
    proxy_rules_input: Entity<InputState>,
    hf_mirror_input: Entity<InputState>,
    gh_mirror_input: Entity<InputState>,
    probe_url_input: Entity<InputState>,
    error: Option<&'static str>,
}

fn mirror_target(policy: &NetworkPolicy, kind: MirrorKind) -> String {
    policy
        .mirrors
        .iter()
        .find(|m| m.kind == kind)
        .map(|m| m.target.clone())
        .unwrap_or_default()
}

fn mirror_enabled(policy: &NetworkPolicy, kind: MirrorKind) -> bool {
    policy
        .mirrors
        .iter()
        .find(|m| m.kind == kind)
        .is_some_and(|m| m.enabled)
}

fn ensure_mirror_mut(policy: &mut NetworkPolicy, kind: MirrorKind) -> &mut MirrorRule {
    if let Some(ix) = policy.mirrors.iter().position(|m| m.kind == kind) {
        return &mut policy.mirrors[ix];
    }
    let rule = match kind {
        MirrorKind::ReplaceHost => MirrorRule {
            name: t::NET_MIRROR_HF_NAME.into(),
            enabled: false,
            match_hosts: vec!["huggingface.co".into()],
            path_prefixes: Vec::new(),
            kind: MirrorKind::ReplaceHost,
            target: "hf-mirror.com".into(),
        },
        MirrorKind::PrefixUrl => MirrorRule {
            name: t::NET_MIRROR_GH_NAME.into(),
            enabled: false,
            match_hosts: vec!["github.com".into(), "raw.githubusercontent.com".into()],
            path_prefixes: Vec::new(),
            kind: MirrorKind::PrefixUrl,
            target: String::new(),
        },
    };
    policy.mirrors.push(rule);
    policy
        .mirrors
        .last_mut()
        .expect("just pushed mirror rule exists")
}

fn map_network_error(code: &'static str) -> &'static str {
    match code {
        "manual proxy requires address" => t::NET_ERR_PROXY_REQUIRED,
        "proxy credentials must not be stored in settings" => t::NET_ERR_PROXY_CREDS,
        "invalid proxy url" | "unsupported proxy scheme or missing host" | "proxy url too long" => {
            t::NET_ERR_PROXY_SCHEME
        }
        "enabled mirror requires a target" => t::NET_ERR_MIRROR_TARGET_REQUIRED,
        "invalid mirror url"
        | "mirror url must use http or https"
        | "mirror url must not embed credentials"
        | "mirror target too long" => t::NET_ERR_MIRROR_URL,
        _ => t::NET_ERR_GENERIC,
    }
}

impl NetworkEditor {
    pub(super) fn new(policy: &NetworkPolicy, w: &mut Window, cx: &mut Context<Shell>) -> Self {
        let proxy_input = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder(t::NET_PROXY_URL_PLACEHOLDER)
                .default_value(policy.proxy_url.clone())
        });
        let direct_rules_input = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder(t::NET_CUSTOM_DIRECT_PLACEHOLDER)
                .default_value(format_rule_list(&policy.direct_rules))
        });
        let proxy_rules_input = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder(t::NET_CUSTOM_PROXY_PLACEHOLDER)
                .default_value(format_rule_list(&policy.proxy_rules))
        });
        let hf_mirror_input = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder("hf-mirror.com")
                .default_value(mirror_target(policy, MirrorKind::ReplaceHost))
        });
        let gh_mirror_input = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder(t::NET_MIRROR_GH_PLACEHOLDER)
                .default_value(mirror_target(policy, MirrorKind::PrefixUrl))
        });
        let probe_url_input = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder(t::NET_TESTER_PLACEHOLDER)
                .default_value(t::NET_TESTER_EXAMPLES[0].1)
        });

        cx.subscribe_in(
            &proxy_input,
            w,
            |this, _, event: &InputEvent, w, cx| match event {
                InputEvent::Change if this.network.error.take().is_some() => cx.notify(),
                InputEvent::PressEnter { .. } => this.apply_manual_proxy(w, cx),
                _ => {}
            },
        )
        .detach();
        for rules_input in [&direct_rules_input, &proxy_rules_input] {
            cx.subscribe_in(
                rules_input,
                w,
                |this, _, event: &InputEvent, w, cx| match event {
                    InputEvent::Change if this.network.error.take().is_some() => cx.notify(),
                    InputEvent::PressEnter { .. } => this.save_custom_rules(w, cx),
                    _ => {}
                },
            )
            .detach();
        }
        cx.subscribe_in(
            &hf_mirror_input,
            w,
            |this, _, event: &InputEvent, w, cx| match event {
                InputEvent::Change if this.network.error.take().is_some() => cx.notify(),
                InputEvent::PressEnter { .. } => {
                    this.save_mirror_target(MirrorKind::ReplaceHost, w, cx)
                }
                _ => {}
            },
        )
        .detach();
        cx.subscribe_in(
            &gh_mirror_input,
            w,
            |this, _, event: &InputEvent, w, cx| match event {
                InputEvent::Change if this.network.error.take().is_some() => cx.notify(),
                InputEvent::PressEnter { .. } => {
                    this.save_mirror_target(MirrorKind::PrefixUrl, w, cx)
                }
                _ => {}
            },
        )
        .detach();
        cx.subscribe(&probe_url_input, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();

        Self {
            proxy_mode_draft: policy.proxy_mode,
            proxy_input,
            direct_rules_input,
            proxy_rules_input,
            hf_mirror_input,
            gh_mirror_input,
            probe_url_input,
            error: None,
        }
    }
}

impl Shell {
    pub(super) fn navigate(&mut self, index: usize, w: &mut Window, cx: &mut Context<Self>) {
        if index == 2 {
            if w.has_active_dialog(cx) {
                return;
            }
            if self.ctrl_frozen {
                let was_frozen = self.is_refresh_frozen();
                self.ctrl_frozen = false;
                self.sync_freeze_state(was_frozen, w, cx);
            }
            // 让 Dialog 管理遮罩、焦点栈与 Esc。底层页面及其选中项保持原样。
            let shell = cx.weak_entity();
            let indicator = gpui_kit::base::motion::TransitionState::<f32>::default();
            w.open_dialog(cx, move |dialog, w, cx| {
                let bounds = console_size(w.viewport_size(), w.rem_size(), w.is_maximized());
                let dialog = kit::apply_overlay_surface(
                    dialog
                        .centered()
                        .overlay_closable(true)
                        .keyboard(true)
                        .w(bounds.width)
                        .h(bounds.height)
                        .p_0()
                        .overflow_hidden(),
                    cx,
                );
                // 默认弹窗主体会整体滚动，使用独立内容容器将滚动限制到右侧表单。
                let shell = shell.clone();
                let indicator = indicator.clone();
                dialog.content(move |content, w, cx| {
                    let body = shell.update(cx, |this, cx| {
                        // 同一次打开共享动效状态，连续点击时从当前显示位置转向。
                        let offset = indicator
                            .sample(
                                this.pages.section as f32,
                                gpui_kit::base::motion::Transition::new(
                                    std::time::Duration::from_millis(180),
                                ),
                                w,
                                cx,
                            )
                            .value;
                        this.settings(offset, cx).into_any_element()
                    });
                    content.min_h_0().overflow_hidden().children(body.ok())
                })
            });
            cx.notify();
            return;
        }
        self.pages.current = index;
        self.inspected_id = None;
        self.focus.focus(w, cx);
        cx.notify();
    }

    /// 校验并热更新引擎与持久化中的网络策略；失败时保留旧策略并展示行内提示。
    fn commit_network_policy(
        &mut self,
        next: NetworkPolicy,
        toast_on_save: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if let Err(code) = next.validate() {
            self.network.error = Some(map_network_error(code));
            cx.notify();
            return false;
        }
        match self.controller.set_network_policy(next.clone()) {
            Ok(()) => {
                self.network.proxy_mode_draft = next.proxy_mode;
                self.network.error = None;
                if toast_on_save {
                    self.notify_toast(
                        w,
                        cx,
                        toast::ToastKind::Success,
                        t::TOAST_NETWORK_SAVED_TITLE,
                        t::TOAST_NETWORK_SAVED_BODY,
                    );
                }
                cx.notify();
                true
            }
            Err(fault) => {
                self.fault = Some(fault);
                cx.notify();
                false
            }
        }
    }

    fn select_proxy_mode(&mut self, mode: ProxyMode, w: &mut Window, cx: &mut Context<Self>) {
        self.network.proxy_mode_draft = mode;
        self.network.error = None;
        let mut next = self.controller.preferences().network;
        next.proxy_mode = mode;
        if mode == ProxyMode::Manual {
            let typed = self.network.proxy_input.read(cx).value().trim().to_owned();
            if typed.is_empty() {
                // 切到手动代理但地址尚为空时，先展开地址栏并等待用户填写，避免回弹到旧标签。
                self.network.proxy_input.focus_handle(cx).focus(w, cx);
                cx.notify();
                return;
            }
            next.proxy_url = typed;
        }
        self.commit_network_policy(next, false, w, cx);
    }

    fn apply_manual_proxy(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let mut next = self.controller.preferences().network;
        next.proxy_mode = self.network.proxy_mode_draft;
        next.proxy_url = self.network.proxy_input.read(cx).value().trim().to_owned();
        if next.proxy_mode == ProxyMode::Manual && next.proxy_url.is_empty() {
            self.network.error = Some(t::NET_ERR_PROXY_REQUIRED);
            cx.notify();
            return;
        }
        self.commit_network_policy(next, true, w, cx);
    }

    fn save_custom_rules(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let mut next = self.controller.preferences().network;
        let direct = parse_rule_list(&self.network.direct_rules_input.read(cx).value());
        let proxy = parse_rule_list(&self.network.proxy_rules_input.read(cx).value());
        let direct_fmt = format_rule_list(&direct);
        let proxy_fmt = format_rule_list(&proxy);
        next.direct_rules = direct;
        next.proxy_rules = proxy;
        if self.commit_network_policy(next, true, w, cx) {
            self.network
                .direct_rules_input
                .update(cx, |s, cx| s.set_value(direct_fmt, w, cx));
            self.network
                .proxy_rules_input
                .update(cx, |s, cx| s.set_value(proxy_fmt, w, cx));
        }
    }

    fn toggle_mirror(
        &mut self,
        kind: MirrorKind,
        enabled: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut next = self.controller.preferences().network;
        let typed = match kind {
            MirrorKind::ReplaceHost => self.network.hf_mirror_input.read(cx).value(),
            MirrorKind::PrefixUrl => self.network.gh_mirror_input.read(cx).value(),
        };
        let rule = ensure_mirror_mut(&mut next, kind);
        rule.target = typed.trim().to_owned();
        rule.enabled = enabled;
        self.commit_network_policy(next, false, w, cx);
    }

    fn save_mirror_target(&mut self, kind: MirrorKind, w: &mut Window, cx: &mut Context<Self>) {
        let mut next = self.controller.preferences().network;
        let typed = match kind {
            MirrorKind::ReplaceHost => self.network.hf_mirror_input.read(cx).value(),
            MirrorKind::PrefixUrl => self.network.gh_mirror_input.read(cx).value(),
        };
        let trimmed = typed.trim().to_owned();
        let rule = ensure_mirror_mut(&mut next, kind);
        rule.target = trimmed.clone();
        if self.commit_network_policy(next, true, w, cx) {
            let input = match kind {
                MirrorKind::ReplaceHost => &self.network.hf_mirror_input,
                MirrorKind::PrefixUrl => &self.network.gh_mirror_input,
            };
            input.update(cx, |s, cx| s.set_value(trimmed, w, cx));
        }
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
        let list_style_ix = self.pages.list_style;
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
            let s_list_style = shell.clone();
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
                .w(rems(27.))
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
                        .small()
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
                        .small()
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
                        .small()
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
                    t::LIST_STYLE,
                    TabBar::new("quick-list-style")
                        .segmented()
                        .small()
                        .children(t::LIST_STYLES)
                        .selected_index(list_style_ix)
                        .on_click(move |ix: &usize, _, cx| {
                            let i = *ix;
                            let _ = s_list_style.update(cx, |this, cx| {
                                this.pages.list_style = i;
                                this.controller.configure(|p| p.list_style = i);
                                cx.notify();
                            });
                        })
                        .into_any_element(),
                ))
                .child(group(
                    t::OVERVIEW,
                    TabBar::new("quick-overview")
                        .segmented()
                        .small()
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
                        .small()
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
                            .h_8()
                            .w_full()
                            .label(t::OPEN_FULL_SETTINGS)
                            .on_click(move |_, w, cx| {
                                let _ = s_open.update(cx, |this, cx| {
                                    this.pages.set_section(SECTION_APPEARANCE);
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
        let outcomes = list_ref.outcomes(self.pages.outcome_period);
        let values = [
            outcomes.total.to_string(),
            outcomes.completed.to_string(),
            outcomes.failed.to_string(),
            outcomes
                .success()
                .map(|p| format!("{p:.1}%"))
                .unwrap_or_else(|| t::UNKNOWN.into()),
            list::bytes(outcomes.bytes),
            outcomes
                .bytes
                .checked_div(outcomes.completed as i64)
                .map(list::bytes)
                .unwrap_or_else(|| t::UNKNOWN.into()),
        ];
        let summary =
            hero::whisper_card(cx)
                .flex_none()
                .px_4()
                .py_3()
                .gap_2()
                .child(
                    h_flex()
                        .justify_between()
                        .gap_2()
                        .text_xs()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(t::OUTCOMES))
                        .when(!narrow, |bar| {
                            bar.child(div().text_color(muted).child(t::OUTCOME_HELP))
                        })
                        .child(
                            TabBar::new("outcome-period")
                                .segmented()
                                .small()
                                .children(t::PERIODS)
                                .selected_index(self.pages.outcome_period)
                                .on_click(cx.listener(|this, i: &usize, _, cx| {
                                    this.pages.outcome_period = *i;
                                    cx.notify()
                                })),
                        ),
                )
                .child(
                    h_flex().w_full().gap_2().children(
                        t::OUTCOME_LABELS
                            .into_iter()
                            .zip(values)
                            .map(|(label, value)| {
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1()
                                    .child(div().text_xs().text_color(muted).child(label))
                                    .child(
                                        div()
                                            .font_family(display_family.clone())
                                            .text_lg()
                                            .font_weight(FontWeight::MEDIUM)
                                            .truncate()
                                            .child(value),
                                    )
                            }),
                    ),
                );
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
            .child(summary)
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

    // 各卡片单独构建，避免调试版将整页控件的临时值堆在同一个栈帧内。
    fn settings(&self, offset: f32, cx: &Context<Self>) -> impl IntoElement {
        #[inline(never)]
        fn settings_card<E: IntoElement>(build: impl FnOnce() -> E) -> AnyElement {
            build().into_any_element()
        }
        let theme = cx.theme();
        let border = theme.border;
        let row_divider = theme.table_row_border;
        let muted = theme.muted_foreground;
        let mono_family = theme.mono_font_family.clone();
        let section = self.pages.section;
        let prefs = self.controller.preferences();
        let limits = *cx.global::<Limits>();
        let row = move |label: &'static str, last: bool| {
            h_flex()
                .min_h_11()
                .py_2()
                .gap_3()
                .flex_shrink_0()
                .items_center()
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

        let sections = [
            (
                SECTION_APPEARANCE,
                "appearance",
                Glyph::SunMoon,
                t::APPEARANCE,
            ),
            (SECTION_DOWNLOADS, "transfer", Glyph::Gauge, t::DOWNLOADS),
            (
                SECTION_NETWORK,
                "network",
                Glyph::Network,
                t::NETWORK_SETTINGS,
            ),
            (SECTION_SHORTCUTS, "keys", Glyph::Keyboard, t::SHORTCUTS),
            (SECTION_UPDATES, "updates", Glyph::RotateCw, t::UPDATES),
        ];
        let form = v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .child(
                h_flex()
                    .h_12()
                    .flex_none()
                    .items_center()
                    .px_5()
                    .border_b_1()
                    .border_color(border)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(sections[section].3),
            );
        h_flex()
            .size_full()
            .min_h_0()
            .font(theme::ui_font(cx))
            .text_base()
            .items_stretch()
            .child(
                v_flex()
                    .w(rems(11.))
                    .flex_none()
                    .h_full()
                    .p_3()
                    .gap_1()
                    .border_r_1()
                    .border_color(border)
                    .bg(theme.sidebar)
                    .child(
                        h_flex()
                            .h_9()
                            .px_3()
                            .items_center()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t::PAGES[2]),
                    )
                    .child(
                        v_flex()
                            .relative()
                            .gap_1()
                            .child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .right_0()
                                    .top(rems(offset * 2.25))
                                    .h_8()
                                    .rounded_md()
                                    .bg(theme.sidebar_accent)
                                    .child(
                                        div()
                                            .absolute()
                                            .left_0()
                                            .top_2()
                                            .h_4()
                                            .w_1()
                                            .rounded_full()
                                            .bg(theme.primary),
                                    ),
                            )
                            .children(sections.map(|(keys, id, icon, label)| {
                                // `Button::label` 内部默认居中；侧栏导航使用占满宽度的子行实现稳定左对齐。
                                Button::new(id)
                                    .ghost()
                                    .h_8()
                                    .px_3()
                                    .accessibility_label(label)
                                    .child(
                                        h_flex()
                                            .w_full()
                                            .items_center()
                                            .gap_2()
                                            .child(Icon::new(icon).small())
                                            .child(label),
                                    )
                                    .when(keys == section, |button| {
                                        button
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.sidebar_accent_foreground)
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.pages.set_section(keys);
                                        cx.notify();
                                    }))
                            })),
                    ),
            )
            .child(
                form.child(
                    v_flex()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .overflow_y_scrollbar()
                        // 滚动句柄由包装层持有，避免长表单的偏移传给下一个分区。
                        .id(("settings-content", section))
                        .p_5()
                        .gap_4()
                        .when(self.controller.settings_failed(), |view| {
                            view.child(kit::StatusBanner::new(
                                kit::Tone::Danger,
                                Glyph::CircleAlert,
                                t::UNSAVED,
                            ))
                        })
                        .when(section == SECTION_APPEARANCE, |view| {
                            let code_err_msg = self.customizer.code_error.map(|e| match e {
                                theme::CodeError::UnsupportedVersion => t::CODE_UNSUPPORTED,
                                theme::CodeError::InvalidFormat => t::CODE_INVALID,
                            });
                            let basic_card = settings_card(|| {
                                hero::whisper_card(cx)
                                    .w_full()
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
                                        row(t::LIST_STYLE, false).child(
                                            TabBar::new("list-style")
                                                .segmented()
                                                .small()
                                                .children(t::LIST_STYLES)
                                                .selected_index(self.pages.list_style)
                                                .on_click(cx.listener(|this, i: &usize, _, cx| {
                                                    this.pages.list_style = *i;
                                                    this.controller
                                                        .configure(|p| p.list_style = *i);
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
                                                        .h_8()
                                                        .px_3()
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
                                    )
                            });
                            // 五种子派生色板与 RF1 分享码卡片
                            let palette_card = settings_card(|| {
                                hero::whisper_card(cx)
                                    .w_full()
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
                                                    .small()
                                                    .h_7()
                                                    .px_2p5()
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
                                                                .small()
                                                                .h_7()
                                                                .px_2p5()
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
                                                                .small()
                                                                .h_8(),
                                                                cx,
                                                            )),
                                                    )
                                                    .child(
                                                        Button::new("apply-share-code")
                                                            .outline()
                                                            .small()
                                                            .h_8()
                                                            .px_3()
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
                                                            .h_8()
                                                            .px_3()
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
                                    )
                            });
                            view.child(basic_card).child(palette_card)
                        })
                        .when(section == SECTION_DOWNLOADS, |view| {
                            let all_controls = limits.controls();
                            let (transfer_controls, close_controls): (Vec<_>, Vec<_>) =
                                all_controls
                                    .into_iter()
                                    .partition(|(key, _, _, _)| *key != "close");
                            let transfer_last = transfer_controls.len().saturating_sub(1);

                            let transfer_card = settings_card(|| {
                                hero::whisper_card(cx).w_full().px_4().py_1().children(
                                    transfer_controls.into_iter().enumerate().map(
                                        |(c_ix, (key, label, choices, index))| {
                                            row(label, c_ix == transfer_last).child(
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
                                    ),
                                )
                            });

                            let behavior_card = settings_card(|| {
                                hero::whisper_card(cx)
                                    .w_full()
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
                                                    .items_center()
                                                    .child(t::DEFAULT_LOCATION)
                                                    .child(
                                                        h_flex()
                                                            .gap_2()
                                                            .child(
                                                                Button::new("reset-directory")
                                                                    .ghost()
                                                                    .small()
                                                                    .h_8()
                                                                    .px_2p5()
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
                                                                    .h_8()
                                                                    .px_3()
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
                                    .children(close_controls.into_iter().map(
                                        |(key, label, choices, index)| {
                                            row(label, false).child(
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
                                    ))
                                    .child(
                                        row(t::COMPLETION, false).child(
                                            TabBar::new("completion-action")
                                                .segmented()
                                                .small()
                                                .children(t::COMPLETION_OPTIONS)
                                                .selected_index(prefs.completion)
                                                .on_click(cx.listener(|this, i: &usize, _, cx| {
                                                    this.controller
                                                        .configure(|p| p.completion = *i);
                                                    cx.notify();
                                                })),
                                        ),
                                    )
                                    .child(
                                        row(t::CLASSIFY, false).child(
                                            TabBar::new("classify")
                                                .segmented()
                                                .small()
                                                .children(t::AUTO_OPTIONS)
                                                .selected_index(usize::from(prefs.classify))
                                                .on_click(cx.listener(|this, i: &usize, _, cx| {
                                                    this.controller
                                                        .configure(|p| p.classify = *i == 1);
                                                    cx.notify();
                                                })),
                                        ),
                                    )
                                    .child(
                                        row(t::CLIPBOARD_MONITOR, true).child(
                                            TabBar::new("clipboard-monitor")
                                                .segmented()
                                                .small()
                                                .children(t::AUTO_OPTIONS)
                                                .selected_index(usize::from(
                                                    prefs.clipboard_monitor,
                                                ))
                                                .on_click(cx.listener(|this, i: &usize, _, cx| {
                                                    this.controller.configure(|p| {
                                                        p.clipboard_monitor = *i == 1
                                                    });
                                                    cx.notify();
                                                })),
                                        ),
                                    )
                            });

                            view.child(transfer_card).child(behavior_card)
                        })
                        .when(section == SECTION_NETWORK, |view| {
                            let net = &prefs.network;
                            let show_proxy_input = self.network.proxy_mode_draft
                                == ProxyMode::Manual
                                || !net.proxy_url.is_empty();
                            let hf_enabled = mirror_enabled(net, MirrorKind::ReplaceHost);
                            let gh_enabled = mirror_enabled(net, MirrorKind::PrefixUrl);
                            let probe_url =
                                self.network.probe_url_input.read(cx).value().to_string();
                            let probe_trace = net.preview(&probe_url, RouteOverride::Auto);
                            let probe_origin_host = kit::extract_host(&probe_url);

                            type ToggleCallback =
                                Box<dyn Fn(&bool, &mut Window, &mut App) + 'static>;
                            let switch_row =
                                |id: &'static str,
                                 title: &'static str,
                                 desc: &'static str,
                                 checked: bool,
                                 last: bool,
                                 on_toggle: ToggleCallback| {
                                    h_flex()
                                        .min_h_12()
                                        .py_2()
                                        .gap_3()
                                        .justify_between()
                                        .items_center()
                                        .when(!last, |r| r.border_b_1().border_color(row_divider))
                                        .child(
                                            v_flex()
                                                .flex_1()
                                                .min_w_0()
                                                .gap_0p5()
                                                .child(div().text_sm().child(title))
                                                .child(
                                                    div().text_xs().text_color(muted).child(desc),
                                                ),
                                        )
                                        .child(
                                            kit::styled_switch(id, checked, cx)
                                                .accessibility_label(title)
                                                .on_change(move |val, w, cx| on_toggle(val, w, cx)),
                                        )
                                };

                            // 卡片 1：代理出口、默认分流方向与域名规则组
                            let proxy_card = settings_card(|| {
                                hero::whisper_card(cx)
                                    .w_full()
                                    .px_4()
                                    .py_3()
                                    .gap_2()
                                    .child(
                                        v_flex()
                                            .gap_0p5()
                                            .pb_1()
                                            .child(
                                                div()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(t::NET_PROXY_CARD_TITLE),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(muted)
                                                    .child(t::NET_PROXY_CARD_HINT),
                                            ),
                                    )
                                    .child(
                                        row(t::NET_PROXY_MODE, false).child(
                                            TabBar::new("net-proxy-mode")
                                                .segmented()
                                                .small()
                                                .children(t::NET_PROXY_MODES)
                                                .selected_index(
                                                    self.network.proxy_mode_draft.index(),
                                                )
                                                .on_click(cx.listener(
                                                    |this, ix: &usize, w, cx| {
                                                        this.select_proxy_mode(
                                                            ProxyMode::from_index(*ix),
                                                            w,
                                                            cx,
                                                        );
                                                    },
                                                )),
                                        ),
                                    )
                                    .when(show_proxy_input, |card| {
                                        card.child(
                                            v_flex()
                                                .py_2()
                                                .gap_1p5()
                                                .border_b_1()
                                                .border_color(row_divider)
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.secondary_foreground)
                                                        .child(t::NET_PROXY_URL),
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
                                                                        &self.network.proxy_input,
                                                                    )
                                                                    .small()
                                                                    .h_8(),
                                                                    cx,
                                                                )),
                                                        )
                                                        .child(
                                                            Button::new("net-apply-proxy")
                                                                .outline()
                                                                .small()
                                                                .h_8()
                                                                .px_3()
                                                                .label(t::NET_APPLY)
                                                                .on_click(cx.listener(
                                                                    |this, _, w, cx| {
                                                                        this.apply_manual_proxy(
                                                                            w, cx,
                                                                        );
                                                                    },
                                                                )),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(muted)
                                                        .child(t::NET_PROXY_URL_HINT),
                                                ),
                                        )
                                    })
                                    .child(
                                        v_flex()
                                            .py_2()
                                            .gap_1p5()
                                            .border_b_1()
                                            .border_color(row_divider)
                                            .child(
                                                h_flex()
                                                    .justify_between()
                                                    .items_center()
                                                    .gap_3()
                                                    .child(t::NET_SPLIT_MODE)
                                                    .child(
                                                        TabBar::new("net-split-mode")
                                                            .segmented()
                                                            .small()
                                                            .children(t::NET_SPLIT_MODES)
                                                            .selected_index(net.split_mode.index())
                                                            .on_click(cx.listener(
                                                                |this, ix: &usize, w, cx| {
                                                                    let mut next = this
                                                                        .controller
                                                                        .preferences()
                                                                        .network;
                                                                    next.split_mode =
                                                                        SplitMode::from_index(*ix);
                                                                    this.commit_network_policy(
                                                                        next, false, w, cx,
                                                                    );
                                                                },
                                                            )),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(muted)
                                                    .child(t::NET_SPLIT_HINT),
                                            ),
                                    )
                                    .child(switch_row(
                                        "net-builtin-direct",
                                        t::NET_BUILTIN_DIRECT_TITLE,
                                        t::NET_BUILTIN_DIRECT_DESC,
                                        net.builtin_direct_mirrors,
                                        false,
                                        Box::new(cx.listener(|this, checked: &bool, w, cx| {
                                            let mut next = this.controller.preferences().network;
                                            next.builtin_direct_mirrors = *checked;
                                            this.commit_network_policy(next, false, w, cx);
                                        })),
                                    ))
                                    .child(switch_row(
                                        "net-builtin-hf",
                                        t::NET_BUILTIN_HF_TITLE,
                                        t::NET_BUILTIN_HF_DESC,
                                        net.builtin_proxy_huggingface,
                                        false,
                                        Box::new(cx.listener(|this, checked: &bool, w, cx| {
                                            let mut next = this.controller.preferences().network;
                                            next.builtin_proxy_huggingface = *checked;
                                            this.commit_network_policy(next, false, w, cx);
                                        })),
                                    ))
                                    .child(switch_row(
                                        "net-builtin-gh",
                                        t::NET_BUILTIN_GH_TITLE,
                                        t::NET_BUILTIN_GH_DESC,
                                        net.builtin_proxy_github,
                                        false,
                                        Box::new(cx.listener(|this, checked: &bool, w, cx| {
                                            let mut next = this.controller.preferences().network;
                                            next.builtin_proxy_github = *checked;
                                            this.commit_network_policy(next, false, w, cx);
                                        })),
                                    ))
                                    .child(
                                        v_flex()
                                            .pt_2()
                                            .gap_2p5()
                                            .child(
                                                v_flex()
                                                    .gap_1()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(theme.secondary_foreground)
                                                            .child(t::NET_CUSTOM_DIRECT),
                                                    )
                                                    .child(
                                                        div()
                                                            .font_family(mono_family.clone())
                                                            .child(kit::styled_input(
                                                                Input::new(
                                                                    &self
                                                                        .network
                                                                        .direct_rules_input,
                                                                )
                                                                .small()
                                                                .h_8(),
                                                                cx,
                                                            )),
                                                    ),
                                            )
                                            .child(
                                                v_flex()
                                                    .gap_1()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(theme.secondary_foreground)
                                                            .child(t::NET_CUSTOM_PROXY),
                                                    )
                                                    .child(
                                                        div()
                                                            .font_family(mono_family.clone())
                                                            .child(kit::styled_input(
                                                                Input::new(
                                                                    &self.network.proxy_rules_input,
                                                                )
                                                                .small()
                                                                .h_8(),
                                                                cx,
                                                            )),
                                                    ),
                                            )
                                            .child(
                                                h_flex().justify_end().child(
                                                    Button::new("net-save-rules")
                                                        .outline()
                                                        .small()
                                                        .h_8()
                                                        .px_3()
                                                        .label(t::NET_SAVE_RULES)
                                                        .on_click(cx.listener(|this, _, w, cx| {
                                                            this.save_custom_rules(w, cx);
                                                        })),
                                                ),
                                            ),
                                    )
                            });
                            // 卡片 2：镜像站加速与 0 字节回退
                            let mirror_card = settings_card(|| {
                                hero::whisper_card(cx)
                                    .w_full()
                                    .px_4()
                                    .py_3()
                                    .gap_3()
                                    .child(
                                        v_flex()
                                            .gap_0p5()
                                            .child(
                                                div()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(t::NET_MIRROR_CARD_TITLE),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(muted)
                                                    .child(t::NET_MIRROR_CARD_HINT),
                                            ),
                                    )
                                    .child(
                                        v_flex()
                                            .gap_2()
                                            .pb_3()
                                            .border_b_1()
                                            .border_color(row_divider)
                                            .child(
                                                h_flex()
                                                    .justify_between()
                                                    .items_center()
                                                    .gap_3()
                                                    .child(
                                                        v_flex()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .gap_0p5()
                                                            .child(
                                                                div()
                                                                    .text_sm()
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .child(t::NET_MIRROR_HF_NAME),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .text_color(muted)
                                                                    .child(t::NET_MIRROR_HF_DESC),
                                                            ),
                                                    )
                                                    .child(
                                                        kit::styled_switch(
                                                            "net-mirror-hf-switch",
                                                            hf_enabled,
                                                            cx,
                                                        )
                                                        .accessibility_label(t::NET_MIRROR_HF_NAME)
                                                        .on_change(cx.listener(
                                                            |this, checked: &bool, w, cx| {
                                                                this.toggle_mirror(
                                                                    MirrorKind::ReplaceHost,
                                                                    *checked,
                                                                    w,
                                                                    cx,
                                                                );
                                                            },
                                                        )),
                                                    ),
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
                                                                    &self.network.hf_mirror_input,
                                                                )
                                                                .small()
                                                                .h_8(),
                                                                cx,
                                                            )),
                                                    )
                                                    .child(
                                                        Button::new("net-save-hf-mirror")
                                                            .outline()
                                                            .small()
                                                            .h_8()
                                                            .px_3()
                                                            .label(t::NET_APPLY)
                                                            .on_click(cx.listener(
                                                                |this, _, w, cx| {
                                                                    this.save_mirror_target(
                                                                        MirrorKind::ReplaceHost,
                                                                        w,
                                                                        cx,
                                                                    );
                                                                },
                                                            )),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        v_flex()
                                            .gap_2()
                                            .child(
                                                h_flex()
                                                    .justify_between()
                                                    .items_center()
                                                    .gap_3()
                                                    .child(
                                                        v_flex()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .gap_0p5()
                                                            .child(
                                                                div()
                                                                    .text_sm()
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .child(t::NET_MIRROR_GH_NAME),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .text_color(muted)
                                                                    .child(t::NET_MIRROR_GH_DESC),
                                                            ),
                                                    )
                                                    .child(
                                                        kit::styled_switch(
                                                            "net-mirror-gh-switch",
                                                            gh_enabled,
                                                            cx,
                                                        )
                                                        .accessibility_label(t::NET_MIRROR_GH_NAME)
                                                        .on_change(cx.listener(
                                                            |this, checked: &bool, w, cx| {
                                                                this.toggle_mirror(
                                                                    MirrorKind::PrefixUrl,
                                                                    *checked,
                                                                    w,
                                                                    cx,
                                                                );
                                                            },
                                                        )),
                                                    ),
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
                                                                    &self.network.gh_mirror_input,
                                                                )
                                                                .small()
                                                                .h_8(),
                                                                cx,
                                                            )),
                                                    )
                                                    .child(
                                                        Button::new("net-save-gh-mirror")
                                                            .outline()
                                                            .small()
                                                            .h_8()
                                                            .px_3()
                                                            .label(t::NET_APPLY)
                                                            .on_click(cx.listener(
                                                                |this, _, w, cx| {
                                                                    this.save_mirror_target(
                                                                        MirrorKind::PrefixUrl,
                                                                        w,
                                                                        cx,
                                                                    );
                                                                },
                                                            )),
                                                    ),
                                            ),
                                    )
                            });
                            // 卡片 3：实时下载路线测试器
                            let tester_card = settings_card(|| {
                                hero::whisper_card(cx)
                                    .w_full()
                                    .px_4()
                                    .py_3()
                                    .gap_2p5()
                                    .child(
                                        h_flex()
                                            .justify_between()
                                            .items_start()
                                            .gap_2()
                                            .child(
                                                v_flex()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .gap_0p5()
                                                    .child(
                                                        div()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .child(t::NET_TESTER_CARD_TITLE),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(muted)
                                                            .child(t::NET_TESTER_CARD_HINT),
                                                    ),
                                            )
                                            .child(h_flex().gap_1().flex_none().children(
                                                t::NET_TESTER_EXAMPLES.into_iter().enumerate().map(
                                                    |(ix, (label, sample_url))| {
                                                        Button::new(("net-sample", ix as u64))
                                                            .ghost()
                                                            .small()
                                                            .h_7()
                                                            .px_2p5()
                                                            .label(label)
                                                            .on_click(cx.listener(
                                                                move |this, _, w, cx| {
                                                                    this.network
                                                                        .probe_url_input
                                                                        .update(cx, |s, cx| {
                                                                            s.set_value(
                                                                                sample_url, w, cx,
                                                                            )
                                                                        });
                                                                    cx.notify();
                                                                },
                                                            ))
                                                    },
                                                ),
                                            )),
                                    )
                                    .child(
                                        div().font_family(mono_family.clone()).child(
                                            kit::styled_input(
                                                Input::new(&self.network.probe_url_input)
                                                    .small()
                                                    .h_8()
                                                    .cleanable(true),
                                                cx,
                                            ),
                                        ),
                                    )
                                    .child(if let Some(trace) = probe_trace {
                                        let reason = trace.reason.clone();
                                        let effective = trace.effective_host.clone();
                                        let show_hop = effective.as_ref().is_some_and(|eff| {
                                            trace.uses_mirror()
                                                || probe_origin_host.as_deref()
                                                    != Some(eff.as_str())
                                        });
                                        let hop_text = show_hop.then(|| {
                                            format!(
                                                "{} → {}",
                                                probe_origin_host.as_deref().unwrap_or("—"),
                                                effective.as_deref().unwrap_or("—")
                                            )
                                        });
                                        let endpoint = trace
                                            .uses_proxy()
                                            .then(|| trace.proxy_endpoint.clone())
                                            .flatten();
                                        h_flex()
                                            .px_3()
                                            .py_2()
                                            .gap_2p5()
                                            .items_center()
                                            .rounded_md()
                                            .bg(theme.secondary.opacity(0.45))
                                            .border_1()
                                            .border_color(row_divider)
                                            .child(
                                                kit::RouteBadge::new(
                                                    "settings-route-preview",
                                                    trace,
                                                )
                                                .origin_url(probe_url)
                                                .predicted(true)
                                                .compact(false),
                                            )
                                            .child(
                                                v_flex()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .gap_0p5()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(theme.foreground)
                                                            .truncate()
                                                            .child(reason),
                                                    )
                                                    .when_some(hop_text, |col, hop| {
                                                        col.child(
                                                            div()
                                                                .text_xs()
                                                                .font_family(mono_family.clone())
                                                                .text_color(muted)
                                                                .truncate()
                                                                .child(hop),
                                                        )
                                                    }),
                                            )
                                            .when_some(endpoint, |bar, ep| {
                                                bar.child(
                                                    div()
                                                        .flex_none()
                                                        .text_xs()
                                                        .font_family(mono_family.clone())
                                                        .text_color(muted)
                                                        .child(ep),
                                                )
                                            })
                                            .into_any_element()
                                    } else {
                                        div()
                                            .px_3()
                                            .py_2()
                                            .rounded_md()
                                            .bg(theme.secondary.opacity(0.35))
                                            .text_xs()
                                            .text_color(muted)
                                            .child(t::ROUTE_PREVIEW_EMPTY)
                                            .into_any_element()
                                    })
                            });
                            view.when_some(self.network.error, |v, msg| {
                                v.child(kit::StatusBanner::new(
                                    kit::Tone::Danger,
                                    Glyph::CircleAlert,
                                    msg,
                                ))
                            })
                            .child(proxy_card)
                            .child(mirror_card)
                            .child(tester_card)
                        })
                        .when(section == SECTION_SHORTCUTS, |view| {
                            let total = t::KEYS.len();
                            view.child(hero::whisper_card(cx).w_full().px_4().py_1().children(
                                t::KEYS.into_iter().enumerate().map(|(ix, (label, keys))| {
                                    row(label, ix + 1 == total).child(Kbd::label(keys).outline())
                                }),
                            ))
                        })
                        .when(section == SECTION_UPDATES, |view| {
                            let status = self.controller.release();
                            let message = match &status {
                                Release::Checking => t::CHECKING,
                                Release::Current => t::CURRENT,
                                Release::Failed => t::CHECK_FAILED,
                                Release::Unavailable => t::MISSING_RELEASE,
                                _ => "",
                            };
                            let release_card = settings_card(|| {
                                hero::whisper_card(cx)
                                    .w_full()
                                    .px_4()
                                    .py_3()
                                    .gap_3()
                                    .child(
                                        h_flex()
                                            .gap_3()
                                            .items_center()
                                            .child(kit::app_mark(34., cx))
                                            .child(
                                                v_flex()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .gap_0p5()
                                                    .child(
                                                        div()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .child(format!(
                                                                "{} v{}",
                                                                t::APP,
                                                                env!("CARGO_PKG_VERSION")
                                                            )),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(muted)
                                                            .child(t::RELEASE_HINT),
                                                    ),
                                            ),
                                    )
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
                                            .items_center()
                                            .flex_wrap()
                                            .child(
                                                Button::new("check-release")
                                                    .small()
                                                    .h_8()
                                                    .px_3()
                                                    .label(t::CHECK_NOW)
                                                    .disabled(
                                                        status == Release::Checking
                                                            || status.is_downloading(),
                                                    )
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
                                            .when_some(status.info().cloned(), |row, info| {
                                                let summary = update_ui::settings_update_summary(
                                                    &info, &status,
                                                );
                                                let action_label =
                                                    update_ui::settings_update_action_label(
                                                        &status,
                                                    );
                                                let ready = matches!(status, Release::Ready { .. });
                                                row.child(
                                                    h_flex()
                                                        .gap_2()
                                                        .items_center()
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(if ready {
                                                                    theme.success
                                                                } else {
                                                                    theme.foreground
                                                                })
                                                                .child(summary),
                                                        )
                                                        .when_some(action_label, |bar, label| {
                                                            bar.child(
                                                                Button::new("settings-open-update")
                                                                    .when(ready, |b| b.primary())
                                                                    .when(!ready, |b| b.outline())
                                                                    .small()
                                                                    .h_8()
                                                                    .px_3()
                                                                    .icon(
                                                                        Icon::new(Glyph::ArrowUp)
                                                                            .small(),
                                                                    )
                                                                    .label(label)
                                                                    .on_click(cx.listener(
                                                                        |this, _, w, cx| {
                                                                            this.open_update_dialog(
                                                                            w, cx,
                                                                        );
                                                                        },
                                                                    )),
                                                            )
                                                        }),
                                                )
                                            }),
                                    )
                            });
                            let policy_card = settings_card(|| {
                                hero::whisper_card(cx)
                                    .w_full()
                                    .px_4()
                                    .py_1()
                                    .child(
                                        row(t::AUTO_CHECK, false).child(
                                            TabBar::new("automatic")
                                                .segmented()
                                                .small()
                                                .children(t::AUTO_OPTIONS)
                                                .selected_index(usize::from(prefs.automatic))
                                                .on_click(cx.listener(|this, i: &usize, _, cx| {
                                                    this.controller
                                                        .configure(|p| p.automatic = *i == 1);
                                                    cx.notify();
                                                })),
                                        ),
                                    )
                                    .child(
                                        row(t::UPDATE_AUTO_DOWNLOAD, true).child(
                                            TabBar::new("auto-download-update")
                                                .segmented()
                                                .small()
                                                .children(t::AUTO_OPTIONS)
                                                .selected_index(usize::from(
                                                    prefs.auto_download_update,
                                                ))
                                                .on_click(cx.listener(|this, i: &usize, _, cx| {
                                                    this.controller
                                                        .set_auto_download_update(*i == 1);
                                                    cx.notify();
                                                })),
                                        ),
                                    )
                            });
                            view.child(release_card).child(policy_card)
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
    use super::{
        Limits, MirrorKind, NetworkPolicy, Pages, ensure_mirror_mut, map_network_error, t,
    };

    #[test]
    fn console_stays_compact_and_leaves_overlay_visible() {
        use super::{console_size, px, size};
        let large = size(px(2400.), px(1400.));
        let small = size(px(900.), px(560.));
        assert_eq!(
            console_size(large, px(14.), false),
            size(px(896.), px(644.))
        );
        assert_eq!(console_size(large, px(14.), true), size(px(952.), px(700.)));
        assert_eq!(
            console_size(small, px(16.), false),
            size(px(852.), px(512.))
        );
    }

    #[test]
    fn maps_network_validation_errors_to_clear_chinese_copy() {
        assert_eq!(
            map_network_error("proxy credentials must not be stored in settings"),
            t::NET_ERR_PROXY_CREDS
        );
        assert_eq!(
            map_network_error("manual proxy requires address"),
            t::NET_ERR_PROXY_REQUIRED
        );
        assert_eq!(
            map_network_error("enabled mirror requires a target"),
            t::NET_ERR_MIRROR_TARGET_REQUIRED
        );
        let mut policy = NetworkPolicy {
            mirrors: Vec::new(),
            ..Default::default()
        };
        let gh = ensure_mirror_mut(&mut policy, MirrorKind::PrefixUrl);
        assert_eq!(gh.kind, MirrorKind::PrefixUrl);
        assert!(!gh.enabled);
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
