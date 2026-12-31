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
//   extractor.png     (32x32)  pumpjack — walking beam with horsehead and
//                             bridle cable over a wellhead, Samson post,
//                             crank counterweight — standing on a mini ore
//                             patch (same grayscale ramp, black background)
//   map-cell.png     (80x60)  the 10x10 board — black ground, mid-gray
//                             inner lines, white frame (stretched to the
//                             800x600 map by the panel's fill: stretch)
//   selection-circle.png (64x64 RGBA, colortype 6) a flat blue ring (#3B82F6,
//                             ~3px stroke) on FULL transparency — interior and
//                             exterior are alpha 0 (it overlays markers/map,
//                             so no black placard background)
// UI chrome (same ramp weight hierarchy, drawn by the window engine):
//   title-strip.png   (64x20)  dark metallic banner strip — vertical gradient
//                             (dark top/bottom edges, lighter mid band),
//                             white rivet dots on the mid-line at a 16px
//                             period; background constant along X so butted
//                             tiles continue seamlessly (stretched across the
//                             250px window title strip)
//   command-frame.png (48x48)  nine-patch window frame with an 8px border
//                             band: lit top/left outer bevel, shaded
//                             bottom/right bevel, mid-tone band; the central
//                             32x32 stays flat near-black (the engine draws
//                             border + texture and never the center)
//   button.png        (64x20)  raised button face on black — lit top/left
//                             bevel, shaded bottom/right bevel, calm mid-tone
//                             face with a subtle highlight line near the top
//                             (text labels are drawn over it by the engine)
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
const HILITE = [170, 170, 170];     // subtle highlight (button sheen line)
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

// RGBA twin of canvas(): 4 channels per pixel, for sprites that need
// transparency (only set() — the ring is drawn per-pixel by distance).
function canvasRGBA(w, h) {
  const px = Buffer.alloc(w * h * 4);
  return {
    w, h, px,
    set(x, y, c) {
      if (x < 0 || y < 0 || x >= w || y >= h) return;
      const i = (y * w + x) * 4;
      px[i] = c[0]; px[i + 1] = c[1]; px[i + 2] = c[2]; px[i + 3] = c[3];
    },
  };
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

// The extractor: a pumpjack (side view) — walking beam with a horsehead
// hanging off its right end, bridle cable running down to the wellhead,
// Samson post with lattice bracing, crank disc with counterweight and
// pitman arm — standing on a mini ore patch (flanking micro-gems + ground
// speckle) so it reads as extracting THE resource underneath it.
function drawExtractor(c) {
  placard(c);
  // ore patch under the unit — micro-gems echoing resource.png
  c.trap(4, 6, 3, 7, 25, 26, SHADE_LIGHT);               // left gem crown (lit)
  c.trap(6, 8, 7, 8, 25, 26, SHADE_MID);                 // left gem crown (shaded)
  c.rect(3, 26, 8, 27, SHADE_DARK);                      // left girdle shadow
  c.trap(3, 8, 5, 6, 27, 28, SHADE_MID);                 // left pavilion
  c.trap(25, 27, 24, 25, 25, 26, SHADE_LIGHT);           // right gem crown (lit)
  c.trap(27, 29, 27, 29, 25, 26, SHADE_MID);             // right gem crown (shaded)
  c.rect(24, 26, 29, 27, SHADE_DARK);                    // right girdle shadow
  c.trap(24, 29, 26, 27, 27, 28, SHADE_MID);             // right pavilion
  c.line(4, 29, 9, 29, SHADE_MID);                       // ground speckle
  c.line(14, 29, 20, 29, SHADE_MID);
  c.line(24, 29, 28, 29, SHADE_MID);
  // base skid — lit top, shaded underside
  c.rect(10, 23, 24, 25, SHADE_MID);
  c.rect(10, 23, 24, 23, SHADE_LIGHT);
  c.rect(10, 25, 24, 25, SHADE_DARK);
  // Samson post (A-frame): lit left leg, shaded right leg, lattice bracing
  c.trap(16, 18, 13, 21, 11, 23, SHADE_LIGHT);
  c.trap(18, 20, 21, 23, 11, 23, SHADE_DARK);
  c.line(15, 16, 20, 20, SHADE_MID);
  c.line(20, 16, 15, 20, SHADE_MID);
  c.rect(16, 7, 18, 7, SHADE_LIGHT);                     // bearing saddle
  // walking beam — lit top edge, shaded underside
  c.rect(7, 8, 25, 10, SHADE_MID);
  c.rect(7, 8, 25, 8, SHADE_LIGHT);
  c.rect(7, 10, 25, 10, SHADE_DARK);
  // horsehead — tapered nose hanging off the beam's right end
  c.trap(26, 29, 27, 28, 7, 14, SHADE_MID);
  c.rect(26, 7, 29, 7, SHADE_LIGHT);                     // lit top face
  c.rect(27, 13, 28, 14, SHADE_DARK);                    // shaded jaw tip
  c.line(27, 9, 28, 11, WHITE);                          // face glint
  // bridle cable + polished rod down to the wellhead
  c.line(28, 14, 28, 20, WHITE);
  c.rect(26, 20, 29, 22, SHADE_DARK);                    // wellhead
  c.rect(26, 20, 29, 20, SHADE_MID);                     // lit wellhead cap
  // crank train — disc, arm, counterweight block, pitman arm up to the beam
  c.disc(11, 19, 3, SHADE_DARK);
  c.line(11, 19, 8, 16, SHADE_MID);
  c.rect(6, 14, 9, 16, SHADE_MID);                       // counterweight
  c.rect(6, 14, 9, 14, SHADE_LIGHT);
  c.rect(6, 16, 9, 16, SHADE_DARK);
  c.line(9, 14, 10, 10, SHADE_LIGHT);                    // pitman arm
}

// The selection circle: a flat blue ring (#3B82F6 = rgb(59,130,246), ~3px
// stroke) on a 64x64 RGBA canvas. Interior AND exterior stay alpha 0 — the
// circle overlays markers and the map, so unlike the placard sprites it
// carries NO black background.
function drawSelectionCircle(c) {
  const BLUE = [59, 130, 246, 255];
  const cx = c.w / 2, cy = c.h / 2;
  const outer = 28.5, inner = 25.5;                      // ~3px stroke band
  for (let y = 0; y < c.h; y++)
    for (let x = 0; x < c.w; x++) {
      const d = Math.hypot(x + 0.5 - cx, y + 0.5 - cy);
      if (d <= outer && d >= inner) c.set(x, y, BLUE);
    }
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

// ─── UI chrome ─────────────────────────────────────────────────────────────

// Title strip: dark metallic banner — a vertical ramp (darkest at the top and
// bottom edges, lightest through the mid band) that is CONSTANT along X, so
// butted tiles continue seamlessly and the engine can stretch it across the
// 250px title bar. White rivet dots ride the mid-line at a 16px period (the
// first at x=8 and the last at x=56 leave both seam columns rivet-free, and
// the next tile's first rivet lands exactly one period away).
function drawTitleStrip(c) {
  for (let y = 0; y < c.h; y++) {
    const t = 1 - Math.abs(y - 9.5) / 10.5;            // 0 at edges, 1 mid
    const v = Math.round(30 + t * 110);                // 30..140 metallic ramp
    c.rect(0, y, c.w - 1, y, [v, v, v]);
  }
  for (let x = 8; x < c.w; x += 16) {
    c.disc(x, 10, 1, WHITE);                           // rivet head
    c.set(x + 1, 11, SHADE_DARK);                      // rivet seat shadow
  }
}

// Command frame: nine-patch window frame with an 8px border band. Per pixel,
// the distance d to the nearest outer edge decides the shade: the outer two
// rings are lit on the top/left bevel and shaded on the bottom/right bevel
// (lit wins at corners where the two meet, so top+left read continuous and
// bottom+right read continuous), the rest of the band is mid-tone metal.
// The central 32x32 stays flat near-black — the engine draws border thickness
// + texture and NEVER draws the center, so the interior only shows through
// the transparent gaps of the window's own black background.
function drawCommandFrame(c) {
  const B = 8;
  c.fill(BLACK);
  for (let y = 0; y < c.h; y++)
    for (let x = 0; x < c.w; x++) {
      const dTop = y, dBot = c.h - 1 - y, dLeft = x, dRight = c.w - 1 - x;
      const d = Math.min(dTop, dBot, dLeft, dRight);
      if (d >= B) continue;                            // interior: near-black
      let col;
      if (d <= 1 && (dTop <= 1 || dLeft <= 1)) col = SHADE_LIGHT; // lit bevel
      else if (d <= 1) col = SHADE_DARK;                          // shaded bevel
      else col = SHADE_MID;                                      // mid band
      c.set(x, y, col);
    }
}

// Button: a raised face (60x16) on black — lit top/left bevel, shaded
// bottom/right bevel, calm mid-tone face (text goes over it), plus one
// subtle highlight line just under the top bevel for the sheen.
function drawButton(c) {
  c.fill(BLACK);
  const x0 = 2, y0 = 2, x1 = c.w - 3, y1 = c.h - 3;
  c.rect(x0, y0, x1, y1, SHADE_MID);                   // mid-tone face
  c.rect(x0, y0, x1, y0, SHADE_LIGHT);                 // lit top bevel
  c.rect(x0, y0, x0, y1, SHADE_LIGHT);                 // lit left bevel
  c.rect(x0, y1, x1, y1, SHADE_DARK);                  // shaded bottom bevel
  c.rect(x1, y0, x1, y1, SHADE_DARK);                  // shaded right bevel
  c.rect(x0 + 2, y0 + 2, x1 - 2, y0 + 2, HILITE);      // sheen highlight line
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
// bpp/colourType: 3/2 = RGB (markers, board), 4/6 = RGBA (sprites with
// real transparency, e.g. the selection circle).
function encode(c, bpp = 3, colorType = 2) {
  const stride = 1 + c.w * bpp;
  const raw = Buffer.alloc(c.h * stride);
  for (let y = 0; y < c.h; y++) {
    c.px.copy(raw, y * stride + 1, y * c.w * bpp, (y + 1) * c.w * bpp);
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(c.w, 0); ihdr.writeUInt32BE(c.h, 4);
  ihdr[8] = 8; ihdr[9] = colorType;
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", ihdr),
    chunk("IDAT", deflateSync(raw, { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

// [width, height, drawFn, bpp?, colourType?] — RGBA sprites pass 4/6.
const SOURCES = {
  "mcv-portrait.png": [32, 32, drawMcv],
  "yard.png": [32, 32, drawYard],
  "resource.png": [32, 32, drawResource],
  "extractor.png": [32, 32, drawExtractor],
  "selection-circle.png": [64, 64, drawSelectionCircle, 4, 6],
  "map-cell.png": [80, 60, drawMapCell],
  "title-strip.png": [64, 20, drawTitleStrip],
  "command-frame.png": [48, 48, drawCommandFrame],
  "button.png": [64, 20, drawButton],
};
for (const [name, [w, h, draw, bpp = 3, colorType = 2]] of Object.entries(SOURCES)) {
  const c = bpp === 4 ? canvasRGBA(w, h) : canvas(w, h);
  draw(c);
  const png = encode(c, bpp, colorType);
  writeFileSync(new URL(name, ASSETS), png);
  console.log(`wrote res/assets/${name} (${w}x${h}, ${png.length} bytes)`);
}
