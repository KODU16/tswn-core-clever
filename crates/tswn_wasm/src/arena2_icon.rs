//! 2.0 专用的 16×16 规则纹样徽章，不消费战斗随机流。
use tswn_core::{namerena::icon::parse_sglname, rc4::RC4};

const PIXELS: usize = 16 * 16;
const FOREGROUNDS: usize = 78;
const FRAMES: usize = 24;
// 图库由 scripts/arena2/generate-icon-masks.cjs 生成，所有外框左右对称。
const MASKS: &[u8; (FOREGROUNDS + FRAMES * 2) * PIXELS] = include_bytes!("arena2_icon_masks.bin");

/// 保留原版前景数量和重抽规则；只扩充候选图库，并采用成对互补色。
pub fn rgba(raw: &str) -> Vec<u8> {
    let identity = raw.split_once('+').map_or(raw, |(identity, _)| identity);
    let mut key = vec![0];
    key.extend_from_slice(parse_sglname(identity).as_bytes());
    let rng = RC4::new(&key, 2);
    let values = rng.main_val.map(|n| (((u16::from(n ^ 6)) * 99 + 218) & 255) as u8);
    let frame = usize::from(values[0]) % FRAMES;
    let mut pos = 1;
    let mut take = || {
        let value = values[pos];
        pos += 1;
        value
    };
    let first = usize::from(take()) % FOREGROUNDS;
    let mut second = usize::from(take()) % FOREGROUNDS;
    if first == second {
        second = usize::from(take()) % FOREGROUNDS;
    }
    let mut shapes = vec![first, second];
    if take() < 4 {
        shapes.push(usize::from(take()) % FOREGROUNDS);
        if take() < 64 {
            shapes.push(usize::from(take()) % FOREGROUNDS);
        }
    }
    let mut color = || [take(), take(), take()];
    let primary = color();
    let complement = primary.map(|v| 255 - v);
    let mut colors = vec![primary, complement];
    if shapes.len() > 2 {
        let secondary = color();
        colors.push(secondary);
        if shapes.len() == 4 {
            colors.push(secondary.map(|v| 255 - v));
        }
    }
    let mut pixels = vec![0; PIXELS * 4];
    for p in 0..PIXELS {
        let alpha = MASKS[(FOREGROUNDS + frame) * PIXELS + p];
        if alpha == 0 {
            continue;
        }
        // 背景复用第一组互补色，避免引入用户未要求的额外颜色。
        let mut rgb = complement;
        for (&shape, color) in shapes.iter().zip(&colors) {
            blend(&mut rgb, color, MASKS[shape * PIXELS + p]);
        }
        // 描边恒为原版灰色 #404040，与内部随机配色无关。
        blend(&mut rgb, &[64; 3], MASKS[(FOREGROUNDS + FRAMES + frame) * PIXELS + p]);
        pixels[p * 4..p * 4 + 3].copy_from_slice(&rgb);
        pixels[p * 4 + 3] = alpha;
    }
    pixels
}

/// 原版前景精灵可能含半透明像素，保持逐层 source-over 混色。
fn blend(rgb: &mut [u8; 3], color: &[u8; 3], alpha: u8) {
    let alpha = u32::from(alpha);
    for channel in 0..3 {
        rgb[channel] = ((u32::from(rgb[channel]) * (255 - alpha) + u32::from(color[channel]) * alpha + 127) / 255) as u8;
    }
}

/// 将专用徽章封装为浏览器可直接使用的 PNG。
pub fn data_url(raw: &str) -> String { tswn_core::namerena::icon_render::render_rgba_b64(&rgba(raw)) }
