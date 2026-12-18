//! 现代高分超采样品牌图标渲染器、Windows 托盘动态进度图标与多尺寸 `.ico` 封装（ADR-032）。
//!
//! 全部图标几何基于解析距离场（SDF）与 4×4 子像素超采样（16 点抗锯齿）纯 Rust 生成，
//! 不依赖外部光栅化库与 `unsafe` 代码，可同步产出桌面窗口、`assets/rainfall.ico` 与托盘实时图标。

use crc32fast::Hasher;
use flate2::{Compression, write::ZlibEncoder};
use std::io::Write;

/// 生成指定正方形像素尺寸（RGBA8 非预乘）的 Rainfall 主程序图标。
pub fn render_app_icon_rgba(size: u32) -> Vec<u8> {
    render_rgba(size, None)
}

/// 生成 Windows 托盘图标：`progress` 为 `None` 时展示完整品牌徽标；
/// 正在下载时在底部叠加高对比度圆角胶囊进度条，确保 16–32 px 系统托盘下清晰可读。
pub fn render_tray_icon_rgba(size: u32, progress: Option<f64>) -> Vec<u8> {
    render_rgba(size, progress.map(|p| p.clamp(0.0, 1.0)))
}

fn render_rgba(size: u32, progress: Option<f64>) -> Vec<u8> {
    let n = size.max(1) as usize;
    let mut out = vec![0_u8; n * n * 4];
    let inv = 1.0 / n as f64;
    let body_r = if size >= 48 { 0.89 } else { 0.94 };
    let shadow_drop = if size >= 48 { 0.055 } else { 0.0 };
    // 小图标略微加粗线条以保证 Win11 16px/24px 任务栏与托盘边缘锐利。
    let stroke_boost = if size <= 32 { 1.18 } else { 1.0 };

    for py in 0..n {
        for px in 0..n {
            let mut acc_r = 0.0_f64;
            let mut acc_g = 0.0_f64;
            let mut acc_b = 0.0_f64;
            let mut acc_a = 0.0_f64;

            for sy in 0..4 {
                for sx in 0..4 {
                    let u = ((px as f64 + (sx as f64 + 0.5) * 0.25) * inv) * 2.0 - 1.0;
                    let v = ((py as f64 + (sy as f64 + 0.5) * 0.25) * inv) * 2.0 - 1.0;
                    let (r, g, b, a) =
                        sample_pixel(u, v, body_r, shadow_drop, stroke_boost, progress);
                    acc_r += r * a;
                    acc_g += g * a;
                    acc_b += b * a;
                    acc_a += a;
                }
            }

            let alpha = acc_a / 16.0;
            let idx = (py * n + px) * 4;
            if alpha > 1e-5 {
                let unpremul = 255.0 / acc_a;
                out[idx] = (acc_r * unpremul).round().clamp(0.0, 255.0) as u8;
                out[idx + 1] = (acc_g * unpremul).round().clamp(0.0, 255.0) as u8;
                out[idx + 2] = (acc_b * unpremul).round().clamp(0.0, 255.0) as u8;
                out[idx + 3] = (alpha * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

#[derive(Clone, Copy)]
struct RgbF(f64, f64, f64);

impl RgbF {
    const fn hex(v: u32) -> Self {
        Self(
            ((v >> 16) & 0xff) as f64 / 255.0,
            ((v >> 8) & 0xff) as f64 / 255.0,
            (v & 0xff) as f64 / 255.0,
        )
    }

    fn lerp(self, other: Self, t: f64) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self(
            self.0 + (other.0 - self.0) * t,
            self.1 + (other.1 - self.1) * t,
            self.2 + (other.2 - self.2) * t,
        )
    }
}

/// Apple / Win11 Fluent 超椭圆方块有向距离估计（指数 4.4）。
fn squircle_sdf(x: f64, y: f64, radius: f64) -> f64 {
    let ax = (x.abs() / radius).powf(4.4);
    let ay = (y.abs() / radius).powf(4.4);
    let norm = (ax + ay).powf(1.0 / 4.4);
    (norm - 1.0) * radius
}

fn seg_dist(px: f64, py: f64, ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    let vx = bx - ax;
    let vy = by - ay;
    let len_sq = vx * vx + vy * vy;
    let t = if len_sq <= 1e-9 {
        0.0
    } else {
        (((px - ax) * vx + (py - ay) * vy) / len_sq).clamp(0.0, 1.0)
    };
    let dx = px - (ax + vx * t);
    let dy = py - (ay + vy * t);
    dx.hypot(dy)
}

fn rounded_rect_sdf(px: f64, py: f64, cx: f64, cy: f64, half_w: f64, half_h: f64, r: f64) -> f64 {
    let qx = (px - cx).abs() - (half_w - r);
    let qy = (py - cy).abs() - (half_h - r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn composite(dst: RgbF, dst_a: f64, src: RgbF, src_a: f64) -> (RgbF, f64) {
    let sa = src_a.clamp(0.0, 1.0);
    let out_a = sa + dst_a * (1.0 - sa);
    if out_a <= 1e-6 {
        return (RgbF(0.0, 0.0, 0.0), 0.0);
    }
    let inv = 1.0 / out_a;
    (
        RgbF(
            (src.0 * sa + dst.0 * dst_a * (1.0 - sa)) * inv,
            (src.1 * sa + dst.1 * dst_a * (1.0 - sa)) * inv,
            (src.2 * sa + dst.2 * dst_a * (1.0 - sa)) * inv,
        ),
        out_a,
    )
}

fn sample_pixel(
    u: f64,
    v: f64,
    body_r: f64,
    shadow_drop: f64,
    stroke_boost: f64,
    progress: Option<f64>,
) -> (f64, f64, f64, f64) {
    const DEEP_COBALT: RgbF = RgbF::hex(0x0A1D42);
    const ELECTRIC_AZURE: RgbF = RgbF::hex(0x1366D6);
    const SKY_CYAN: RgbF = RgbF::hex(0x28C7FA);
    const WHITE: RgbF = RgbF::hex(0xFFFFFF);
    const INK: RgbF = RgbF::hex(0x040B1A);
    const CYAN_GLOW: RgbF = RgbF::hex(0x5EEAD4);

    // 1. 柔和外投影（仅大尺寸桌面/应用图标启用，小尺寸留足锐利边界）。
    let mut color = RgbF(0.0, 0.0, 0.0);
    let mut alpha = 0.0;
    if shadow_drop > 0.0 {
        let shadow_d = squircle_sdf(u, v - shadow_drop, body_r * 0.99);
        if shadow_d > -0.05 && shadow_d < 0.095 {
            let s_alpha = (1.0 - smoothstep(-0.02, 0.095, shadow_d)) * 0.34;
            color = INK;
            alpha = s_alpha;
        }
    }

    // 2. 主超椭圆玻璃底座：左下深钴蓝 -> 中段电光蓝 -> 右上透亮天青。
    let d_body = squircle_sdf(u, v, body_r);
    let body_cov = 1.0 - smoothstep(-0.012, 0.012, d_body);
    if body_cov > 0.0 {
        let grad_t = ((u * 0.52 - v * 0.58) / (body_r * 1.45) + 0.5).clamp(0.0, 1.0);
        let mut base = if grad_t < 0.55 {
            DEEP_COBALT.lerp(ELECTRIC_AZURE, grad_t / 0.55)
        } else {
            ELECTRIC_AZURE.lerp(SKY_CYAN, (grad_t - 0.55) / 0.45)
        };

        // 顶部左侧折射高光穹顶，塑造 iOS / macOS 液态玻璃通透体积感。
        let dome_dist = (u + 0.24 * body_r).hypot(v + 0.42 * body_r);
        let dome = (1.0 - smoothstep(0.0, body_r * 1.05, dome_dist)) * 0.26;
        base = base.lerp(WHITE, dome);

        // 内部精细高光描边（顶部亮 36%，底部收敛至 10%）。
        let rim_t =
            (1.0 - smoothstep(0.0, 0.058 * body_r, -d_body)) * smoothstep(-0.014, 0.008, d_body);
        let rim_alpha = rim_t * (0.10 + 0.26 * (1.0 - (v / body_r + 1.0) * 0.5).clamp(0.0, 1.0));
        base = base.lerp(WHITE, rim_alpha);

        // 外缘抗锯齿 1px 亮环。
        let inner_hairline = smoothstep(-0.028 * body_r, -0.012 * body_r, d_body)
            * (1.0 - smoothstep(-0.012 * body_r, 0.006 * body_r, d_body));
        base = base.lerp(
            WHITE,
            inner_hairline * (0.18 + 0.20 * (1.0 - v / body_r).clamp(0.0, 1.0)),
        );

        (color, alpha) = composite(color, alpha, base, body_cov);
    }

    // 3. 纯白极简下载符号（托盘进度模式下略微上移，为底部胶囊留出呼吸空间）。
    let shift_y = if progress.is_some() { -0.095 } else { 0.0 };
    let gu = u / body_r;
    let gv = (v - shift_y) / body_r;
    let scale = if progress.is_some() { 0.88 } else { 1.0 };
    let sx = gu / scale;
    let sy = gv / scale;

    let d_stem = seg_dist(sx, sy, 0.0, -0.39, 0.0, 0.14);
    let d_left_wing = seg_dist(sx, sy, -0.24, -0.08, 0.0, 0.16);
    let d_right_wing = seg_dist(sx, sy, 0.24, -0.08, 0.0, 0.16);
    let d_arrow = d_stem.min(d_left_wing).min(d_right_wing);

    let d_tray_l = seg_dist(sx, sy, -0.34, 0.22, -0.34, 0.36);
    let d_tray_b = seg_dist(sx, sy, -0.34, 0.36, 0.34, 0.36);
    let d_tray_r = seg_dist(sx, sy, 0.34, 0.36, 0.34, 0.22);
    let d_tray = d_tray_l.min(d_tray_b).min(d_tray_r);

    let glyph_d = d_arrow.min(d_tray);
    let stroke_r = 0.068 * stroke_boost;

    // 微弱青白光晕增强立体度。
    if body_cov > 0.0 {
        let glow_alpha = (1.0 - smoothstep(stroke_r, stroke_r + 0.16, glyph_d)) * 0.22 * body_cov;
        if glow_alpha > 0.002 {
            (color, alpha) = composite(color, alpha, CYAN_GLOW, glow_alpha);
        }
    }

    let glyph_cov = (1.0 - smoothstep(stroke_r - 0.016, stroke_r + 0.016, glyph_d)) * body_cov;
    if glyph_cov > 0.002 {
        (color, alpha) = composite(color, alpha, WHITE, glyph_cov * 0.98);
    }

    // 4. 托盘下载中态：底部高对比度胶囊进度槽 + 薄荷天青填充条。
    if let Some(pct) = progress {
        let track_cy = 0.54 * body_r;
        let track_hw = 0.64 * body_r;
        let track_hh = 0.115 * body_r;
        let track_d = rounded_rect_sdf(u, v, 0.0, track_cy, track_hw, track_hh, track_hh);
        let track_cov = 1.0 - smoothstep(-0.012, 0.012, track_d);
        if track_cov > 0.002 {
            (color, alpha) = composite(color, alpha, INK, track_cov * 0.84);
            let fill_min_x = -track_hw + track_hh * 0.4;
            let fill_max_w = (track_hw - track_hh * 0.4) * 2.0;
            let fill_w = fill_max_w * pct;
            if fill_w > 0.02 {
                let inner_hh = track_hh * 0.66;
                let fill_cx = fill_min_x + fill_w * 0.5;
                let fill_d = rounded_rect_sdf(
                    u,
                    v,
                    fill_cx,
                    track_cy,
                    (fill_w * 0.5).max(inner_hh),
                    inner_hh,
                    inner_hh,
                );
                let fill_cov = (1.0 - smoothstep(-0.010, 0.010, fill_d)) * track_cov;
                if fill_cov > 0.002 {
                    let bar_grad =
                        CYAN_GLOW.lerp(SKY_CYAN, ((u - fill_min_x) / fill_max_w).clamp(0.0, 1.0));
                    (color, alpha) = composite(color, alpha, bar_grad, fill_cov);
                }
            }
        }
    }

    (color.0, color.1, color.2, alpha)
}

/// 将 RGBA8 图像编码为无损 PNG 字节流（供 Win11 多分辨率 `.ico` 与桌面高分图标使用）。
pub fn encode_png_rgba(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    assert_eq!(rgba.len(), (width as usize) * (height as usize) * 4);
    let mut raw = Vec::with_capacity((height as usize) * (1 + (width as usize) * 4));
    let stride = (width as usize) * 4;
    for row in 0..(height as usize) {
        raw.push(0); // Filter type 0 (None)
        raw.extend_from_slice(&rgba[row * stride..(row + 1) * stride]);
    }
    let mut zlib = ZlibEncoder::new(Vec::new(), Compression::best());
    zlib.write_all(&raw).expect("zlib write to Vec cannot fail");
    let idat = zlib.finish().expect("zlib finish cannot fail");

    let mut png = Vec::with_capacity(64 + idat.len());
    png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(6); // RGBA color type
    ihdr.push(0); // compression
    ihdr.push(0); // filter
    ihdr.push(0); // interlace
    write_png_chunk(&mut png, *b"IHDR", &ihdr);
    write_png_chunk(&mut png, *b"IDAT", &idat);
    write_png_chunk(&mut png, *b"IEND", &[]);
    png
}

fn write_png_chunk(out: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(&kind);
    out.extend_from_slice(data);
    let mut hasher = Hasher::new();
    hasher.update(&kind);
    hasher.update(data);
    out.extend_from_slice(&hasher.finalize().to_be_bytes());
}

/// 将指定分辨率列表编码为 Windows 标准 PNG 压缩多尺寸 `.ico` 容器（支持 16–256 px）。
pub fn encode_ico_png_frames(sizes: &[u32]) -> Vec<u8> {
    assert!(!sizes.is_empty() && sizes.len() <= u16::MAX as usize);
    let frames: Vec<(u32, Vec<u8>)> = sizes
        .iter()
        .map(|&s| {
            let rgba = render_app_icon_rgba(s);
            (s, encode_png_rgba(s, s, &rgba))
        })
        .collect();

    let count = frames.len();
    let header_len = 6 + count * 16;
    let total_len: usize = header_len + frames.iter().map(|(_, p)| p.len()).sum::<usize>();
    let mut ico = Vec::with_capacity(total_len);

    // ICONDIR
    ico.extend_from_slice(&0_u16.to_le_bytes());
    ico.extend_from_slice(&1_u16.to_le_bytes()); // Type 1 = Icon
    ico.extend_from_slice(&(count as u16).to_le_bytes());

    let mut offset = header_len as u32;
    for (s, png) in &frames {
        let dim = if *s >= 256 { 0_u8 } else { *s as u8 };
        ico.push(dim);
        ico.push(dim);
        ico.push(0); // color count
        ico.push(0); // reserved
        ico.extend_from_slice(&1_u16.to_le_bytes()); // planes
        ico.extend_from_slice(&32_u16.to_le_bytes()); // bpp
        ico.extend_from_slice(&(png.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for (_, png) in &frames {
        ico.extend_from_slice(png);
    }
    ico
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_crisp_squircle_with_transparent_corners_and_opaque_center() {
        let size = 64_u32;
        let rgba = render_app_icon_rgba(size);
        assert_eq!(rgba.len(), (size * size * 4) as usize);
        // 四个最外角应完全透明。
        assert_eq!(rgba[3], 0);
        assert_eq!(rgba[((size - 1) * 4 + 3) as usize], 0);
        // 正中心箭头主干区域应为高亮不透明白。
        let center = (((size / 2) * size + (size / 2)) * 4) as usize;
        assert!(rgba[center + 3] > 245);
        assert!(rgba[center] > 220 && rgba[center + 1] > 220 && rgba[center + 2] > 230);
    }

    #[test]
    fn tray_progress_render_differs_between_idle_and_active_download() {
        let idle = render_tray_icon_rgba(64, None);
        let half = render_tray_icon_rgba(64, Some(0.5));
        let full = render_tray_icon_rgba(64, Some(1.0));
        assert_ne!(idle, half);
        assert_ne!(half, full);
    }

    #[test]
    fn encodes_valid_png_and_multiframe_ico() {
        let ico = encode_ico_png_frames(&[16, 32, 256]);
        assert_eq!(&ico[0..6], &[0, 0, 1, 0, 3, 0]);
        assert_eq!(ico[6], 16);
        // 256px 帧在 ICONDIRENTRY 宽高字段编码为 0。
        assert_eq!(ico[6 + 2 * 16], 0);
        assert_eq!(ico[6 + 2 * 16 + 1], 0);
        // 第一帧偏移指向标准 PNG 文件头。
        let off = u32::from_le_bytes(ico[6 + 12..6 + 16].try_into().unwrap()) as usize;
        assert_eq!(&ico[off..off + 8], &[137, 80, 78, 71, 13, 10, 26, 10]);
    }
}
