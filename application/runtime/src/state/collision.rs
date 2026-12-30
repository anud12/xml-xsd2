//! Entity collision — the CollisionWorld service's internals
//! (plans/collision-extension-spec.md; the §3b reference pipeline of
//! plans/collision-areas.md): the occupancy candidates, the world union,
//! the world generation counter, and the per-world contact tables.
//!
//! Per tick, in order:
//!   0. prune the contact table (bump: pair no longer overlaps; glide: normal
//!      separation > size OR tangent separation >= size -> drop, record
//!      the glider's rejoin leg), reset slides;
//!   1. up to max_passes passes over pairs in id order (skip both-frozen): create a
//!      contact FROZEN at first overlap (normal = smaller-overlap axis;
//!      tangent motion decides glider/holder or bump/closer/both-hold);
//!      glide slides the glider with its normal coordinate clamped to
//!      touching;
//!   2. release: a frozen entity whose CAUSE contact is gone unfreezes
//!      (catch-up resumes from the frozen hold, no teleport);
//!   3. the caller renders: slide -> frozen hold -> catch-up resume -> the
//!      re-resolved walk from the glided position -> base route.
//!
//! Roles and axes freeze at the contact's first tick (the normal axis can
//! flip mid-glide if recomputed); the rejoin record persists until the
//! re-resolved walk consumes it.
//!
//! FIXED-POINT INTEGER MATH (decision 21): positions, velocities, half-
//! extents, contact axes and amounts are i64 integer units; TOUCHING IS
//! EXACT — the f64 EPS band is retired (the slide clamps the normal
//! coordinate to the exact touching distance, and the overlap/prune tests
//! compare integers strictly).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};

use super::area::{Aabb, Poly};

/// Reserved name prefix for the collision areas registered on the entity
/// store (`set_entity_area`, `__collision:<index>`).
pub const AREA_PREFIX: &str = "__collision:";

// ---------------------------------------------------------------------------
// The world generation counter (decision 19)
// ---------------------------------------------------------------------------

/// The world geometry generation: bumps on entity add, entity removal,
/// area register/change (`set_entity_area`), x/y writes on non-moving
/// participants and state clears. The visibility-graph cache and any
/// in-flight route are keyed by it (`RouteState::gen`): a mismatch
/// force-re-resolves the route on the next advance.
static WORLD_GENERATION: AtomicU64 = AtomicU64::new(0);

pub fn world_generation() -> u64 {
    WORLD_GENERATION.load(Ordering::SeqCst)
}

pub fn bump_world_generation() {
    WORLD_GENERATION.fetch_add(1, Ordering::SeqCst);
}

/// One participant of a collision world snapshot, as read from the entity
/// store for the `entities`-selected set.
#[derive(Debug, Clone)]
pub struct Mover {
    pub id: String,
    /// Live position (the entity's base position in i64 integer world units).
    pub base: (i64, i64),
    /// Current walk direction (the route's next-step vector); zero when the
    /// entity is frozen or idle.
    pub vel: (i64, i64),
    /// Half-extents of the world-transformed area union (AABB span / 2).
    pub half: (i64, i64),
    /// World-translated convex pieces (traversable union + occupancy).
    pub areas: Vec<Poly>,
    /// True while the entity carries a goal or an active route: movers always
    /// join the blocked set; statics only when the encounter's isStatic
    /// condition holds.
    pub moving: bool,
    /// True when the entity participates in contact pairing AND the blocked
    /// set for this encounter: movers always; statics only when the encounter
    ///'s isStatic condition holds (a passing mover walks through the rest).
    pub contactable: bool,
}

impl Mover {
    /// The union AABB of the mover's areas, or None when area-less.
    pub fn aabb(&self) -> Option<Aabb> {
        let mut out: Option<Aabb> = None;
        for p in &self.areas {
            out = Some(match out {
                None => p.aabb,
                Some(acc) => Aabb {
                    min_x: acc.min_x.min(p.aabb.min_x),
                    min_y: acc.min_y.min(p.aabb.min_y),
                    max_x: acc.max_x.max(p.aabb.max_x),
                    max_y: acc.max_y.max(p.aabb.max_y),
                },
            });
        }
        out
    }
}

/// A contact, frozen at the pair's first overlapping tick. Bump contacts
/// carry the closer (the frozen entity, or None for a both-hold deadlock);
/// glide contacts carry the frozen face axes, the glider and the side sign.
#[derive(Debug, Clone)]
pub struct Contact {
    pub bump: bool,
    pub closer: Option<String>,
    pub normal: usize,
    pub tangent: usize,
    pub glider: String,
    pub side: i64,
}

/// Per-entity collision-walker state inside one world.
#[derive(Debug, Clone, Default)]
pub struct Walker {
    pub frozen: bool,
    pub hold: (i64, i64),
    /// The contact key that froze this entity (its CAUSE).
    pub cause: Option<(String, String)>,
    /// Mid-glide slide position (this tick only).
    pub slide: Option<(i64, i64)>,
    /// Last glided position — the rejoin leg's `from`.
    pub last_slide: Option<(i64, i64)>,
    /// The recomputed rejoin leg: (from, goal).
    pub rejoin: Option<((i64, i64), (i64, i64))>,
    pub rejoin_t: i64,
}

/// The per-world state: the contact table and the walker states, keyed by the
/// declaring instance + extension key.
#[derive(Debug, Clone, Default)]
pub struct WorldTable {
    pub tick: i64,
    pub contacts: BTreeMap<(String, String), Contact>,
    pub walkers: HashMap<String, Walker>,
}

static WORLD_TABLES: LazyLock<Mutex<HashMap<String, WorldTable>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn world_table(key: &str) -> &'static Mutex<HashMap<String, WorldTable>> {
    &WORLD_TABLES
}

/// Look up (or default-initialize) the world table for a declaring instance.
pub fn with_table<T>(key: &str, f: impl FnOnce(&mut WorldTable) -> T) -> T {
    let mut tables = WORLD_TABLES.lock().unwrap();
    f(tables.entry(key.to_owned()).or_default())
}

/// Clear the contact tables and bump the world generation (every cached
/// planner structure and in-flight route goes stale with the reset).
pub fn clear_world_tables() {
    WORLD_TABLES.lock().unwrap().clear();
    bump_world_generation();
}

/// Axis access on an (x, y) pair (0 = x, 1 = y).
fn axis(p: (i64, i64), i: usize) -> i64 {
    if i == 0 { p.0 } else { p.1 }
}

// ---------------------------------------------------------------------------
// The tick pipeline (§3b)
// ---------------------------------------------------------------------------

fn rendered(table: &WorldTable, movers: &HashMap<&str, &Mover>, id: &str) -> (i64, i64) {
    let m = movers.get(id).copied();
    match (table.walkers.get(id), m) {
        (Some(w), Some(m)) => w.slide.unwrap_or(if w.frozen { w.hold } else { m.base }),
        _ => m.map(|m| m.base).unwrap_or((0, 0)),
    }
}

fn vel_of(table: &WorldTable, m: &Mover) -> (i64, i64) {
    match table.walkers.get(&m.id) {
        Some(w) if w.frozen => (0, 0),
        _ => m.vel,
    }
}

/// Strict-interior rectangle overlap of two rendered positions, given the
/// summed half-extents on each axis. EXACT integer comparison: touching
/// (separation == summed half-extents) is NOT overlap — the f64 EPS band is
/// retired (integer touching is exact).
fn rect_overlap(pa: (i64, i64), pb: (i64, i64), ha: (i64, i64), hb: (i64, i64)) -> bool {
    (ha.0 + hb.0 - (pb.0 - pa.0).abs()) > 0 && (ha.1 + hb.1 - (pb.1 - pa.1).abs()) > 0
}

/// The pair key: the two ids in sorted order. A PAIR-KEYED map (not a
/// joined-string key) so an id containing any separator cannot corrupt the
/// pairing.
fn key_of(a: &str, b: &str) -> (String, String) {
    if a <= b {
        (a.to_string(), b.to_string())
    } else {
        (b.to_string(), a.to_string())
    }
}

/// Drop the rejoin record bookkeeping: on a glide-contact drop, the glider's
/// rejoin leg is (lastSlide -> goal).
fn record_rejoin(table: &mut WorldTable, glider: &str, goal: (i64, i64)) {
    if let Some(w) = table.walkers.get_mut(glider) {
        if let Some(from) = w.last_slide {
            w.rejoin = Some((from, goal));
            w.rejoin_t = table.tick;
        }
    }
}

/// One tick of the §3b pipeline. `movers` are the current filter-selected
/// participants (any order; pairs resolve in id order); `goals` supplies each
/// entity's goal for the rejoin record. Returns the rendered position
/// map (slide -> frozen hold -> base) for the participants, plus the set of
/// JUST-RELEASED entities (their cause contact pruned this tick): the bridge
/// renders them at the frozen hold and skips their base step for that
/// advance (the resume starts on the NEXT tick).
/// One tick of the §3b pipeline with the passes cap from the collision
/// config's `resolve.maxPasses` knob (decision 7 — a policy knob, not
/// algorithm): `max_passes` >= 1 caps the pair-resolution passes per tick
/// (the default 4 is the hardcoded cap the pre-knob pipeline ran). The
/// `headOn` knob admits only 'hold' (the v1 deadlock stays documented), so
/// the head-on mechanics need no runtime switch.
pub fn tick_with(
    table: &mut WorldTable,
    movers: &[Mover],
    goals: &HashMap<String, (i64, i64)>,
    max_passes: usize,
) -> (HashMap<String, (i64, i64)>, HashSet<String>) {
    let max_passes = max_passes.max(1);
    table.tick += 1;
    let mut by_id: HashMap<&str, &Mover> = HashMap::new();
    for m in movers {
        by_id.insert(m.id.as_str(), m);
    }
    let mut ids: Vec<&str> = by_id.keys().copied().collect();
    ids.sort();

    // -- step 0: reset slides, prune the contact table -----------------------
    for w in table.walkers.values_mut() {
        w.slide = None;
    }
    let size = |id: &str, ax: usize| -> i64 {
        by_id.get(id).map(|m| axis(m.half, ax)).unwrap_or(0)
    };
    let mut drop_keys: Vec<(String, String)> = Vec::new();
    // The just-released set: entities unfrozen by a pruned cause contact —
    // either in the step-0 gone branch (a member left the participant set or
    // flipped non-contactable) or in the step-2 cause check (the overlap
    // separated). The bridge renders them at the frozen hold this tick and
    // resumes their base step on the NEXT advance.
    let mut released: HashSet<String> = HashSet::new();
    for (k, c) in table.contacts.clone() {
        let (a, b) = k.clone();
        // A member that left the participant set — or is no longer contactable
        // (its isStatic gate flipped, or its goal cleared) — releases the
        // contact: the cause-based release then unfreezes its holders.
        let gone = !by_id.contains_key(a.as_str()) || !by_id.contains_key(b.as_str())
            || !by_id[a.as_str()].contactable || !by_id[b.as_str()].contactable;
        if gone {
            drop_keys.push(k);
            for id in [&a, &b] {
                if let Some(w) = table.walkers.get_mut(id.as_str()) {
                    if w.frozen {
                        released.insert(id.to_string());
                    }
                    w.frozen = false;
                    w.cause = None;
                }
            }
            continue;
        }
        let pa = rendered(table, &by_id, &a);
        let pb = rendered(table, &by_id, &b);
        let drop = if c.bump {
            !rect_overlap(pa, pb, by_id[a.as_str()].half, by_id[b.as_str()].half)
        } else {
            let g = c.glider.as_str();
            let h = if g == a.as_str() { b.as_str() } else { a.as_str() };
            let gp = rendered(table, &by_id, g);
            let hp = rendered(table, &by_id, h);
            let sep_n = (axis(gp, c.normal) - axis(hp, c.normal)).abs();
            let sep_t = (axis(gp, c.tangent) - axis(hp, c.tangent)).abs();
            let size_n = size(g, c.normal) + size(h, c.normal);
            let size_t = size(g, c.tangent) + size(h, c.tangent);
            // EXACT integer prune: the normal separation past the touching
            // distance drops the contact (no EPS band — the slide holds the
            // touching distance exactly).
            sep_n > size_n || sep_t >= size_t
        };
        if drop {
            if !c.bump {
                let goal = goals.get(&c.glider).copied().unwrap_or((0, 0));
                record_rejoin(table, &c.glider, goal);
            }
            drop_keys.push(k);
        }
    }
    for k in drop_keys {
        table.contacts.remove(&k);
    }

    // -- step 1: the passes (capped by max_passes), pairs in id order --------
    'passes: for _ in 0..max_passes {
        // (the pair is collected by value: ids are borrowed from `by_id`)
        let mut pair: Option<(String, String)> = None;
        'pairs: for i in 0..ids.len() {
            for j in i + 1..ids.len() {
                let (a, b) = (ids[i], ids[j]);
                let ma = by_id[a];
                let mb = by_id[b];
                // A pair resolves only when both participants are contactable
                // for this encounter (movers always; statics under the gate).
                if !(ma.contactable && mb.contactable) {
                    continue;
                }
                let fa = table.walkers.get(a).map_or(false, |w| w.frozen);
                let fb = table.walkers.get(b).map_or(false, |w| w.frozen);
                if fa && fb {
                    continue;
                }
                let pa = rendered(table, &by_id, a);
                let pb = rendered(table, &by_id, b);
                if rect_overlap(pa, pb, ma.half, mb.half) {
                    pair = Some((a.to_string(), b.to_string()));
                    break 'pairs;
                }
            }
        }
        let Some((x, y)) = pair else { break 'passes };
        let ma = by_id[x.as_str()].clone();
        let mb = by_id[y.as_str()].clone();
        let k = key_of(&x, &y);

        let c = match table.contacts.get(&k).cloned() {
            Some(c) => c,
            None => {
                // Create the contact, frozen at this tick.
                let pa = rendered(table, &by_id, &x);
                let pb = rendered(table, &by_id, &y);
                let d = (pb.0 - pa.0, pb.1 - pa.1);
                let ox = ma.half.0 + mb.half.0 - d.0.abs();
                let oy = ma.half.1 + mb.half.1 - d.1.abs();
                let normal = if ox < oy { 0 } else { 1 };
                let tangent = 1 - normal;
                let vx = vel_of(table, &ma);
                let vy = vel_of(table, &mb);
                let tx = axis(vx, tangent).abs();
                let ty = axis(vy, tangent).abs();
                let c = if tx == ty {
                    // No tangent: queue / head-on. Whoever closes on the
                    // other bumps; BOTH closing => both hold (the 180°
                    // deadlock: frozen at the overlap, accepted for v1);
                    // neither closing => both keep walking (the contact
                    // prunes on separation). EXACT closing test: the closing
                    // dot product must be strictly positive (no EPS).
                    let cx = vx.0 * d.0 + vx.1 * d.1;
                    let cy = -(vy.0 * d.0 + vy.1 * d.1);
                    let x_closes = cx > 0;
                    let y_closes = cy > 0;
                    let closer = if x_closes && y_closes {
                        None // deadlock: freeze both below
                    } else if x_closes {
                        Some(x.clone())
                    } else if y_closes {
                        Some(y.clone())
                    } else {
                        None
                    };
                    let hold_ids: Vec<String> = if x_closes && y_closes {
                        vec![x.clone(), y.clone()]
                    } else {
                        closer.clone().into_iter().collect()
                    };
                    for id in &hold_ids {
                        let hold = rendered(table, &by_id, id);
                        let w = table.walkers.entry(id.clone()).or_default();
                        if !w.frozen {
                            w.frozen = true;
                            w.hold = hold;
                            w.cause = Some(k.clone());
                        }
                    }
                    Contact { bump: true, closer, normal, tangent, glider: String::new(), side: 1 }
                } else {
                    // Glide: glider = larger |v·tangent|; holder frozen.
                    let g_is_x = tx > ty;
                    let g = if g_is_x { x.clone() } else { y.clone() };
                    let h = if g_is_x { y.clone() } else { x.clone() };
                    let hp = rendered(table, &by_id, &h);
                    let hw = table.walkers.entry(h.clone()).or_default();
                    if !hw.frozen {
                        hw.frozen = true;
                        hw.hold = hp;
                        hw.cause = Some(k.clone());
                    }
                    let gp = rendered(table, &by_id, &g);
                    // The side sign picks WHICH face the glider slides on: the
                    // side the glider contacted on (the NORMAL axis). The
                    // reference demo computed this from the tangent offset —
                    // hidden there by its geometry, it teleports the glider
                    // across the holder on a left-side approach; the normal
                    // axis keeps the contact continuous (no teleport).
                    let side = {
                        let s = (axis(gp, normal) - axis(hp, normal)).signum();
                        if s == 0 { 1 } else { s }
                    };
                    Contact { bump: false, closer: None, normal, tangent, glider: g, side }
                };
                table.contacts.insert(k.clone(), c.clone());
                c
            }
        };

        if c.bump {
            continue;
        }
        // Glide contact: slide the glider with its normal clamped to touching.
        let h = if c.glider == x { y.clone() } else { x.clone() };
        let mg = by_id[c.glider.as_str()].clone();
        let gp = mg.base;
        let hp = rendered(table, &by_id, &h);
        let size_t = axis(mg.half, c.tangent) + axis(by_id[h.as_str()].half, c.tangent);
        let sep_t = (axis(gp, c.tangent) - axis(hp, c.tangent)).abs();
        if sep_t < size_t {
            let size_n = axis(mg.half, c.normal) + axis(by_id[h.as_str()].half, c.normal);
            let mut slide = gp;
            // Touching distance, EXACT (decision 21): the clamped normal
            // coordinate holds the touching distance exactly — integer
            // touching is exact, the f64 EPS outward nudge is retired (the
            // downstream overlap test reads "touching", never "overlapping",
            // with no tolerance band).
            let touching = axis(hp, c.normal) + c.side * size_n;
            if c.normal == 0 { slide.0 = touching; } else { slide.1 = touching; }
            let w = table.walkers.entry(c.glider.clone()).or_default();
            w.slide = Some(slide);
            w.last_slide = Some(slide);
        } else {
            let goal = goals.get(&c.glider).copied().unwrap_or((0, 0));
            record_rejoin(table, &c.glider, goal);
            table.contacts.remove(&k);
        }
    }

    // -- step 2: release frozen entities whose CAUSE contact is gone ---------
    let causes: Vec<(String, Option<(String, String)>)> = table
        .walkers
        .iter()
        .filter(|(_, w)| w.frozen)
        .map(|(id, w)| (id.clone(), w.cause.clone()))
        .collect();
    for (id, cause) in causes {
        let gone = match &cause {
            Some(k) => !table.contacts.contains_key(k),
            None => true,
        };
        if gone {
            if let Some(w) = table.walkers.get_mut(&id) {
                w.frozen = false;
                w.cause = None;
            }
            released.insert(id);
        }
    }

    // -- step 3: the rendered position map -----------------------------------
    let mut out = HashMap::new();
    for id in &ids {
        out.insert(id.to_string(), rendered(table, &by_id, id));
    }
    (out, released)
}

/// One tick of the §3b pipeline at the DEFAULT passes cap (4 — the
/// pre-knob hardcoded cap; the CollisionWorld service routes the config's
/// `resolve.maxPasses` through [`tick_with`]).
pub fn tick(
    table: &mut WorldTable,
    movers: &[Mover],
    goals: &HashMap<String, (i64, i64)>,
) -> (HashMap<String, (i64, i64)>, HashSet<String>) {
    tick_with(table, movers, goals, 4)
}

// ---------------------------------------------------------------------------
// The swept clamp (CCD): the step segment's slab test over the expanded
// footprints (spec §9 — no tunneling)
// ---------------------------------------------------------------------------

/// The swept-clamp ENTRY parameter: the standard slab test of the step
/// segment `cur -> next` (the CHORD of the tick step — the straight
/// segment between the two i64 integer-world-unit positions, NOT the
/// polyline arc; near bends the clamped point can sit slightly off the
/// route, self-correcting because the next tick re-derives `cur` from
/// `position_at(progress)`) against each EXPANDED candidate AABB (the
/// static's footprint AABB inflated by the mover's half-extents — the
/// Minkowski sum of the contact footprints). Returns `min` over the
/// candidates' clamp parameters, or None when no rect clamps this step.
///
/// A rect clamps in one of two ways:
///
/// 1. FORWARD ENTRY (0 < t < 1) whose slab span still holds t = 1 (the
///    step END lies inside OR ON the rect — `tmax >= 1`): the unclamped
///    end would land the mover's footprint in overlap with (or touching)
///    the static, so the step stops at the entry point (exact touching on
///    the expanded boundary). A chord that ENTERS and EXITS before the
///    step ends (the corner clip of a taut resolved route bending at the
///    inflated footprint's corner — tmax < 1 with a forward entry) leaves
///    no end overlap to prevent: the written position lands clear, exactly
///    as the pre-CCD march did, and is NOT clamped.
///
/// 2. DOORSTEP HOLD (t = 0): the segment STARTS exactly on a rect face
///    (tmin == 0) and the chord TRAVERSES the rect face-to-face — it
///    exits through the OPPOSITE face of the same axis (tmax <= 1, the
///    exit axis == the entry axis) while the other axis runs strictly
///    through the rect's span (a parallel axis lies strictly inside the
///    slab; a moving axis starts strictly inside it). The unclamped step
///    would carry the mover PAST the far face in one tick — and the §3b
///    pipeline is blind to exact touching (its rect_overlap is strict),
///    so without this hold the mover would fly over the static. The step
///    instead HOLDS at `cur` (t = 0 — the bridge pools no progress and
///    stays unarrived): the bump/queue doorstep hold of design §2, owned
///    by the sweep (NOT the pipeline) at exact touching, repeated every
///    tick while the static holds; the release path is unchanged (once
///    the static clears or the route re-resolves, the next advance steps
///    on).
///
///   The hold is deliberately NARROW so the tangent glide survives: a
///   chord running ALONG a face (the other axis parallel and exactly on
///   the slab boundary — e.g. sliding along the bottom face) is not a
///   traversal and advances (the base may pool progress; the §3b slide
///   owns the normal clamp). A chord starting on a face but exiting
///   through a DIFFERENT axis (a diagonal escape off the corner band)
///   also advances — its end lands clear.
///
///   A segment starting strictly INSIDE a rect (tmin < 0 — penetrated) is
///   NOT a clamp: the §3b tick pipeline sees the strict overlap (its
///   rect_overlap) and owns the hold (freeze / normal-clamped slide)
///   from there. A segment on a face whose end lands inside or on the
///   rect (tmin == 0, tmax >= 1 — a short step into the rect) is likewise
///   left to the base step + the pipeline's slide, which clamps the
///   written position back onto the face.
pub fn swept_clamp_entry(cur: (i64, i64), next: (i64, i64), rects: &[Aabb]) -> Option<f64> {
    let (dx, dy) = (next.0 - cur.0, next.1 - cur.1);
    let mut best: Option<f64> = None;
    for r in rects {
        // Per-axis slab intervals; an axis-parallel segment whose coordinate
        // lies outside the slab MISSES the rect entirely. The per-axis
        // entry/exit pairs feed the t = 0 face classification below.
        let mut slab = [(f64::NEG_INFINITY, f64::INFINITY); 2];
        let mut missed = false;
        for (i, (c, d, lo, hi)) in [
            (cur.0, dx, r.min_x, r.max_x),
            (cur.1, dy, r.min_y, r.max_y),
        ]
        .into_iter()
        .enumerate()
        {
            if d == 0 {
                if c < lo || c > hi {
                    missed = true;
                    break;
                }
                // Parallel and within the slab: the axis contributes no
                // constraint (its entry/exit stay +/- infinity).
            } else {
                let a = (lo - c) as f64 / d as f64;
                let b = (hi - c) as f64 / d as f64;
                slab[i] = if a <= b { (a, b) } else { (b, a) };
            }
        }
        if missed {
            continue;
        }
        let tmin = slab[0].0.max(slab[1].0);
        let tmax = slab[0].1.min(slab[1].1);
        // 1) A forward entry (0, 1) clamps while the span still holds the
        // step END (tmax >= 1): the unclamped end lands inside or on the
        // rect. Entry < 0 is the §3b-owned inside case; a chord that exits
        // before the end (tmax < 1 with a forward entry) is the taut
        // route's transient corner clip — no end overlap to prevent.
        if tmin > 0.0 && tmin < 1.0 && tmax >= 1.0 {
            best = Some(best.map_or(tmin, |b: f64| b.min(tmin)));
            continue;
        }
        // 2) The doorstep hold: the segment starts exactly on a face
        // (tmin == 0) and traverses the rect face-to-face within the step
        // (tmax <= 1, the exit falling on the SAME axis as the entry) while
        // the other axis runs strictly through the span — the unclamped
        // step would fly past the far face (the pipeline is blind to exact
        // touching), so HOLD at cur. tmax <= 1 (not < 1) also closes the
        // exact seam of a face-to-EXACT-far-face chord: landing touching
        // the far face is pipeline-blind too.
        if tmin == 0.0 && tmax <= 1.0 {
            for entry in [0usize, 1] {
                let other = 1 - entry;
                // The entry axis binds tmin at exactly 0 AND the exit
                // (tmax) falls on the same axis: a face-to-face traversal.
                if slab[entry].0 != 0.0 || slab[entry].1 != tmax {
                    continue;
                }
                // The other axis runs strictly through the span: a parallel
                // axis must lie strictly INSIDE the slab (the chord skims
                // the rect's interior band); a moving axis must start
                // strictly inside it (an entry of 0 on it too would be the
                // corner/edge tangent — the glide case, left to the base
                // step + the §3b slide).
                let through = if slab[other].0 == f64::NEG_INFINITY {
                    let (c, lo, hi) = if other == 0 {
                        (cur.0, r.min_x, r.max_x)
                    } else {
                        (cur.1, r.min_y, r.max_y)
                    };
                    lo < c && c < hi
                } else {
                    slab[other].0 < 0.0
                };
                if through {
                    best = Some(best.map_or(0.0, |b: f64| b.min(0.0)));
                    break;
                }
            }
        }
    }
    best
}

/// The clamped step point: `cur + t·(next − cur)`, ROUNDED to integer
/// world units (decision 21 — half away from zero, matching `area::unit`).
pub fn swept_clamp_point(cur: (i64, i64), next: (i64, i64), t: f64) -> (i64, i64) {
    (
        cur.0 + super::area::unit(t * (next.0 - cur.0) as f64),
        cur.1 + super::area::unit(t * (next.1 - cur.1) as f64),
    )
}

/// The ARRIVAL LANDING guard (the rest-on-patch corner pin): the last
/// TOUCHING point on the step chord `cur -> next` whose footprint lies
/// clear of every expanded rect — the doorstep landing for a step that
/// ARRIVES (progress >= total) while its unclamped end lands strictly
/// INSIDE an expanded footprint.
///
/// Why the sweep alone misses it: the corner-start chord (the step starts
/// exactly on the expanded rect's corner — `tmin == 0` on BOTH axes, the
/// march's forward clamp landing the mover on the corner the tick before
/// the final step) traverses the rect face-diagonally: the forward-entry
/// branch needs `tmin > 0`, the doorstep hold needs `tmax <= 1`, and the
/// documented "short step into the rect" escape (tmin == 0, tmax > 1 —
/// the base steps in and the §3b slide clamps the written position back
/// onto the face) only holds while the route STAYS ACTIVE: a subsequent
/// advance runs the pipeline and the slide corrects the overlap. When the
/// very step that steps in ALSO arrives, the route clears, the move
/// schedule dies (reoccurAfterMs sees active() absent) and no further
/// advance ever runs — the overlapping write would rest FOREVER (the
/// live "MCV resting on the resource patch" report: the goal-on-patch
/// click whose penultimate step clamped onto the expanded rect's corner).
///
/// The guard pulls the landing back along the chord to the largest safe
/// t: the step end when it lies clear, else the latest rect ENTRY in
/// (0, 1) (the chord's exit from the overlap interval containing the
/// end — the boundary touch), else `cur` (the touching start). The
/// second pass falls back to `cur` when the max entry still lands inside
/// ANOTHER rect (overlapping rects can chain); `cur` itself overlapping
/// (a re-resolved walk starting inside) is returned unchanged — no
/// backtracking.
///
/// EXACT integer overlap: the mover footprint (p ± half) strictly
/// overlaps the static footprint iff the CENTER p lies strictly INSIDE
/// the footprint-inflated (expanded) rect (the Minkowski sum) — touching
/// (p on the rect boundary) is NOT overlap, the §3b rect_overlap
/// convention.
pub fn arrival_landing(cur: (i64, i64), next: (i64, i64), rects: &[Aabb]) -> (i64, i64) {
    let overlaps = |p: (i64, i64)| {
        rects
            .iter()
            .any(|r| p.0 > r.min_x && p.0 < r.max_x && p.1 > r.min_y && p.1 < r.max_y)
    };
    if !overlaps(next) {
        return next;
    }
    let mut best = 0.0f64;
    for r in rects {
        for (c, d, lo) in [
            (cur.0, next.0 - cur.0, r.min_x),
            (cur.0, next.0 - cur.0, r.max_x),
            (cur.1, next.1 - cur.1, r.min_y),
            (cur.1, next.1 - cur.1, r.max_y),
        ] {
            if d == 0 {
                continue;
            }
            let t = (lo - c) as f64 / d as f64;
            if t > best && t < 1.0 {
                best = t;
            }
        }
    }
    let p = swept_clamp_point(cur, next, best);
    if overlaps(p) && best > 0.0 {
        return cur;
    }
    p
}

// ---------------------------------------------------------------------------
// Occupancy candidates + the world union
// ---------------------------------------------------------------------------

/// The occupancy candidates for one mover: every other participant with a
/// registered area that is contactable for this encounter (movers always;
/// statics under the encounter's isStatic verdict — the verdict is carried
/// on each mover's `contactable`, so no separate flag is needed here). The
/// planner's static obstacle set is the candidates that are NOT moving
/// (movers stay out of planner geometry — the contact model owns them).
pub fn occupancy_candidates(movers: &[Mover], self_id: &str) -> Vec<Mover> {
    movers
        .iter()
        .filter(|m| m.id != self_id && !m.areas.is_empty() && m.contactable)
        .cloned()
        .collect()
}

/// The traversable world: the union of every participant's areas (a position
/// is traversable iff it lies inside one — a point-in-area test at the step
/// position, never per cell).
pub fn world_union(movers: &[Mover]) -> Vec<Vec<Poly>> {
    movers.iter().map(|m| m.areas.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::area;

    /// A 2x2-footprint mover (half-extents 1) at (x, y) with the given
    /// velocity; its area is the square centred on the base. (The legacy
    /// f64 scene used 1x1 footprints at 0.5 half-extents; the integer
    /// rework scales the scene x2 — same topology, exact landings.)
    fn mover(id: &str, x: i64, y: i64, vx: i64, vy: i64) -> Mover {
        let areas = area::make_area(&[
            (-1, -1),
            (1, -1),
            (1, 1),
            (-1, 1),
        ]).unwrap().translated(x, y);
        Mover { id: id.into(), base: (x, y), vel: (vx, vy), half: (1, 1), areas, moving: true, contactable: true }
    }

    /// A custom-extent mover (the area is the w×h rectangle centred on base).
    fn sized_mover(id: &str, x: i64, y: i64, vx: i64, vy: i64, w: i64, h: i64) -> Mover {
        let areas = area::make_area(&[
            (-w / 2, -h / 2),
            (w / 2, -h / 2),
            (w / 2, h / 2),
            (-w / 2, h / 2),
        ]).unwrap().translated(x, y);
        Mover { id: id.into(), base: (x, y), vel: (vx, vy), half: (w / 2, h / 2), areas, moving: true, contactable: true }
    }

    /// The bridge's per-tick driver: every NON-frozen mover's base advances
    /// by its velocity (a frozen entity's own advance withholds the step),
    /// then the tick pipeline runs.
    struct Scene {
        table: WorldTable,
        movers: Vec<Mover>,
        goals: HashMap<String, (i64, i64)>,
    }

    impl Scene {
        fn new(movers: Vec<Mover>) -> Scene {
            let goals: HashMap<String, (i64, i64)> =
                movers.iter().map(|m| (m.id.clone(), (m.base.0 + 8, m.base.1))).collect();
            Scene { table: WorldTable::default(), movers, goals }
        }

        fn step(&mut self) -> HashMap<String, (i64, i64)> {
            // Advance the non-frozen bases (the bridge steps before the tick).
            for m in self.movers.iter_mut() {
                let frozen = self.table.walkers.get(&m.id).map_or(false, |w| w.frozen);
                if !frozen {
                    m.base = (m.base.0 + m.vel.0, m.base.1 + m.vel.1);
                    // Keep the area glued to the base (the bridge re-reads the
                    // store position each tick).
                    let dx = m.vel.0;
                    let dy = m.vel.1;
                    m.areas = m.areas.iter().map(|p| Poly {
                        aabb: Aabb {
                            min_x: p.aabb.min_x + dx,
                            min_y: p.aabb.min_y + dy,
                            max_x: p.aabb.max_x + dx,
                            max_y: p.aabb.max_y + dy,
                        },
                        pts: p.pts.iter().map(|(x, y)| (x + dx, y + dy)).collect(),
                    }).collect();
                }
            }
            let (rendered, _released) = tick(&mut self.table, &self.movers, &self.goals);
            rendered
        }

        fn frozen(&self, id: &str) -> bool {
            self.table.walkers.get(id).map_or(false, |w| w.frozen)
        }

        fn walker(&self, id: &str) -> Option<&Walker> {
            self.table.walkers.get(id)
        }
    }

    // -- world generation (decision 19) ---------------------------------------

    #[test]
    fn world_generation_bumps_on_clear_and_is_monotonic() {
        // Every cached planner structure and in-flight route is keyed by the
        // generation: a clear bumps it, so nothing stale survives the reset.
        let before = world_generation();
        bump_world_generation();
        assert_eq!(world_generation(), before + 1);
        clear_world_tables();
        assert!(world_generation() > before, "a clear invalidates every cached structure");
    }

    // -- bump: wait and release ----------------------------------------------

    #[test]
    fn bump_pair_waits_and_releases_when_the_lane_clears() {
        // A ahead (vel 4), C behind faster (vel 5): C catches A, bumps (the
        // closer freezes), waits; once A's separation prunes the contact, C
        // releases and keeps walking.
        let mut scene = Scene::new(vec![
            mover("a", 0, 0, 4, 0),
            mover("c", -6, 0, 5, 0),
        ]);
        // t0..t3: the gap closes from 5 to touching (2) without overlap
        // (separations 5, 4, 3, 2 — the last is EXACT touching).
        for _ in 0..4 {
            let _ = scene.step();
            assert!(!scene.frozen("c"));
        }
        // t4: overlap begins (separation 1); C (the closer) bumps and freezes.
        let r = scene.step();
        assert!(scene.frozen("c"), "the closer bumps: {:?}", r);
        assert_eq!(scene.walker("c").unwrap().hold, (19, 0));
        // t5: A moves clear; the bump contact prunes and C releases.
        let _ = scene.step();
        assert!(!scene.frozen("c"), "cause-based release");
        // t6: C walks again.
        let r = scene.step();
        assert_eq!(r["c"].0, 24);
    }

    // -- head-on: the documented v1 deadlock ---------------------------------

    #[test]
    fn head_on_pair_holds_both_and_deadlocks() {
        // Perfectly 180°: no tangent => both close => both hold (frozen at
        // the overlap), the accepted v1 deadlock.
        let mut scene = Scene::new(vec![
            mover("a", 0, 0, 2, 0),
            mover("b", 5, 0, -2, 0),
        ]);
        let r = scene.step(); // t0: overlap at (2,0)/(3,0)
        assert!(scene.frozen("a") && scene.frozen("b"), "both hold: {:?}", r);
        // Further ticks change nothing: the pair is skipped (both frozen).
        for _ in 0..5 {
            let r = scene.step();
            assert_eq!(r["a"], (2, 0));
            assert_eq!(r["b"], (3, 0));
        }
    }

    // -- edge glide: the 120° reference geometry ------------------------------

    #[test]
    fn edge_glide_slides_clamped_holder_frozen_then_releases_and_rejoins() {
        // The 120° demo replica (integer scene, x10 of the f64 original):
        // A eastbound, B crossing down-left. At the contact tick the resolver
        // picks the face (normal = x): B glides down A's right face with its
        // normal coordinate clamped to touching (EXACT — no interpenetration
        // tick); A holds, then resumes; B records its rejoin leg (lastSlide
        // -> goal).
        let mut scene = Scene::new(vec![
            sized_mover("a", -32, 0, 4, 0, 12, 12),
            sized_mover("b", 24, -26, -2, 3, 12, 12),
        ]);
        let mut contact_tick = None;
        let mut clear_tick = None;
        let mut interpenetrated = false;
        for t in 0..24 {
            let r = scene.step();
            let has_contact = scene.table.contacts.contains_key(&key_of("a", "b"));
            if has_contact && contact_tick.is_none() {
                contact_tick = Some(t);
                // The glider is B (its |v·tangent| dominates); A holds.
                let c = scene.table.contacts[&key_of("a", "b")].clone();
                assert!(!c.bump, "120° has a tangent => glide, not bump");
                assert_eq!(c.glider, "b");
                assert_eq!(c.normal, 0, "side-by-side => the normal is x");
                assert!(scene.frozen("a"), "the holder freezes");
            }
            if has_contact {
                // No interpenetration tick: the rendered normal separation is
                // at least the touching distance (EXACT integer compare — the
                // slide holds the touching distance exactly).
                let sep = (r["b"].0 - r["a"].0).abs();
                if sep < 12 {
                    interpenetrated = true;
                }
            } else if contact_tick.is_some() && clear_tick.is_none() {
                clear_tick = Some(t);
                // A released (catch-up resume from the frozen hold).
                assert!(!scene.frozen("a"), "holder resumes when the slide clears");
                // B's rejoin leg recorded: from the last glided position.
                let w = scene.walker("b").unwrap();
                assert!(w.last_slide.is_some(), "the glided position is recorded");
                assert!(w.rejoin.is_some(), "the rejoin leg is recorded");
                let (from, _to) = w.rejoin.unwrap();
                assert_eq!(Some(from), w.last_slide);
            }
        }
        assert!(contact_tick.is_some(), "the pair must meet within 24 ticks");
        assert!(clear_tick.is_some(), "the slide must clear within 24 ticks");
        assert!(!interpenetrated, "the footprints never phase into each other");
        // A held still through the glide, then resumed: its position moved
        // again after the clear tick.
        let after = scene.step();
        assert!(after["a"].0 > -4, "A resumed from where it stopped");
    }

    // -- the queue: cause-based release, one link per tick ---------------------

    #[test]
    fn queue_releases_one_link_per_tick() {
        // C queues behind A (bump); B glides across A (glide, A frozen).
        // When B slides free, A releases; C's contact with A prunes once A
        // moves clear and C releases — the queue propagates link by link.
        let mut scene = Scene::new(vec![
            mover("a", 0, 0, 2, 0),
            mover("b", 5, -4, 0, 2),
            mover("c", -9, 0, 3, 0),
        ]);
        let r = scene.step(); // t0: no overlap yet
        assert!(!scene.frozen("a") && !scene.frozen("c"), "{:?}", r);
        // t1: B meets A's side (normal = x): A freezes as the glide holder.
        let r = scene.step();
        assert!(scene.frozen("a"), "A is the glide holder: {:?}", r);
        assert_eq!(scene.walker("a").unwrap().cause.as_ref(), Some(&key_of("a", "b")));
        assert!(!scene.frozen("b"), "B is the glider");
        // t2: B slid free => the a|b contact drops, A releases, B's rejoin
        // leg is recorded.
        let _ = scene.step();
        assert!(!scene.frozen("a"), "A releases when its cause contact is gone");
        assert!(scene.walker("b").unwrap().rejoin.is_some(), "the glider records its rejoin leg");
        // t3..t4: A walks clear; C closing in.
        let _ = scene.step();
        let _ = scene.step();
        assert!(!scene.frozen("c"), "C has not reached A yet");
        // t5: C catches A and bumps (the queue forms behind the resumed A).
        let r = scene.step();
        assert!(scene.frozen("c"), "C bumps behind A: {:?}", r);
        assert_eq!(scene.walker("c").unwrap().cause.as_ref(), Some(&key_of("a", "c")));
        // t6: A moves clear => a|c prunes => C releases (one link later).
        let _ = scene.step();
        assert!(!scene.frozen("c"), "the queue propagates link by link");
        // t7: C walks again.
        let r = scene.step();
        assert_eq!(r["c"].0, 12);
    }

    // -- contact prune ------------------------------------------------------------

    #[test]
    fn glide_contact_prunes_on_tangent_separation_only() {
        // A gliding pair keeps TOUCHING on the normal axis mid-slide (the
        // normal separation stays at the touching distance — rectangle
        // overlap is zero), so the rectangle-overlap test is the wrong prune;
        // the glide contact survives while touching and dies on the tangent
        // separation (>= size), recording the rejoin leg.
        let mut scene = Scene::new(vec![
            sized_mover("a", -32, 0, 4, 0, 12, 12),
            sized_mover("b", 24, -26, -2, 3, 12, 12),
        ]);
        let mut glider: Option<String> = None;
        let mut had = false;
        let mut alive_ticks = 0;
        let mut dropped_with_rejoin = false;
        let mut touching_held = true;
        for _ in 0..24 {
            let r = scene.step();
            let contact = scene.table.contacts.get(&key_of("a", "b")).cloned();
            if let Some(c) = &contact {
                alive_ticks += 1;
                glider = Some(c.glider.clone());
                let g = c.glider.as_str();
                let h = if g == "a" { "b" } else { "a" };
                // While alive, the rendered normal separation holds at the
                // touching distance (the clamped slide), never overlapping —
                // EXACT integer compare.
                let sep = (r[g].0 - r[h].0).abs();
                if sep < 12 {
                    touching_held = false;
                }
            }
            if had && contact.is_none() {
                if let Some(g) = &glider {
                    dropped_with_rejoin = scene.walker(g).map_or(false, |w| w.rejoin.is_some());
                }
            }
            had = contact.is_some();
        }
        assert!(glider.is_some(), "the pair must form a glide contact");
        assert!(alive_ticks >= 2, "the contact survives several touching ticks: {}", alive_ticks);
        assert!(touching_held, "the slide keeps the normal clamped to touching");
        assert!(dropped_with_rejoin, "the tangent prune records the rejoin leg");
    }

    // -- swept clamp (CCD): the slab-test pins (spec §9) -----------------------

    /// The expanded-rect footprint of a 32x32 static at (cx, cy) against a
    /// mover with half-extents (16, 16): the Minkowski-sum AABB.
    fn expanded_static(cx: i64, cy: i64) -> Aabb {
        Aabb { min_x: cx - 16 - 16, min_y: cy - 16 - 16, max_x: cx + 16 + 16, max_y: cy + 16 + 16 }
    }

    #[test]
    fn tunnel_stop_clamps_at_the_expanded_boundary_then_holds() {
        // The tunnel-stop pin: a mover at (0, 0) steps +x with speed 103
        // across a 32x32 static at (100, 0) (half-extents 16 each; the step
        // 103 EXCEEDS the 64-unit overlap window — without the sweep it
        // tunnels). The sweep clamps EXACTLY at x = 68 (the expanded-rect
        // boundary: 100 - 16 - 16).
        let rect = expanded_static(100, 0);
        let t = swept_clamp_entry((0, 0), (103, 0), &[rect]).unwrap();
        assert_eq!(swept_clamp_point((0, 0), (103, 0), t), (68, 0));
        // Next tick — THE FLY-OVER PIN: the mover rests ON the boundary
        // (exact touching) and steps 103 again: the chord (68,0) -> (171,0)
        // starts on the near face (tmin == 0), exits the FAR face (x = 132
        // at t ~= 0.62, tmax < 1) through the SAME axis, with the y axis
        // running strictly through the span — a face-to-face traversal the
        // unclamped step would carry PAST the patch (landing at 171 with
        // the pipeline blind to the exact touching). The sweep HOLDS at
        // t = 0: the clamped point is `cur` itself (68, 0), never 171.
        let t2 = swept_clamp_entry((68, 0), (171, 0), &[rect]).unwrap();
        assert_eq!(t2, 0.0, "the boundary re-clamp is a t = 0 hold, not None");
        assert_eq!(swept_clamp_point((68, 0), (171, 0), t2), (68, 0), "the hold rests at cur");
    }

    #[test]
    fn face_to_exact_far_face_holds() {
        // The exact-seam pin: a chord from the near face to EXACTLY the
        // far face (tmin == 0, same-axis exit at tmax == 1) — landing
        // touching the far face is pipeline-blind (strict overlap), so the
        // hold branch (`tmax <= 1.0`) HOLDS at cur instead of carrying the
        // mover across and leaving it touching the far face.
        let rect = expanded_static(100, 0);
        let t = swept_clamp_entry((68, 0), (132, 0), &[rect]).unwrap();
        assert_eq!(t, 0.0, "face-to-exact-far-face is a t = 0 hold");
        assert_eq!(swept_clamp_point((68, 0), (132, 0), t), (68, 0));
    }

    #[test]
    fn diagonal_corner_entry_is_deterministic_min_over_faces() {
        // The diagonal-approach pin, ASYMMETRIC so the face selection is
        // actually contested: a step (120, 50) toward the expanded rect
        // 80..120 x 40..60 — the x-face (x = 80) is crossed at t = 2/3,
        // the y-face (y = 40) at t = 0.8; the x-face crossing sits at
        // (80, 33.3), OUTSIDE the rect's y span, so it is NOT an entry.
        // The entry is the binding max — the y-face at t = 0.8 — and the
        // clamped point (96, 40) lies on that face within its span. A
        // selection picking the earlier face (or the corner) would land
        // (80, 33) — off the rect — so the pin contests the choice.
        let rect = Aabb { min_x: 80, min_y: 40, max_x: 120, max_y: 60 };
        let t = swept_clamp_entry((0, 0), (120, 50), &[rect]).unwrap();
        assert!((t - 0.8).abs() < 1e-12, "entry t = {}, expected 0.8", t);
        assert_eq!(swept_clamp_point((0, 0), (120, 50), t), (96, 40));
        // The symmetric corner case (45° onto the corner (80, 40): both
        // faces coincide at t = 0.8) stays deterministic too.
        let t = swept_clamp_entry((0, 0), (100, 50), &[rect]).unwrap();
        assert!((t - 0.8).abs() < 1e-12, "corner entry t = {}, expected 0.8", t);
        assert_eq!(swept_clamp_point((0, 0), (100, 50), t), (80, 40));
    }

    #[test]
    fn end_exactly_on_the_far_face_still_clamps() {
        // The MINOR-2 boundary pin: `tmax >= 1.0` (not `> 1.0`) — a chord
        // whose end lands EXACTLY on the far face (x = 132, touching, not
        // strict overlap) still clamps at the near-face entry: the chord's
        // interior traversed the rect, and a `> 1.0` test would let the
        // step tunnel to the far face (the pipeline is blind to the exact
        // touching it leaves behind).
        let rect = expanded_static(100, 0);
        let t = swept_clamp_entry((0, 0), (132, 0), &[rect]).unwrap();
        assert!((t - 68.0 / 132.0).abs() < 1e-12, "entry t = {}, expected 68/132", t);
        assert_eq!(swept_clamp_point((0, 0), (132, 0), t), (68, 0));
    }

    #[test]
    fn oblique_step_clamps_the_normal_and_keeps_the_tangent() {
        // The glide pin: an oblique step (103, 10) onto the x-face of the
        // static — the slab entry clamps the NORMAL component (x holds the
        // boundary 68 exactly) while the TANGENT component keeps its
        // progress (y = round(68/103 * 10) = 7): the glide emerges from
        // the per-tick normal clamp, the face slide being the pipeline's.
        let rect = expanded_static(100, 0);
        let t = swept_clamp_entry((0, 0), (103, 10), &[rect]).unwrap();
        assert_eq!(swept_clamp_point((0, 0), (103, 10), t), (68, 7));
    }

    #[test]
    fn empty_corridor_never_clamps() {
        // No statics in the corridor: no clamp (the march/detour pins are
        // unchanged by the sweep).
        assert_eq!(swept_clamp_entry((0, 0), (103, 0), &[]), None);
        // A static whose entry lies beyond the step (t >= 1) does not clamp.
        let far = expanded_static(216, 0);
        assert_eq!(swept_clamp_entry((0, 0), (103, 0), &[far]), None);
        // A segment starting strictly INSIDE a rect (entry <= 0) is not a
        // clamp — the §3b pipeline owns the inside case.
        let around = expanded_static(100, 0);
        assert_eq!(swept_clamp_entry((100, 0), (203, 0), &[around]), None);
        // Axis-parallel steps beside the rect (the slab misses on the other
        // axis) do not clamp either.
        assert_eq!(swept_clamp_entry((0, 64), (103, 64), &[around]), None);
        // The t = 0 hold is NARROW (the glide survives):
        // - a chord running ALONG a face (the other axis parallel and
        //   exactly on the slab boundary — sliding along the bottom face
        //   y = -32) is not a traversal: it advances (the base may pool
        //   progress; the §3b slide owns the normal clamp).
        assert_eq!(swept_clamp_entry((68, -32), (171, -32), &[around]), None);
        // - a chord starting on a face but exiting through a DIFFERENT
        //   axis (a diagonal escape off the corner band, end clear) also
        //   advances.
        assert_eq!(swept_clamp_entry((68, 30), (171, 40), &[around]), None);
        // - a segment on a face whose short step lands INSIDE the rect
        //   (tmin == 0, tmax >= 1) is not a sweep clamp: the base steps
        //   in and the §3b pipeline's slide clamps the written position
        //   back onto the face.
        assert_eq!(swept_clamp_entry((68, 0), (98, 0), &[around]), None);
    }

    #[test]
    fn goal_on_patch_lands_on_the_doorstep_never_inside() {
        // The goal-on-patch doorstep pin (the Ecocide rest-on-patch re-pin
        // geometry): the final leg from (2101, 2929) toward the goal
        // (2142, 2973) enters the 64x64 expanded rect 2110..2174 x
        // 2941..3005 through its TOP face (y = 2941 — the y slab enters
        // first); the clamp lands on the boundary touch, never inside.
        let rect = Aabb { min_x: 2110, min_y: 2941, max_x: 2174, max_y: 3005 };
        let cur = (2101, 2929);
        let next = (2142, 2973);
        let t = swept_clamp_entry(cur, next, &[rect]).unwrap();
        let p = swept_clamp_point(cur, next, t);
        assert_eq!(p.1, 2941, "the doorstep lands on the expanded-rect boundary");
        assert!(p.0 >= 2110 && p.0 <= 2174, "the touch lies within the face span: {:?}", p);
        assert_ne!(p, next, "the step must not reach the goal-on-patch cell");
    }

    #[test]
    fn corner_clipping_chord_does_not_clamp_the_taut_detour() {
        // The detour pin (the GdUnit path-around test): the taut route
        // bends at the expanded-rect corner (2110, 3005); the step chord
        // crossing the bend CLIPS the corner — it enters the left face at
        // t ~= 0.633 and EXITS the bottom face at t ~= 0.663, before the
        // step ends — while its end lands OUTSIDE the rect. No overlap to
        // prevent, no clamp (the pre-CCD march landing is unchanged).
        let rect = Aabb { min_x: 2110, min_y: 2941, max_x: 2174, max_y: 3005 };
        assert_eq!(swept_clamp_entry((2072, 2950), (2132, 3033), &[rect]), None);
        // The same corner approached so the step ENDS inside the rect
        // (the footprint would overlap) DOES clamp.
        let t = swept_clamp_entry((2072, 2950), (2112, 2952), &[rect]).unwrap();
        assert!(t > 0.0 && t < 1.0);
    }

    // -- the arrival landing guard (the rest-on-patch corner pin) -----------------

    #[test]
    fn arrival_landing_guard_pins() {
        // The live-game rect: the footprint-inflated 32x32 patch at
        // (1285, 1532) against the mover's half-extents (16, 16).
        let rect = Aabb { min_x: 1253, min_y: 1500, max_x: 1317, max_y: 1564 };
        // The corner-start chord (THE bug): cur exactly on the expanded
        // rect's corner, the end strictly inside (the goal on the patch
        // center) — the landing holds at the touching start (t = 0).
        assert_eq!(
            arrival_landing((1253, 1500), (1285, 1532), &[rect]),
            (1253, 1500),
            "the corner-start arrival rests at the touching corner"
        );
        // A clear end is returned UNCHANGED (the guard is a no-op on the
        // clean arrivals — the march-to-destination pins are untouched).
        assert_eq!(arrival_landing((1200, 1400), (103, 0), &[rect]), (103, 0));
        // A forward-entry chord clamps at the ENTRY (the boundary touch),
        // not the start: (1200,1400) -> (1285,1532) enters through the
        // y-face at t = 100/132 — the landing (1264, 1500) sits on the
        // bottom face, clear of the rect interior.
        let p = arrival_landing((1200, 1400), (1285, 1532), &[rect]);
        assert_eq!(p.1, 1500, "the landing sits on the entry face: {:?}", p);
        assert!(p.0 >= 1253 && p.0 <= 1317, "the touch lies within the face span: {:?}", p);
        // A start already strictly inside (a re-resolved walk from
        // within): no backtracking — the start is returned unchanged.
        assert_eq!(arrival_landing((1285, 1532), (1300, 1540), &[rect]), (1285, 1532));
        // No rects: the end is returned unchanged.
        assert_eq!(arrival_landing((0, 0), (103, 103), &[]), (103, 103));
    }

    // -- isStatic gating -----------------------------------------------------------

    #[test]
    fn is_static_gates_static_participation_per_encounter() {
        // A static (no route) joins the blocked set / contact pairing only
        // while the encounter's isStatic condition holds; movers always join.
        let mut s = sized_mover("s", 4, 0, 0, 0, 2, 2);
        s.moving = false; // a static: no goal, no route
        s.contactable = true; // the encounter's isStatic holds for it
        let m = Mover { id: "m".into(), base: (0, 0), vel: (2, 0), half: (1, 1), areas: vec![], moving: true, contactable: true };
        let idle = Mover { id: "i".into(), base: (10, 0), vel: (0, 0), half: (1, 1), areas: vec![], moving: false, contactable: false };
        let movers = vec![s.clone(), m.clone(), idle.clone()];
        let blocking = occupancy_candidates(&movers, "m");
        assert_eq!(blocking.len(), 1, "the static blocks by default");
        assert_eq!(blocking[0].id, "s");
        // The gate off: the static is not contactable — the mover passes
        // through (no blocked cell, no contact pairing).
        let mut s_pass = s.clone();
        s_pass.contactable = false;
        let passing = occupancy_candidates(&[s_pass, m.clone(), idle.clone()], "m");
        assert!(passing.is_empty(), "the encounter passes through statics");
        // A mover (goal/route) joins regardless of the gate.
        let mv = Mover { id: "mv".into(), base: (2, 0), vel: (2, 0), half: (1, 1), areas: area::make_area(&[(1, -1), (3, -1), (3, 1), (1, 1)]).unwrap().pieces, moving: true, contactable: true };
        let movers2 = vec![mv.clone()];
        assert_eq!(occupancy_candidates(&movers2, "m").len(), 1);
        // Area-less entities never join (they collide with nothing).
        assert!(occupancy_candidates(&[idle], "m").is_empty());
    }
}
