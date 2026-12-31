// Shared dimensions, derived layout metrics, and entity ids used across
// the module's files.
//
// UNITS (decision 21, precision rescale): every position the module declares,
// writes or reads is a raw i64 INTEGER world unit. The precision knob is the
// DECLARATION scale: the declared play area now resolves at 1000 px per unit
// of the old scale — 1 world unit = 1/1000 of a declared px of the old scale.
// The whole domain (world extent, footprints, spacing, speed) is multiplied
// by 1000, so the ON-SCREEN geometry is IDENTICAL (VIEW_SCALE = 600 /
// 10_000_000 = 0.00006 screen px per unit keeps MARKER = FOOTPRINT x
// VIEW_SCALE = 19.2 screen px, and the ticks-to-cross the world ratio is
// unchanged at ~194) while the integer granularity for positions and
// contacts gains 1000x headroom (a 51.5-unit step of the old scale is now a
// whole 51_500-unit step; the runtime's Q16 march progress stays exact
// integer math). The world is the 10_000_000 x 10_000_000 rectangle the map
// group declares; the MCV and the resource patches carry 320_000 x 320_000
// footprints (the declaration-vocabulary reading of the 320px hitbox at the
// new scale, so on the 600px map the hitbox is 320_000 x VIEW_SCALE = 19.2
// screen px — unchanged). The ONLY places the world units meet the screen
// are the view mapping (position x VIEW_SCALE, mapView.ts) and the click
// mapping (the inverse — the layout group's sizeX/sizeY carry the world
// extent, so the resolved cursor cell IS the world-unit destination).

// The world rectangle's side, in world units: the map group declares
// fromBoundingPoints([[0,0],[WORLD,0],[WORLD,WORLD],[0,WORLD]]) as the
// walk world (the traversability carrier; the MCV's and the patches'
// declared areas are footprints on top of it). 10_000_000 = 10000 x 1000 —
// the old declared extent at 1000 declared px per old unit (max position
// 1e7 — trivially within i64).
export const WORLD = 10000 * 1000; // 10_000_000

// The footprint side of the MCV and every resource patch (the collision
// areas are centre-anchored rectangles of this size). The 320 reading is
// the DECLARATION-vocabulary one of "320px": 1 old-scale declared px = 1000
// world units, so a footprint is 320 x 1000 = 320_000 world units — on the
// 600px map that is 320_000 x VIEW_SCALE = 19.2 screen px (the marker draws
// the hitbox 1:1 at its on-view size, MARKER below — the on-screen size is
// UNCHANGED by the rescale).
export const FOOTPRINT = 320 * 1000; // 320_000
export const FOOTPRINT_HALF = FOOTPRINT / 2; // 160_000 — the placement margin

// Placement knobs: rejection sampling draws (x, y) uniformly over the
// inner world rectangle [MARGIN, WORLD - MARGIN]^2 (a 320_000x320_000
// footprint fits fully inside the world); the accept predicate rejects a
// draw within MIN_SPACING (squared distance) of the MCV spawn or of any
// previously drawn patch. Each trial consumes exactly one stream draw; the
// sampler caps at 1024 trials per accepted value.
export const MARGIN = FOOTPRINT_HALF;
// MIN_SPACING keeps the legacy 3x-footprint ratio: the old knob was 96 =
// 3 x 32 and the pre-rescale knob 960 = 3 x 320, so the rescaled knob is
// 960_000 = 3 x 320_000 (the ratio is scale-invariant — the whole domain
// scaled x1000). The ratio also happens to be the SAFE one for
// non-overlapping patch boxes: the 960_000 centre distance exceeds the
// 320_000 x sqrt(2) ~= 452_548 diagonal of the footprint squares, so no
// two patches can overlap even diagonally — the suggested 384_000 (=
// 320_000 + 64_000 gap) would NOT: two centres 384_000 apart along a
// diagonal land |dx| and |dy| at ~271_529 each, both under 320_000, so the
// boxes overlap at their corners.
export const MIN_SPACING = 960 * 1000; // 960_000

// The march rate: the speed lambda's world units per tick. 51_500
// units/tick = 51.5 (old-scale units) x 1000 — the same ticks-to-cross
// ratio as the pre-rescale knob (roughly a sixth of the footprint per
// tick; ~194 ticks to cross the 10M world, a long legible march), fast
// enough that the visibility-graph detours and the contact bumps stay
// visible. The rescale keeps the Q16 march progress EXACT in the runtime's
// integer math: 51_500 x 65536 = 3_375_104_000, a whole Q16 unit (the
// driver's Math.round and the runtime's f64::round both land on it; it is
// exactly 1000 x the old 3_375_104). The integer landings (51_500 x tick)
// are whole integers now — no half-unit tie at all — and strictly
// MONOTONIC (a 51_500-unit step can never round backwards or stall).
export const SPEED = 51.5 * 1000; // 51_500

// The map view: a 600x600 screen-px square window mapping the square world
// with a SINGLE scale (VIEW_SCALE screen px per world unit — the window
// size over the world extent; the square window keeps the view mapping and
// the layout group's click->world resolution the same inverse transform on
// both axes). The markers bind position x VIEW_SCALE and draw at the
// footprint's ON-VIEW size (FOOTPRINT x VIEW_SCALE — the hitbox at 1:1 with
// the panel: a marker's pixels ARE its collision footprint's pixels),
// centred on the bound position — one convention for the MCV and every
// patch marker. VERIFIED: the rescale leaves the on-screen geometry
// identical — VIEW_SCALE = 600 / 10_000_000 = 0.00006 (vs 0.06 before) and
// MARKER = FOOTPRINT x VIEW_SCALE = 320_000 x 0.00006 = 19.2 screen px,
// exactly the pre-rescale 19.2 px (WORLD and FOOTPRINT both scaled x1000,
// the ratio cancels).
export const MAP_VIEW = 600;
export const VIEW_SCALE = MAP_VIEW / WORLD; // 600 / 10_000_000 = 0.00006 screen px per world unit
export const MARKER = FOOTPRINT * VIEW_SCALE; // 320_000 x 0.00006 = 19.2 screen px — the footprint at view scale (unchanged)

// Logistic range (WORLD units): the radius of the ring shown while the MCV
// is SELECTED. It lives on the entity as numberMap.logisticRange, so game
// rules can raise or lower it; the ring view stretches the ring sprite to
// diameter = logisticRange x VIEW_SCALE and centres it on the MCV. Default =
// 3 x MIN_SPACING (2_880_000 -> 172.8 px radius on the 600 px map).
export const LOGISTIC_RANGE = 2_880_000; // 2_880_000

// Building points granted once, when the MCV deploys into a Construction
// Yard. It lives on the entity as numberMap.buildingPoints (0 while the MCV
// can still march; 10 from deployment on) — a currency future build/train
// orders will spend.
export const DEPLOY_BUILDING_POINTS = 10;

// The extractor build economy. Building an extractor on a resource patch
// costs EXTRACTOR_COST building points and adds EXTRACTOR_UPKEEP to the
// MCV's upkeep field (the running sum of all built extractors' upkeeps).
// AVAILABLE points = buildingPoints - upkeep is COMPUTED by the gates/UI,
// never a stored field — the two stored values above are the only truth.
export const EXTRACTOR_COST = 2;
export const EXTRACTOR_UPKEEP = 2;

// Entity ids shared across modules.
export const MCV_ID = "mcv";
export const MAP_GROUP_ID = "ecocide-map";

// Procedural resource patches: how many distinct positions (drawn by
// rejection sampling off the shared seeded LXM stream, avoiding the MCV
// spawn and every previously drawn patch by MIN_SPACING) carry a resource
// entity at module load. The drawn patches join the collision participant
// set with 320_000x320_000 footprints, so the visibility-graph planner
// routes the MCV around their footprint-inflated corners.
export const RESOURCE_COUNT = 24;