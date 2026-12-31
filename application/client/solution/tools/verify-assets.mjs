// Verifies the Ecocide assets after regeneration:
//   node tools/verify-assets.mjs
// Checks PNG signatures, IHDR dimensions/colour type, and non-trivial pixel
// content by inflating IDAT (all rows use filter 0, so pixels are readable
// directly): the extractor + selection circle, and the new UI chrome
// (title-strip, command-frame nine-patch band, button bevels).
// Pure Node (zlib) — no image deps.
import { readFileSync } from "node:fs";
import { inflateSync } from "node:zlib";

const A = new URL("../Modules/EcocideSource/res/assets/", import.meta.url);

function parse(name) {
  const b = readFileSync(new URL(name, A));
  const sig = b.subarray(0, 8).toString("hex") === "89504e470d0a1a0a";
  const w = b.readUInt32BE(16), h = b.readUInt32BE(20), bd = b[24], ct = b[25];
  let p = 8; const idat = [];
  while (p < b.length) {
    const len = b.readUInt32BE(p);
    const t = b.toString("ascii", p + 4, p + 8);
    if (t === "IDAT") idat.push(b.subarray(p + 8, p + 8 + len));
    p += 12 + len;
  }
  return { sig, w, h, bd, ct, raw: inflateSync(Buffer.concat(idat)) };
}

let fail = 0;
const ok = (cond, msg) => { console.log((cond ? "  PASS " : "  FAIL ") + msg); if (!cond) fail++; };

// ── extractor.png: 32x32 RGB (colortype 2), grayscale ramp, lit faces ──────
{
  const e = parse("extractor.png");
  const bpp = 3, stride = 1 + e.w * bpp;
  const px = (x, y) => { const i = y * stride + 1 + x * bpp; return [e.raw[i], e.raw[i + 1], e.raw[i + 2]]; };
  let white = 0, lit = 0, mid = 0, dark = 0; const levels = new Set();
  for (let y = 0; y < e.h; y++) for (let x = 0; x < e.w; x++) {
    const v = px(x, y)[0]; levels.add(v);
    if (v >= 230) white++; else if (v >= 180) lit++; else if (v >= 100) mid++; else if (v >= 40) dark++;
  }
  console.log(`extractor.png: ${e.w}x${e.h} bitdepth=${e.bd} colortype=${e.ct}`);
  ok(e.sig && e.w === 32 && e.h === 32 && e.bd === 8 && e.ct === 2, "32x32, 8-bit, colortype 2 (RGB)");
  ok(levels.size >= 4, `grayscale ramp present (${levels.size} distinct grays)`);
  ok(white > 5 && lit > 20 && mid > 40 && dark > 20, `lit faces + ramp populated (white=${white} lit=${lit} mid=${mid} dark=${dark})`);
  ok(px(12, 8)[0] >= 180 && px(12, 8)[1] === px(12, 8)[0], "beam lit face @ (12,8) is light gray");
  ok(px(2, 15)[0] < 40, "background @ (2,15) is black");
}

// ── selection-circle.png: 64x64 RGBA (colortype 6), blue ring, transparent ─
{
  const c = parse("selection-circle.png");
  const stride = 1 + c.w * 4;
  const cp = (x, y) => { const i = y * stride + 1 + x * 4; return [c.raw[i], c.raw[i + 1], c.raw[i + 2], c.raw[i + 3]]; };
  let blue = 0, trans = 0;
  for (let y = 0; y < c.h; y++) for (let x = 0; x < c.w; x++) {
    const p = cp(x, y);
    if (p[0] === 59 && p[1] === 130 && p[2] === 246 && p[3] === 255) blue++;
    else if (p[3] === 0) trans++;
  }
  let stroke = 0; for (let x = 32; x < 64; x++) if (cp(x, 32)[3] === 255) stroke++;
  console.log(`selection-circle.png: ${c.w}x${c.h} bitdepth=${c.bd} colortype=${c.ct}`);
  ok(c.sig && c.w === 64 && c.h === 64 && c.bd === 8 && c.ct === 6, "64x64, 8-bit, colortype 6 (RGBA)");
  ok(blue > 300 && trans > 2500, `ring is rgb(59,130,246) (${blue} px), rest transparent (${trans} px)`);
  ok(stroke === 3, `stroke width along radius = ${stroke}px (~3)`);
  ok(cp(32, 32)[3] === 0, "interior (32,32) fully transparent");
  ok(cp(0, 0)[3] === 0 && cp(2, 32)[3] === 0, "exterior/corner fully transparent (no black background)");
  ok(cp(59, 32)[0] === 59 && cp(32, 59)[1] === 130, "ring pixels are blue on both axes");
}

// ── title-strip.png: 64x20 RGB — X-tileable metallic banner ────────────────
{
  const t = parse("title-strip.png");
  const bpp = 3, stride = 1 + t.w * bpp;
  const px = (x, y) => { const i = y * stride + 1 + x * bpp; return [t.raw[i], t.raw[i + 1], t.raw[i + 2]]; };
  const rowMean = y => { let s = 0; for (let x = 0; x < t.w; x++) s += px(x, y)[0]; return s / t.w; };
  let white = 0, seamWhite = 0;
  for (let y = 0; y < t.h; y++) for (let x = 0; x < t.w; x++) {
    if (px(x, y)[0] >= 230) { white++; if (x < 4 || x >= t.w - 4) seamWhite++; }
  }
  // X-tileability: background constant along X => columns 0 and w-1 match row
  // by row, and no rivet crosses either seam column.
  let edgeCont = true;
  for (let y = 0; y < t.h; y++) if (px(0, y)[0] !== px(t.w - 1, y)[0]) edgeCont = false;
  console.log(`title-strip.png: ${t.w}x${t.h} bitdepth=${t.bd} colortype=${t.ct}`);
  ok(t.sig && t.w === 64 && t.h === 20 && t.bd === 8 && t.ct === 2, "64x20, 8-bit, colortype 2 (RGB)");
  ok(edgeCont, "left/right edge columns continue seamlessly (tileable along X)");
  ok(seamWhite === 0 && white >= 12, `white rivet dots on mid-line (white=${white}, none near seams)`);
  ok(rowMean(0) < rowMean(6) && rowMean(19) < rowMean(13) && rowMean(10) > rowMean(4),
    `dark edges, lighter mid band (row0=${rowMean(0).toFixed(0)} row10=${rowMean(10).toFixed(0)} row19=${rowMean(19).toFixed(0)})`);
  ok(px(8, 10)[0] >= 230 && px(24, 10)[0] >= 230 && px(56, 10)[0] >= 230, "rivets at 16px period (x=8,24,...,56)");
}

// ── command-frame.png: 48x48 RGB — nine-patch, 8px beveled band ────────────
{
  const f = parse("command-frame.png");
  const bpp = 3, stride = 1 + f.w * bpp;
  const px = (x, y) => { const i = y * stride + 1 + x * bpp; return [f.raw[i], f.raw[i + 1], f.raw[i + 2]]; };
  const d = (x, y) => Math.min(y, f.h - 1 - y, x, f.w - 1 - x);
  let borderDim = 0, interiorSpread = 0, iMin = 255, iMax = 0;
  for (let y = 0; y < f.h; y++) for (let x = 0; x < f.w; x++) {
    const v = px(x, y)[0];
    if (d(x, y) < 8) { if (v < 40) borderDim++; }      // band: bevel/mid, never near-black
    else { if (v < iMin) iMin = v; if (v > iMax) iMax = v; if (v > 20) interiorSpread++; }
  }
  console.log(`command-frame.png: ${f.w}x${f.h} bitdepth=${f.bd} colortype=${f.ct}`);
  ok(f.sig && f.w === 48 && f.h === 48 && f.bd === 8 && f.ct === 2, "48x48, 8-bit, colortype 2 (RGB)");
  ok(borderDim === 0, `8px border band fully populated (no dim px, lit bevel=${px(24, 0)[0]})`);
  ok(interiorSpread === 0, `central 32x32 flat near-black (${iMin}..${iMax})`);
  ok(px(0, 0)[0] >= 180 && px(47, 0)[0] >= 180 && px(0, 24)[0] >= 180, "lit top/left outer bevel (TL, TR, left edge)");
  ok(px(47, 47)[0] <= 80 && px(24, 47)[0] <= 80 && px(47, 24)[0] <= 80, "shaded bottom/right bevel (BR, bottom, right edge)");
  ok(Math.abs(px(24, 4)[0] - 130) <= 2 && Math.abs(px(4, 24)[0] - 130) <= 2, "mid-tone metal band between bevels");
}

// ── button.png: 64x20 RGB — raised face on black ───────────────────────────
{
  const b = parse("button.png");
  const bpp = 3, stride = 1 + b.w * bpp;
  const px = (x, y) => { const i = y * stride + 1 + x * bpp; return [b.raw[i], b.raw[i + 1], b.raw[i + 2]]; };
  let black = 0;
  for (let y = 0; y < b.h; y++) for (let x = 0; x < b.w; x++) if (px(x, y)[0] < 40) black++;
  console.log(`button.png: ${b.w}x${b.h} bitdepth=${b.bd} colortype=${b.ct}`);
  ok(b.sig && b.w === 64 && b.h === 20 && b.bd === 8 && b.ct === 2, "64x20, 8-bit, colortype 2 (RGB)");
  ok(black > 80 && px(0, 0)[0] < 40 && px(63, 0)[0] < 40, `black background margin around face (${black} px)`);
  ok(px(32, 2)[0] >= 180 && px(2, 10)[0] >= 180, "lit top/left bevel");
  ok(px(32, 17)[0] <= 80 && px(61, 10)[0] <= 80, "shaded bottom/right bevel");
  const face = px(32, 10)[0];
  ok(face >= 100 && face <= 180, `calm mid-tone face @ (32,10) = ${face}`);
  ok(px(32, 4)[0] > face + 20, `subtle highlight line near top edge (${px(32, 4)[0]} > face ${face})`);
}

console.log(fail === 0 ? "ALL CHECKS PASSED" : `${fail} CHECK(S) FAILED`);
process.exit(fail === 0 ? 0 : 1);