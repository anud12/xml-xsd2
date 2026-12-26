//! Entity collision for the pathfinding extension — the §3b reference tick
//! pipeline (plans/collision-areas.md), the occupancy rasterization, and the
//! per-world contact tables.
//!
//! Per tick, in order:
//!   0. prune the contact table (bump: pair no longer overlaps; glide: normal
//!      separation > size + eps OR tangent separation >= size -> drop, record
//!      the glider's rejoin leg), reset slides;
//!   1. up to 4 passes over pairs in id order (skip both-frozen): create a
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

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};

use super::area::{self, Aabb, Poly};

/// Reserved name prefix for the collision areas registered on the entity
/// store (`set_entity_area`, `__collision:<index>`).
pub const AREA_PREFIX: &str = "__collision:";

/// Touching is not overlap: the interior-overlap tolerance (mirrors
/// `area::separated`'s 1e-9 band).
const EPS: f64 = 1e-9;

/// One participant of a collision world snapshot, as read from the entity
/// store for the `entities`-selected set.
#[derive(Debug, Clone)]
pub struct Mover {
    pub id: String,
    /// Live position (the entity's base cell coordinates).
    pub base: (f64, f64),
    /// Current walk direction (the route's next-step vector); zero when the
    /// entity is frozen or idle.
    pub vel: (f64, f64),
    /// Half-extents of the world-transformed area union (AABB span / 2).
    pub half: (f64, f64),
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
    pub side: i32,
}

/// Per-entity collision-walker state inside one world.
#[derive(Debug, Clone, Default)]
pub struct Walker {
    pub frozen: bool,
    pub hold: (f64, f64),
    /// The contact key that froze this entity (its CAUSE).
    pub cause: Option<(String, String)>,
    /// Mid-glide slide position (this tick only).
    pub slide: Option<(f64, f64)>,
    /// Last glided position — the rejoin leg's `from`.
    pub last_slide: Option<(f64, f64)>,
    /// The recomputed rejoin leg: (from, goal).
    pub rejoin: Option<((f64, f64), (f64, f64))>,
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

/// Narrow-phase overlap-test counter (the perf pin asserts it does not grow
/// with the number of out-of-world / far entities).
static NARROW_TESTS: AtomicU64 = AtomicU64::new(0);

pub fn narrow_tests() -> u64 {
    NARROW_TESTS.load(Ordering::SeqCst)
}

pub fn reset_narrow_tests() {
    NARROW_TESTS.store(0, Ordering::SeqCst);
}

pub fn world_table(key: &str) -> &'static Mutex<HashMap<String, WorldTable>> {
    &WORLD_TABLES
}

/// Look up (or default-initialize) the world table for a declaring instance.
pub fn with_table<T>(key: &str, f: impl FnOnce(&mut WorldTable) -> T) -> T {
    let mut tables = WORLD_TABLES.lock().unwrap();
    f(tables.entry(key.to_owned()).or_default())
}

pub fn clear_world_tables() {
    WORLD_TABLES.lock().unwrap().clear();
    reset_narrow_tests();
}

/// The cell square of cell (cx, cy): the unit square centred on the cell.
pub fn cell_poly(cx: i64, cy: i64) -> Option<Poly> {
    let x = cx as f64;
    let y = cy as f64;
    let pts = vec![
        (x - 0.5, y - 0.5),
        (x + 0.5, y - 0.5),
        (x + 0.5, y + 0.5),
        (x - 0.5, y + 0.5),
    ];
    Some(Poly {
        aabb: Aabb { min_x: x - 0.5, min_y: y - 0.5, max_x: x + 0.5, max_y: y + 0.5 },
        pts,
    })
}

/// Axis access on an (x, y) pair (0 = x, 1 = y).
fn axis(p: (f64, f64), i: usize) -> f64 {
    if i == 0 { p.0 } else { p.1 }
}

// ---------------------------------------------------------------------------
// The tick pipeline (§3b)
// ---------------------------------------------------------------------------

fn rendered(table: &WorldTable, movers: &HashMap<&str, &Mover>, id: &str) -> (f64, f64) {
    let m = movers.get(id).copied();
    match (table.walkers.get(id), m) {
        (Some(w), Some(m)) => w.slide.unwrap_or(if w.frozen { w.hold } else { m.base }),
        _ => m.map(|m| m.base).unwrap_or((0.0, 0.0)),
    }
}

fn vel_of(table: &WorldTable, m: &Mover) -> (f64, f64) {
    match table.walkers.get(&m.id) {
        Some(w) if w.frozen => (0.0, 0.0),
        _ => m.vel,
    }
}

/// Strict-interior rectangle overlap of two rendered positions, given the
/// summed half-extents on each axis.
fn rect_overlap(pa: (f64, f64), pb: (f64, f64), ha: (f64, f64), hb: (f64, f64)) -> bool {
    (ha.0 + hb.0 - (pb.0 - pa.0).abs()) > EPS && (ha.1 + hb.1 - (pb.1 - pa.1).abs()) > EPS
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
fn record_rejoin(table: &mut WorldTable, glider: &str, goal: (f64, f64)) {
    if let Some(w) = table.walkers.get_mut(glider) {
        if let Some(from) = w.last_slide {
            w.rejoin = Some((from, goal));
            w.rejoin_t = table.tick;
        }
    }
}

/// One tick of the §3b pipeline. `movers` are the current filter-selected
/// participants (any order; pairs resolve in id order); `goals` supplies each
/// entity's goal cell for the rejoin record. Returns the rendered position
/// map (slide -> frozen hold -> base) for the participants, plus the set of
/// JUST-RELEASED entities (their cause contact pruned this tick): the bridge
/// renders them at the frozen hold and skips their base step for that
/// advance (the resume starts on the NEXT tick).
pub fn tick(
    table: &mut WorldTable,
    movers: &[Mover],
    goals: &HashMap<String, (f64, f64)>,
) -> (HashMap<String, (f64, f64)>, HashSet<String>) {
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
    let size = |id: &str, ax: usize| -> f64 {
        by_id.get(id).map(|m| axis(m.half, ax)).unwrap_or(0.0)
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
            sep_n > size_n + EPS || sep_t >= size_t
        };
        if drop {
            if !c.bump {
                let goal = goals.get(&c.glider).copied().unwrap_or((0.0, 0.0));
                record_rejoin(table, &c.glider, goal);
            }
            drop_keys.push(k);
        }
    }
    for k in drop_keys {
        table.contacts.remove(&k);
    }

    // -- step 1: the passes (cap 4), pairs in id order -----------------------
    'passes: for _ in 0..4 {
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
                    // prunes on separation).
                    let cx = vx.0 * d.0 + vx.1 * d.1;
                    let cy = -(vy.0 * d.0 + vy.1 * d.1);
                    let x_closes = cx > EPS;
                    let y_closes = cy > EPS;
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
                        if s == 0.0 { 1 } else { s as i32 }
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
            let touching = axis(hp, c.normal) + c.side as f64 * size_n;
            if c.normal == 0 { slide.0 = touching; } else { slide.1 = touching; }
            let w = table.walkers.entry(c.glider.clone()).or_default();
            w.slide = Some(slide);
            w.last_slide = Some(slide);
        } else {
            let goal = goals.get(&c.glider).copied().unwrap_or((0.0, 0.0));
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

// ---------------------------------------------------------------------------
// Occupancy: broad-phase cull + narrow-phase overlap rasterization
// ---------------------------------------------------------------------------

/// The occupancy candidates for one mover: every other participant with a
/// registered area that is contactable for this encounter (movers always;
/// statics under the encounter's isStatic verdict — the verdict is carried
/// on each mover's `contactable`, so no separate flag is needed here).
pub fn occupancy_candidates(movers: &[Mover], self_id: &str) -> Vec<Mover> {
    movers
        .iter()
        .filter(|m| m.id != self_id && !m.areas.is_empty() && m.contactable)
        .cloned()
        .collect()
}

/// Narrow-phase rasterization: the cells of `region` (inclusive bbox) whose
/// unit square is overlapped (SAT, `areas_overlap`) by one of the occupants'
/// areas. Broad phase: an occupant whose area AABB misses the region box is
/// culled before any cell test — the cost scales with the selected, in-world
/// set, not with the store size (perf pin).
pub fn rasterize_blocked(
    occupants: &[Mover],
    region_min: (i64, i64),
    region_max: (i64, i64),
) -> HashSet<(i64, i64)> {
    let mut blocked: HashSet<(i64, i64)> = HashSet::new();
    let region = Aabb {
        min_x: region_min.0 as f64 - 0.5,
        min_y: region_min.1 as f64 - 0.5,
        max_x: region_max.0 as f64 + 0.5,
        max_y: region_max.1 as f64 + 0.5,
    };
    let cells: Vec<(i64, i64)> = {
        let mut v = Vec::new();
        for cy in region_min.1..=region_max.1 {
            for cx in region_min.0..=region_max.0 {
                v.push((cx, cy));
            }
        }
        v
    };
    'outer: for o in occupants {
        // Broad phase: the occupant's area AABBs vs the region box — a far
        // or out-of-world occupant is culled before any cell test.
        let mut near = false;
        for p in &o.areas {
            if p.aabb.overlaps(&region) {
                near = true;
                break;
            }
        }
        if !near {
            continue;
        }
        for &(cx, cy) in &cells {
            let cell = match cell_poly(cx, cy) {
                Some(c) => c,
                None => continue,
            };
            NARROW_TESTS.fetch_add(1, Ordering::SeqCst);
            if area::areas_overlap(&o.areas, std::slice::from_ref(&cell)) {
                blocked.insert((cx, cy));
            }
            if blocked.len() > 1 << 20 {
                break 'outer;
            }
        }
    }
    blocked
}

/// The traversable world: the union of every participant's areas (a cell is
/// traversable iff it lies inside one).
pub fn world_union(movers: &[Mover]) -> Vec<Vec<Poly>> {
    movers.iter().map(|m| m.areas.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 1x1-footprint mover (half-extents 0.5) at (x, y) with the given
    /// velocity; its area is the unit square centred on the base.
    fn mover(id: &str, x: f64, y: f64, vx: f64, vy: f64) -> Mover {
        let areas = area::make_area(&[
            (-0.5, -0.5),
            (0.5, -0.5),
            (0.5, 0.5),
            (-0.5, 0.5),
        ]).unwrap().translated(x, y);
        Mover { id: id.into(), base: (x, y), vel: (vx, vy), half: (0.5, 0.5), areas, moving: true, contactable: true }
    }

    /// A custom-extent mover (the area is the w×h rectangle centred on base).
    fn sized_mover(id: &str, x: f64, y: f64, vx: f64, vy: f64, w: f64, h: f64) -> Mover {
        let areas = area::make_area(&[
            (-w / 2.0, -h / 2.0),
            (w / 2.0, -h / 2.0),
            (w / 2.0, h / 2.0),
            (-w / 2.0, h / 2.0),
        ]).unwrap().translated(x, y);
        Mover { id: id.into(), base: (x, y), vel: (vx, vy), half: (w / 2.0, h / 2.0), areas, moving: true, contactable: true }
    }

    /// The bridge's per-tick driver: every NON-frozen mover's base advances
    /// by its velocity (a frozen entity's own advance withholds the step),
    /// then the tick pipeline runs.
    struct Scene {
        table: WorldTable,
        movers: Vec<Mover>,
        goals: HashMap<String, (f64, f64)>,
    }

    impl Scene {
        fn new(movers: Vec<Mover>) -> Scene {
            let goals: HashMap<String, (f64, f64)> =
                movers.iter().map(|m| (m.id.clone(), (m.base.0 + 4.0, m.base.1))).collect();
            Scene { table: WorldTable::default(), movers, goals }
        }

        fn step(&mut self) -> HashMap<String, (f64, f64)> {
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

    // -- rasterization -------------------------------------------------------

    #[test]
    fn rasterization_blocks_only_cells_overlapped_by_the_area() {
        // A 1x1 footprint at (2, 2) blocks exactly the cell whose unit square
        // it overlaps: touching neighbours are NOT blocked (interior overlap).
        let o = mover("o", 2.0, 2.0, 0.0, 0.0);
        let blocked = rasterize_blocked(&[o], (0, 0), (4, 4));
        assert_eq!(blocked.len(), 1);
        assert!(blocked.contains(&(2, 2)));
    }

    #[test]
    fn concave_area_pocket_cell_is_not_blocked() {
        // An L covering cells (0,0), (1,0), (0,1), (0,2): the pocket cell
        // (1,1) lies inside the L's AABB but outside the polygon.
        let l = area::make_area(&[
            (-0.5, -0.5),
            (1.5, -0.5),
            (1.5, 0.5),
            (0.5, 0.5),
            (0.5, 2.5),
            (-0.5, 2.5),
        ]).unwrap();
        let o = Mover { id: "l".into(), base: (0.0, 0.0), vel: (0.0, 0.0), half: (1.0, 1.5), areas: l.pieces, moving: false, contactable: false };
        let blocked = rasterize_blocked(&[o], (-1, -1), (2, 3));
        let mut want: HashSet<(i64, i64)> = HashSet::new();
        for c in [(0, 0), (1, 0), (0, 1), (0, 2)] {
            want.insert(c);
        }
        assert_eq!(blocked, want);
    }

    #[test]
    fn broad_phase_culls_far_occupants_and_pins_the_cost() {
        // The perf pin: the narrow-phase overlap-test count is invariant to
        // the number of out-of-region / far entities.
        crate::state::collision::reset_narrow_tests();
        let near = mover("near", 2.0, 0.0, 0.0, 0.0);
        let _ = rasterize_blocked(&[near.clone()], (0, 0), (4, 0));
        let alone = crate::state::collision::narrow_tests();
        crate::state::collision::reset_narrow_tests();
        let mut crowd = vec![near.clone()];
        for i in 0..50 {
            crowd.push(mover(&format!("far{}", i), 100.0 + (i as f64) * 3.0, 100.0, 0.0, 0.0));
        }
        let _ = rasterize_blocked(&crowd, (0, 0), (4, 0));
        let with_crowd = crate::state::collision::narrow_tests();
        assert_eq!(alone, with_crowd, "resolver cost must not grow with far entities");
        assert!(alone > 0, "the near occupant must still be rasterized");
    }

    // -- bump: wait and release ----------------------------------------------

    #[test]
    fn bump_pair_waits_and_releases_when_the_lane_clears() {
        // A ahead (vel 2), C behind faster (vel 2.5): C catches A, bumps (the
        // closer freezes), waits; once A's separation prunes the contact, C
        // releases and keeps walking.
        let mut scene = Scene::new(vec![
            mover("a", 0.0, 0.0, 2.0, 0.0),
            mover("c", -3.0, 0.0, 2.5, 0.0),
        ]);
        // t0..t3: the gap closes from 2.5 to touching (1.0) without overlap.
        for _ in 0..4 {
            let _ = scene.step();
            assert!(!scene.frozen("c"));
        }
        // t4: overlap begins (gap 0.5); C (the closer) bumps and freezes.
        let r = scene.step();
        assert!(scene.frozen("c"), "the closer bumps: {:?}", r);
        assert_eq!(scene.walker("c").unwrap().hold, (9.5, 0.0));
        // t5: A moves clear; the bump contact prunes and C releases.
        let _ = scene.step();
        assert!(!scene.frozen("c"), "cause-based release");
        // t6: C walks again.
        let r = scene.step();
        assert_eq!(r["c"].0, 12.0);
    }

    // -- head-on: the documented v1 deadlock ---------------------------------

    #[test]
    fn head_on_pair_holds_both_and_deadlocks() {
        // Perfectly 180°: no tangent => both close => both hold (frozen at
        // the overlap), the accepted v1 deadlock.
        let mut scene = Scene::new(vec![
            mover("a", 0.0, 0.0, 1.0, 0.0),
            mover("b", 2.5, 0.0, -1.0, 0.0),
        ]);
        let r = scene.step(); // t0: overlap at (1,0)/(1.5,0)
        assert!(scene.frozen("a") && scene.frozen("b"), "both hold: {:?}", r);
        // Further ticks change nothing: the pair is skipped (both frozen).
        for _ in 0..5 {
            let r = scene.step();
            assert_eq!(r["a"], (1.0, 0.0));
            assert_eq!(r["b"], (1.5, 0.0));
        }
    }

    // -- edge glide: the 120° reference geometry ------------------------------

    #[test]
    fn edge_glide_slides_clamped_holder_frozen_then_releases_and_rejoins() {
        // The 120° demo replica: A eastbound, B crossing down-left. At the
        // contact tick the resolver picks the face (normal = x): B glides
        // down A's right face with its normal coordinate clamped to touching
        // (no interpenetration tick); A holds, then resumes; B records its
        // rejoin leg (lastSlide -> goal).
        let mut scene = Scene::new(vec![
            sized_mover("a", -3.2, 0.0, 0.35, 0.0, 1.2, 1.2),
            sized_mover("b", 2.35, -2.6, -0.175, 0.303, 1.2, 1.2),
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
                // at least the touching distance.
                let sep = (r["b"].0 - r["a"].0).abs();
                if sep < 1.2 - 1e-6 {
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
        assert!(after["a"].0 > 0.0, "A resumed from where it stopped");
    }

    // -- the queue: cause-based release, one link per tick ---------------------

    #[test]
    fn queue_releases_one_link_per_tick() {
        // C queues behind A (bump); B glides across A (glide, A frozen).
        // When B slides free, A releases; C's contact with A prunes once A
        // moves clear and C releases — the queue propagates link by link.
        let mut scene = Scene::new(vec![
            mover("a", 0.0, 0.0, 1.0, 0.0),
            mover("b", 2.6, -1.5, 0.0, 1.0),
            mover("c", -3.0, 0.0, 1.5, 0.0),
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
        assert_eq!(r["c"].0, 6.0);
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
            sized_mover("a", -3.2, 0.0, 0.35, 0.0, 1.2, 1.2),
            sized_mover("b", 2.35, -2.6, -0.175, 0.303, 1.2, 1.2),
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
                // touching distance (the clamped slide), never overlapping.
                let sep = (r[g].0 - r[h].0).abs();
                if sep < 1.2 - 1e-6 {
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

    // -- isStatic gating -----------------------------------------------------------

    #[test]
    fn is_static_gates_static_participation_per_encounter() {
        // A static (no route) joins the blocked set / contact pairing only
        // while the encounter's isStatic condition holds; movers always join.
        let mut s = sized_mover("s", 2.0, 0.0, 0.0, 0.0, 1.0, 1.0);
        s.moving = false; // a static: no goal, no route
        s.contactable = true; // the encounter's isStatic holds for it
        let m = Mover { id: "m".into(), base: (0.0, 0.0), vel: (1.0, 0.0), half: (0.5, 0.5), areas: vec![], moving: true, contactable: true };
        let idle = Mover { id: "i".into(), base: (5.0, 0.0), vel: (0.0, 0.0), half: (0.5, 0.5), areas: vec![], moving: false, contactable: false };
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
        let mv = Mover { id: "mv".into(), base: (1.0, 0.0), vel: (1.0, 0.0), half: (0.5, 0.5), areas: area::make_area(&[(0.5, -0.5), (1.5, -0.5), (1.5, 0.5), (0.5, 0.5)]).unwrap().pieces, moving: true, contactable: true };
        let movers2 = vec![mv.clone()];
        assert_eq!(occupancy_candidates(&movers2, "m").len(), 1);
        // Area-less entities never join (they collide with nothing).
        assert!(occupancy_candidates(&[idle], "m").is_empty());
    }
}
