//! Integer-grid A* for the pathfinding extension (plan item 7).
//!
//! 8-way movement over a cell grid WITHOUT diagonal corner cutting: a diagonal
//! step `(dx, dy)` is only allowed when both orthogonal neighbours
//! `(x+dx, y)` and `(x, y+dy)` are passable, so a unit never squeezes between
//! two diagonally adjacent blocked cells. The `blocked` cell list is supplied
//! per request (static obstacles); entity-occupancy blocking is OUT of scope.
//!
//! Bounds follow the `active_plans.rs` pattern: the addressed group's
//! `sizeX`/`sizeY` numbers are the INCLUSIVE maximum cell per axis (an
//! absent bound leaves that axis unbounded). Start and goal are clamped into
//! the bounds before the search, so an out-of-bounds goal walks to the nearest
//! in-bounds cell instead of failing.
//!
//! Costs are integers: a straight step costs `C_STR` (10_000) and a diagonal
//! step `C_DIAG` (14_142 ≈ 10_000·√2); the heuristic is the matching octile
//! distance, which is admissible and consistent, so the result is optimal.
//! Ties break deterministically on (f, h, x, y).
//!
//! Unreachable target ⇒ EMPTY route. `advance()` treats that as
//! noop-with-clear: it clears the goal and the route and fires the goal-empty
//! transition (the module removes its published moveGoal keys); it does NOT
//! walk to the nearest reachable cell.

use crate::js_executor::active_plans::{isqrt, Q16};

/// Straight-step cost in the A* cost domain.
const C_STR: i64 = 10_000;
/// Diagonal-step cost (≈ C_STR·√2, integer).
const C_DIAG: i64 = 14_142;

/// Per-axis inclusive maximum cell (from the group's `sizeX`/`sizeY`).
/// `None` leaves that axis unbounded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GridBounds {
    pub max_x: Option<i64>,
    pub max_y: Option<i64>,
}

impl GridBounds {
    fn passable(&self, x: i64, y: i64) -> bool {
        x >= 0 && y >= 0
            && self.max_x.map_or(true, |b| x <= b)
            && self.max_y.map_or(true, |b| y <= b)
    }

    fn clamp(&self, mut x: i64, mut y: i64) -> (i64, i64) {
        if let Some(b) = self.max_x { x = x.clamp(0, b); }
        if let Some(b) = self.max_y { y = y.clamp(0, b); }
        (x, y)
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

/// A* over the integer grid. Returns the waypoint polyline INCLUDING start and
/// goal (so a zero-length walk yields `[(x, y)]`), or an EMPTY vec when the
/// goal is unreachable (blocked, walled off, or the goal cell is itself
/// blocked). The start cell is treated as passable even if listed as blocked —
/// the unit is standing on it.
pub fn a_star(
    start: (i64, i64),
    goal: (i64, i64),
    bounds: &GridBounds,
    blocked: &[(i64, i64)],
) -> Vec<(i64, i64)> {
    let (start, goal) = {
        let (sx, sy) = bounds.clamp(start.0, start.1);
        let (gx, gy) = bounds.clamp(goal.0, goal.1);
        ((sx, sy), (gx, gy))
    };
    let blocked: std::collections::HashSet<(i64, i64)> = blocked.iter().copied().collect();
    let passable = |x: i64, y: i64| {
        bounds.passable(x, y)
            && ((x, y) == start || !blocked.contains(&(x, y)))
    };

    if start == goal {
        return vec![start];
    }
    // A blocked goal can never be entered: unreachable.
    if blocked.contains(&goal) {
        return Vec::new();
    }

    // g-score per cell; came-from for path reconstruction.
    let mut g_score: std::collections::HashMap<(i64, i64), i64> =
        std::collections::HashMap::from([ (start, 0) ]);
    let mut came_from: std::collections::HashMap<(i64, i64), (i64, i64)> =
        std::collections::HashMap::new();
    // Open set ordered by (f, h, x, y) ascending — deterministic ties.
    let mut open: std::collections::BinaryHeap<std::cmp::Reverse<(i64, i64, i64, i64, (i64, i64))>> =
        std::collections::BinaryHeap::new();
    open.push(std::cmp::Reverse((
        heuristic(goal.0 - start.0, goal.1 - start.0),
        heuristic(goal.0 - start.0, goal.1 - start.0),
        start.0, start.1, start,
    )));
    let mut closed: std::collections::HashSet<(i64, i64)> = std::collections::HashSet::new();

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
            if !passable(nx, ny) {
                continue;
            }
            // No diagonal corner cutting: both orthogonal neighbours must be
            // passable, so the diagonal never slips between two blocked cells.
            if dx != 0 && dy != 0 && (!passable(cell.0 + dx, cell.1) || !passable(cell.0, cell.1 + dy)) {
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

    fn free() -> GridBounds { GridBounds::default() }

    #[test]
    fn straight_line_is_direct() {
        let route = a_star((0, 0), (3, 0), &free(), &[]);
        assert_eq!(route, vec![(0, 0), (1, 0), (2, 0), (3, 0)]);
    }

    #[test]
    fn diagonal_walks_without_extra_cost_shape() {
        let route = a_star((0, 0), (2, 2), &free(), &[]);
        assert_eq!(route, vec![(0, 0), (1, 1), (2, 2)]);
    }

    #[test]
    fn zero_length_route_is_single_waypoint() {
        assert_eq!(a_star((2, 2), (2, 2), &free(), &[]), vec![(2, 2)]);
    }

    #[test]
    fn detours_around_blocked_cells() {
        // A wall of blocked cells forces an L-shaped detour.
        let blocked = [(1, 0), (1, 1), (1, 2)];
        let route = a_star((0, 0), (2, 0), &free(), &blocked);
        assert_eq!(route.first(), Some(&(0, 0)));
        assert_eq!(route.last(), Some(&(2, 0)));
        assert!(route.contains(&(0, 1)), "must route around the wall: {:?}", route);
        // Every consecutive pair is a legal 8-way step.
        for pair in route.windows(2) {
            let dx = (pair[1].0 - pair[0].0).abs();
            let dy = (pair[1].1 - pair[0].1).abs();
            assert!(dx <= 1 && dy <= 1 && (dx + dy) > 0);
        }
    }

    #[test]
    fn no_diagonal_corner_cutting() {
        // (1,0) and (0,1) blocked: the diagonal (0,0)->(1,1) must be refused.
        let blocked = [(1, 0), (0, 1)];
        let route = a_star((0, 0), (1, 1), &free(), &blocked);
        assert_eq!(route, Vec::new(), "diagonal between blocked orthogonals is impassable");
    }

    #[test]
    fn diagonal_allowed_when_both_orthogonals_passable() {
        let route = a_star((0, 0), (1, 1), &free(), &[(5, 5)]);
        assert_eq!(route, vec![(0, 0), (1, 1)]);
    }

    #[test]
    fn unreachable_walled_goal_is_empty() {
        // Fully enclose the goal (2,2) with a ring of blocked cells.
        let blocked = [(1, 1), (2, 1), (3, 1), (1, 2), (3, 2), (1, 3), (2, 3), (3, 3)];
        let route = a_star((0, 0), (2, 2), &GridBounds { max_x: Some(10), max_y: Some(10) }, &blocked);
        assert!(route.is_empty(), "enclosed goal is unreachable: {:?}", route);
    }

    #[test]
    fn blocked_goal_is_unreachable() {
        assert!(a_star((0, 0), (1, 0), &free(), &[(1, 0)]).is_empty());
    }

    #[test]
    fn start_on_blocked_cell_can_leave() {
        // The unit stands on a blocked cell; it must still be able to move.
        let route = a_star((0, 0), (1, 0), &free(), &[(0, 0)]);
        assert_eq!(route, vec![(0, 0), (1, 0)]);
    }

    #[test]
    fn out_of_bounds_goal_clamps_into_bounds() {
        let bounds = GridBounds { max_x: Some(3), max_y: Some(2) };
        let route = a_star((0, 0), (99, 99), &bounds, &[]);
        assert_eq!(route.last(), Some(&(3, 2)));
        let route = a_star((0, 0), (-5, 0), &bounds, &[]);
        assert_eq!(route, vec![(0, 0)]);
    }

    #[test]
    fn out_of_bounds_cells_are_not_traversable() {
        let bounds = GridBounds { max_x: Some(2), max_y: Some(2) };
        let route = a_star((0, 0), (4, 0), &bounds, &[]);
        assert!(route.iter().all(|&(x, y)| x <= 2 && y <= 2));
        assert_eq!(route.last(), Some(&(2, 0)));
    }

    #[test]
    fn arc_length_scales_segment_distances_by_q16() {
        // (0,0)->(3,4)->(3,4): 5 + 0 cells, Q16-scaled.
        assert_eq!(polyline_arc_q16(&[(0, 0), (3, 4), (3, 4)]), 5 * Q16);
        assert_eq!(polyline_arc_q16(&[(1, 1)]), 0);
    }
}