// 一次性脚本：生成一张 512×512 PNG 占位源图，供 `tauri icon` 派生整套图标。
// 用 Node 内置 zlib，不引第三方依赖。铃(suzu)主题：深色底 + 圆形铃身 + 高光。
import { deflateSync } from "node:zlib";
import { writeFileSync, mkdirSync } from "node:fs";

const S = 512;
const buf = Buffer.alloc(S * S * 4);

// 背景渐变色 + 中心一个铃铛轮廓的极简圆
const bg = [0x1b, 0x1f, 0x2a]; // 深靛
const bell = [0xf5, 0xc2, 0x42]; // 暖金
const cx = S / 2;
const cy = S / 2 + 10;
const rOuter = 150;
const rInner = 132;

for (let y = 0; y < S; y++) {
  for (let x = 0; x < S; x++) {
    const i = (y * S + x) * 4;
    const dx = x - cx;
    const dy = y - cy;
    const d = Math.sqrt(dx * dx + dy * dy);
    let c = bg;
    // 铃身圆环
    if (d <= rOuter && d >= rInner) c = bell;
    // 铃口横条
    if (Math.abs(dy - (rOuter - 8)) < 14 && Math.abs(dx) < rOuter) c = bell;
    // 顶部提环
    const ty = cy - rOuter - 26;
    if (Math.sqrt(dx * dx + (y - ty) * (y - ty)) < 26 &&
        Math.sqrt(dx * dx + (y - ty) * (y - ty)) > 12) c = bell;
    buf[i] = c[0];
    buf[i + 1] = c[1];
    buf[i + 2] = c[2];
    buf[i + 3] = 255;
  }
}

// 组装成 PNG：每行前加 filter byte 0
const raw = Buffer.alloc(S * (S * 4 + 1));
for (let y = 0; y < S; y++) {
  raw[y * (S * 4 + 1)] = 0;
  buf.copy(raw, y * (S * 4 + 1) + 1, y * S * 4, (y + 1) * S * 4);
}
const idat = deflateSync(raw);

function chunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length, 0);
  const typeBuf = Buffer.from(type, "ascii");
  const body = Buffer.concat([typeBuf, data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body) >>> 0, 0);
  return Buffer.concat([len, body, crc]);
}

function crc32(buf) {
  let c = ~0;
  for (let i = 0; i < buf.length; i++) {
    c ^= buf[i];
    for (let k = 0; k < 8; k++) c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
  }
  return ~c;
}

const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
const ihdr = Buffer.alloc(13);
ihdr.writeUInt32BE(S, 0);
ihdr.writeUInt32BE(S, 4);
ihdr[8] = 8; // bit depth
ihdr[9] = 6; // color type RGBA
const png = Buffer.concat([
  sig,
  chunk("IHDR", ihdr),
  chunk("IDAT", idat),
  chunk("IEND", Buffer.alloc(0)),
]);

mkdirSync("scripts", { recursive: true });
writeFileSync("app-icon.png", png);
console.log("wrote app-icon.png", png.length, "bytes");
