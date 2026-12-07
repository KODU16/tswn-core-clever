// 将可编辑的最终图库打包为 16×16 前景、外框和固定色板，不修改原版图标数据。
const fs = require('node:fs');
const path = require('node:path');
const root = path.resolve(__dirname, '../..');
const library = JSON.parse(fs.readFileSync(path.join(__dirname, 'icon-library.json'), 'utf8'));
const { foregrounds, frames, palette } = library;
function assert(ok, message) { if (!ok) throw new Error(message); }
function pixels(rows) {
    assert(rows.length === 16 && rows.every(row => /^[.#]{16}$/.test(row)), '图案必须为16×16');
    return rows.flatMap(row => [...row].map(value => value === '#' ? 255 : 0));
}
function symmetry(mask, map) {
    return mask.every((value, i) => { const [x, y] = map(i % 16, Math.floor(i / 16)); return value === mask[y * 16 + x]; });
}
const maps = [(x,y)=>[15-x,y], (x,y)=>[x,15-y], (x,y)=>[y,x], (x,y)=>[15-y,15-x], (x,y)=>[15-x,15-y]];
assert(library.resolution === 16 && foregrounds.length === 84 && frames.length === 24, '图库数量错误');
assert(palette.length === 48 && new Set(palette.map(color => color.join(','))).size === 48, '色板必须包含48种不同颜色');
assert(palette.every(color => color.length === 3 && color.every(value => Number.isInteger(value) && value >= 0 && value <= 255)), 'RGB取值错误');
const shapes = foregrounds.map(item => {
    const mask = pixels(item.rows);
    assert(maps.some(map => symmetry(mask, map)), item.id + '没有轴对称或中心对称');
    // 新增候选中不再保留含横竖笔画的线型变体，原版候选允许保留。
    if (!item.id.startsWith('O-') && item.type === 'line') {
        assert(!item.strokes.some(stroke => stroke.axis === 'x' || stroke.axis === 'y'), item.id + '仍含新增横竖线');
    }
    return mask;
});
assert(new Set(shapes.map(mask => mask.join(','))).size === shapes.length, '存在重复前景');
const opacity = frames.map(item => {
    const mask = pixels(item.rows);
    assert(symmetry(mask, maps[0]), item.id + '外框不对称');
    assert(mask.slice(0,16).some(Boolean) && mask.slice(240).some(Boolean) && Array.from({length:16},(_,y)=>mask[y*16]).some(Boolean) && Array.from({length:16},(_,y)=>mask[y*16+15]).some(Boolean), item.id + '外框未贴四边');
    return mask;
});
const edges = frames.map((item, index) => {
    const edge = pixels(item.outline);
    assert(symmetry(edge, maps[0]), item.id + '描边不对称');
    assert(edge.every((value, i) => !value || opacity[index][i]), item.id + '描边超出轮廓');
    return edge;
});
assert(new Set(opacity.map(mask => mask.join(','))).size === frames.length, '存在重复外框');
// 二进制布局为前景、外框透明度、灰边掩码、48项RGB色板。
const binary = Buffer.from([...shapes.flat(), ...opacity.flat(), ...edges.flat(), ...palette.flat()]);
fs.writeFileSync(path.join(root, 'crates/tswn_wasm/src/arena2_icon_masks.bin'), binary);
console.log(JSON.stringify({foregrounds:shapes.length, frames:frames.length, colors:palette.length, bytes:binary.length}));
