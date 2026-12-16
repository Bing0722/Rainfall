//! Five-seed Whisper-Surface palette engine, built-in presets, and share codes.
//!
//! Raw hex literals are restricted to preset seed definitions in this module.
//! All views and custom elements consume resolved semantic tokens via `cx.theme()`
//! and [`Palette`].

use gpui_kit::{
    App, FontFeatures, Global, Hsla, Pixels, Rgba, Window, WindowAppearance,
    WindowBackgroundAppearance,
    component::{Theme, ThemeColor, ThemeMode},
    px,
};
use rainfall_app::Preferences;
use std::sync::{Arc, LazyLock};

/// Cached OpenType tabular-numeral (`tnum`) feature list to avoid per-frame allocation.
pub fn tabular() -> FontFeatures {
    static TNUM: LazyLock<FontFeatures> =
        LazyLock::new(|| FontFeatures(Arc::new(vec![("tnum".to_owned(), 1)])));
    TNUM.clone()
}

/// 24-bit sRGB color used exclusively by the deterministic palette compiler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Rgb(pub [u8; 3]);

impl Rgb {
    pub const fn hex(value: u32) -> Self {
        Self([
            ((value >> 16) & 0xff) as u8,
            ((value >> 8) & 0xff) as u8,
            (value & 0xff) as u8,
        ])
    }

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self([r, g, b])
    }

    pub fn parse_hex(input: &str) -> Option<Self> {
        let trimmed = input.trim();
        let digits = trimmed.strip_prefix('#').unwrap_or(trimmed);
        if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let value = u32::from_str_radix(digits, 16).ok()?;
        Some(Self::hex(value))
    }

    pub fn to_hash_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0[0], self.0[1], self.0[2])
    }

    pub fn to_upper_code(self) -> String {
        format!("{:02X}{:02X}{:02X}", self.0[0], self.0[1], self.0[2])
    }

    /// Composite `src` over `base` with `alpha` in `[0.0, 1.0]`.
    pub fn mix(src: Self, base: Self, alpha: f32) -> Self {
        let a = alpha.clamp(0.0, 1.0);
        let channel = |s: u8, b: u8| -> u8 {
            (f32::from(b) + (f32::from(s) - f32::from(b)) * a)
                .round_ties_even()
                .clamp(0.0, 255.0) as u8
        };
        Self([
            channel(src.0[0], base.0[0]),
            channel(src.0[1], base.0[1]),
            channel(src.0[2], base.0[2]),
        ])
    }

    /// Perceived brightness threshold (`Y > 0.60`) that triggers light-polarity flip.
    pub fn is_light(self) -> bool {
        let [r, g, b] = self.0.map(f32::from);
        (0.299 * r + 0.587 * g + 0.114 * b) / 255.0 > 0.60
    }

    pub fn to_hsla(self) -> Hsla {
        self.with_alpha(1.0)
    }

    pub fn with_alpha(self, alpha: f32) -> Hsla {
        Rgba {
            r: f32::from(self.0[0]) / 255.0,
            g: f32::from(self.0[1]) / 255.0,
            b: f32::from(self.0[2]) / 255.0,
            a: alpha.clamp(0.0, 1.0),
        }
        .into()
    }

    pub fn from_hsla(color: Hsla) -> Self {
        let rgb = color.to_rgb();
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        Self([byte(rgb.r), byte(rgb.g), byte(rgb.b)])
    }
}

/// Built-in theme presets matching `docs/08-视觉主题与配色.md` §3.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Preset {
    Classic,
    Dark,
    Light,
}

impl Preset {
    pub fn from_preference(theme_ix: usize, system_dark: bool) -> Self {
        match theme_ix {
            1 => Self::Light,
            2 => Self::Dark,
            3 => Self::Classic,
            _ if system_dark => Self::Dark,
            _ => Self::Light,
        }
    }

    pub const fn seeds(self) -> Seeds {
        match self {
            Self::Classic => Seeds {
                accent: Rgb::hex(0xb7ead4),
                chart: Rgb::hex(0x73bdf5),
                bg: Rgb::hex(0x303438),
                text: Rgb::hex(0xeef5fb),
                muted: Rgb::hex(0xa3adbb),
            },
            Self::Dark => Seeds {
                accent: Rgb::hex(0xecebe8),
                chart: Rgb::hex(0x73bdf5),
                bg: Rgb::hex(0x121212),
                text: Rgb::hex(0xecebe8),
                muted: Rgb::hex(0xa3a19f),
            },
            Self::Light => Seeds {
                accent: Rgb::hex(0x1f1e1c),
                chart: Rgb::hex(0x2b87d1),
                bg: Rgb::hex(0xffffff),
                text: Rgb::hex(0x1f1e1c),
                muted: Rgb::hex(0x54524e),
            },
        }
    }
}

/// The five customizable seed colors that deterministically drive the entire UI palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Seeds {
    pub accent: Rgb,
    pub chart: Rgb,
    pub bg: Rgb,
    pub text: Rgb,
    pub muted: Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CodeError {
    UnsupportedVersion,
    InvalidFormat,
}

impl Seeds {
    pub fn encode_code(self) -> String {
        format!(
            "RF1-{}-{}-{}-{}-{}",
            self.accent.to_upper_code(),
            self.chart.to_upper_code(),
            self.bg.to_upper_code(),
            self.text.to_upper_code(),
            self.muted.to_upper_code(),
        )
    }

    /// Parses `RF1-<ACCENT>-<CHART>-<BG>-<TEXT>-<MUTED>` as well as Token Monitor
    /// `TM1-<ACCENT>-<BG>-<TEXT>-<MUTED>` and `TM2-<ACCENT>-<BG>-<TEXT>-<MUTED>-<CHART>`.
    pub fn decode_code(input: &str) -> Result<Self, CodeError> {
        let code = input.trim();
        let mut parts = code.split('-');
        let head = parts.next().ok_or(CodeError::InvalidFormat)?;
        let fields: Vec<&str> = parts.collect();
        let upper = head.to_ascii_uppercase();
        let parse_all = |items: &[&str]| -> Result<Vec<Rgb>, CodeError> {
            items
                .iter()
                .map(|s| Rgb::parse_hex(s).ok_or(CodeError::InvalidFormat))
                .collect()
        };
        if let Some(ver) = upper.strip_prefix("RF") {
            if ver.is_empty() || !ver.bytes().all(|b| b.is_ascii_digit()) {
                return Err(CodeError::InvalidFormat);
            }
            if ver != "1" {
                return Err(CodeError::UnsupportedVersion);
            }
            if fields.len() != 5 {
                return Err(CodeError::InvalidFormat);
            }
            let c = parse_all(&fields)?;
            return Ok(Self {
                accent: c[0],
                chart: c[1],
                bg: c[2],
                text: c[3],
                muted: c[4],
            });
        }
        if let Some(ver) = upper.strip_prefix("TM") {
            if ver.is_empty() || !ver.bytes().all(|b| b.is_ascii_digit()) {
                return Err(CodeError::InvalidFormat);
            }
            match ver {
                "1" => {
                    if fields.len() != 4 {
                        return Err(CodeError::InvalidFormat);
                    }
                    let c = parse_all(&fields)?;
                    let bg = c[1];
                    let chart = if bg.is_light() {
                        Preset::Light.seeds().chart
                    } else {
                        Preset::Classic.seeds().chart
                    };
                    Ok(Self {
                        accent: c[0],
                        chart,
                        bg,
                        text: c[2],
                        muted: c[3],
                    })
                }
                "2" => {
                    if fields.len() != 5 {
                        return Err(CodeError::InvalidFormat);
                    }
                    let c = parse_all(&fields)?;
                    Ok(Self {
                        accent: c[0],
                        chart: c[4],
                        bg: c[1],
                        text: c[2],
                        muted: c[3],
                    })
                }
                _ => Err(CodeError::UnsupportedVersion),
            }
        } else {
            Err(CodeError::InvalidFormat)
        }
    }
}

#[derive(Clone, Copy)]
struct Surfaces {
    overlay: Rgb,
    line: Rgb,
    sunken: Rgb,
}

fn surfaces_for(bg: Rgb) -> Surfaces {
    if bg == Preset::Light.seeds().bg {
        Surfaces {
            overlay: Rgb::new(31, 30, 28),
            line: Rgb::new(31, 30, 28),
            sunken: Rgb::new(191, 191, 191),
        }
    } else if bg == Preset::Dark.seeds().bg {
        Surfaces {
            overlay: Rgb::new(236, 235, 232),
            line: Rgb::new(236, 235, 232),
            sunken: Rgb::new(6, 6, 6),
        }
    } else if bg == Preset::Classic.seeds().bg || !bg.is_light() {
        Surfaces {
            overlay: Rgb::new(255, 255, 255),
            line: Rgb::new(232, 238, 244),
            sunken: Rgb::new(4, 8, 13),
        }
    } else {
        Surfaces {
            overlay: Rgb::new(15, 18, 24),
            line: Rgb::new(24, 28, 36),
            sunken: Rgb::new(188, 196, 206),
        }
    }
}

/// Extended Whisper-Surface tokens stored as a GPUI [`Global`] alongside `cx.theme()`.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct Palette {
    pub seeds: Seeds,
    pub light: bool,
    pub hero_number: Hsla,
    pub card_bg: Hsla,
    pub card_border: Hsla,
    pub line_strong: Hsla,
    pub ribbon_pending: Hsla,
    pub live_dot: Hsla,
}

impl Global for Palette {}

impl Default for Palette {
    fn default() -> Self {
        compile(Preset::Dark.seeds(), false).1
    }
}

/// Pure deterministic compiler from 5 seeds into `(ThemeColor, Palette)`.
pub fn compile(seeds: Seeds, translucent_backdrop: bool) -> (ThemeColor, Palette) {
    let light = seeds.bg.is_light();
    let s = surfaces_for(seeds.bg);
    let base = if light {
        *ThemeColor::light()
    } else {
        *ThemeColor::dark()
    };
    let mut c = base;

    let bg = seeds.bg;
    let card_rgb = Rgb::mix(s.overlay, bg, if light { 0.021 } else { 0.012 });
    let card_border_rgb = Rgb::mix(s.line, bg, if light { 0.085 } else { 0.068 });
    let row_divider_rgb = Rgb::mix(s.line, bg, 0.060);
    let border_rgb = Rgb::mix(s.line, bg, 0.138);
    let line_strong_rgb = Rgb::mix(s.line, bg, 0.238);
    let control_rgb = Rgb::mix(s.overlay, bg, 0.049);
    let segmented_rgb = Rgb::mix(s.overlay, bg, 0.045);
    let pill_active_rgb = Rgb::mix(s.overlay, bg, if light { 0.085 } else { 0.115 });
    let hover_rgb = Rgb::mix(s.overlay, bg, if light { 0.070 } else { 0.080 });
    let active_rgb = Rgb::mix(s.overlay, bg, if light { 0.110 } else { 0.120 });
    let selected_rgb = Rgb::mix(seeds.accent, bg, if light { 0.115 } else { 0.130 });
    let selected_border_rgb = Rgb::mix(seeds.accent, bg, if light { 0.240 } else { 0.280 });
    let track_rgb = Rgb::mix(s.sunken, bg, 0.350);
    let popover_rgb = if light {
        Rgb::hex(0xffffff)
    } else {
        Rgb::mix(s.overlay, bg, 0.050)
    };
    let readable_muted_rgb = Rgb::mix(seeds.text, seeds.muted, 0.22);
    let tab_fg_rgb = Rgb::mix(seeds.text, bg, 0.62);
    let hero_number_rgb = if light {
        seeds.text
    } else {
        Rgb::mix(Rgb::hex(0xffffff), seeds.text, 0.35)
    };
    let scroll_thumb_rgb = Rgb::mix(s.overlay, bg, if light { 0.22 } else { 0.24 });
    let scroll_hover_rgb = Rgb::mix(s.overlay, bg, if light { 0.34 } else { 0.36 });

    // Root surfaces: transparent alpha only when Windows 11 Mica backdrop is requested.
    let root_bg = if translucent_backdrop {
        bg.with_alpha(if light { 0.78 } else { 0.72 })
    } else {
        bg.to_hsla()
    };
    let card_bg = if translucent_backdrop {
        s.overlay.with_alpha(if light { 0.42 } else { 0.045 })
    } else {
        card_rgb.to_hsla()
    };

    c.background = root_bg;
    c.title_bar = root_bg;
    c.title_bar_border = border_rgb.to_hsla();
    c.status_bar = root_bg;
    c.status_bar_border = border_rgb.to_hsla();
    c.sidebar = card_bg;
    c.sidebar_border = card_border_rgb.to_hsla();
    c.sidebar_foreground = seeds.text.to_hsla();
    c.sidebar_accent = selected_rgb.to_hsla();
    c.sidebar_accent_foreground = seeds.text.to_hsla();

    c.foreground = seeds.text.to_hsla();
    c.muted_foreground = seeds.muted.to_hsla();
    c.secondary_foreground = readable_muted_rgb.to_hsla();
    c.caret = seeds.accent.to_hsla();

    c.group_box = card_bg;
    c.group_box_foreground = seeds.text.to_hsla();
    c.accordion = card_bg;
    c.popover = popover_rgb.to_hsla();
    c.popover_foreground = seeds.text.to_hsla();
    c.description_list_label = control_rgb.to_hsla();
    c.description_list_label_foreground = seeds.muted.to_hsla();

    c.border = border_rgb.to_hsla();
    c.input = border_rgb.to_hsla();
    c.drag_border = line_strong_rgb.to_hsla();

    c.muted = track_rgb.to_hsla();
    c.slider_bar = track_rgb.to_hsla();
    c.slider_thumb = seeds.accent.to_hsla();
    c.switch = track_rgb.to_hsla();
    c.switch_thumb = if light {
        Rgb::hex(0xffffff).to_hsla()
    } else {
        seeds.text.to_hsla()
    };
    c.skeleton = control_rgb.to_hsla();

    c.accent = selected_rgb.to_hsla();
    c.accent_foreground = seeds.text.to_hsla();
    c.selection = seeds.accent.with_alpha(0.28);
    c.ring = seeds.accent.to_hsla();

    let primary_fg = if seeds.accent.is_light() {
        if bg.is_light() {
            Rgb::hex(0x1f1e1c)
        } else {
            bg
        }
    } else {
        Rgb::hex(0xffffff)
    };
    c.primary = seeds.accent.to_hsla();
    c.primary_hover = Rgb::mix(seeds.accent, bg, 0.90).to_hsla();
    c.primary_active = Rgb::mix(seeds.accent, bg, 0.80).to_hsla();
    c.primary_foreground = primary_fg.to_hsla();
    c.button_primary = c.primary;
    c.button_primary_hover = c.primary_hover;
    c.button_primary_active = c.primary_active;
    c.button_primary_foreground = c.primary_foreground;

    c.button = control_rgb.to_hsla();
    c.button_hover = hover_rgb.to_hsla();
    c.button_active = active_rgb.to_hsla();
    c.button_foreground = seeds.text.to_hsla();
    c.secondary = control_rgb.to_hsla();
    c.secondary_hover = hover_rgb.to_hsla();
    c.secondary_active = active_rgb.to_hsla();
    c.button_secondary = c.secondary;
    c.button_secondary_hover = c.secondary_hover;
    c.button_secondary_active = c.secondary_active;
    c.button_secondary_foreground = c.secondary_foreground;

    c.tab_bar = segmented_rgb.to_hsla();
    c.tab_bar_segmented = segmented_rgb.to_hsla();
    c.tab = gpui_kit::transparent_black();
    c.tab_foreground = tab_fg_rgb.to_hsla();
    c.tab_active = pill_active_rgb.to_hsla();
    c.tab_active_foreground = if light {
        seeds.text.to_hsla()
    } else {
        seeds.accent.to_hsla()
    };

    c.table = card_bg;
    c.table_head = card_bg;
    c.table_head_foreground = readable_muted_rgb.to_hsla();
    c.table_even = card_bg;
    c.table_hover = hover_rgb.to_hsla();
    c.table_active = selected_rgb.to_hsla();
    c.table_active_border = selected_border_rgb.to_hsla();
    c.table_row_border = row_divider_rgb.to_hsla();
    c.table_foot = card_bg;
    c.table_foot_foreground = seeds.muted.to_hsla();

    c.list = card_bg;
    c.list_head = card_bg;
    c.list_even = card_bg;
    c.list_hover = hover_rgb.to_hsla();
    c.list_active = selected_rgb.to_hsla();
    c.list_active_border = selected_border_rgb.to_hsla();

    c.scrollbar = gpui_kit::transparent_black();
    c.scrollbar_thumb = scroll_thumb_rgb.to_hsla();
    c.scrollbar_thumb_hover = scroll_hover_rgb.to_hsla();

    let ramp_target = if light {
        Rgb::hex(0x000000)
    } else {
        Rgb::hex(0xffffff)
    };
    let chart_2 = Rgb::mix(ramp_target, seeds.chart, 0.18);
    let chart_3 = Rgb::mix(ramp_target, seeds.chart, 0.36);
    let chart_4 = Rgb::mix(ramp_target, seeds.chart, 0.54);
    c.chart_1 = seeds.chart.to_hsla();
    c.chart_2 = chart_2.to_hsla();
    c.chart_3 = chart_3.to_hsla();
    c.chart_4 = chart_4.to_hsla();
    c.chart_5 = chart_4.to_hsla();
    c.chart_grid = row_divider_rgb.to_hsla();
    c.progress_bar = seeds.chart.to_hsla();

    // Semantic status colors stay decoupled from custom `accent` (`docs/08` §4).
    let (success, info, warning, yellow, magenta, danger, status_fg) = if light {
        (
            Rgb::hex(0x18794e),
            Rgb::hex(0x1f6fb2),
            Rgb::hex(0xb35c1e),
            Rgb::hex(0x8f6b00),
            Rgb::hex(0x6f4cc4),
            Rgb::hex(0xc4314b),
            Rgb::hex(0xffffff),
        )
    } else {
        (
            Rgb::hex(0xb7ead4),
            Rgb::hex(0x73bdf5),
            Rgb::hex(0xf4a073),
            Rgb::hex(0xf1d973),
            Rgb::hex(0xb394f4),
            Rgb::hex(0xf47788),
            Rgb::hex(0x121212),
        )
    };

    c.success = success.to_hsla();
    c.success_hover = Rgb::mix(success, bg, 0.90).to_hsla();
    c.success_active = Rgb::mix(success, bg, 0.80).to_hsla();
    c.success_foreground = status_fg.to_hsla();
    c.button_success = c.success;
    c.button_success_hover = c.success_hover;
    c.button_success_active = c.success_active;
    c.button_success_foreground = c.success_foreground;

    c.info = info.to_hsla();
    c.info_hover = Rgb::mix(info, bg, 0.90).to_hsla();
    c.info_active = Rgb::mix(info, bg, 0.80).to_hsla();
    c.info_foreground = status_fg.to_hsla();
    c.button_info = c.info;
    c.button_info_hover = c.info_hover;
    c.button_info_active = c.info_active;
    c.button_info_foreground = c.info_foreground;
    c.link = info.to_hsla();
    c.link_hover = Rgb::mix(info, seeds.text, 0.75).to_hsla();
    c.link_active = info.to_hsla();

    c.warning = warning.to_hsla();
    c.warning_hover = Rgb::mix(warning, bg, 0.90).to_hsla();
    c.warning_active = Rgb::mix(warning, bg, 0.80).to_hsla();
    c.warning_foreground = status_fg.to_hsla();
    c.button_warning = c.warning;
    c.button_warning_hover = c.warning_hover;
    c.button_warning_active = c.warning_active;
    c.button_warning_foreground = c.warning_foreground;

    c.danger = danger.to_hsla();
    c.danger_hover = Rgb::mix(danger, bg, 0.90).to_hsla();
    c.danger_active = Rgb::mix(danger, bg, 0.80).to_hsla();
    c.danger_foreground = status_fg.to_hsla();
    c.button_danger = c.danger;
    c.button_danger_hover = c.danger_hover;
    c.button_danger_active = c.danger_active;
    c.button_danger_foreground = c.danger_foreground;

    c.green = success.to_hsla();
    c.blue = info.to_hsla();
    c.cyan = info.to_hsla();
    c.yellow = yellow.to_hsla();
    c.magenta = magenta.to_hsla();
    c.red = danger.to_hsla();

    c.overlay = if light {
        Rgb::new(15, 18, 24).with_alpha(0.24)
    } else {
        Rgb::new(0, 0, 0).with_alpha(0.36)
    };

    let palette = Palette {
        seeds,
        light,
        hero_number: hero_number_rgb.to_hsla(),
        card_bg,
        card_border: card_border_rgb.to_hsla(),
        line_strong: line_strong_rgb.to_hsla(),
        ribbon_pending: Rgb::mix(s.overlay, bg, 0.14).to_hsla(),
        live_dot: success.to_hsla(),
    };
    (c, palette)
}

pub fn effective_seeds(p: &Preferences, system_dark: bool) -> Seeds {
    if let Some(code) = p.palette.as_deref()
        && let Ok(custom) = Seeds::decode_code(code)
    {
        return custom;
    }
    Preset::from_preference(p.theme, system_dark).seeds()
}

pub fn resolved_font_size(font_size: u8, scale: u8) -> Pixels {
    // Base font size anchors GPUI's `rem` scale (`docs/08` §7.3 & Coding Guides).
    let scaled = (f32::from(font_size.clamp(11, 20)) * f32::from(scale.clamp(80, 150)) / 100.0)
        .round()
        .clamp(9.0, 30.0);
    px(scaled)
}

/// Synchronizes GPUI's global `Theme`, [`Palette`], `rem` zoom base, and Windows backdrop.
pub fn sync(p: &Preferences, window: &mut Window, cx: &mut App) {
    let system_dark = matches!(
        window.appearance(),
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    );
    let seeds = effective_seeds(p, system_dark);
    let light = seeds.bg.is_light();
    let mode = if light {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    };
    let backdrop = match p.backdrop {
        1 => WindowBackgroundAppearance::MicaBackdrop,
        2 => WindowBackgroundAppearance::MicaAltBackdrop,
        _ => WindowBackgroundAppearance::Opaque,
    };
    let translucent = cfg!(target_os = "windows") && p.backdrop != 0;
    let (colors, palette) = compile(seeds, translucent);
    let base_font = resolved_font_size(p.font_size, p.scale);

    Theme::change(mode, Some(window), cx);
    cx.set_global(palette);
    Theme::update(cx, |theme| {
        theme.mode = mode;
        theme.colors = colors;
        theme.font_size = base_font;
        // Concentric radii tiers (`docs/08` §7.1: `md` = 6px, `xl` = 14px).
        theme.radius = px(6.);
        theme.radius_lg = px(14.);
    });
    window.set_background_appearance(backdrop);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex_of(color: Hsla) -> String {
        Rgb::from_hsla(color).to_hash_hex()
    }

    #[test]
    fn presets_match_documented_opaque_reference_tokens() {
        let (classic, p_classic) = compile(Preset::Classic.seeds(), false);
        assert!(!p_classic.light);
        assert_eq!(hex_of(classic.background), "#303438");
        assert_eq!(hex_of(classic.foreground), "#eef5fb");
        assert_eq!(hex_of(p_classic.hero_number), "#f4f8fc");
        assert_eq!(hex_of(classic.muted_foreground), "#a3adbb");
        assert_eq!(hex_of(classic.group_box), "#32363a");
        assert_eq!(hex_of(p_classic.card_border), "#3d4145");
        assert_eq!(hex_of(classic.table_row_border), "#3b3f43");
        assert_eq!(hex_of(classic.border), "#494e52");
        assert_eq!(hex_of(classic.primary), "#b7ead4");
        assert_eq!(hex_of(classic.primary_foreground), "#303438");
        assert_eq!(hex_of(classic.chart_1), "#73bdf5");

        let (dark, p_dark) = compile(Preset::Dark.seeds(), false);
        assert!(!p_dark.light);
        assert_eq!(hex_of(dark.background), "#121212");
        assert_eq!(hex_of(dark.group_box), "#151515");
        assert_eq!(hex_of(dark.primary), "#ecebe8");
        assert_eq!(hex_of(dark.primary_foreground), "#121212");

        let (light, p_light) = compile(Preset::Light.seeds(), false);
        assert!(p_light.light);
        assert_eq!(hex_of(light.background), "#ffffff");
        assert_eq!(hex_of(light.foreground), "#1f1e1c");
        assert_eq!(hex_of(light.group_box), "#fafafa");
        assert_eq!(hex_of(p_light.card_border), "#ececec");
        assert_eq!(hex_of(light.border), "#e0e0e0");
        assert_eq!(hex_of(light.chart_1), "#2b87d1");
        // Semantic success stays dark green on light surfaces even with monochrome accent.
        assert_eq!(hex_of(light.success), "#18794e");
        assert_eq!(hex_of(light.danger), "#c4314b");
    }

    #[test]
    fn custom_red_accent_never_corrupts_semantic_success() {
        let mut custom = Preset::Classic.seeds();
        custom.accent = Rgb::hex(0xff5555);
        let (colors, _) = compile(custom, false);
        assert_eq!(hex_of(colors.primary), "#ff5555");
        assert_eq!(hex_of(colors.success), "#b7ead4");
    }

    #[test]
    fn theme_share_codes_round_trip_and_import_token_monitor_codes() {
        let classic = Preset::Classic.seeds();
        let encoded = classic.encode_code();
        assert_eq!(encoded, "RF1-B7EAD4-73BDF5-303438-EEF5FB-A3ADBB");
        assert_eq!(Seeds::decode_code(&encoded.to_lowercase()), Ok(classic));

        // Token Monitor TM1 (4 fields: accent, bg, text, muted) & TM2 (+ chart).
        let tm1 = Seeds::decode_code("TM1-B7EAD4-303438-EEF5FB-A3ADBB").unwrap();
        assert_eq!(tm1, classic);
        let tm2 = Seeds::decode_code("TM2-1F1E1C-FFFFFF-1F1E1C-54524E-2B87D1").unwrap();
        assert_eq!(tm2, Preset::Light.seeds());

        assert_eq!(
            Seeds::decode_code("RF9-B7EAD4-73BDF5-303438-EEF5FB-A3ADBB"),
            Err(CodeError::UnsupportedVersion)
        );
        assert_eq!(
            Seeds::decode_code("TM3-B7EAD4-303438-EEF5FB-A3ADBB"),
            Err(CodeError::UnsupportedVersion)
        );
        assert_eq!(
            Seeds::decode_code("RF1-ZZZZZZ-73BDF5-303438-EEF5FB-A3ADBB"),
            Err(CodeError::InvalidFormat)
        );
    }
}
