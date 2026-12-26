//! Visibility-graph planner for the pathfinding extension — the continuous
//! world's replacement for the cell lattice (plans/visibility-graph-spec.md,
//! decision 20).
//!
//! FIXED-POINT INTEGER MATH (decision 21): every geometry operation runs in
//! i64 integer units — positions, polyline waypoints, contact inputs. The
//! segment-visibility tests are exact integer cross products (i128 products,
//! exact while |coord| < ~3e9); the Dijkstra weights are integer square roots
//! of the squared distance (Q16-scaled, the same integer units as the arc
//! stepping); the world clamp is an integer segment projection; the
//! world-coverage clip (`segment_in_world`) compares REDUCED RATIONAL
//! interval bounds — its cross-product comparisons are exact while
//! |coord| <~ 1.2e9, the NARROWEST exactness scale in the module (the
//! `ratio_cmp` debug assert enforces a conservative bound inside it). There are NO floats inside the math
//! and NO epsilon nudges — integer touching is exact (the f64 EPS
//! intersection band is retired). The precision knob is the DECLARATION
//! scale: raw integer units; bigger play area / collision shapes ⇒ more
//! precision.
//!
//! Nodes are the obstacle polygon vertices (the LIVE static areas, world
//! translated, read at resolve time) plus the start and the goal; edges are
//! segment-visibility: a segment is blocked when a proper crossing with any
//! obstacle edge, when its midpoint lies strictly inside a piece (a segment
//! threading a polygon between two of its own corners), or when an endpoint
//! lies strictly inside a polygon. A start/goal INSIDE a polygon connects to
//! every vertex of the containing polygon (visible from within) in addition
//! to its ordinary visible nodes — so a goal inside a static footprint still
//! routes via the containing polygon's vertices and lands on the goal
//! (goal-overrides-occupancy). Weights are Euclidean (integer sqrt of the
//! squared distance, Q16-scaled); the search is a Dijkstra over a
//! (distance, node-index) heap — deterministic tie-breaks make the same
//! input produce the identical taut polyline. `start == goal` yields no step
//! (`[start]`); an empty world (or an unreachable goal) yields the EMPTY-vec
//! contract the walker treats as noop-with-clear.
//!
//! The walk WORLD is the union of the declared collision areas of the
//! `entities`-selected participants (decision 15): traversability is a
//! point-in-area test at the step position, never per cell. A next position
//! (or a goal) outside the world clamps to the NEAREST point of the world
//! union — the nearest boundary point over every area's edges (integer
//! segment projections, which cover the vertices; a rectangle world reduces
//! to the rectangle clamp), the minimum over areas, replacing the cell
//! `clamp_to_world`.
//!
//! WORLD-AWARE EDGES (the anti-flatten hardening): every planner EDGE —
//! start/goal leg OR obstacle-vertex leg — is usable only when the segment
//! is FULLY COVERED by the world union (`segment_in_world`, the exact
//! rational coverage test). A footprint-inflated obstacle near the world
//! edge therefore detours IN-WORLD instead of routing through its
//! out-of-world detour corners, which the per-tick clamp would flatten and
//! the walker would slide along the world edge over the obstacle. The
//! `clamp_to_world` stays as the per-tick SAFETY NET (the documented
//! transient corner clip / integer rounding) — the route no longer leaves
//! the world, so it stops flattening detours.
//!
//! Caching (decision 19): the visibility graph is keyed by the world
//! generation counter (`crate::state::collision::world_generation`) — entity
//! add/remove, area register/change and x/y writes on non-moving participants
//! bump it; a stale route force-re-resolves on the next advance (the walker
//! checks `RouteState::gen`). The isStatic verdict is per-mover, so the same
//! generation may serve different obstacle sets: a geometric fingerprint of
//! the obstacle vertices (plus the world bounding box AND the world's own
//! vertices — coverage depends on the world SHAPE, so the bbox alone is no
//! longer a sufficient world proxy) guards the cache against those shifts.
//!
//! The narrow-phase counters (`NARROW_TESTS`) track the resolver's
//! segment-vs-edge intersection tests AND the world-coverage clip's
//! per-edge tests (`clip_piece`); the broad phase culls obstacle groups
//! whose pieces all miss the world union's bounding box, so the resolver's
//! computation does not grow with out-of-world / far entities (perf pin).

use std::collections::BinaryHeap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};

use crate::js_executor::active_plans::Q16;
use crate::state::area::{self, Aabb, Poly};

// ---------------------------------------------------------------------------
// The narrow-phase counters (the perf pin's measurement)
// ---------------------------------------------------------------------------

static NARROW_TESTS: AtomicU64 = AtomicU64::new(0);

pub fn narrow_tests() -> u64 {
    NARROW_TESTS.load(Ordering::SeqCst)
}

pub fn reset_narrow_tests() {
    NARROW_TESTS.store(0, Ordering::SeqCst);
}

// ---------------------------------------------------------------------------
// Integer math helpers (decision 21)
// ---------------------------------------------------------------------------

/// Truncating integer square root of `n` (Newton iteration, no floats):
/// the largest `r` with `r*r <= n` (a perfect square is EXACT). i128 domain:
/// the squared-distance weights are Q16-scaled, so the argument runs to
/// ~1.5e29 for the |coord| < 3e9 declaration scale.
fn isqrt(n: i128) -> i128 {
    if n <= 0 {
        return 0;
    }
    let mut x = n;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

/// Rounding integer square root: the nearest integer to sqrt(n) (half away
/// from zero). Perfect squares are exact. The round-up test is exact
/// integer algebra: sqrt(n) >= r + 1/2 <=> n >= r*r + r + 1/4, and with
/// integer n that is <=> 4*(n - r*r) >= 4*r + 1.
fn isqrt_round(n: i128) -> i128 {
    if n <= 0 {
        return 0;
    }
    let r = isqrt(n);
    if 4 * (n - r * r) >= 4 * r + 1 { r + 1 } else { r }
}

/// Rounded division `n / d` (d > 0), half away from zero — the integer
/// convention for converting an exact rational position/point to an integer
/// unit (the written positions and clamped boundary points).
fn round_div(n: i128, d: i128) -> i64 {
    debug_assert!(d > 0);
    let q = n / d;
    let r = n - q * d;
    if 2 * r >= d { (q + 1) as i64 } else if 2 * r <= -d { (q - 1) as i64 } else { q as i64 }
}

/// The segment length in Q16 arc units: round(sqrt(dx^2 + dy^2) * 65536),
/// the exact integer square root of the Q16-scaled squared distance
/// (i128; exact for the |coord| < 3e9 declaration scale).
fn segment_arc_q16(dx: i64, dy: i64) -> i64 {
    let d2 = (dx as i128) * (dx as i128) + (dy as i128) * (dy as i128);
    isqrt_round(d2 * (Q16 as i128) * (Q16 as i128)) as i64
}

// ---------------------------------------------------------------------------
// The cached visibility graph (keyed by world generation + geometry)
// ---------------------------------------------------------------------------

/// The visibility graph over one obstacle set: the nodes are the obstacle
/// polygon vertices in a deterministic order (obstacle group order, piece
/// order, vertex order); the adjacency is the segment-visibility graph.
#[derive(Debug, Clone)]
pub struct VgGraph {
    /// The world generation the graph was built at.
    pub generation: u64,
    /// The obstacle vertex nodes (the start/goal are appended per resolve).
    pub nodes: Vec<(i64, i64)>,
    /// Visibility adjacency: `adj[i]` lists the nodes visible from `i`.
    pub adj: Vec<Vec<usize>>,
    /// The cache fingerprint: the obstacle vertex list, the world union's
    /// bounding-box corners (the broad phase culls against it) and the
    /// world's own vertices in deterministic group/piece/vertex order —
    /// edge coverage depends on the world SHAPE, so a world-shape change
    /// invalidates the cached graph (the bbox alone is no longer a
    /// sufficient world proxy).
    fingerprint: Vec<(i64, i64)>,
}

static VG_CACHE: LazyLock<Mutex<Option<VgGraph>>> = LazyLock::new(|| Mutex::new(None));

/// Drop the cached graph (the generation guard alone also invalidates it;
/// this keeps test isolation tight).
pub fn clear_vg_cache() {
    *VG_CACHE.lock().unwrap() = None;
}

fn world_bbox(world: &[Vec<Poly>]) -> Option<Aabb> {
    let mut out: Option<Aabb> = None;
    for group in world {
        for piece in group {
            out = Some(match out {
                None => piece.aabb,
                Some(acc) => Aabb {
                    min_x: acc.min_x.min(piece.aabb.min_x),
                    min_y: acc.min_y.min(piece.aabb.min_y),
                    max_x: acc.max_x.max(piece.aabb.max_x),
                    max_y: acc.max_y.max(piece.aabb.max_y),
                },
            });
        }
    }
    out
}

/// Build the visibility graph over the obstacle set (deterministic node
/// order) or reuse the cached graph when the world generation AND the
/// fingerprint (obstacle vertices + world bbox) both match. Obstacle groups
/// whose pieces all miss the world union's bounding box are culled — the
/// broad phase of the perf pin.
fn graph_for(obstacles: &[Vec<Poly>], world: &[Vec<Poly>], generation: u64) -> VgGraph {
    let mut fingerprint: Vec<(i64, i64)> = obstacles
        .iter()
        .flat_map(|group| group.iter())
        .flat_map(|piece| piece.pts.iter().copied())
        .collect();
    if let Some(bbox) = world_bbox(world) {
        fingerprint.push((bbox.min_x, bbox.min_y));
        fingerprint.push((bbox.max_x, bbox.max_y));
    }
    // The world SHAPE (every vertex, deterministic group/piece/vertex
    // order): edge coverage is a shape test, not a bbox test.
    for group in world {
        for piece in group {
            fingerprint.extend(piece.pts.iter().copied());
        }
    }
    if let Some(cached) = VG_CACHE.lock().unwrap().as_ref() {
        if cached.generation == generation && cached.fingerprint == fingerprint {
            return cached.clone();
        }
    }
    let world_aabb = world_bbox(world);
    let kept: Vec<&Vec<Poly>> = obstacles
        .iter()
        .filter(|group| {
            world_aabb.as_ref().map_or(true, |bbox| {
                group.iter().any(|piece| piece.aabb.overlaps(bbox))
            })
        })
        .collect();
    let mut nodes: Vec<(i64, i64)> = Vec::new();
    for group in &kept {
        for piece in *group {
            nodes.extend(piece.pts.iter().copied());
        }
    }
    let kept: Vec<Vec<Poly>> = kept.into_iter().cloned().collect();
    let n = nodes.len();
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for i in 0..n {
        for j in i + 1..n {
            // The edge is world-aware: visible AND fully covered by the
            // world union (an out-of-world detour leg is unusable).
            if segment_visible(nodes[i], nodes[j], &kept)
                && segment_in_world(world, nodes[i], nodes[j])
            {
                adj[i].push(j);
                adj[j].push(i);
            }
        }
    }
    let graph = VgGraph { generation, nodes, adj, fingerprint };
    *VG_CACHE.lock().unwrap() = Some(graph.clone());
    graph
}

// ---------------------------------------------------------------------------
// Segment visibility (exact integer cross products)
// ---------------------------------------------------------------------------

/// The cross product (b - a) x (c - a) in i128 — EXACT (no tolerance band:
/// integer touching is exact; the f64 EPS intersection band is retired).
fn cross(ax: i64, ay: i64, bx: i64, by: i64) -> i128 {
    (ax as i128) * (by as i128) - (ay as i128) * (bx as i128)
}

/// Proper segment-segment crossing: the four orientation tests strictly
/// straddle on both segments. Touching at a shared endpoint or grazing along
/// an edge does NOT count — a taut path may run along an obstacle boundary.
/// EXACT integer orientation (cross != 0 straddles; no EPS).
fn segments_properly_cross(p1: (i64, i64), p2: (i64, i64), a: (i64, i64), b: (i64, i64)) -> bool {
    let d1 = cross(b.0 - a.0, b.1 - a.1, p1.0 - a.0, p1.1 - a.1);
    let d2 = cross(b.0 - a.0, b.1 - a.1, p2.0 - a.0, p2.1 - a.1);
    let d3 = cross(p2.0 - p1.0, p2.1 - p1.1, a.0 - p1.0, a.1 - p1.1);
    let d4 = cross(p2.0 - p1.0, p2.1 - p1.1, b.0 - p1.0, b.1 - p1.1);
    ((d1 > 0 && d2 < 0) || (d1 < 0 && d2 > 0))
        && ((d3 > 0 && d4 < 0) || (d3 < 0 && d4 > 0))
}

/// Strict-interior test for a CCW convex polygon (on-edge is OUTSIDE): a
/// vertex on its own piece's boundary is not inside it, so obstacle-vertex
/// edges survive. EXACT integer orientation (cross > 0; no EPS).
fn strict_interior(poly: &Poly, x: i64, y: i64) -> bool {
    let n = poly.pts.len();
    for i in 0..n {
        let a = poly.pts[i];
        let b = poly.pts[(i + 1) % n];
        if cross(b.0 - a.0, b.1 - a.1, x - a.0, y - a.1) <= 0 {
            return false;
        }
    }
    true
}

/// The strict-interior test for the DOUBLED midpoint (p1 + p2): the sign of
/// cross(b - a, mid - a) equals the sign of cross(b - a, (p1 + p2) - 2a)
/// (the second argument scaled by 2 — exact integer, no halving).
fn strict_interior_mid(poly: &Poly, mx: i64, my: i64) -> bool {
    let n = poly.pts.len();
    for i in 0..n {
        let a = poly.pts[i];
        let b = poly.pts[(i + 1) % n];
        if cross(b.0 - a.0, b.1 - a.1, mx - 2 * a.0, my - 2 * a.1) <= 0 {
            return false;
        }
    }
    true
}

/// A point strictly inside one of the obstacle pieces.
fn strictly_inside(p: (i64, i64), obstacles: &[Vec<Poly>]) -> bool {
    for group in obstacles {
        for piece in group {
            if piece.aabb.contains_point(p.0, p.1) && strict_interior(piece, p.0, p.1) {
                return true;
            }
        }
    }
    false
}

/// Segment visibility between two nodes: no endpoint strictly inside a
/// polygon, no proper crossing with an obstacle edge, and the midpoint not
/// strictly inside a piece (a segment threading a polygon between two of its
/// own corners is blocked). The inside-START/GOAL case is handled by the
/// caller: a start/goal inside a polygon connects to the containing
/// polygon's vertices unconditionally (visible from within).
fn segment_visible(p1: (i64, i64), p2: (i64, i64), obstacles: &[Vec<Poly>]) -> bool {
    if strictly_inside(p1, obstacles) || strictly_inside(p2, obstacles) {
        return false;
    }
    let (mx, my) = (p1.0 + p2.0, p1.1 + p2.1); // the DOUBLED midpoint
    let seg = segment_aabb(p1, p2);
    for group in obstacles {
        for piece in group {
            // Broad phase: the piece AABB vs the segment box.
            if !piece.aabb.overlaps(&seg) {
                continue;
            }
            // The midpoint probe: the rounded midpoint (within 0.5 of the
            // exact midpoint) inside the piece AABB expanded by 1 admits the
            // exact doubled-midpoint interior test.
            let bx = round_div(mx as i128, 2);
            let by = round_div(my as i128, 2);
            if bx >= piece.aabb.min_x - 1 && bx <= piece.aabb.max_x + 1
                && by >= piece.aabb.min_y - 1 && by <= piece.aabb.max_y + 1
                && strict_interior_mid(piece, mx, my)
            {
                return false;
            }
            let n = piece.pts.len();
            for i in 0..n {
                NARROW_TESTS.fetch_add(1, Ordering::SeqCst);
                let a = piece.pts[i];
                let b = piece.pts[(i + 1) % n];
                if segments_properly_cross(p1, p2, a, b) {
                    return false;
                }
            }
        }
    }
    true
}

fn segment_aabb(p1: (i64, i64), p2: (i64, i64)) -> Aabb {
    Aabb {
        min_x: p1.0.min(p2.0),
        min_y: p1.1.min(p2.1),
        max_x: p1.0.max(p2.0),
        max_y: p1.1.max(p2.1),
    }
}

// ---------------------------------------------------------------------------
// World coverage of a segment (exact rational Cyrus-Beck, decision 21)
// ---------------------------------------------------------------------------

/// The gcd of two i128 magnitudes.
fn gcd_i128(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

/// A REDUCED rational t-bound `(num, den)` with `den > 0` — the Cyrus-Beck
/// interval bound. The gcd reduction keeps the cross-interval comparison
/// products (`a*d` vs `c*b`) as small as possible. SCALE BOUND: at the
/// declared |coord| < C scale the UNREDUCED numerators and denominators
/// run to 8C^2 (an edge vector crossed with a segment vector, both
/// components <= 2C), so the `ratio_cmp` products run to 64C^4 — exact
/// while 64C^4 < 2^127, i.e. |coord| <~ 1.2e9: NARROWER than the
/// single-cross tests' ~3e9 scale (the `ratio_cmp` debug assert pins the
/// bound). The Ecocide declaration scale (a 10000-unit world) leaves
/// ~20 orders of product headroom (~5 orders of coordinate headroom).
fn rational(num: i128, den: i128) -> (i128, i128) {
    debug_assert!(den > 0);
    if num == 0 {
        return (0, 1);
    }
    let g = gcd_i128(num, den);
    (num / g, den / g)
}

/// Exact rational comparison `a` vs `b` (denominators > 0): the cross
/// products `a.num * b.den` vs `b.num * a.den` in i128 (no floats, no
/// epsilons — integer touching is exact). The debug assert enforces a
/// CONSERVATIVE 2^63 operand bound (|coord| <= 2^30), tighter than the
/// ~1.2e9 exactness scale of `rational` above, so the products (<= 2^126)
/// always fit i128 and the `wrapping_mul` never wraps in practice; the
/// assert fires before the true ~1.2e9 wrap point.
fn ratio_cmp(a: (i128, i128), b: (i128, i128)) -> std::cmp::Ordering {
    debug_assert!(
        a.0.unsigned_abs() <= (1i128 as u128) << 63
            && b.1.unsigned_abs() <= (1i128 as u128) << 63
            && b.0.unsigned_abs() <= (1i128 as u128) << 63
            && a.1.unsigned_abs() <= (1i128 as u128) << 63,
        "rational comparison operand exceeds the conservative 2^63 bound (declaration scale beyond ~1.07e9)"
    );
    let lhs = (a.0 as i128).wrapping_mul(b.1 as i128);
    let rhs = (b.0 as i128).wrapping_mul(a.1 as i128);
    lhs.cmp(&rhs)
}

/// `a <= b` for reduced rationals.
fn ratio_le(a: (i128, i128), b: (i128, i128)) -> bool {
    ratio_cmp(a, b) != std::cmp::Ordering::Greater
}

/// `a >= b` for reduced rationals.
fn ratio_ge(a: (i128, i128), b: (i128, i128)) -> bool {
    ratio_cmp(a, b) != std::cmp::Ordering::Less
}

/// The parameter interval [lo, hi] subset of [0, 1] that ONE convex CCW
/// piece covers along the segment p1 -> p2 — the exact rational Cyrus-Beck
/// clip. For each CCW edge (a, b) the inside test is
/// `cross(b - a, p1 + t*d - a) >= 0`, i.e. `c0 + t*c1 >= 0` with
/// `c0 = cross(b - a, p1 - a)` and `c1 = cross(b - a, d)` (i128, exact).
/// `c1 == 0`: `c0 < 0` misses the piece entirely, else the edge imposes no
/// constraint. `c1 > 0` raises the lower bound (`t >= -c0/c1`); `c1 < 0`
/// lowers the upper bound (`t <= -c0/c1`). The bounds are reduced rationals
/// (see `rational`); the interval is dropped when `lo > hi`.
fn clip_piece(piece: &Poly, p1: (i64, i64), p2: (i64, i64)) -> Option<((i128, i128), (i128, i128))> {
    let (dx, dy) = ((p2.0 - p1.0) as i128, (p2.1 - p1.1) as i128);
    let mut lo = (0i128, 1i128);
    let mut hi = (1i128, 1i128);
    let n = piece.pts.len();
    for i in 0..n {
        NARROW_TESTS.fetch_add(1, Ordering::SeqCst);
        let a = piece.pts[i];
        let b = piece.pts[(i + 1) % n];
        let (ex, ey) = ((b.0 - a.0) as i128, (b.1 - a.1) as i128);
        let c0 = ex * ((p1.1 - a.1) as i128) - ey * ((p1.0 - a.0) as i128);
        let c1 = ex * dy - ey * dx;
        if c1 == 0 {
            if c0 < 0 {
                // Parallel and outside the edge half-plane: the piece misses
                // the segment entirely.
                return None;
            }
            // Parallel and inside (or on the edge line): no constraint.
        } else if c1 > 0 {
            let cand = rational(-c0, c1);
            if ratio_cmp(cand, lo) == std::cmp::Ordering::Greater {
                lo = cand;
            }
        } else {
            // c1 < 0: t <= -c0/c1 == c0/(-c1) (den > 0).
            let cand = rational(c0, -c1);
            if ratio_cmp(cand, hi) == std::cmp::Ordering::Less {
                hi = cand;
            }
        }
        if ratio_cmp(lo, hi) == std::cmp::Ordering::Greater {
            return None;
        }
    }
    Some((lo, hi))
}

/// EXACT world-coverage test for a planner edge (decision 15 hardening):
/// the segment p1 -> p2 is usable when the per-piece Cyrus-Beck intervals
/// (above) merge — TOUCHING intervals merge (a point-gap is covered) — into
/// a SINGLE span reaching [0, 1]. An out-of-world stretch of the segment
/// leaves a gap, so a detour leg the world does not fully cover is
/// UNUSABLE: the out-of-world detour corners of a footprint-inflated
/// obstacle near the world edge become unreachable and the route detours
/// in-world; `clamp_to_world` stays the per-tick safety net.
///
/// Degenerate `p1 == p2` reduces to `world_contains`. No floats, no
/// epsilons: the bounds are reduced rationals in i128 (see `rational`).
pub fn segment_in_world(world: &[Vec<Poly>], p1: (i64, i64), p2: (i64, i64)) -> bool {
    if p1 == p2 {
        return world_contains(world, p1.0, p1.1);
    }
    let seg = segment_aabb(p1, p2);
    let mut ivs: Vec<((i128, i128), (i128, i128))> = Vec::new();
    for group in world {
        for piece in group {
            // Broad phase: the piece AABB vs the segment box.
            if !piece.aabb.overlaps(&seg) {
                continue;
            }
            if let Some(iv) = clip_piece(piece, p1, p2) {
                ivs.push(iv);
            }
        }
    }
    if ivs.is_empty() {
        return false;
    }
    ivs.sort_by(|a, b| ratio_cmp(a.0, b.0));
    let zero = (0i128, 1i128);
    let one = (1i128, 1i128);
    let mut run = ivs[0];
    for (lo, hi) in ivs.iter().skip(1) {
        if ratio_cmp(*lo, run.1) != std::cmp::Ordering::Greater {
            // Touching or overlapping: merge (a point-gap is covered).
            if ratio_cmp(*hi, run.1) == std::cmp::Ordering::Greater {
                run.1 = *hi;
            }
        } else {
            // A gap: the running span cannot reach [0, 1] past it unless it
            // already did — a gap INSIDE the span means the segment leaves
            // the world and the coverage restarts here.
            if ratio_le(run.0, zero) && ratio_ge(run.1, one) {
                return true;
            }
            run = (*lo, *hi);
        }
    }
    ratio_le(run.0, zero) && ratio_ge(run.1, one)
}

// ---------------------------------------------------------------------------
// World traversability + clamping (integer segment projection)
// ---------------------------------------------------------------------------

/// Point-in-area at the step position: the point lies inside the world union
/// when one of the world areas' pieces contains it (broad phase: the piece
/// AABB; the narrow-phase piece test is counted by `NARROW_TESTS`).
pub fn world_contains(world: &[Vec<Poly>], x: i64, y: i64) -> bool {
    for group in world {
        for piece in group {
            if !piece.aabb.contains_point(x, y) {
                continue;
            }
            NARROW_TESTS.fetch_add(1, Ordering::SeqCst);
            if area::piece_contains(piece, x, y) {
                return true;
            }
        }
    }
    false
}

/// The nearest point of the world union to `p` (the old cell
/// `clamp_to_world`): an in-world point is itself; an out-of-world point
/// clamps to the NEAREST boundary point over every area's edges (INTEGER
/// segment projections — which cover the vertices; a rectangle world reduces
/// to the rectangle clamp), the minimum over areas with a deterministic
/// (group, piece, edge) order (ties keep the first found). The projected
/// point rounds to the nearest integer unit (round_div, half away from zero).
/// None when the world is empty.
pub fn clamp_to_world(world: &[Vec<Poly>], p: (i64, i64)) -> Option<(i64, i64)> {
    if world_contains(world, p.0, p.1) {
        return Some(p);
    }
    let mut best: Option<((i64, i64), i128)> = None;
    for group in world {
        for piece in group {
            let n = piece.pts.len();
            for i in 0..n {
                let a = piece.pts[i];
                let b = piece.pts[(i + 1) % n];
                let (ex, ey) = (b.0 - a.0, b.1 - a.1);
                let len2 = (ex as i128) * (ex as i128) + (ey as i128) * (ey as i128);
                if len2 <= 0 {
                    continue;
                }
                // The projection parameter, clamped to the edge exactly:
                // t_num = (p - a) . e; t <= 0 -> a; t >= 1 -> b; else the
                // interior projection, rounded to the integer unit.
                let t_num = ((p.0 - a.0) as i128) * (ex as i128)
                    + ((p.1 - a.1) as i128) * (ey as i128);
                let q = if t_num <= 0 {
                    a
                } else if t_num >= len2 {
                    b
                } else {
                    (
                        a.0 + round_div(t_num * (ex as i128), len2),
                        a.1 + round_div(t_num * (ey as i128), len2),
                    )
                };
                let d2 = ((q.0 - p.0) as i128) * ((q.0 - p.0) as i128)
                    + ((q.1 - p.1) as i128) * ((q.1 - p.1) as i128);
                if best.as_ref().map_or(true, |(_, bd)| d2 < *bd) {
                    best = Some((q, d2));
                }
            }
        }
    }
    best.map(|(q, _)| q)
}

// ---------------------------------------------------------------------------
// The resolver
// ---------------------------------------------------------------------------

/// Resolve the taut polyline from `start` to `goal` (both clamped into the
/// world union; an out-of-world goal walks to the nearest in-world point).
/// `obstacles` are the live static obstacle areas (world translated);
/// `world` is the union of every participant's areas (traversability).
///
/// Returns the waypoint polyline INCLUDING start and goal (`start == goal`
/// yields `[start]` — no step), or an EMPTY vec when the world walls the
/// start/goal off entirely or the goal is unreachable (the walker's
/// noop-with-clear contract).
pub fn resolve_route(
    start: (i64, i64),
    goal: (i64, i64),
    obstacles: &[Vec<Poly>],
    world: &[Vec<Poly>],
) -> Vec<(i64, i64)> {
    let start = match clamp_to_world(world, start) {
        Some(s) => s,
        None => return Vec::new(),
    };
    let goal = match clamp_to_world(world, goal) {
        Some(g) => g,
        None => return Vec::new(),
    };
    if start == goal {
        return vec![start];
    }
    let generation = crate::state::world_generation();
    let graph = graph_for(obstacles, world, generation);

    // The search nodes: 0 = start, 1 = goal, then the obstacle vertices.
    let mut nodes: Vec<(i64, i64)> = Vec::with_capacity(graph.nodes.len() + 2);
    nodes.push(start);
    nodes.push(goal);
    nodes.extend(graph.nodes.iter().copied());
    let offset = 2; // the graph's vertex i is search node offset + i

    // The kept obstacle groups' vertex index bases (the same kept/cull walk
    // as graph_for: a group is kept when any piece overlaps the world bbox,
    // and ALL of its pieces then contribute vertices).
    let world_aabb = world_bbox(world);
    let kept = |group: &Vec<Poly>| -> bool {
        world_aabb.as_ref().map_or(true, |bbox| group.iter().any(|piece| piece.aabb.overlaps(bbox)))
    };

    // A start/goal INSIDE a polygon: its containing polygons' vertices are
    // always visible (visible from within).
    let inside_vertices = |node: usize| -> Vec<usize> {
        let p = nodes[node];
        let mut out = Vec::new();
        let mut cursor = offset;
        for group in obstacles {
            if !kept(group) {
                continue;
            }
            for piece in group {
                if piece.aabb.contains_point(p.0, p.1) && strict_interior(piece, p.0, p.1) {
                    for k in 0..piece.pts.len() {
                        out.push(cursor + k);
                    }
                }
                cursor += piece.pts.len();
            }
        }
        out
    };

    let visible = |a: usize, b: usize| -> bool {
        if a < offset || b < offset {
            // A start/goal endpoint: the containing polygon's vertices are
            // visible from within; everything else needs segment visibility.
            // EVERY non-cached leg is world-aware (decision 15 hardening):
            // the segment must be fully covered by the world union, so an
            // out-of-world leg (e.g. a detour corner below the world edge)
            // is unusable and the route detours in-world.
            let inside_leg = (a < offset && inside_vertices(a).contains(&b))
                || (b < offset && inside_vertices(b).contains(&a));
            if inside_leg {
                return segment_in_world(world, nodes[a], nodes[b]);
            }
            return segment_visible(nodes[a], nodes[b], obstacles)
                && segment_in_world(world, nodes[a], nodes[b]);
        }
        // Both obstacle vertices: the cached graph adjacency (symmetric);
        // the world-coverage check is inherited from the graph build.
        graph.adj[a - offset].contains(&(b - offset))
    };

    // Dijkstra over (distance, node index) — deterministic tie-breaks. The
    // weights are the integer square roots of the squared distances,
    // Q16-scaled (the same integer units as the arc stepping).
    let n = nodes.len();
    let mut dist: Vec<i128> = vec![i128::MAX; n];
    let mut pred: Vec<Option<usize>> = vec![None; n];
    dist[0] = 0;
    let mut heap: BinaryHeap<std::cmp::Reverse<(i128, usize)>> = BinaryHeap::new();
    heap.push(std::cmp::Reverse((0, 0)));
    let mut closed = vec![false; n];
    while let Some(std::cmp::Reverse((d, u))) = heap.pop() {
        if closed[u] || d > dist[u] {
            continue;
        }
        closed[u] = true;
        if u == 1 {
            break;
        }
        for v in 0..n {
            if v == u || closed[v] || !visible(u, v) {
                continue;
            }
            let dx = (nodes[v].0 - nodes[u].0) as i128;
            let dy = (nodes[v].1 - nodes[u].1) as i128;
            let d2 = dx * dx + dy * dy;
            let w = isqrt(d2 * (Q16 as i128) * (Q16 as i128));
            let nd = d + w;
            if nd < dist[v] {
                dist[v] = nd;
                pred[v] = Some(u);
                heap.push(std::cmp::Reverse((nd, v)));
            }
        }
    }
    if dist[1] == i128::MAX {
        return Vec::new();
    }
    // Reconstruct goal <- ... <- start, then reverse.
    let mut path = vec![1];
    let mut cursor = 1;
    while cursor != 0 {
        cursor = match pred[cursor] {
            Some(p) => p,
            None => return Vec::new(),
        };
        path.push(cursor);
    }
    path.reverse();
    path.iter().map(|&i| nodes[i]).collect()
}

/// Total polyline arc length in Q16 arc units (each segment contributes its
/// world-unit length scaled and ROUNDED to Q16 — the walker's convention;
/// the exact integer square root of the Q16-scaled squared distance).
pub fn polyline_arc_q16(polyline: &[(i64, i64)]) -> i64 {
    let mut total = 0i64;
    for pair in polyline.windows(2) {
        let (dx, dy) = (pair[1].0 - pair[0].0, pair[1].1 - pair[0].1);
        total = total.wrapping_add(segment_arc_q16(dx, dy));
    }
    total
}

/// Position along a resolved polyline at `progress` Q16 arc units, as an
/// i64 INTEGER-unit position (decision 21): each axis offsets from the
/// segment start by `delta * t / len` (one i128 division, ROUNDED half away
/// from zero — the written positions are integer units; the sub-unit residue
/// stays pooled in `progress`). Landings on every waypoint (and on the final
/// target) are exact: `t >= len` returns the segment end, `t <= 0` the
/// segment start.
pub fn position_at(polyline: &[(i64, i64)], progress: i64) -> (i64, i64) {
    match polyline.len() {
        0 => (0, 0),
        1 => polyline[0],
        _ => {
            let mut cum = 0i64;
            for i in 0..polyline.len() - 1 {
                let (dx, dy) = (polyline[i + 1].0 - polyline[i].0, polyline[i + 1].1 - polyline[i].1);
                let len = segment_arc_q16(dx, dy);
                if progress <= cum.wrapping_add(len) || i + 2 == polyline.len() {
                    let t = (progress - cum).max(0).min(len);
                    if t >= len {
                        return polyline[i + 1];
                    }
                    if t <= 0 {
                        return polyline[i];
                    }
                    return (
                        polyline[i].0 + round_div((dx as i128) * (t as i128), len as i128),
                        polyline[i].1 + round_div((dy as i128) * (t as i128), len as i128),
                    );
                }
                cum = cum.wrapping_add(len);
            }
            *polyline.last().unwrap()
        }
    }
}

/// The route's next-step vector (the walk direction for contact face picks):
/// the delta from the live position to the polyline waypoint the arc progress
/// is heading for. Zero-length or exhausted routes give the zero vector.
pub fn route_next_delta(polyline: &[(i64, i64)], progress: i64, base: (i64, i64)) -> (i64, i64) {
    if polyline.len() < 2 {
        return (0, 0);
    }
    let mut cum = 0i64;
    for i in 0..polyline.len() - 1 {
        let (dx, dy) = (polyline[i + 1].0 - polyline[i].0, polyline[i + 1].1 - polyline[i].1);
        let len = segment_arc_q16(dx, dy);
        if progress < cum.wrapping_add(len) || i + 2 == polyline.len() {
            let next = polyline[(i + 1).min(polyline.len() - 1)];
            return (next.0 - base.0, next.1 - base.1);
        }
        cum = cum.wrapping_add(len);
    }
    (0, 0)
}

// ---------------------------------------------------------------------------
// Pins
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// A rectangular world area covering [min_x..max_x] x [min_y..max_y].
    fn world_rect(min_x: i64, min_y: i64, max_x: i64, max_y: i64) -> Vec<Vec<Poly>> {
        vec![area::make_area(&[
            (min_x, min_y),
            (max_x, min_y),
            (max_x, max_y),
            (min_x, max_y),
        ]).unwrap().pieces]
    }

    /// One obstacle rectangle centred at (cx, cy) with half-extents.
    fn rect_obstacle(cx: i64, cy: i64, hw: i64, hh: i64) -> Vec<Vec<Poly>> {
        vec![area::make_area(&[
            (cx - hw, cy - hh),
            (cx + hw, cy - hh),
            (cx + hw, cy + hh),
            (cx - hw, cy + hh),
        ]).unwrap().pieces]
    }

    fn leaked(areas: Vec<Vec<Poly>>) -> &'static [Vec<Poly>] {
        Box::leak(areas.into_boxed_slice())
    }

    fn assert_path(path: &[(i64, i64)], expected: &[(i64, i64)]) {
        assert_eq!(path, expected, "waypoint list (EXACT integer equality)");
    }

    #[test]
    fn taut_path_bends_at_rectangle_corners() {
        let _guard = crate::state::test_lock();
        // The straight lane (-2,0) -> (4,0) is walled by the rectangle
        // x 0..2, y -1..1: the taut path bends at the CORNER vertices — the
        // bottom pair wins the symmetric tie on node-index order (lower
        // indices settle first).
        let world = leaked(world_rect(-10, -10, 10, 10));
        let obs = leaked(rect_obstacle(1, 0, 1, 1));
        let route = resolve_route((-2, 0), (4, 0), obs, world);
        assert_path(
            &route,
            &[(-2, 0), (0, -1), (2, -1), (4, 0)],
        );
    }

    #[test]
    fn shortest_among_offset_rectangles_matches_the_known_optimum() {
        let _guard = crate::state::test_lock();
        // Wall A: x 0..1, y -5..3 (asymmetric); wall B: x 4..5, y -2..2.
        // The optimum threads the gap under A and over B's top edge:
        // (-2,0) -> (0,3) -> (1,3) -> (5,2) -> (7,0)  (the (1,3) -> (4,2)
        // -> (5,2) chain is longer; the top route around A is much longer).
        let world = leaked(world_rect(-10, -10, 10, 10));
        let a = area::make_area(&[(0, -5), (1, -5), (1, 3), (0, 3)]).unwrap();
        let b = area::make_area(&[(4, -2), (5, -2), (5, 2), (4, 2)]).unwrap();
        let obs = leaked(vec![a.pieces, b.pieces]);
        let route = resolve_route((-2, 0), (7, 0), obs, world);
        assert_path(
            &route,
            &[(-2, 0), (0, 3), (1, 3), (5, 2), (7, 0)],
        );
    }

    #[test]
    fn start_inside_a_polygon_exits_via_the_containing_vertices() {
        let _guard = crate::state::test_lock();
        // The start (1,1) sits INSIDE the rectangle 0..2: it connects to
        // every vertex of the containing polygon; the nearest-index corner
        // (0,0)... the corner chain to the goal (4,1) runs through (2,0)
        // (the equidistant corners tie on index; (2,0) offers the shortest
        // exit leg to the goal).
        let world = leaked(world_rect(-10, -10, 10, 10));
        let obs = leaked(rect_obstacle(1, 1, 1, 1));
        let route = resolve_route((1, 1), (4, 1), obs, world);
        assert_eq!(route.len(), 3, "start -> one corner -> goal: {:?}", route);
        assert_eq!(route[0], (1, 1));
        assert_eq!(route[2], (4, 1));
        // The middle waypoint is a corner of the containing rectangle and
        // the exit leg is short (sqrt(5) — EXACT integer squared length 5,
        // the two right-hand corners).
        let mid = route[1];
        assert!(
            [(0, 0), (2, 0), (2, 2), (0, 2)].contains(&mid),
            "the exit leg leaves through a corner: {:?}",
            mid
        );
        let exit2 = (route[2].0 - mid.0).pow(2) + (route[2].1 - mid.1).pow(2);
        assert_eq!(exit2, 5, "exit leg squared length {:?}", exit2);
    }

    #[test]
    fn goal_inside_a_static_footprint_lands_on_the_goal() {
        let _guard = crate::state::test_lock();
        // Goal-override: the goal (4,0) is INSIDE the footprint x 3..5,
        // y -1..1 — the route reaches it through the containing polygon's
        // vertices and lands on the goal EXACTLY.
        let world = leaked(world_rect(-10, -10, 10, 10));
        let obs = leaked(rect_obstacle(4, 0, 1, 1));
        let route = resolve_route((0, 0), (4, 0), obs, world);
        assert_eq!(route.len(), 3, "start -> corner -> goal: {:?}", route);
        assert_eq!(route[0], (0, 0));
        let mid = route[1];
        assert!(
            mid == (3, -1) || mid == (3, 1),
            "the entry leg bends at a left corner: {:?}",
            mid
        );
        assert_eq!(route[2], (4, 0));
    }

    #[test]
    fn zero_length_route_is_single_waypoint() {
        let _guard = crate::state::test_lock();
        let world = leaked(world_rect(-10, -10, 10, 10));
        let obs = leaked(Vec::new());
        assert_eq!(resolve_route((2, 3), (2, 3), obs, world), vec![(2, 3)]);
    }

    #[test]
    fn determinism_same_input_same_polyline() {
        let _guard = crate::state::test_lock();
        let world = leaked(world_rect(-10, -10, 10, 10));
        let obs = leaked(rect_obstacle(1, 0, 1, 1));
        let a = resolve_route((-2, 0), (4, 0), obs, world);
        // Clear the cache between runs: the SAME input under a cold cache
        // must still produce the identical polyline.
        clear_vg_cache();
        let b = resolve_route((-2, 0), (4, 0), obs, world);
        assert_eq!(a, b, "deterministic tie-breaks (EXACT integer equality)");
    }

    #[test]
    fn touching_distance_clamp_is_exact() {
        let _guard = crate::state::test_lock();
        // The EXACTNESS pin (decision 21): a segment ENDING exactly on an
        // obstacle corner is visible (touching is not crossing — no epsilon),
        // and a segment ending exactly on the obstacle EDGE is visible too;
        // only a PROPER crossing blocks.
        let world = leaked(world_rect(-10, -10, 10, 10));
        let obs = leaked(rect_obstacle(0, 0, 2, 2));
        // (4,0) -> (-4,0) crosses the rectangle properly => blocked; the
        // corner-touching lanes around it are visible.
        assert!(!segment_visible((4, 0), (-4, 0), &obs));
        // The lane y = 2 touches the rectangle's top edge exactly (grazing):
        // visible (the taut path may run along an obstacle boundary).
        assert!(segment_visible((4, 2), (-4, 2), &obs));
        // The lane through the corner (2,2)... a segment ENDING at the corner
        // (2,2) from outside is visible (endpoint touching, not inside).
        assert!(segment_visible((4, 4), (2, 2), &obs));
        // A segment whose endpoint is strictly inside the rectangle is
        // blocked.
        assert!(!segment_visible((4, 0), (1, 0), &obs));
        // The corner-threading pin: the diagonal (0,-1) -> (2,1) of the
        // rectangle x 0..2, y -1..1 runs CORNER-TO-CORNER — neither endpoint
        // is strictly inside and no obstacle edge is PROPERLY crossed (the
        // endpoints only touch corners) — but the midpoint (1, 0) is
        // strictly inside the piece: a segment threading the polygon between
        // its own corners is blocked (the midpoint-interior probe).
        let diag = leaked(rect_obstacle(1, 0, 1, 1));
        assert!(!segment_visible((0, -1), (2, 1), &diag));
    }

    #[test]
    fn out_of_world_goal_clamps_to_the_nearest_world_point() {
        let _guard = crate::state::test_lock();
        let world = leaked(world_rect(0, 0, 4, 4));
        let obs = leaked(Vec::new());
        // (10, 10) is far outside: the nearest point of the [0,4] box is
        // its corner (4, 4) — the rectangle clamp.
        let route = resolve_route((2, 2), (10, 10), obs, world);
        assert_path(&route, &[(2, 2), (4, 4)]);
        // (-5, 2): the nearest point is (0, 2) on the left edge.
        let route = resolve_route((2, 2), (-5, 2), obs, world);
        assert_path(&route, &[(2, 2), (0, 2)]);
        // An in-world point is itself (EXACT).
        assert_eq!(clamp_to_world(world, (2, 3)), Some((2, 3)));
        // A concave world: a point in the pocket clamps to the nearest
        // boundary point, not the AABB corner.
        let l = area::make_area(&[
            (0, 0),
            (8, 0),
            (8, 2),
            (2, 2),
            (2, 8),
            (0, 8),
        ]).unwrap();
        let lworld = leaked(vec![l.pieces]);
        // (7, 7) sits in the pocket: the nearest boundary point is (7, 2) on
        // the pocket floor (the (2,7) side wall ties on distance and loses
        // on the deterministic edge order — the floor edge comes first).
        assert_eq!(clamp_to_world(lworld, (7, 7)), Some((7, 2)));
    }

    #[test]
    fn point_in_area_traversability_is_continuous() {
        let _guard = crate::state::test_lock();
        let world = leaked(world_rect(-10, -10, 10, 10));
        assert!(world_contains(world, 0, 0));
        assert!(!world_contains(world, 11, 0));
        // The concave pocket: inside the AABB, outside the polygon.
        let l = area::make_area(&[
            (0, 0),
            (8, 0),
            (8, 2),
            (2, 2),
            (2, 8),
            (0, 8),
        ]).unwrap();
        let lworld = leaked(vec![l.pieces]);
        assert!(world_contains(lworld, 1, 1));
        assert!(!world_contains(lworld, 7, 7));
    }

    #[test]
    fn empty_world_yields_empty_route() {
        let _guard = crate::state::test_lock();
        let world = leaked(Vec::new());
        let obs = leaked(Vec::new());
        assert!(resolve_route((0, 0), (3, 0), obs, world).is_empty());
    }

    #[test]
    fn resolver_cost_is_invariant_to_out_of_world_obstacles() {
        let _guard = crate::state::test_lock();
        // The perf pin: the narrow-phase (segment-vs-edge) test count does
        // not grow with the number of out-of-world / far entities — the
        // broad phase culls obstacle groups missing the world's bbox.
        let world = leaked(world_rect(0, 0, 10, 10));
        let near = area::make_area(&[(4, 4), (6, 4), (6, 6), (4, 6)]).unwrap();
        reset_narrow_tests();
        let alone = {
            let obs = leaked(vec![near.pieces.clone()]);
            let _ = resolve_route((0, 5), (10, 5), obs, world);
            narrow_tests()
        };
        reset_narrow_tests();
        let with_crowd = {
            let mut obs = vec![near.pieces.clone()];
            for i in 0..50 {
                let far = area::make_area(&[
                    (100 + i * 3, 100),
                    (101 + i * 3, 100),
                    (101 + i * 3, 101),
                    (100 + i * 3, 101),
                ]).unwrap();
                obs.push(far.pieces);
            }
            let obs = leaked(obs);
            let _ = resolve_route((0, 5), (10, 5), obs, world);
            narrow_tests()
        };
        assert_eq!(alone, with_crowd, "resolver cost must not grow with far entities");
        assert!(alone > 0, "the near obstacle must still be tested");
    }

    #[test]
    fn arc_length_and_position_landings_are_exact() {
        let _guard = crate::state::test_lock();
        // (0,0)->(3,4): arc length 5 units, Q16-scaled (the exact integer
        // square root of 25 * 65536^2 — a perfect square).
        assert_eq!(polyline_arc_q16(&[(0, 0), (3, 4)]), 5 * Q16);
        assert_eq!(polyline_arc_q16(&[(1, 1)]), 0);
        // The TRUE-rounding pin (F1): the diagonal (1,1) rounds to the
        // NEAREST Q16 unit — round(sqrt(2) * 65536) = 92682 (sqrt(2)*65536
        // = 92681.90...); the retired floor returned 92681.
        assert_eq!(segment_arc_q16(1, 1), 92682);
        assert_eq!(segment_arc_q16(3, 4), 5 * Q16);
        // The 3-4-5 triangle at speed 1: the integer-unit landings round the
        // exact fractional positions (0.8/0.6 -> 1/1, 1.6/1.2 -> 2/1); the
        // sub-unit residue stays pooled in `progress`, so the waypoint and
        // goal landings stay EXACT.
        let poly = [(0, 0), (4, 3)];
        assert_eq!(position_at(&poly, Q16), (1, 1));
        assert_eq!(position_at(&poly, 2 * Q16), (2, 1));
        assert_eq!(position_at(&poly, 5 * Q16), (4, 3));
        // Waypoint landings are exact.
        let poly = [(0, 0), (1, 0), (1, 1)];
        assert_eq!(position_at(&poly, Q16), (1, 0));
        assert_eq!(position_at(&poly, 2 * Q16), (1, 1));
    }

    #[test]
    fn next_step_vector_points_at_the_heading_waypoint() {
        let _guard = crate::state::test_lock();
        let poly = [(0, 0), (1, 0), (1, 1)];
        assert_eq!(route_next_delta(&poly, 0, (0, 0)), (1, 0));
        assert_eq!(route_next_delta(&poly, Q16, (1, 0)), (0, 1));
        assert_eq!(route_next_delta(&[(0, 0)], 0, (0, 0)), (0, 0));
    }

    // ---- the edge-patch anti-flatten pins (decision 15 hardening) ----

    /// The edge-patch scene (the anti-flatten repro): world rect
    /// [0,10000]^2, the MCV 32x32 (half-extents 16), a 32x32 resource
    /// patch at (2142,0) straddling the y=0 world edge. The footprint-
    /// inflated obstacle (the Minkowski sum with the half-extents 16,16)
    /// is the rect x 2110..2174, y -32..32 — its BOTTOM corners sit
    /// OUTSIDE the world rect, the exact geometry the old planner routed
    /// through (the taut detour corner (2110,-32) / (2174,-32) is below
    /// the edge; the per-tick clamp flattened it and the walker slid along
    /// the world edge over the patch).
    fn edge_patch_obstacle() -> Vec<Vec<Poly>> {
        let patch =
            area::make_area(&[(2126, -16), (2158, -16), (2158, 16), (2126, 16)]).unwrap();
        vec![area::inflated(&patch.pieces, 16, 16)]
    }

    /// Goal BEYOND the patch (2400, 0): every waypoint must lie inside the
    /// walkable rect (no out-of-world detour corners), and the detour goes
    /// OVER the top: [(0,0), (2110,32), (2174,32), (2400,0)]. The two
    /// TOP corners carry the taut in-world route — the direct lane
    /// (0,0)->(2400,0) properly crosses the inflated right edge; the
    /// (0,0)->(2174,32) hypotenuse hop properly crosses the inflated LEFT
    /// edge (at y = 32*2110/2174 ~ 31.06, inside the edge span); the
    /// (2110,32)->(2400,0) chord properly crosses the RIGHT edge; the
    /// (2110,32)->(2174,32) top-edge graze and the (2174,32)->(2400,0)
    /// corner exit survive. The BOTTOM corners (2110,-32)/(2174,-32) are
    /// unreachable (their legs leave the world) — EXACT integer pin.
    #[test]
    fn edge_patch_detour_routes_over_the_top_never_through_the_world_edge() {
        let _guard = crate::state::test_lock();
        let world = leaked(world_rect(0, 0, 10000, 10000));
        let obs = leaked(edge_patch_obstacle());
        let route = resolve_route((0, 0), (2400, 0), &obs, world);
        for &(x, y) in &route {
            assert!(world_contains(world, x, y), "waypoint ({}, {}) outside the world: {:?}", x, y, route);
            assert!(y >= 0, "a waypoint sits below the world edge: {:?}", route);
        }
        assert_path(&route, &[(0, 0), (2110, 32), (2174, 32), (2400, 0)]);
    }

    /// Goal ON the patch (2142, 0) — the harvest pattern: the goal is
    /// strictly inside the inflated footprint, so it connects to the
    /// containing polygon's vertices (visible from within) and lands on
    /// the goal exactly (goal-overrides-occupancy). The entry leg bends at
    /// the TOP-LEFT corner (2110, 32) — the bottom corners
    /// (2110,-32)/(2174,-32) are NOT used (their legs leave the world);
    /// every waypoint is in-world. EXACT integer pin.
    #[test]
    fn edge_patch_goal_on_the_patch_lands_via_the_top_corner() {
        let _guard = crate::state::test_lock();
        let world = leaked(world_rect(0, 0, 10000, 10000));
        let obs = leaked(edge_patch_obstacle());
        let route = resolve_route((0, 0), (2142, 0), &obs, world);
        for &(x, y) in &route {
            assert!(world_contains(world, x, y), "waypoint ({}, {}) outside the world: {:?}", x, y, route);
            assert!(y >= 0, "a waypoint sits below the world edge: {:?}", route);
        }
        assert_path(&route, &[(0, 0), (2110, 32), (2142, 0)]);
    }

    /// The `segment_in_world` unit pins: the EXACT rational coverage test
    /// (decision 21 convention — no floats, no epsilons; integer touching
    /// is exact).
    #[test]
    fn segment_in_world_covers_exactly() {
        let _guard = crate::state::test_lock();
        let world = leaked(world_rect(0, 0, 10000, 10000));
        // Fully inside.
        assert!(segment_in_world(world, (100, 100), (200, 200)));
        // Crossing the world edge (one endpoint out): the coverage leaves
        // the world — unusable.
        assert!(!segment_in_world(world, (100, 100), (100, -50)));
        // A lane straddling the edge is not covered either.
        assert!(!segment_in_world(world, (-5, 0), (15, 0)));
        // Degenerate point: inside / outside (world_contains).
        assert!(segment_in_world(world, (5000, 5000), (5000, 5000)));
        assert!(!segment_in_world(world, (15000, 5000), (15000, 5000)));
        // Boundary-touching: the lane ALONG the bottom edge (y = 0) is
        // covered — grazing the boundary (on-edge counts as inside).
        assert!(segment_in_world(world, (0, 0), (10000, 0)));
    }

    /// The concave L-world pins: the coverage MERGES touching intervals
    /// (a point-gap is covered) but a genuine pocket GAP is not.
    #[test]
    fn segment_in_world_l_world_pocket_gap() {
        let _guard = crate::state::test_lock();
        let l = area::make_area(&[
            (0, 0),
            (8, 0),
            (8, 2),
            (2, 2),
            (2, 8),
            (0, 8),
        ]).unwrap();
        let lworld = leaked(vec![l.pieces]);
        // Inside the body (the vertical arm x 0..2).
        assert!(segment_in_world(lworld, (1, 1), (1, 7)));
        // Exiting the body into the pocket gap (the cut-out quadrant
        // x 2..8, y 2..8) and re-entering the other arm: the coverage has
        // a GAP across the pocket interior — unusable.
        assert!(!segment_in_world(lworld, (1, 5), (5, 1)));
        // Grazing the inner corner (2, 2): the two arms touch exactly at
        // the corner point — the intervals TOUCH and merge — covered.
        assert!(segment_in_world(lworld, (1, 3), (3, 1)));
    }
}
