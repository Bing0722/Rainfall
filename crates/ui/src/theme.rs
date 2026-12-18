//! 五种子派生调色板引擎、材质表面配方、Windows 字体栈与短码解析。
//!
//! 裸十六进制字面量仅允许出现在本模块的预设种子定义中；其余视图与组件统一通过
//! `cx.theme()` 与 [`Palette`] 读取语义令牌与材质无关的 [`SurfaceRecipe`]。

use gpui_kit::{
    Anchor, App, Background, BoxShadow, Font, FontFallbacks, FontFeatures, FontStyle, FontWeight,
    Global, Hsla, Pixels, Rgba, SharedString, Window, WindowAppearance, WindowBackgroundAppearance,
    component::{Theme, ThemeColor, ThemeMode, ThemeToken},
    font, linear_color_stop, linear_gradient, point, px,
};
use rainfall_app::Preferences;
use std::sync::{Arc, LazyLock, OnceLock};

/// 缓存 OpenType 等宽数字（`tnum`）特性，避免高频刷新时产生每帧分配或数字横向跳动。
pub fn tabular() -> FontFeatures {
    static TNUM: LazyLock<FontFeatures> =
        LazyLock::new(|| FontFeatures(Arc::new(vec![("tnum".to_owned(), 1)])));
    TNUM.clone()
}

/// 24 位 sRGB 颜色，专供确定性五种子调色板编译器使用。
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

    /// 在 sRGB 空间以不透明度 `alpha` 将 `src` 叠合在 `base` 之上。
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

    /// 感知亮度阈值（`Y > 0.60`），用于触发浅色极性自动翻转。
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

/// 按比例混合两个 `Hsla` 颜色并指定输出透明度，用于构造带折射高光的磨砂渐变。
fn blend_hsla(base: Hsla, tint: Hsla, ratio: f32, alpha: f32) -> Hsla {
    let r = ratio.clamp(0.0, 1.0);
    let a_rgba: Rgba = base.into();
    let b_rgba: Rgba = tint.into();
    Rgba {
        r: a_rgba.r + (b_rgba.r - a_rgba.r) * r,
        g: a_rgba.g + (b_rgba.g - a_rgba.g) * r,
        b: a_rgba.b + (b_rgba.b - a_rgba.b) * r,
        a: alpha.clamp(0.0, 1.0),
    }
    .into()
}

/// 窗口与卡片材质类型（映射自 `Preferences::backdrop`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Backdrop {
    /// 纯色（静默微浮层基线，零额外合成开销）。
    #[default]
    Opaque,
    /// Windows 11 原生云母材质。
    Mica,
    /// Windows 11 深层云母材质。
    MicaAlt,
    /// 半透明磨砂亚克力材质（浮层自动提升浓度防透穿）。
    Acrylic,
    /// 液态玻璃材质（折射渐变、镜面高光与高可读厚磨砂浮层）。
    LiquidGlass,
}

impl Backdrop {
    pub fn from_preference(index: usize) -> Self {
        match index {
            1 => Self::Mica,
            2 => Self::MicaAlt,
            3 => Self::Acrylic,
            4 => Self::LiquidGlass,
            _ => Self::Opaque,
        }
    }

    pub fn window_appearance(self) -> WindowBackgroundAppearance {
        match self {
            Self::Opaque => WindowBackgroundAppearance::Opaque,
            Self::Mica => WindowBackgroundAppearance::MicaBackdrop,
            Self::MicaAlt => WindowBackgroundAppearance::MicaAltBackdrop,
            Self::Acrylic | Self::LiquidGlass => WindowBackgroundAppearance::Blurred,
        }
    }

    /// 是否在根画布背后铺设柔和环境光晕，以增强亚克力与液态玻璃的折射层次。
    pub fn has_ambient_glow(self) -> bool {
        matches!(self, Self::Acrylic | Self::LiquidGlass)
    }

    pub fn is_translucent(self) -> bool {
        self != Self::Opaque
    }
}

/// 语义表面层级：所有卡片、控件与浮层按层级向 [`Palette::surface`] 请求配方，与具体材质解耦。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SurfaceTier {
    /// 主内容卡片（概况带、任务表舞台、统计卡片、设置分组卡）。
    Card,
    /// 非模态轻浮层（Toast 通知、外观速调 `Popover`、上下文菜单）。
    Elevated,
    /// 模态与半模态浮层（`Dialog`、`AlertDialog`、右侧任务详情抽屉）。
    Overlay,
    /// 控件槽位（分段控件外槽、输入框凹槽、次级按钮）。
    Control,
    /// 分段选择器激活胶囊。
    ActivePill,
}

/// [`Palette::surface`] 解析出的完整材质绘制配方。
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct SurfaceRecipe {
    pub bg: Background,
    /// 供需要单色合成或 `ThemeColor` 桥接的原生组件使用的代表色。
    pub solid_bg: Hsla,
    pub border: Hsla,
    pub radius: Pixels,
    pub shadows: Vec<BoxShadow>,
    /// 亚克力与液态玻璃卡片/浮层顶部的 1 px 镜面高光条。
    pub top_specular: Option<Hsla>,
}

/// 内置三套主题预设（见 `docs/08-视觉主题与配色.md` §3）。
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

/// 驱动全量界面令牌的五个可自定义种子色。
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

    /// 解析 `RF1-<ACCENT>-<CHART>-<BG>-<TEXT>-<MUTED>` 以及 Token Monitor 的 `TM1` / `TM2` 短码。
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

/// 挂在 GPUI 全局上的扩展主题令牌与材质表面解析器，与 `cx.theme()` 同步更新。
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct Palette {
    pub seeds: Seeds,
    pub light: bool,
    pub backdrop: Backdrop,
    pub hero_number: Hsla,
    pub card_bg: Hsla,
    pub card_border: Hsla,
    pub line_strong: Hsla,
    pub ribbon_pending: Hsla,
    pub live_dot: Hsla,
    /// 输入框微凹底色（替代生硬默认底色，避免外边框显得突兀）。
    pub input_bg: Hsla,
    /// 输入框悬停柔和描边。
    pub input_hover_border: Hsla,
    /// 开关激活态底槽色（与白色滑块保持高对比度，防止深色主题下叠成白块）。
    pub switch_checked: Hsla,
    /// Rainfall 现代品牌标志渐变、外光晕与顶部内高光令牌。
    pub brand_start: Hsla,
    pub brand_end: Hsla,
    pub brand_glow: Hsla,
    pub brand_rim: Hsla,
    pub brand_glyph: Hsla,
    /// 卡片与浮层用于计算磨砂/玻璃渐变的基准表面色。
    pub surface_card: Hsla,
    pub surface_elevated: Hsla,
    pub surface_control: Hsla,
    pub surface_pill: Hsla,
    /// 阴影墨色（浅色模式带冷靛色相，暗色模式纯黑）。
    pub shadow_ink: Hsla,
    /// 亚克力与液态玻璃画布背后的柔和环境光晕色，完全由当前种子派生。
    pub ambient_a: Hsla,
    pub ambient_b: Hsla,
    pub card_radius: Pixels,
    pub control_radius: Pixels,
}

impl Global for Palette {}

impl Default for Palette {
    fn default() -> Self {
        compile_for_backdrop(Preset::Dark.seeds(), Backdrop::Opaque).1
    }
}

impl Palette {
    /// 按语义层级解析当前材质下的完整表面配方（背景、描边、圆角、阴影与镜面高光）。
    ///
    /// 在亚克力与液态玻璃材质下，卡片保持通透玻璃光泽，而浮在文字之上的 `Elevated` /
    /// `Overlay` 自动切换为 94%–97% 高密度着墨磨砂，避免因 Windows DWM 不对应用内部做逐层模糊
    /// 而造成背景文字透穿。
    pub fn surface(&self, tier: SurfaceTier) -> SurfaceRecipe {
        let dark = !self.light;
        let white = Rgb::hex(0xffffff).to_hsla();
        let ink = self.shadow_ink;
        let card_r = self.card_radius;
        let ctrl_r = self.control_radius;
        let pill_r = (ctrl_r - px(2.)).max(px(4.));

        match self.backdrop {
            Backdrop::Opaque => {
                let (solid_bg, border, radius, shadows) = match tier {
                    SurfaceTier::Card => (
                        self.card_bg,
                        self.card_border,
                        card_r,
                        if dark {
                            Vec::new()
                        } else {
                            // 浅色实底极轻投影增强卡片与纯白画布的微层次
                            vec![BoxShadow {
                                color: ink.opacity(0.045),
                                offset: point(px(0.), px(2.)),
                                blur_radius: px(8.),
                                spread_radius: px(-2.),
                                inset: false,
                            }]
                        },
                    ),
                    SurfaceTier::Elevated => (
                        self.surface_elevated,
                        self.line_strong,
                        card_r,
                        vec![BoxShadow {
                            color: ink.opacity(if dark { 0.42 } else { 0.14 }),
                            offset: point(px(0.), px(10.)),
                            blur_radius: px(24.),
                            spread_radius: px(-6.),
                            inset: false,
                        }],
                    ),
                    SurfaceTier::Overlay => (
                        self.surface_elevated,
                        self.line_strong,
                        card_r,
                        vec![BoxShadow {
                            color: ink.opacity(if dark { 0.56 } else { 0.20 }),
                            offset: point(px(0.), px(18.)),
                            blur_radius: px(38.),
                            spread_radius: px(-8.),
                            inset: false,
                        }],
                    ),
                    SurfaceTier::Control => {
                        (self.surface_control, self.card_border, ctrl_r, vec![])
                    }
                    SurfaceTier::ActivePill => {
                        (self.surface_pill, self.card_border, pill_r, vec![])
                    }
                };
                SurfaceRecipe {
                    bg: solid_bg.into(),
                    solid_bg,
                    border,
                    radius,
                    shadows,
                    top_specular: None,
                }
            }

            Backdrop::Mica | Backdrop::MicaAlt => {
                let (solid_bg, border, radius, shadows) = match tier {
                    SurfaceTier::Card => (
                        self.card_bg,
                        self.card_border,
                        card_r,
                        vec![BoxShadow {
                            color: ink.opacity(if dark { 0.20 } else { 0.06 }),
                            offset: point(px(0.), px(2.)),
                            blur_radius: px(10.),
                            spread_radius: px(-2.),
                            inset: false,
                        }],
                    ),
                    SurfaceTier::Elevated => (
                        self.surface_elevated
                            .opacity(if dark { 0.95 } else { 0.97 }),
                        self.line_strong,
                        card_r,
                        vec![BoxShadow {
                            color: ink.opacity(if dark { 0.42 } else { 0.15 }),
                            offset: point(px(0.), px(10.)),
                            blur_radius: px(24.),
                            spread_radius: px(-6.),
                            inset: false,
                        }],
                    ),
                    SurfaceTier::Overlay => (
                        self.surface_elevated
                            .opacity(if dark { 0.97 } else { 0.98 }),
                        self.line_strong,
                        card_r,
                        vec![BoxShadow {
                            color: ink.opacity(if dark { 0.54 } else { 0.22 }),
                            offset: point(px(0.), px(18.)),
                            blur_radius: px(38.),
                            spread_radius: px(-8.),
                            inset: false,
                        }],
                    ),
                    SurfaceTier::Control => (
                        self.surface_control.opacity(if dark { 0.78 } else { 0.84 }),
                        self.card_border,
                        ctrl_r,
                        Vec::new(),
                    ),
                    SurfaceTier::ActivePill => (
                        self.surface_pill.opacity(0.95),
                        self.card_border,
                        pill_r,
                        Vec::new(),
                    ),
                };
                SurfaceRecipe {
                    bg: solid_bg.into(),
                    solid_bg,
                    border,
                    radius,
                    shadows,
                    top_specular: None,
                }
            }

            Backdrop::Acrylic => {
                let top_rim = white.opacity(if dark { 0.16 } else { 0.72 });
                let (bg, solid_bg, border, radius, shadows) = match tier {
                    SurfaceTier::Card => {
                        let top = self.surface_card.opacity(if dark { 0.74 } else { 0.84 });
                        let bot = self.surface_card.opacity(if dark { 0.62 } else { 0.74 });
                        (
                            linear_gradient(
                                180.,
                                linear_color_stop(top, 0.0),
                                linear_color_stop(bot, 1.0),
                            ),
                            top,
                            if dark {
                                white.opacity(0.13)
                            } else {
                                white.opacity(0.72)
                            },
                            card_r,
                            vec![
                                BoxShadow {
                                    color: top_rim,
                                    offset: point(px(0.), px(1.)),
                                    blur_radius: px(0.),
                                    spread_radius: px(0.),
                                    inset: true,
                                },
                                BoxShadow {
                                    color: ink.opacity(if dark { 0.30 } else { 0.10 }),
                                    offset: point(px(0.), px(8.)),
                                    blur_radius: px(24.),
                                    spread_radius: px(-8.),
                                    inset: false,
                                },
                            ],
                        )
                    }
                    SurfaceTier::Elevated | SurfaceTier::Overlay => {
                        let is_modal = matches!(tier, SurfaceTier::Overlay);
                        let (a_top, a_bot) = if is_modal {
                            if dark { (0.96, 0.94) } else { (0.97, 0.95) }
                        } else if dark {
                            (0.95, 0.92)
                        } else {
                            (0.96, 0.93)
                        };
                        let top = blend_hsla(
                            self.surface_elevated,
                            white,
                            if dark { 0.05 } else { 0.25 },
                            a_top,
                        );
                        let bot = self.surface_elevated.opacity(a_bot);
                        (
                            linear_gradient(
                                180.,
                                linear_color_stop(top, 0.0),
                                linear_color_stop(bot, 1.0),
                            ),
                            top,
                            if dark {
                                white.opacity(if is_modal { 0.22 } else { 0.17 })
                            } else {
                                white.opacity(0.84)
                            },
                            card_r,
                            vec![
                                BoxShadow {
                                    color: top_rim,
                                    offset: point(px(0.), px(1.)),
                                    blur_radius: px(0.),
                                    spread_radius: px(0.),
                                    inset: true,
                                },
                                BoxShadow {
                                    color: ink.opacity(if dark { 0.52 } else { 0.20 }),
                                    offset: point(px(0.), px(if is_modal { 18. } else { 12. })),
                                    blur_radius: px(if is_modal { 40. } else { 28. }),
                                    spread_radius: px(-8.),
                                    inset: false,
                                },
                            ],
                        )
                    }
                    SurfaceTier::Control => {
                        let c = self.surface_control.opacity(if dark { 0.58 } else { 0.70 });
                        (
                            c.into(),
                            c,
                            if dark {
                                white.opacity(0.11)
                            } else {
                                white.opacity(0.58)
                            },
                            ctrl_r,
                            Vec::new(),
                        )
                    }
                    SurfaceTier::ActivePill => {
                        let p = self
                            .surface_elevated
                            .opacity(if dark { 0.90 } else { 0.96 });
                        (
                            p.into(),
                            p,
                            top_rim,
                            pill_r,
                            vec![BoxShadow {
                                color: ink.opacity(if dark { 0.24 } else { 0.10 }),
                                offset: point(px(0.), px(2.)),
                                blur_radius: px(6.),
                                spread_radius: px(0.),
                                inset: false,
                            }],
                        )
                    }
                };
                SurfaceRecipe {
                    bg,
                    solid_bg,
                    border,
                    radius,
                    shadows,
                    top_specular: Some(top_rim),
                }
            }

            Backdrop::LiquidGlass => {
                // Apple 风格液态玻璃双层光学配方：
                // 1) 主内容卡片使用高通透低不透明度底色 + 斜向天光渐变 + 顶/底双向高光与焦散反射，配合 DWM 背景模糊呈现晶莹玻璃质感；
                // 2) 悬浮弹出层（Popover / Toast / Dialog / Inspector）维持 94%-97% 厚磨砂，保证密集文字之上清晰锐利不透穿。
                let spec_hi = white.opacity(if dark { 0.24 } else { 0.88 });
                let spec_edge = white.opacity(if dark { 0.16 } else { 0.76 });
                let caustic_bot = white.opacity(if dark { 0.06 } else { 0.36 });
                let (bg, solid_bg, border, radius, shadows) = match tier {
                    SurfaceTier::Card => {
                        let top = blend_hsla(
                            self.surface_elevated,
                            white,
                            if dark { 0.10 } else { 0.68 },
                            if dark { 0.56 } else { 0.72 },
                        );
                        let bot = self.surface_card.opacity(if dark { 0.44 } else { 0.58 });
                        (
                            linear_gradient(
                                145.,
                                linear_color_stop(top, 0.0),
                                linear_color_stop(bot, 1.0),
                            ),
                            top,
                            spec_edge,
                            card_r,
                            vec![
                                BoxShadow {
                                    color: spec_hi,
                                    offset: point(px(0.), px(1.)),
                                    blur_radius: px(1.),
                                    spread_radius: px(0.),
                                    inset: true,
                                },
                                BoxShadow {
                                    color: caustic_bot,
                                    offset: point(px(0.), px(-1.)),
                                    blur_radius: px(1.),
                                    spread_radius: px(0.),
                                    inset: true,
                                },
                                BoxShadow {
                                    color: ink.opacity(if dark { 0.16 } else { 0.05 }),
                                    offset: point(px(0.), px(2.)),
                                    blur_radius: px(6.),
                                    spread_radius: px(0.),
                                    inset: false,
                                },
                                BoxShadow {
                                    color: ink.opacity(if dark { 0.34 } else { 0.14 }),
                                    offset: point(px(0.), px(14.)),
                                    blur_radius: px(30.),
                                    spread_radius: px(-12.),
                                    inset: false,
                                },
                            ],
                        )
                    }
                    SurfaceTier::Elevated | SurfaceTier::Overlay => {
                        let is_modal = matches!(tier, SurfaceTier::Overlay);
                        let (a_top, a_bot) = if is_modal {
                            if dark { (0.96, 0.94) } else { (0.97, 0.95) }
                        } else if dark {
                            (0.95, 0.92)
                        } else {
                            (0.96, 0.93)
                        };
                        let top = blend_hsla(
                            self.surface_elevated,
                            white,
                            if dark { 0.09 } else { 0.45 },
                            a_top,
                        );
                        let bot = blend_hsla(self.surface_card, self.surface_elevated, 0.74, a_bot);
                        let rim_border = white.opacity(if dark {
                            if is_modal { 0.32 } else { 0.26 }
                        } else {
                            0.88
                        });
                        (
                            linear_gradient(
                                155.,
                                linear_color_stop(top, 0.0),
                                linear_color_stop(bot, 1.0),
                            ),
                            top,
                            rim_border,
                            card_r,
                            vec![
                                BoxShadow {
                                    color: spec_hi,
                                    offset: point(px(0.), px(1.)),
                                    blur_radius: px(1.),
                                    spread_radius: px(0.),
                                    inset: true,
                                },
                                BoxShadow {
                                    color: ink.opacity(if dark { 0.28 } else { 0.08 }),
                                    offset: point(px(0.), px(4.)),
                                    blur_radius: px(10.),
                                    spread_radius: px(0.),
                                    inset: false,
                                },
                                BoxShadow {
                                    color: ink.opacity(if dark { 0.62 } else { 0.26 }),
                                    offset: point(px(0.), px(if is_modal { 24. } else { 16. })),
                                    blur_radius: px(if is_modal { 48. } else { 32. }),
                                    spread_radius: px(-10.),
                                    inset: false,
                                },
                            ],
                        )
                    }
                    SurfaceTier::Control => {
                        let top = blend_hsla(
                            self.surface_elevated,
                            white,
                            if dark { 0.08 } else { 0.56 },
                            if dark { 0.72 } else { 0.82 },
                        );
                        let bot = self.surface_card.opacity(if dark { 0.64 } else { 0.72 });
                        (
                            linear_gradient(
                                180.,
                                linear_color_stop(top, 0.0),
                                linear_color_stop(bot, 1.0),
                            ),
                            top,
                            spec_edge,
                            ctrl_r,
                            vec![BoxShadow {
                                color: spec_hi.opacity(0.65),
                                offset: point(px(0.), px(1.)),
                                blur_radius: px(0.),
                                spread_radius: px(0.),
                                inset: true,
                            }],
                        )
                    }
                    SurfaceTier::ActivePill => {
                        let top = blend_hsla(
                            self.surface_elevated,
                            white,
                            if dark { 0.18 } else { 0.78 },
                            if dark { 0.90 } else { 0.96 },
                        );
                        let bot = blend_hsla(
                            self.surface_elevated,
                            white,
                            if dark { 0.08 } else { 0.45 },
                            if dark { 0.82 } else { 0.90 },
                        );
                        (
                            linear_gradient(
                                180.,
                                linear_color_stop(top, 0.0),
                                linear_color_stop(bot, 1.0),
                            ),
                            top,
                            spec_hi,
                            pill_r,
                            vec![
                                BoxShadow {
                                    color: spec_hi,
                                    offset: point(px(0.), px(1.)),
                                    blur_radius: px(0.),
                                    spread_radius: px(0.),
                                    inset: true,
                                },
                                BoxShadow {
                                    color: ink.opacity(if dark { 0.30 } else { 0.12 }),
                                    offset: point(px(0.), px(2.)),
                                    blur_radius: px(8.),
                                    spread_radius: px(-2.),
                                    inset: false,
                                },
                            ],
                        )
                    }
                };
                SurfaceRecipe {
                    bg,
                    solid_bg,
                    border,
                    radius,
                    shadows,
                    top_specular: Some(spec_hi),
                }
            }
        }
    }
}

/// 兼容旧签名的编译入口：`translucent_backdrop` 为真时按 `Backdrop::Mica` 处理。
pub fn compile(seeds: Seeds, translucent_backdrop: bool) -> (ThemeColor, Palette) {
    let backdrop = if translucent_backdrop {
        Backdrop::Mica
    } else {
        Backdrop::Opaque
    };
    compile_for_backdrop(seeds, backdrop)
}

/// 纯函数确定性编译器：从五种子与材质类型派生 `(ThemeColor, Palette)`。
pub fn compile_for_backdrop(seeds: Seeds, backdrop: Backdrop) -> (ThemeColor, Palette) {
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
    // 输入框使用更柔和的发丝边（8.8% 暗色 / 10.5% 浅色），消除原有 13.8% 线框的生硬感。
    let input_border_rgb = Rgb::mix(s.line, bg, if light { 0.105 } else { 0.088 });
    let input_hover_rgb = Rgb::mix(s.line, bg, if light { 0.185 } else { 0.165 });
    let input_fill_rgb = Rgb::mix(s.overlay, bg, if light { 0.032 } else { 0.038 });
    let control_rgb = Rgb::mix(s.overlay, bg, 0.049);
    // GPUI 用窗口背景绘制移动滑块。玻璃背景半透明，底槽须留足明度差，避免滑动时只看见文字变色。
    let segmented_rgb = Rgb::mix(
        s.overlay,
        bg,
        if backdrop.has_ambient_glow() {
            0.19
        } else {
            0.14
        },
    );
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

    let (root_bg, card_bg) = match backdrop {
        Backdrop::Opaque => (bg.to_hsla(), card_rgb.to_hsla()),
        Backdrop::Mica | Backdrop::MicaAlt => (
            bg.with_alpha(if light { 0.78 } else { 0.72 }),
            s.overlay.with_alpha(if light { 0.42 } else { 0.045 }),
        ),
        Backdrop::Acrylic => (
            bg.with_alpha(if light { 0.78 } else { 0.72 }),
            card_rgb.with_alpha(if light { 0.84 } else { 0.76 }),
        ),
        Backdrop::LiquidGlass => (
            bg.with_alpha(if light { 0.66 } else { 0.58 }),
            card_rgb.with_alpha(if light { 0.70 } else { 0.54 }),
        ),
    };

    // 控件圆角严格控制在 6px（明显小于紧凑按钮半高与水平内边距），
    // 防止液态玻璃下圆角侵入小按钮与分段胶囊的中文文字区域（design-guides §Radius）。
    let (card_radius, control_radius) = match backdrop {
        Backdrop::Acrylic | Backdrop::LiquidGlass => (px(14.), px(6.)),
        Backdrop::Opaque | Backdrop::Mica | Backdrop::MicaAlt => (px(12.), px(6.)),
    };

    let input_border = match backdrop {
        Backdrop::Acrylic | Backdrop::LiquidGlass => {
            s.line.with_alpha(if light { 0.19 } else { 0.20 })
        }
        _ => input_border_rgb.to_hsla(),
    };
    let input_bg = match backdrop {
        Backdrop::Acrylic | Backdrop::LiquidGlass => {
            if light {
                Rgb::hex(0xffffff).with_alpha(0.74)
            } else {
                s.overlay.with_alpha(0.095)
            }
        }
        _ => input_fill_rgb.to_hsla(),
    };

    c.background = root_bg;
    c.title_bar = root_bg;
    c.title_bar_border = match backdrop {
        Backdrop::Acrylic | Backdrop::LiquidGlass => s.line.with_alpha(0.10),
        _ => border_rgb.to_hsla(),
    };
    c.status_bar = root_bg;
    c.status_bar_border = c.title_bar_border;
    c.sidebar = card_bg;
    c.sidebar_border = card_border_rgb.to_hsla();
    c.sidebar_foreground = seeds.text.to_hsla();
    c.sidebar_accent = selected_rgb.to_hsla();
    c.sidebar_accent_foreground = seeds.text.to_hsla();

    c.foreground = seeds.text.to_hsla();
    // 亚克力与液态玻璃穿透桌面背景时，适当提升次要与弱化文字对比度，保证界面清晰锐利。
    if backdrop.has_ambient_glow() {
        c.muted_foreground = Rgb::mix(seeds.text, seeds.muted, 0.26).to_hsla();
        c.secondary_foreground = Rgb::mix(seeds.text, seeds.muted, 0.44).to_hsla();
    } else {
        c.muted_foreground = seeds.muted.to_hsla();
        c.secondary_foreground = readable_muted_rgb.to_hsla();
    }
    c.caret = seeds.chart.to_hsla();

    c.group_box = card_bg;
    c.group_box_foreground = seeds.text.to_hsla();
    c.accordion = card_bg;
    c.popover = popover_rgb.to_hsla();
    c.popover_foreground = seeds.text.to_hsla();
    c.description_list_label = control_rgb.to_hsla();
    c.description_list_label_foreground = seeds.muted.to_hsla();

    c.border = border_rgb.to_hsla();
    c.input = input_border;
    c.drag_border = line_strong_rgb.to_hsla();

    c.muted = track_rgb.to_hsla();
    c.slider_bar = track_rgb.to_hsla();
    c.slider_thumb = seeds.accent.to_hsla();
    // 关闭态开关轨道使用清晰可辨的微凹胶囊底，激活态使用独立的高饱和图表强调色，配纯白圆钮，
    // 彻底解决深色主题下 `seeds.accent` 偏白导致白底白圆钮、难以分辨开关状态的问题。
    c.switch = Rgb::mix(s.overlay, bg, if light { 0.28 } else { 0.24 }).to_hsla();
    c.switch_thumb = Rgb::hex(0xffffff).to_hsla();
    let mut switch_checked = seeds.chart.to_hsla();
    switch_checked.s = switch_checked.s.max(0.68);
    switch_checked.l = switch_checked.l.clamp(0.42, 0.48);
    switch_checked.a = 1.0;
    c.skeleton = control_rgb.to_hsla();

    c.accent = selected_rgb.to_hsla();
    c.accent_foreground = seeds.text.to_hsla();
    c.selection = seeds.chart.with_alpha(0.28);
    // 聚焦描边改用柔和图表强调混色（配合 `theme.focus_ring = false` 只画 1px 清晰描边，不再弹出 3px 粗光圈）。
    c.ring = Rgb::mix(seeds.chart, seeds.accent, 0.30).with_alpha(if light { 0.72 } else { 0.80 });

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

    // 表格底色在亚克力与液态玻璃下设为透明，让外层卡片的折射渐变与高光自然贯穿整张表。
    let table_bg = if backdrop.has_ambient_glow() {
        gpui_kit::transparent_black()
    } else {
        card_bg
    };
    c.table = table_bg;
    c.table_head = table_bg;
    c.table_head_foreground = readable_muted_rgb.to_hsla();
    c.table_even = table_bg;
    c.table_hover = hover_rgb.to_hsla();
    c.table_active = selected_rgb.to_hsla();
    c.table_active_border = selected_border_rgb.to_hsla();
    c.table_row_border = row_divider_rgb.to_hsla();
    c.table_foot = table_bg;
    c.table_foot_foreground = seeds.muted.to_hsla();

    c.list = table_bg;
    c.list_head = table_bg;
    c.list_even = table_bg;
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

    // 独立语义状态色严格与自定义 `accent` 解耦（`docs/08` §4）。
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

    // 亚克力与液态玻璃下加深模态遮罩，让底层任务表自然退后，凸显弹窗文字。
    c.overlay = match backdrop {
        Backdrop::Acrylic | Backdrop::LiquidGlass => {
            if light {
                Rgb::new(15, 23, 42).with_alpha(0.32)
            } else {
                Rgb::new(5, 7, 12).with_alpha(0.56)
            }
        }
        _ => {
            if light {
                Rgb::new(15, 18, 24).with_alpha(0.24)
            } else {
                Rgb::new(0, 0, 0).with_alpha(0.36)
            }
        }
    };

    let shadow_ink = if light {
        Rgb::new(30, 43, 82).to_hsla()
    } else {
        Rgb::new(0, 0, 0).to_hsla()
    };

    let palette = Palette {
        seeds,
        light,
        backdrop,
        hero_number: hero_number_rgb.to_hsla(),
        card_bg,
        card_border: card_border_rgb.to_hsla(),
        line_strong: line_strong_rgb.to_hsla(),
        ribbon_pending: Rgb::mix(s.overlay, bg, 0.14).to_hsla(),
        live_dot: success.to_hsla(),
        input_bg,
        input_hover_border: input_hover_rgb.to_hsla(),
        switch_checked,
        brand_start: Rgb::hex(0x1366d6).to_hsla(),
        brand_end: Rgb::hex(0x28c7fa).to_hsla(),
        brand_glow: Rgb::hex(0x28c7fa).with_alpha(if light { 0.24 } else { 0.34 }),
        brand_rim: Rgb::hex(0xffffff).with_alpha(if light { 0.55 } else { 0.34 }),
        brand_glyph: Rgb::hex(0xffffff).to_hsla(),
        surface_card: card_rgb.to_hsla(),
        surface_elevated: popover_rgb.to_hsla(),
        surface_control: control_rgb.to_hsla(),
        surface_pill: pill_active_rgb.to_hsla(),
        shadow_ink,
        ambient_a: if light {
            Rgb::hex(0xffffff).with_alpha(0.24)
        } else {
            Rgb::hex(0xffffff).with_alpha(0.045)
        },
        ambient_b: seeds.chart.with_alpha(if light { 0.06 } else { 0.035 }),
        card_radius,
        control_radius,
    };

    // 将材质解析后的浮层、控件按钮与分段槽底色回写到 ThemeColor，使原生控件呈现一致的玻璃层次。
    if backdrop.has_ambient_glow() {
        let elevated = palette.surface(SurfaceTier::Elevated);
        let control = palette.surface(SurfaceTier::Control);
        let pill = palette.surface(SurfaceTier::ActivePill);

        c.popover = elevated.solid_bg;
        c.tab_active = pill.solid_bg;
        c.button = control.solid_bg;
        c.button_hover = pill.solid_bg;
        c.button_active = pill.solid_bg;
    }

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
    // 基准字号决定 GPUI 的 `rem` 尺度（`docs/08` §7.3）。
    let scaled = (f32::from(font_size.clamp(11, 20)) * f32::from(scale.clamp(80, 150)) / 100.0)
        .round()
        .clamp(9.0, 30.0);
    px(scaled)
}

/// 将 `Preferences::toast_placement` 映射为 `gpui-kit` 原生 [`Anchor`]。
pub fn toast_anchor(placement: usize) -> Anchor {
    match placement {
        0 => Anchor::TopLeft,
        1 => Anchor::TopCenter,
        3 => Anchor::BottomLeft,
        4 => Anchor::BottomCenter,
        5 => Anchor::BottomRight,
        _ => Anchor::TopRight,
    }
}

// ─────────────────────────── Windows 字体栈优化 ───────────────────────────

/// 单个无枚举 O(1) 字体安装探测（与 `gpui-component::theme::mono_font` 同原理，避免启动枚举全系统字体）。
fn family_is_installed(cx: &App, family: &str) -> bool {
    const MISSING: &str = "rainfall-nonexistent-font-probe";
    let text_system = cx.text_system();
    let candidate = text_system.resolve_font(&font(family));
    let missing = text_system.resolve_font(&font(MISSING));
    candidate != missing
}

fn first_installed_font(cx: &App, candidates: &[&str], fallback: &str) -> SharedString {
    candidates
        .iter()
        .copied()
        .find(|name| family_is_installed(cx, name))
        .unwrap_or(fallback)
        .to_owned()
        .into()
}

#[derive(Clone)]
struct FontStack {
    ui_family: SharedString,
    display_family: SharedString,
    mono_family: SharedString,
    fallbacks: Option<FontFallbacks>,
}

/// 进程级缓存最佳 Windows UI / Display / Mono 字体栈（`docs/08` §7.3）。
///
/// 在 Windows 11 上优先使用 `Segoe UI Variable Text`（拉丁与数字更锐利）配
/// `Microsoft YaHei UI` / `Noto Sans SC` 中文回退，避免中文 Windows 默认将全部西文和数字
/// 交给旧版 `Microsoft YaHei UI` 渲染而显得字距偏松；等宽字体优先 `Cascadia Mono`。
fn resolved_font_stack(cx: &App) -> &'static FontStack {
    static STACK: OnceLock<FontStack> = OnceLock::new();
    STACK.get_or_init(|| {
        if cfg!(target_os = "windows") {
            let ui_family = first_installed_font(
                cx,
                &["Segoe UI Variable Text", "Segoe UI", "Microsoft YaHei UI"],
                ".SystemUIFont",
            );
            let display_family = first_installed_font(
                cx,
                &[
                    "Segoe UI Variable Display",
                    "Segoe UI Variable Text",
                    "Segoe UI",
                ],
                ui_family.as_ref(),
            );
            let mono_family = first_installed_font(
                cx,
                &["Cascadia Mono", "JetBrains Mono", "Consolas"],
                ".SystemUIFont",
            );
            let cjk_fallbacks: Vec<String> =
                ["Microsoft YaHei UI", "Noto Sans SC", "Segoe UI Emoji"]
                    .into_iter()
                    .filter(|name| *name != ui_family.as_ref() && family_is_installed(cx, name))
                    .map(str::to_owned)
                    .collect();
            let fallbacks =
                (!cjk_fallbacks.is_empty()).then(|| FontFallbacks::from_fonts(cjk_fallbacks));
            FontStack {
                ui_family,
                display_family,
                mono_family,
                fallbacks,
            }
        } else {
            FontStack {
                ui_family: ".SystemUIFont".into(),
                display_family: ".SystemUIFont".into(),
                mono_family: "Consolas".into(),
                fallbacks: None,
            }
        }
    })
}

/// 供根视图 `Shell` 使用的完整优化 UI 字体（含 CJK 回退链与全局 `tnum` 等宽数字）。
pub fn ui_font(cx: &App) -> Font {
    let stack = resolved_font_stack(cx);
    Font {
        family: stack.ui_family.clone(),
        features: tabular(),
        fallbacks: stack.fallbacks.clone(),
        weight: FontWeight::NORMAL,
        style: FontStyle::Normal,
    }
}

/// 供英雄大数字（总速率、队列体积、统计 KPI）使用的展示字体家族。
pub fn display_font_family(cx: &App) -> SharedString {
    resolved_font_stack(cx).display_family.clone()
}

/// 同步 GPUI 全局 `Theme`、[`Palette`]、字体栈、材质表面、通知方位与 Windows 窗口背景。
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
    let effective_backdrop = if cfg!(target_os = "windows") {
        Backdrop::from_preference(p.backdrop)
    } else {
        Backdrop::Opaque
    };
    let (colors, palette) = compile_for_backdrop(seeds, effective_backdrop);
    let base_font = resolved_font_size(p.font_size, p.scale);
    let fonts = resolved_font_stack(cx);
    let elevated = palette.surface(SurfaceTier::Elevated);
    let control = palette.surface(SurfaceTier::Control);
    let pill = palette.surface(SurfaceTier::ActivePill);
    let placement = toast_anchor(p.toast_placement);

    Theme::change(mode, Some(window), cx);
    cx.set_global(palette);
    Theme::update(cx, |theme| {
        theme.mode = mode;
        theme.colors = colors;
        theme.font_family = fonts.ui_family.clone();
        theme.mono_font_family = fonts.mono_family.clone();
        theme.font_size = base_font;
        theme.mono_font_size = (base_font - px(1.)).max(px(10.));
        // 关闭外扩 3px 粗焦点环，改为克制的 1px 主题色聚焦描边，避免输入框与顶栏搜索框外框突兀或裁切。
        theme.focus_ring = false;
        // 同心圆角层级随材质微调（控件统一 6px 防压迫紧凑中文标签；卡片纯色/云母 12px，亚克力/液态玻璃 14px）。
        theme.radius = palette.control_radius;
        theme.radius_lg = palette.card_radius;
        theme.notification.placement = placement;

        if effective_backdrop.has_ambient_glow() {
            // 将高密度磨砂渐变同步写入 ThemeTokens，使原生 Popover / Button / 标签页自动获得玻璃光泽；
            // 分段外槽沿用主题色，避免渐变遮蔽滑块。
            theme.tokens.popover = ThemeToken::new(elevated.solid_bg, elevated.bg);
            theme.tokens.tab_active = ThemeToken::new(pill.solid_bg, pill.bg);
            theme.tokens.button = ThemeToken::new(control.solid_bg, control.bg);
            theme.tokens.button_hover = ThemeToken::new(pill.solid_bg, pill.bg);
            theme.tokens.button_active = ThemeToken::new(pill.solid_bg, pill.bg);
        }
    });
    window.set_background_appearance(effective_backdrop.window_appearance());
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
        // 输入框柔边应比常规 13.8% 边框更克制。
        assert_ne!(classic.input, classic.border);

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
    fn acrylic_and_liquid_glass_keep_floating_overlays_high_opacity_with_specular_rim() {
        for preset in [Preset::Classic, Preset::Dark, Preset::Light] {
            for backdrop in [Backdrop::Acrylic, Backdrop::LiquidGlass] {
                let (colors, palette) = compile_for_backdrop(preset.seeds(), backdrop);
                assert_eq!(palette.backdrop, backdrop);
                assert!(backdrop.has_ambient_glow());
                let card = palette.surface(SurfaceTier::Card);
                let elevated = palette.surface(SurfaceTier::Elevated);
                let overlay = palette.surface(SurfaceTier::Overlay);

                assert!(card.top_specular.is_some());
                assert!(!card.shadows.is_empty());
                assert!(
                    elevated.solid_bg.a >= 0.94,
                    "非模态浮层必须保持 >=94% 磨砂浓度防止背景文字透穿"
                );
                assert!(
                    overlay.solid_bg.a >= 0.95,
                    "模态弹窗必须保持 >=95% 磨砂浓度防止背景文字透穿"
                );
                assert!(
                    palette.control_radius <= px(6.),
                    "控件圆角不得大于 6px，防止挤压紧凑按钮中的中文文字与图标"
                );
                assert!(
                    (colors.tab_bar_segmented.l - colors.background.l).abs() >= 0.12,
                    "分段外槽底色必须与激活胶囊（background）保持层次对比"
                );
                assert!(colors.overlay.a >= 0.30);
            }
        }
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

    #[test]
    fn switches_keep_clear_thumb_and_track_contrast_in_all_presets() {
        for preset in [Preset::Classic, Preset::Dark, Preset::Light] {
            for backdrop in [Backdrop::Opaque, Backdrop::LiquidGlass] {
                let (colors, palette) = compile_for_backdrop(preset.seeds(), backdrop);
                assert!(
                    (colors.switch_thumb.l - palette.switch_checked.l).abs() >= 0.40,
                    "{preset:?}/{backdrop:?}: 激活态开关底槽与纯白滑块明度差不足，容易叠成一整块白"
                );
                assert!(
                    (colors.switch_thumb.l - colors.switch.l).abs() >= 0.20,
                    "{preset:?}/{backdrop:?}: 关闭态开关底槽与滑块明度差不足"
                );
            }
        }
    }
}
