//! Integer-grid A* for the pathfinding extension (plan item 7, collision era).
//!
//! 8-way movement over a cell grid. The walk WORLD is the union of the
//! declared collision areas of the `entities`-selected participants (the
//! `active_plans.rs` sizeX/sizeY bounds group left the collision path): a
//! cell is traversable iff it lies inside one of the world areas, and the
//! occupancy snapshot (the participants' areas rasterized at their live
//! positions, the mover excluded) blocks mid-walk cells. Start and goal are
//! clamped into the world before the search — an out-of-world goal walks to
//! the NEAREST in-world cell; a goal the world walls off entirely (or an
//! unreachable goal) exhausts the open set and returns EMPTY. The goal cell
//! itself always OVERRIDES the occupancy blocked set: a mover walks to its
//! goal cell even while an occupant stands on it (the contact table then
//! resolves the encounter).
//!
//! Costs are integers: a straight step costs `C_STR` (10_000) and a diagonal
//! step `C_DIAG` (14_142 ≈ 10_000·√2); the heuristic is the matching octile
//! distance, which is admissible and consistent, so the result is optimal.
//! Ties break deterministically on (f, h, x, y).
//!
//! The EMPTY-vec return remains the exhausted-open-set contract, and
//! `advance()` treats an empty route as noop-with-clear: it clears the goal
//! and the route and fires the goal-empty transition (the module removes its
//! published moveGoal keys).

use std::collections::{HashMap, HashSet};

use crate::js_executor::active_plans::{isqrt, Q16};
use crate::state::area::{area_contains, Aabb, Poly};

/// Straight-step cost in the A* cost domain.
const C_STR: i64 = 10_000;
/// Diagonal-step cost (≈ C_STR·√2, integer).
const C_DIAG: i64 = 14_142;

/// The walk world: the traversable area union plus the occupancy blocked set.
pub struct WorldGrid<'a> {
    /// World-translated convex pieces of every participant's areas — the
    /// traversable union (a cell is passable iff its centre lies inside one).
    pub areas: &'a [Vec<Poly>],
    /// The occupancy snapshot: cells blocked by other participants' areas.
    pub blocked: &'a HashSet<(i64, i64)>,
}

impl WorldGrid<'_> {
    /// A cell is traversable when its centre lies inside a world area.
    pub fn traversable(&self, x: i64, y: i64) -> bool {
        self.areas
            .iter()
            .any(|a| area_contains(a, x as f64, y as f64))
    }

    pub fn passable(&self, x: i64, y: i64) -> bool {
        !self.blocked.contains(&(x, y)) && self.traversable(x, y)
    }

    /// The world's bounding box (union of the areas' AABBs), or None when the
    /// world is empty.
    fn bbox(&self) -> Option<Aabb> {
        let mut out: Option<Aabb> = None;
        for group in self.areas {
            for p in group {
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
        }
        out
    }

    /// Clamp a cell to the NEAREST traversable cell (Chebyshev rings, the
    /// world's bbox as the scan bound; deterministic (dy, dx) order within a
    /// ring). None when the world walls the cell off entirely.
    pub fn clamp_to_world(&self, x: i64, y: i64) -> Option<(i64, i64)> {
        let bbox = self.bbox()?;
        let min_x = (bbox.min_x.floor() as i64) - 1;
        let max_x = (bbox.max_x.ceil() as i64) + 1;
        let min_y = (bbox.min_y.floor() as i64) - 1;
        let max_y = (bbox.max_y.ceil() as i64) + 1;
        // Project onto the bbox first (the nearest traversable cell to a far
        // point is the nearest cell to its bbox projection), then ring-scan.
        let x = x.clamp(min_x, max_x);
        let y = y.clamp(min_y, max_y);
        let max_r = ((max_x - min_x).max(max_y - min_y) + 2) as usize;
        for r in 0..=max_r {
            let ri = r as i64;
            for dy in -ri..=ri {
                for dx in -ri..=ri {
                    if dx.abs().max(dy.abs()) != ri {
                        continue;
                    }
                    let (cx, cy) = (x + dx, y + dy);
                    if cx < min_x || cx > max_x || cy < min_y || cy > max_y {
                        continue;
                    }
                    if self.traversable(cx, cy) {
                        return Some((cx, cy));
                    }
                }
            }
        }
        None
    }
}

/// The 8 neighbour offsets, axis-major for determinism.
const NEIGHBOURS: [(i64, i64); 8] = [
    (1, 0), (-1, 0), (0, 1), (0, -1),
    (1, 1), (1, -1), (-1, 1), (-1, -1),
];

/// Octile distance heuristic (admissible + consistent with the costs above).
fn heuristic(dx: i64, dy: i64) -> i64 {
    let (a, b) = (dx.unsigned_abs() as i64, dy.unsigned_abs() as i64);
    let (lo, hi) = (a.min(b), a.max(b));
    C_DIAG * lo + C_STR * (hi - lo)
}

/// A* over the world grid. Returns the waypoint polyline INCLUDING start and
/// goal (so a zero-length walk yields `[(x, y)]`), or an EMPTY vec when the
/// goal is unreachable, the world walls it off, or the open set is exhausted.
pub fn a_star(
    start: (i64, i64),
    goal: (i64, i64),
    world: &WorldGrid,
) -> Vec<(i64, i64)> {
    let (start, goal) = match (world.clamp_to_world(start.0, start.1), world.clamp_to_world(goal.0, goal.1)) {
        (Some(s), Some(g)) => ((s.0, s.1), (g.0, g.1)),
        // The world walls the goal (or the start) off entirely: unreachable.
        _ => return Vec::new(),
    };

    if start == goal {
        return vec![start];
    }

    // g-score per cell; came-from for path reconstruction.
    let mut g_score: HashMap<(i64, i64), i64> = HashMap::from([(start, 0)]);
    let mut came_from: HashMap<(i64, i64), (i64, i64)> = HashMap::new();
    // Open set ordered by (f, h, x, y) ascending — deterministic ties.
    let mut open: std::collections::BinaryHeap<std::cmp::Reverse<(i64, i64, i64, i64, (i64, i64))>> =
        std::collections::BinaryHeap::new();
    open.push(std::cmp::Reverse((
        heuristic(goal.0 - start.0, goal.1 - start.0),
        heuristic(goal.0 - start.0, goal.1 - start.0),
        start.0, start.1, start,
    )));
    let mut closed: HashSet<(i64, i64)> = HashSet::new();

    while let Some(std::cmp::Reverse((_, _, _, _, cell))) = open.pop() {
        if cell == goal {
            // Reconstruct goal ← … ← start, then reverse.
            let mut path = vec![goal];
            let mut cursor = goal;
            while cursor != start {
                cursor = match came_from.get(&cursor) {
                    Some(prev) => *prev,
                    None => return Vec::new(),
                };
                path.push(cursor);
            }
            path.reverse();
            return path;
        }
        if !closed.insert(cell) {
            continue;
        }
        let base = g_score.get(&cell).copied().unwrap_or(i64::MAX);
        for (dx, dy) in NEIGHBOURS {
            let (nx, ny) = (cell.0 + dx, cell.1 + dy);
            // The goal cell always overrides the occupancy blocked set: a
            // mover walks to its goal cell even while an occupant stands on
            // it (the contact table then resolves the encounter).
            if !world.passable(nx, ny) && (nx, ny) != goal {
                continue;
            }
            let step = if dx != 0 && dy != 0 { C_DIAG } else { C_STR };
            let next = base + step;
            let better = g_score.get(&(nx, ny)).map_or(true, |g| next < *g);
            if !better {
                continue;
            }
            g_score.insert((nx, ny), next);
            came_from.insert((nx, ny), cell);
            let h = heuristic(goal.0 - nx, goal.1 - ny);
            open.push(std::cmp::Reverse((next + h, h, nx, ny, (nx, ny))));
        }
    }
    // Open set exhausted without reaching the goal: unreachable.
    Vec::new()
}

/// Total polyline arc length in Q16 arc units (each segment contributes its
/// integer cell distance scaled by Q16 — the same convention the walker uses).
pub fn polyline_arc_q16(polyline: &[(i64, i64)]) -> i64 {
    let mut total = 0i64;
    for pair in polyline.windows(2) {
        let (dx, dy) = (pair[1].0 - pair[0].0, pair[1].1 - pair[0].1);
        total = total.wrapping_add(isqrt(dx * dx + dy * dy).wrapping_mul(Q16));
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::area;

    /// A rectangular world area covering cells (min..=max) per axis: the
    /// polygon spans the cell squares, so a cell centre is inside iff its
    /// coordinates lie within [min - 0.5, max + 0.5].
    fn world_rect(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Vec<Vec<Poly>> {
        vec![area::make_area(&[
            (min_x, min_y),
            (max_x, min_y),
            (max_x, max_y),
            (min_x, max_y),
        ]).unwrap().pieces]
    }

    /// The 10x10 board world: cell centres 0..9 traversable (the migrated
    /// Stage_25 board rectangle, centred at (5, 5) with span 10).
    fn board() -> Vec<Vec<Poly>> {
        world_rect(-0.5, -0.5, 9.5, 9.5)
    }

    // Small helper: build a WorldGrid over a leaked areas slice + empty blocked.
    fn leaked_areas(areas: Vec<Vec<Poly>>) -> &'static [Vec<Poly>] {
        Box::leak(areas.into_boxed_slice())
    }

    fn leaked_blocked() -> &'static HashSet<(i64, i64)> {
        Box::leak(Box::new(HashSet::new()))
    }

    #[test]
    fn straight_line_is_direct() {
        let areas = leaked_areas(board());
        let blocked = leaked_blocked();
        let route = a_star((0, 0), (3, 0), &WorldGrid { areas, blocked });
        assert_eq!(route, vec![(0, 0), (1, 0), (2, 0), (3, 0)]);
    }

    #[test]
    fn diagonal_walks_without_extra_cost_shape() {
        let areas = leaked_areas(board());
        let blocked = leaked_blocked();
        let route = a_star((0, 0), (2, 2), &WorldGrid { areas, blocked });
        assert_eq!(route, vec![(0, 0), (1, 1), (2, 2)]);
    }

    #[test]
    fn zero_length_route_is_single_waypoint() {
        let areas = leaked_areas(board());
        let blocked = leaked_blocked();
        assert_eq!(a_star((2, 2), (2, 2), &WorldGrid { areas, blocked }), vec![(2, 2)]);
    }

    #[test]
    fn world_area_is_fully_connected() {
        let areas = leaked_areas(board());
        let blocked = leaked_blocked();
        let route = a_star((0, 0), (9, 9), &WorldGrid { areas, blocked });
        assert_eq!(route.len(), 10, "ten diagonal steps, unobstructed: {:?}", route);
    }

    #[test]
    fn out_of_world_goal_clamps_to_nearest_in_world_cell() {
        // The old sizeX/sizeY clamp semantics preserved: an out-of-world goal
        // walks to the nearest in-world cell, not failing.
        let areas = leaked_areas(board());
        let blocked = leaked_blocked();
        let route = a_star((0, 0), (99, 99), &WorldGrid { areas, blocked });
        assert_eq!(route.last(), Some(&(9, 9)));
        let route = a_star((0, 0), (-5, 0), &WorldGrid { areas, blocked });
        assert_eq!(route.last(), Some(&(0, 0)));
    }

    #[test]
    fn blocked_cells_are_not_traversable_and_route_detours() {
        // A wall of blocked cells at x = 2, y 0..8: the route detours around
        // it through (2, 9)-ish instead of phasing through.
        let areas = leaked_areas(board());
        let mut blocked = HashSet::new();
        for y in 0..9i64 {
            blocked.insert((2, y));
        }
        let blocked: &'static HashSet<(i64, i64)> = Box::leak(Box::new(blocked));
        let route = a_star((0, 0), (4, 0), &WorldGrid { areas, blocked });
        assert!(route.iter().all(|&(x, y)| !blocked.contains(&(x, y))), "no cell of the route is blocked: {:?}", route);
        assert_eq!(route.last(), Some(&(4, 0)));
    }

    #[test]
    fn empty_world_yields_empty_route() {
        let areas = leaked_areas(Vec::new());
        let blocked = leaked_blocked();
        assert!(a_star((0, 0), (3, 0), &WorldGrid { areas, blocked }).is_empty());
    }

    #[test]
    fn walled_goal_clamps_or_exhausts() {
        // The goal cell walled off by a FULL ring of blocked cells: the open
        // set exhausts (unreachable) => the EMPTY contract. (The goal cell
        // itself always overrides occupancy — see the next test.)
        let areas = leaked_areas(board());
        let mut blocked = HashSet::new();
        for dy in -1..=1i64 {
            for dx in -1..=1i64 {
                if dx != 0 || dy != 0 {
                    blocked.insert((5 + dx, 5 + dy));
                }
            }
        }
        let blocked: &'static HashSet<(i64, i64)> = Box::leak(Box::new(blocked));
        assert!(a_star((0, 0), (5, 5), &WorldGrid { areas, blocked }).is_empty());
    }

    #[test]
    fn goal_cell_overrides_occupancy() {
        // A blocked goal cell still routes: the goal overrides the blocked
        // set (the mover walks to the goal cell even while an occupant
        // stands on it; the contact table resolves the encounter).
        let areas = leaked_areas(board());
        let mut blocked = HashSet::new();
        blocked.insert((5, 5));
        let blocked: &'static HashSet<(i64, i64)> = Box::leak(Box::new(blocked));
        let route = a_star((0, 0), (5, 5), &WorldGrid { areas, blocked });
        assert_eq!(route.last(), Some(&(5, 5)));
    }

    #[test]
    fn clamp_to_world_finds_nearest_traversable_cell() {
        let areas = leaked_areas(world_rect(0.0, 0.0, 4.0, 4.0));
        let blocked = leaked_blocked();
        let world = WorldGrid { areas, blocked };
        // (10, 10) is far outside: the nearest traversable cell centre inside
        // the [0,4] box is (4, 4) (Chebyshev distance 6 both ways).
        assert_eq!(world.clamp_to_world(10, 10), Some((4, 4)));
        assert_eq!(world.clamp_to_world(2, 2), Some((2, 2)));
    }

    #[test]
    fn arc_length_scales_segment_distances_by_q16() {
        // (0,0)->(3,4)->(3,4): 5 + 0 cells, Q16-scaled.
        assert_eq!(polyline_arc_q16(&[(0, 0), (3, 4), (3, 4)]), 5 * Q16);
        assert_eq!(polyline_arc_q16(&[(1, 1)]), 0);
    }
}
