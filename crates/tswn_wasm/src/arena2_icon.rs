//! 2.0 专用的 16×16 规则纹样徽章，不消费战斗随机流。
use tswn_core::{namerena::icon::parse_sglname, rc4::RC4};

const PIXELS: usize = 16 * 16;
const FOREGROUNDS: usize = 84;
const FRAMES: usize = 24;
const COLORS: usize = 48;
const PALETTE_OFFSET: usize = (FOREGROUNDS + FRAMES * 2) * PIXELS;
// 图库由 scripts/arena2/icon-library.json 生成；外框贴四边、左右对称。
const MASKS: &[u8; PALETTE_OFFSET + COLORS * 3] = include_bytes!("arena2_icon_masks.bin");

/// 先选2或3个不同图形，再为每层和背景分配不同的固定色板颜色。
pub fn rgba(raw: &str) -> Vec<u8> {
    // 继续使用名字或战队身份生成徽章，装备不改变图标。
    let identity = raw.split_once('+').map_or(raw, |(identity, _)| identity);
    let mut key = vec![0];
    key.extend_from_slice(parse_sglname(identity).as_bytes());
    let rng = RC4::new(&key, 2);
    let values = rng.main_val.map(|n| (((u16::from(n ^ 6)) * 99 + 218) & 255) as u8);
    let mut pos = 0;
    let mut take = || {
        let value = usize::from(values[pos]);
        pos += 1;
        value
    };
    let count = 2 + take() % 2;
    let frame = take() % FRAMES;
    let mut available_shapes: Vec<_> = (0..FOREGROUNDS).collect();
    let shapes: Vec<_> = (0..count).map(|_| available_shapes.remove(take() % available_shapes.len())).collect();
    let mut available_colors: Vec<_> = (0..COLORS).collect();
    let background = color(available_colors.remove(take() % available_colors.len()));
    let colors: Vec<_> = (0..count)
        .map(|_| color(available_colors.remove(take() % available_colors.len())))
        .collect();
    let mut pixels = vec![0; PIXELS * 4];
    for p in 0..PIXELS {
        let alpha = MASKS[(FOREGROUNDS + frame) * PIXELS + p];
        if alpha == 0 {
            continue;
        }
        let mut rgb = background;
        // 按抽取顺序覆盖；不因细线、色差或前景被完全遮住而重新抽取。
        for (&shape, color) in shapes.iter().zip(&colors) {
            if MASKS[shape * PIXELS + p] != 0 {
                rgb = *color;
            }
        }
        if MASKS[(FOREGROUNDS + FRAMES + frame) * PIXELS + p] != 0 {
            rgb = [64; 3];
        }
        pixels[p * 4..p * 4 + 3].copy_from_slice(&rgb);
        pixels[p * 4 + 3] = alpha;
    }
    pixels
}

/// 颜色来自固定48色板，不做互补配对或色差筛选。
fn color(index: usize) -> [u8; 3] {
    let start = PALETTE_OFFSET + index * 3;
    [MASKS[start], MASKS[start + 1], MASKS[start + 2]]
}

/// 将专用徽章封装为浏览器可直接使用的 PNG。
pub fn data_url(raw: &str) -> String { tswn_core::namerena::icon_render::render_rgba_b64(&rgba(raw)) }
