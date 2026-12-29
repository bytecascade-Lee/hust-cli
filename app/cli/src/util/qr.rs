//! 二维码终端渲染与 PNG 编码

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use clap::ValueEnum;
use qrcode::{Color, QrCode};

use crate::error::AppError;

/// 二维码渲染格式
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum QrFormat {
    /// 检测到终端图像协议时使用图像，否则回退 Unicode 半块
    Auto,
    /// 强制黑白对比的 Unicode 半块渲染
    Unicode,
    /// 使用检测到的终端图像协议，不支持时返回错误
    Image,
    /// Sixel 图形（Windows Terminal、foot、mintty 等）
    Sixel,
    /// iTerm2 内联图像协议（iTerm2、WezTerm 等）
    Iterm2,
    /// Kitty 图形协议（kitty、Ghostty 等）
    Kitty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageProtocol {
    Sixel,
    Iterm2,
    Kitty,
}

/// 按指定格式渲染二维码为终端可显示的字符串
pub fn render_for_terminal(content: &str, format: QrFormat) -> Result<String, AppError> {
    let code = QrCode::new(content.as_bytes())
        .map_err(|e| AppError::other(format!("生成二维码失败：{e}")))?;
    match format {
        QrFormat::Unicode => Ok(render_unicode(&code)),
        QrFormat::Sixel => Ok(render_sixel(&code)),
        QrFormat::Iterm2 => render_iterm2(&code),
        QrFormat::Kitty => render_kitty(&code),
        QrFormat::Image => {
            let protocol = detect_image_protocol().ok_or_else(|| {
                AppError::usage("未检测到支持的终端图像协议")
                    .with_hint("使用 --qr-format unicode，或运行 hust auth qr --save 导出 PNG 图片")
            })?;
            render_with_protocol(&code, protocol)
        }
        QrFormat::Auto => match detect_image_protocol() {
            Some(protocol) => render_with_protocol(&code, protocol),
            None => Ok(render_unicode(&code)),
        },
    }
}

fn render_with_protocol(code: &QrCode, protocol: ImageProtocol) -> Result<String, AppError> {
    match protocol {
        ImageProtocol::Sixel => Ok(render_sixel(code)),
        ImageProtocol::Iterm2 => render_iterm2(code),
        ImageProtocol::Kitty => render_kitty(code),
    }
}

/// 根据环境变量探测终端支持的图像协议
pub fn detect_image_protocol() -> Option<ImageProtocol> {
    let env = |key: &str| std::env::var(key).ok().filter(|v| !v.is_empty());
    let term = env("TERM").unwrap_or_default();
    let term_program = env("TERM_PROGRAM").unwrap_or_default();

    if env("KITTY_WINDOW_ID").is_some()
        || term.contains("kitty")
        || term_program.eq_ignore_ascii_case("ghostty")
    {
        return Some(ImageProtocol::Kitty);
    }
    if matches!(term_program.as_str(), "iTerm.app" | "WezTerm") {
        return Some(ImageProtocol::Iterm2);
    }
    if env("WT_SESSION").is_some()
        || matches!(term_program.as_str(), "mintty" | "contour")
        || matches!(term.as_str(), "foot" | "foot-extra" | "mlterm" | "contour")
        || term.contains("sixel")
    {
        return Some(ImageProtocol::Sixel);
    }
    None
}

/// Unicode 半块渲染
///
/// 深色模块强制为黑底、浅色模块为白色字符，与终端主题无关，保证扫码对比度。
pub fn render_unicode(code: &QrCode) -> String {
    use qrcode::render::unicode::Dense1x2;
    let rendered = code
        .render::<Dense1x2>()
        .quiet_zone(true)
        .dark_color(Dense1x2::Light)
        .light_color(Dense1x2::Dark)
        .build();
    rendered
        .lines()
        .map(|line| format!("\x1b[97;40m{line}\x1b[0m"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// 将二维码编码为 PNG 字节
pub fn render_png(content: &str) -> Result<Vec<u8>, AppError> {
    let code = QrCode::new(content.as_bytes())
        .map_err(|e| AppError::other(format!("生成二维码失败：{e}")))?;
    png_from_code(&code)
}

fn png_from_code(code: &QrCode) -> Result<Vec<u8>, AppError> {
    let buffer = code
        .render::<image::Luma<u8>>()
        .min_dimensions(320, 320)
        .build();
    let dynamic = image::DynamicImage::ImageLuma8(buffer);
    let mut cursor = std::io::Cursor::new(Vec::new());
    dynamic
        .write_to(&mut cursor, image::ImageFormat::Png)
        .map_err(|e| AppError::other(format!("编码二维码 PNG 失败：{e}")))?;
    Ok(cursor.into_inner())
}

fn render_iterm2(code: &QrCode) -> Result<String, AppError> {
    let png = png_from_code(code)?;
    let encoded = BASE64.encode(&png);
    Ok(format!(
        "\x1b]1337;File=inline=1;width=40;preserveAspectRatio=1:{encoded}\x07"
    ))
}

fn render_kitty(code: &QrCode) -> Result<String, AppError> {
    let png = png_from_code(code)?;
    let encoded = BASE64.encode(&png);
    const CHUNK: usize = 4096;

    let mut out = String::new();
    let total = encoded.len();
    let mut offset = 0;
    while offset < total {
        let end = (offset + CHUNK).min(total);
        let chunk = &encoded[offset..end];
        let more = u8::from(end < total);
        if offset == 0 {
            out.push_str(&format!(
                "\x1b_Ga=T,f=100,t=d,q=2,c=40,r=20,m={more};{chunk}\x1b\\"
            ));
        } else {
            out.push_str(&format!("\x1b_Gm={more};{chunk}\x1b\\"));
        }
        offset = end;
    }
    Ok(out)
}

/// 双色 Sixel 渲染：调色板 0 为黑色（深色模块），调色板 1 为白色（浅色模块与静区）
fn render_sixel(code: &QrCode) -> String {
    const MODULE_PX: u32 = 8;
    const QUIET_MODULES: u32 = 4;

    let colors = code.to_colors();
    let width_modules = code.version().width() as u32;
    let colors_width = width_modules as usize;
    let total_modules = width_modules + QUIET_MODULES * 2;
    let width = total_modules * MODULE_PX;
    let height = total_modules * MODULE_PX;

    let is_dark = |x: u32, y: u32| -> bool {
        let mx = x / MODULE_PX;
        let my = y / MODULE_PX;
        if mx < QUIET_MODULES
            || my < QUIET_MODULES
            || mx >= QUIET_MODULES + width_modules
            || my >= QUIET_MODULES + width_modules
        {
            return false;
        }
        let cx = (mx - QUIET_MODULES) as usize;
        let cy = (my - QUIET_MODULES) as usize;
        matches!(colors[cy * colors_width + cx], Color::Dark)
    };

    let mut out = String::new();
    out.push_str("\x1bPq");
    out.push_str(&format!("\"1;1;{width};{height}"));
    out.push_str("#0;2;0;0;0#1;2;100;100;100");

    let bands = height.div_ceil(6);
    for band in 0..bands {
        let y0 = band * 6;
        let mut dark_masks = Vec::with_capacity(width as usize);
        let mut light_masks = Vec::with_capacity(width as usize);
        for x in 0..width {
            let mut dark = 0u8;
            let mut light = 0u8;
            for bit in 0..6 {
                let y = y0 + bit;
                if y < height {
                    if is_dark(x, y) {
                        dark |= 1 << bit;
                    } else {
                        light |= 1 << bit;
                    }
                }
            }
            dark_masks.push(dark);
            light_masks.push(light);
        }
        out.push_str("#0");
        push_sixel_pass(&mut out, &dark_masks);
        out.push('$');
        out.push_str("#1");
        push_sixel_pass(&mut out, &light_masks);
        if band + 1 < bands {
            out.push('-');
        }
    }
    out.push_str("\x1b\\");
    out
}

fn push_sixel_pass(out: &mut String, masks: &[u8]) {
    let mut i = 0;
    while i < masks.len() {
        let ch = (b'?' + masks[i]) as char;
        let mut j = i + 1;
        while j < masks.len() && masks[j] == masks[i] {
            j += 1;
        }
        let count = j - i;
        if count > 3 {
            out.push('!');
            out.push_str(&count.to_string());
            out.push(ch);
        } else {
            for _ in 0..count {
                out.push(ch);
            }
        }
        i = j;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str =
        "https://pass.hust.edu.cn/cas/qyQrLogin?uuid=0123456789abcdef0123456789abcdef&service=";

    #[test]
    fn unicode_renderer_forces_contrast() {
        let code = QrCode::new(SAMPLE.as_bytes()).expect("生成二维码");
        let rendered = render_unicode(&code);
        assert!(rendered.contains("\x1b[97;40m"));
        assert!(rendered.contains('█'));
        assert!(!rendered.ends_with('\n'));
    }

    #[test]
    fn png_renderer_produces_png() {
        let png = render_png(SAMPLE).expect("编码 PNG");
        assert_eq!(&png[..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        assert!(png.len() > 100);
    }

    #[test]
    fn sixel_renderer_emits_well_formed_stream() {
        let code = QrCode::new(SAMPLE.as_bytes()).expect("生成二维码");
        let sixel = render_sixel(&code);
        assert!(sixel.starts_with("\x1bPq\"1;1;"));
        assert!(sixel.contains("#0;2;0;0;0#1;2;100;100;100"));
        assert!(sixel.ends_with("\x1b\\"));
        assert!(!sixel.contains("\x1b\\\x1b\\"));
    }

    #[test]
    fn iterm2_and_kitty_embeds_png_base64() {
        let code = QrCode::new(SAMPLE.as_bytes()).expect("生成二维码");
        let iterm = render_iterm2(&code).expect("iTerm2 渲染");
        assert!(iterm.starts_with("\x1b]1337;File=inline=1;"));
        assert!(iterm.ends_with('\x07'));

        let kitty = render_kitty(&code).expect("Kitty 渲染");
        assert!(kitty.starts_with("\x1b_Ga=T,f=100,t=d,q=2,c=40,r=20,m="));
        assert!(kitty.ends_with("\x1b\\"));
    }

    #[test]
    fn unicode_format_ignores_detection() {
        let rendered = render_for_terminal(SAMPLE, QrFormat::Unicode).expect("Unicode 渲染");
        assert!(rendered.contains('█'));
    }
}
