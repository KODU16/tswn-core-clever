const fs = require('node:fs');
const path = require('node:path');
const root = path.resolve(__dirname, '../..');
// 前景只采用几何公式；不使用噪声、随机散点或随机块状纹理。
const mod=(x,n)=>((x%n)+n)%n;
const patterns=[
 ['Vertical', (x,y)=>x%4<2],['Horizontal',(x,y)=>y%4<2],['Diagonal /',(x,y)=>(x+y)%5<2],['Diagonal back',(x,y)=>mod(x-y,5)<2],
 ['Chevron',(x,y)=>mod(y-Math.abs(x-7.5),5)<2],['Herringbone',(x,y)=>mod((Math.floor(x/4)%2?y+x:y-x),6)<2],['Checker',(x,y)=>(Math.floor(x/3)+Math.floor(y/3))%2===0],['Grid',(x,y)=>x%4===1||y%4===1],
 ['Diamond rings',(x,y,d,e)=>Math.floor(d+e)%4<2],['Circle rings',(x,y,d,e)=>Math.floor(Math.hypot(d,e))%3===0],['Square rings',(x,y,d,e)=>Math.floor(Math.max(d,e))%3===0],['Diamonds',(x,y)=>Math.abs(x%6-2.5)+Math.abs(y%6-2.5)<2.6],
 ['Cross',(x,y,d,e)=>d<1.6||e<1.6],['Saltire',(x,y,d,e)=>Math.abs(d-e)<1.2],['Quartered',(x,y)=>(x<8)===(y<8)],['Split',(x,y)=>x<8],
 ['Diamond',(x,y,d,e)=>d+e<6.5],['Disk',(x,y,d,e)=>d*d+e*e<33],['Ring',(x,y,d,e)=>{let q=d*d+e*e;return q<42&&q>20;}],['Pyramid',(x,y,d)=>y>3&&y<13&&d<(y-2)/2],
 ['Hourglass',(x,y,d,e)=>d<e&&e<6],['Twin bars',(x,y)=>[4,5,10,11].includes(x)],['Dot grid',(x,y)=>x%4===1&&y%4===1],['Lattice',(x,y)=>mod(x+y,6)===0||mod(x-y,6)===0],
 ['Brickwork',(x,y)=>y%4===0||(x+(Math.floor(y/4)%2)*3)%6===0],['Steps',(x,y)=>mod(y-Math.floor(x/3)*2,6)<2],['Stair chevron',(x,y,d)=>mod(y-Math.floor(d/2)*2,6)<2],['Diagonal mesh',(x,y)=>mod(x+y,8)<2||mod(x-y,8)<2],
 ['Four diamonds',(x,y)=>Math.abs(x%8-3.5)+Math.abs(y%8-3.5)<3],['Diamond weave',(x,y)=>Math.abs(x%8-3.5)+Math.abs(y%8-3.5)>5],['Target',(x,y,d,e)=>{let q=Math.max(d,e);return q<2||q>=4&&q<6;}],['Eight rays',(x,y,d,e)=>d<1||e<1||Math.abs(d-e)<.7],
 ['Sawtooth',(x,y)=>mod(y-(x%6<3?x%6:5-x%6),6)<2],['Arches',(x,y)=>{let d=x%8-3.5;let e=y%8-7;return d*d+e*e>23&&d*d+e*e<38;}],['Triangle tiles',(x,y)=>x%6<=y%6],['T bars',(x,y)=>y%6===1||(x%6===3&&y%6<5)],
 ['Meander',(x,y)=>{x=x%8;y=y%8;return y===1&&x<7||x===6&&y<7||y===6&&x>1||x===2&&y>2;}],['Central lozenge',(x,y,d,e)=>d/2+e<5],['Banded diamond',(x,y,d,e)=>d+e<7&&y%4<2],['Four squares',(x,y)=>[3,4,5,10,11,12].includes(x)&&[3,4,5,10,11,12].includes(y)]
];
const src=fs.readFileSync(path.join(root, 'crates/tswn_core/src/namerena/icon_render/sprite_data.rs'),'utf8');
function read(name){const i=src.indexOf('pub const '+name+':'),start=src.indexOf('= [',i)+2;return JSON.parse(src.slice(start,src.indexOf('];',start)+1).replace(/,\s*]/g,']'));}
const old=read('BORDERS_OPACITY'),oldEdge=read('BORDERS_DARK');
// 左侧内缩量定义整行轮廓，右半边自动镜像；null 表示透明行。
const frames=[
 ['Rounded rectangle',[3,1,0,0,0,0,0,0,0,0,0,0,0,0,1,3]],
 ['Octagon',[4,3,2,1,0,0,0,0,0,0,0,0,1,2,3,4]],
 ['Circle',[6,4,3,2,1,1,0,0,0,0,1,1,2,3,4,6]],
 ['Oval',[6,4,3,2,2,1,1,1,1,1,1,2,2,3,4,6]],
 ['Diamond',[7,6,5,4,3,2,1,0,0,1,2,3,4,5,6,7]],
 ['Hexagon',[4,4,3,3,2,2,1,1,1,1,2,2,3,3,4,4]],
 ['Long shield',[0,0,0,0,0,0,0,0,1,1,2,2,3,4,5,7]],
 ['Kite shield',[3,2,1,0,0,0,0,0,1,1,2,3,4,5,6,7]],
 ['Pentagon',[7,5,3,1,0,0,0,0,0,0,0,0,0,0,0,0]],
 ['Tall arch',[6,4,2,1,0,0,0,0,0,0,0,0,0,0,0,0]],
 ['Cut corners',[2,1,0,0,0,0,0,0,0,0,0,0,0,0,1,2]],
 ['Stepped shield',[0,0,0,0,1,1,1,1,2,2,3,3,4,4,6,6]],
 ['Medallion',[5,3,3,1,1,0,0,0,0,0,0,1,1,3,3,5]],
 ['Indented sides',[1,0,0,0,1,2,2,3,3,2,2,1,0,0,0,1]],
 ['Crown shield',[0,0,1,1,0,0,0,0,0,0,1,1,2,3,5,7]],
 ['Banner',[1,1,1,1,1,1,1,1,1,1,1,1,2,3,4,5]]
].map(([name,rows])=>{let mask=Array.from({length:256},(_,i)=>{let x=i%16,y=Math.floor(i/16);return rows[y]!==null&&x>=rows[y]&&x<16-rows[y]?255:0;});let edge=mask.map((a,i)=>{let x=i%16,y=Math.floor(i/16);return a&&(!x||!y||x===15||y===15||!mask[i-1]||!mask[i+1]||!mask[i-16]||!mask[i+16])?255:0;});return {name,mask,edge};});
for(let n=7;n>=0;n--)frames.unshift({name:'Original '+(n+1),mask:old[n].map((_,i)=>old[n][Math.floor(i/16)*16+Math.min(i%16,15-i%16)]),edge:oldEdge[n].map((_,i)=>oldEdge[n][Math.floor(i/16)*16+Math.min(i%16,15-i%16)])});
const foregrounds=patterns.map(([name,fn])=>({name,mask:Array.from({length:256},(_,i)=>fn(i%16,Math.floor(i/16),Math.abs(i%16-7.5),Math.abs(Math.floor(i/16)-7.5))?255:0)}));
// 校验图库不为空、前景不重复，以及外框轮廓和描边都左右对称。
if(new Set(foregrounds.map(p=>p.mask.join(','))).size!==40)throw Error('duplicate foreground');
for(const f of frames)for(let y=0;y<16;y++)for(let x=0;x<8;x++)if(f.mask[y*16+x]!==f.mask[y*16+15-x]||f.edge[y*16+x]!==f.edge[y*16+15-x])throw Error('asymmetric frame');
// 保留原版 38 种前景，并将新增的 40 种规则纹样加入同一候选库。
const combined = [...read('SHAPES'), ...foregrounds.map(p=>p.mask)];
// 按前景、外框透明度、外框描边顺序保存，运行时无需解析 JSON。
const masks = Buffer.from([...combined.flat(), ...frames.flatMap(f=>f.mask), ...frames.flatMap(f=>f.edge)]);
const output = path.join(root, 'crates/tswn_wasm/src/arena2_icon_masks.bin');
fs.writeFileSync(output, masks);
console.log(JSON.stringify({foregrounds:combined.length, frames:frames.length, bytes:masks.length}));
