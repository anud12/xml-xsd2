// Generates the Ecocide module's monochrome symbol asset set — representational
// grayscale icons on a black background: each object is shaded with a
// light/mid/dark ramp (lit faces, mid bodies, shadowed undersides) plus white
// highlights and glass glints — one weight hierarchy per graphic. The marker
// sprites are 32x32; the board tile stays 80x60 (aspect-matched to the
// 10x10 grid):
//   mcv-portrait.png (32x32)  box truck — ribbed cargo box, glazed cab,
//                             hubbed wheels
//   yard.png         (32x32)  lattice tower crane — braced mast, jib with
//                             tie cables, counterweight, cab, hook
//   resource.png     (32x32)  ore cluster — large faceted gem flanked by
//                             two smaller ones, shaded facet faces
//   map-cell.png     (80x60)  the 10x10 board — black ground, mid-gray
//                             inner lines, white frame (stretched to the
//                             800x600 map by the panel's fill: stretch)
// black_pixel.png stays a solid fill (backgrounds) and is not regenerated.
// Pure Node (zlib) — no image deps.
// Run: node tools/make-symbols-png.mjs
import { deflateSync } from "node:zlib";
import { writeFileSync } from "node:fs";

const BLACK = [8, 8, 8];            // black background (marker + board)
const SHADE_DARK = [64, 64, 64];    // shadowed faces
const SHADE_MID = [130, 130, 130];  // mid-tone bodies
const SHADE_LIGHT = [200, 200, 200];// lit faces
const WHITE = [245, 245, 245];      // highlights, frames, glass glints
const ASSETS = new URL("../Modules/EcocideSource/res/assets/", import.meta.url);

// ─── canvas ────────────────────────────────────────────────────────────────

function canvas(w, h) {
  const px = Buffer.alloc(w * h * 3);
  const api = {
    w, h, px,
    set(x, y, c) {
      if (x < 0 || y < 0 || x >= w || y >= h) return;
      const i = (y * w + x) * 3;
      px[i] = c[0]; px[i + 1] = c[1]; px[i + 2] = c[2];
    },
    // Solid rectangle, inclusive bounds.
    rect(x0, y0, x1, y1, c) {
      for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) api.set(x, y, c);
    },
    // 1px line (Bresenham); used for facet cuts and the map grid.
    line(x0, y0, x1, y1, c) {
      let dx = Math.abs(x1 - x0), dy = Math.abs(y1 - y0);
      let sx = x0 < x1 ? 1 : -1, sy = y0 < y1 ? 1 : -1;
      let err = dx - dy;
      for (;;) {
        api.set(x0, y0, c);
        if (x0 === x1 && y0 === y1) break;
        const e2 = 2 * err;
        if (e2 > -dy) { err -= dy; x0 += sx; }
        if (e2 < dx) { err += dx; y0 += sy; }
      }
    },
    // Filled disc.
    disc(cx, cy, r, c) {
      for (let y = cy - r; y <= cy + r; y++)
        for (let x = cx - r; x <= cx + r; x++)
          if ((x - cx) * (x - cx) + (y - cy) * (y - cy) <= r * r) api.set(x, y, c);
    },
    // Filled trapezoid: top edge (tx0..tx1) at y0 widening to (bx0..bx1) at y1.
    trap(tx0, tx1, bx0, bx1, y0, y1, c) {
      for (let y = y0; y <= y1; y++) {
        const t = (y - y0) / (y1 - y0 || 1);
        const l = Math.round(tx0 + (bx0 - tx0) * t);
        const r = Math.round(tx1 + (bx1 - tx1) * t);
        for (let x = l; x <= r; x++) api.set(x, y, c);
      }
    },
    fill(c) { api.rect(0, 0, w - 1, h - 1, c); },
  };
  return api;
}

// The shared placard tile: black ground with a 1px white frame — every marker
// reads as a handling-label placard on the board.
function placard(c) {
  c.fill(BLACK);
  c.rect(0, 0, c.w - 1, 0, WHITE);
  c.rect(0, c.h - 1, c.w - 1, c.h - 1, WHITE);
  c.rect(0, 0, 0, c.h - 1, WHITE);
  c.rect(c.w - 1, 0, c.w - 1, c.h - 1, WHITE);
}

// ─── symbols ───────────────────────────────────────────────────────────────

// The MCV: a box truck in side view — ribbed cargo box (lit top, shaded
// underside), glazed cab, exhaust stack, chassis rail, hubbed wheels.
function drawMcv(c) {
  placard(c);
  c.rect(3, 11, 18, 20, SHADE_MID);                  // cargo box
  c.rect(3, 11, 18, 12, SHADE_LIGHT);                // lit top face
  c.rect(7, 13, 7, 19, SHADE_DARK);                  // box ribs
  c.rect(11, 13, 11, 19, SHADE_DARK);
  c.rect(15, 13, 15, 19, SHADE_DARK);
  c.rect(3, 19, 18, 20, SHADE_DARK);                 // shaded underside
  c.rect(17, 8, 18, 13, SHADE_LIGHT);                // exhaust stack
  c.rect(18, 13, 27, 20, SHADE_MID);                 // cab
  c.rect(18, 13, 27, 14, SHADE_LIGHT);               // lit cab roof
  c.rect(20, 15, 26, 17, WHITE);                     // windshield glint
  c.rect(22, 18, 22, 20, SHADE_DARK);                // door line
  c.rect(3, 20, 28, 22, SHADE_DARK);                 // chassis rail
  c.disc(8, 24, 4, SHADE_DARK);                      // rear tyre
  c.disc(8, 24, 2, SHADE_LIGHT);                     // hub
  c.disc(23, 24, 4, SHADE_DARK);                     // front tyre
  c.disc(23, 24, 2, SHADE_LIGHT);                    // hub
}

// The Construction Yard: a lattice tower crane — hatched base pad, braced
// mast chords (lit left, mid right), jib with apex tie cables, counterweight,
// glazed cab, hoist rope and hook.
function drawYard(c) {
  placard(c);
  c.rect(10, 26, 24, 28, SHADE_MID);                 // base pad
  for (let x = 11; x <= 22; x += 2) c.line(x, 27, x + 1, 26, SHADE_DARK); // hatch
  c.rect(14, 6, 15, 26, SHADE_LIGHT);                // lit mast chord
  c.rect(18, 6, 19, 26, SHADE_MID);                  // shaded mast chord
  for (let y = 8; y <= 22; y += 4) {                 // lattice bracing
    c.line(15, y, 18, y + 2, SHADE_MID);
    c.line(18, y, 15, y + 2, SHADE_MID);
  }
  c.rect(4, 6, 28, 8, SHADE_MID);                    // jib
  c.rect(4, 6, 28, 6, SHADE_LIGHT);                  // lit jib edge
  c.rect(16, 3, 17, 6, SHADE_MID);                   // apex
  c.line(16, 4, 5, 6, SHADE_LIGHT);                  // tie cable
  c.line(17, 4, 27, 6, SHADE_LIGHT);                 // tie cable
  c.rect(22, 8, 28, 11, SHADE_MID);                  // counterweight
  c.rect(22, 10, 28, 11, SHADE_DARK);                // shaded underside
  c.rect(18, 8, 22, 12, SHADE_MID);                  // cab
  c.rect(19, 9, 21, 10, WHITE);                      // cab window glint
  c.rect(8, 8, 8, 17, SHADE_LIGHT);                  // hoist rope
  for (let y = 19; y <= 23; y++) {                   // hook bowl
    for (let x = 5; x <= 11; x++) {
      const d = Math.hypot(x - 8, y - 19);
      if (d >= 2 && d <= 3.5) c.set(x, y, SHADE_LIGHT);
    }
  }
  for (let y = 15; y <= 19; y++) {                   // hook tip
    for (let x = 5; x <= 8; x++) {
      const d = Math.hypot(x - 8, y - 19);
      if (d >= 2 && d <= 3.5) c.set(x, y, SHADE_LIGHT);
    }
  }
}

// The resource patch: an ore cluster — one large faceted gem (lit left
// crown, mid right, shadowed pavilion) flanked by two smaller ones.
function drawResource(c) {
  placard(c);
  c.rect(12, 7, 20, 9, SHADE_LIGHT);                 // table
  c.trap(12, 16, 8, 16, 9, 13, SHADE_LIGHT);         // lit crown face
  c.trap(16, 20, 16, 24, 9, 13, SHADE_MID);          // shaded crown face
  c.rect(8, 13, 24, 15, SHADE_DARK);                 // girdle shadow
  c.trap(8, 16, 16, 16, 15, 25, SHADE_MID);          // lit pavilion face
  c.trap(16, 24, 16, 16, 15, 25, SHADE_DARK);        // shadowed pavilion face
  c.line(14, 9, 10, 13, WHITE);                      // facet cuts catching light
  c.line(18, 9, 22, 13, WHITE);
  c.line(16, 9, 16, 13, WHITE);
  c.line(9, 15, 16, 24, WHITE);
  c.line(23, 15, 16, 24, WHITE);
  c.line(16, 15, 16, 24, WHITE);
  // flanking smaller gems (mid tones, recessed)
  c.rect(4, 18, 8, 19, SHADE_MID);
  c.trap(4, 6, 2, 6, 19, 22, SHADE_LIGHT);
  c.trap(6, 8, 6, 10, 19, 22, SHADE_MID);
  c.rect(2, 22, 10, 23, SHADE_DARK);
  c.trap(2, 6, 6, 6, 23, 28, SHADE_MID);
  c.trap(6, 10, 6, 6, 23, 28, SHADE_DARK);
  c.rect(24, 18, 28, 19, SHADE_MID);
  c.trap(24, 26, 22, 26, 19, 22, SHADE_LIGHT);
  c.trap(26, 28, 26, 30, 19, 22, SHADE_MID);
  c.rect(22, 22, 30, 23, SHADE_DARK);
  c.trap(22, 26, 26, 26, 23, 28, SHADE_MID);
  c.trap(26, 30, 26, 26, 23, 28, SHADE_DARK);
  c.line(4, 29, 7, 29, SHADE_MID);                   // ground speckle
  c.line(13, 29, 19, 29, SHADE_MID);
  c.line(24, 29, 27, 29, SHADE_MID);
}

// The map tile: the 10x10 board grid (8px per source column = one cell per
// 80px when stretched to the 800px map) — mid-gray inner lines on black,
// white frame.
function drawMapCell(c) {
  c.fill(BLACK);
  for (let x = 8; x < 80; x += 8) c.line(x, 0, x, 59, SHADE_MID);
  for (let y = 6; y < 60; y += 6) c.line(0, y, 79, y, SHADE_MID);
  c.rect(0, 0, 79, 0, WHITE);                        // frame
  c.rect(0, 59, 79, 59, WHITE);
  c.rect(0, 0, 0, 59, WHITE);
  c.rect(79, 0, 79, 59, WHITE);
}

// ─── PNG encode (RGB, no filter) ───────────────────────────────────────────

function crc32(buf) {
  let table = crc32.table;
  if (!table) {
    table = crc32.table = new Int32Array(256);
    for (let n = 0; n < 256; n++) {
      let v = n;
      for (let k = 0; k < 8; k++) v = v & 1 ? 0xedb88320 ^ (v >>> 1) : v >>> 1;
      table[n] = v;
    }
  }
  let v = ~0;
  for (let i = 0; i < buf.length; i++) v = table[(v ^ buf[i]) & 0xff] ^ (v >>> 8);
  return ~v >>> 0;
}
function chunk(type, data) {
  const len = Buffer.alloc(4); len.writeUInt32BE(data.length);
  const t = Buffer.from(type, "ascii");
  const body = Buffer.concat([t, data]);
  const crc = Buffer.alloc(4); crc.writeUInt32BE(crc32(body));
  return Buffer.concat([len, body, crc]);
}
function encode(c) {
  const raw = Buffer.alloc(c.h * (1 + c.w * 3));
  for (let y = 0; y < c.h; y++) {
    raw[y * (1 + c.w * 3)] = 0;
    c.px.copy(raw, y * (1 + c.w * 3) + 1, y * c.w * 3, (y + 1) * c.w * 3);
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(c.w, 0); ihdr.writeUInt32BE(c.h, 4);
  ihdr[8] = 8; ihdr[9] = 2;
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", ihdr),
    chunk("IDAT", deflateSync(raw, { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

const SOURCES = {
  "mcv-portrait.png": [32, 32, drawMcv],
  "yard.png": [32, 32, drawYard],
  "resource.png": [32, 32, drawResource],
  "map-cell.png": [80, 60, drawMapCell],
};
for (const [name, [w, h, draw]] of Object.entries(SOURCES)) {
  const c = canvas(w, h);
  draw(c);
  const png = encode(c);
  writeFileSync(new URL(name, ASSETS), png);
  console.log(`wrote res/assets/${name} (${w}x${h}, ${png.length} bytes)`);
}
