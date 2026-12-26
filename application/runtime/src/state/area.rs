//! Continuous polygonal areas attached to entities.
//!
//! An area is a polygon in entity-local units (y increases downward),
//! implicitly closed. It is decomposed once, at declare time, into convex
//! pieces so every per-query intersection test is convex-vs-convex (SAT).
//! An AABB is cached per area for broad-phase rejection. An entity with no
//! area has no presence in the simulation.
//!
//! FIXED-POINT INTEGER MATH (decision 21): every coordinate, edge and
//! projection runs in i64 integer units — the raw declaration scale is the
//! precision knob (a bigger declared play area / collision shape buys more
//! precision). Cross products and projections widen to i128 for the product
//! so the COMPARISONS stay exact while |coord| < ~3e9 (the i64 headroom the
//! spec quotes); touching is exact — there is no epsilon band anywhere (the
//! f64 1e-9/1e-12 tolerances are retired).

/// One convex piece of a decomposed area, world-translated.
#[derive(Debug, Clone, PartialEq)]
pub struct Poly {
    pub pts: Vec<(i64, i64)>,
    pub aabb: Aabb,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    pub min_x: i64,
    pub min_y: i64,
    pub max_x: i64,
    pub max_y: i64,
}

/// The f64 -> i64 integer-unit boundary conversion (decision 21): module-
/// facing expressions, the declared polygons and the store's number map
/// carry fractional values; every runtime geometry operation is integer.
/// ROUNDING, half away from zero — the documented convention (the same
/// rounding the driver applies to the f64 speed expression). Exact for every
/// integer within f64's 2^53 range.
pub fn unit(v: f64) -> i64 {
    if v >= 0.0 { (v + 0.5).floor() as i64 } else { (v - 0.5).ceil() as i64 }
}

/// A declared polygon from the f64 boundary into the i64 integer-unit domain.
pub fn unit_pts(poly: &[(f64, f64)]) -> Vec<(i64, i64)> {
    poly.iter().map(|(x, y)| (unit(*x), unit(*y))).collect()
}

impl Aabb {
    pub fn contains_point(&self, x: i64, y: i64) -> bool {
        x >= self.min_x && x <= self.max_x && y >= self.min_y && y <= self.max_y
    }

    pub fn overlaps(&self, o: &Aabb) -> bool {
        self.min_x <= o.max_x && o.min_x <= self.max_x
            && self.min_y <= o.max_y && o.min_y <= self.max_y
    }
}

/// The declared area of one entity: the raw local polygon (kept for
/// introspection) and its convex decomposition, both in local units.
#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    pub local: Vec<(i64, i64)>,
    pub pieces: Vec<Poly>,
}

impl Area {
    pub fn aabb(&self) -> Aabb {
        self.pieces[0].aabb
    }

    /// Translate the convex pieces to world space by (dx, dy).
    pub fn translated(&self, dx: i64, dy: i64) -> Vec<Poly> {
        self.pieces
            .iter()
            .map(|p| {
                let pts: Vec<(i64, i64)> = p.pts.iter().map(|(x, y)| (x + dx, y + dy)).collect();
                Poly {
                    aabb: aabb_of(&pts),
                    pts,
                }
            })
            .collect()
    }
}

fn aabb_of(pts: &[(i64, i64)]) -> Aabb {
    let min_x = pts.iter().map(|p| p.0).fold(i64::MAX, i64::min);
    let max_x = pts.iter().map(|p| p.0).fold(i64::MIN, i64::max);
    let min_y = pts.iter().map(|p| p.1).fold(i64::MAX, i64::min);
    let max_y = pts.iter().map(|p| p.1).fold(i64::MIN, i64::max);
    Aabb { min_x, min_y, max_x, max_y }
}

/// Build an Area from a local polygon: normalize (dedupe consecutive
/// duplicates, enforce CCW winding so area is positive) and decompose.
/// Returns None for degenerate input (fewer than 3 distinct points or
/// zero area).
pub fn make_area(poly: &[(i64, i64)]) -> Option<Area> {
    let pts = normalize(poly);
    if pts.len() < 3 {
        return None;
    }
    let signed = signed_area(&pts);
    if signed == 0 {
        return None;
    }
    let pts = if signed > 0 { pts } else { let mut r = pts.clone(); r.reverse(); r };
    let pieces = if is_convex(&pts) {
        vec![Poly { aabb: aabb_of(&pts), pts: pts.clone() }]
    } else {
        ear_cut(&pts)
    };
    Some(Area { local: pts, pieces })
}

/// Twice the signed area (positive for CCW winding) — the exact integer
/// cross-product sum (no halving, no tolerance).
fn signed_area(pts: &[(i64, i64)]) -> i128 {
    let mut s: i128 = 0;
    for i in 0..pts.len() {
        let (x1, y1) = pts[i];
        let (x2, y2) = pts[(i + 1) % pts.len()];
        s += (x1 as i128) * (y2 as i128) - (x2 as i128) * (y1 as i128);
    }
    s
}

/// The convex test assumes CCW winding: an edge (a->b) supports the polygon
/// when the next vertex lies strictly left of the directed edge (cross > 0 —
/// exact integer; collinear spikes fail).
fn is_convex(pts: &[(i64, i64)]) -> bool {
    let n = pts.len();
    if n < 3 {
        return false;
    }
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        let c = pts[(i + 2) % n];
        if cross(b.0 - a.0, b.1 - a.1, c.0 - b.0, c.1 - b.1) <= 0 {
            return false;
        }
    }
    true
}

/// Decompose a simple CCW polygon into convex pieces via ear clipping.
fn ear_cut(pts_in: &[(i64, i64)]) -> Vec<Poly> {
    let mut pts: Vec<(i64, i64)> = pts_in.to_vec();
    let mut remaining: Vec<usize> = (0..pts.len()).collect();
    let mut pieces: Vec<Vec<(i64, i64)>> = Vec::new();
    let mut guard = 0;
    while remaining.len() > 3 && guard < 100000 {
        guard += 1;
        let mut cut = false;
        let len = remaining.len();
        for i in 0..len {
            if is_ear(&pts, &remaining, i) {
                let a = pts[remaining[(i + len - 1) % len]];
                let b = pts[remaining[i]];
                let c = pts[remaining[(i + 1) % len]];
                // Defensive: every emitted piece is convex (the ear test
                // guarantees it; normalize strips collinear points, so this
                // is practically unreachable).
                let tri = vec![a, b, c];
                debug_assert!(is_convex(&tri), "ear triangle is convex");
                pieces.push(tri);
                remaining.remove(i);
                cut = true;
                break;
            }
        }
        if !cut {
            // Degenerate leftover (collinear spikes, etc.): emit as one piece.
            let poly: Vec<(i64, i64)> =
                remaining.iter().map(|&i| pts[i]).collect();
            if poly.len() >= 3 && signed_area(&poly) != 0 {
                // Defensive: normalize strips collinear points, so a leftover
                // without ears is convex in practice (the two-ears theorem).
                debug_assert!(is_convex(&poly), "leftover piece is convex");
                pieces.push(poly);
            }
            break;
        }
    }
    if remaining.len() == 3 {
        let poly: Vec<(i64, i64)> =
            remaining.iter().map(|&i| pts[i]).collect();
        pieces.push(poly);
    }
    pieces
        .into_iter()
        .map(|p| Poly { aabb: aabb_of(&p), pts: p })
        .collect()
}

/// A vertex (previous, current, next) is an ear when it is convex and no
/// other vertex lies strictly inside the triangle it would cut.
fn is_ear(pts: &[(i64, i64)], rem: &[usize], i: usize) -> bool {
    let len = rem.len();
    let a = pts[rem[(i + len - 1) % len]];
    let b = pts[rem[i]];
    let c = pts[rem[(i + 1) % len]];
    if cross(b.0 - a.0, b.1 - a.1, c.0 - b.0, c.1 - b.1) <= 0 {
        return false;
    }
    for &j in rem.iter() {
        let vi = rem[(i + 1) % len];
        let vj = rem[(i + len - 1) % len];
        if j == vi || j == vj {
            continue;
        }
        let p = pts[j];
        if point_in_triangle(p, a, b, c) {
            return false;
        }
    }
    true
}

/// The cross product (b - a) x (c - a) in i128 (exact while |coord| < ~3e9;
/// the i128 product keeps the SIGN exact far beyond that).
fn cross(ax: i64, ay: i64, bx: i64, by: i64) -> i128 {
    (ax as i128) * (by as i128) - (ay as i128) * (bx as i128)
}

/// Strict interior test for a CCW triangle.
fn point_in_triangle(p: (i64, i64), a: (i64, i64), b: (i64, i64), c: (i64, i64)) -> bool {
    let e1 = cross(b.0 - a.0, b.1 - a.1, p.0 - a.0, p.1 - a.1);
    let e2 = cross(c.0 - b.0, c.1 - b.1, p.0 - b.0, p.1 - b.1);
    let e3 = cross(a.0 - c.0, a.1 - c.1, p.0 - c.0, p.1 - c.1);
    e1 > 0 && e2 > 0 && e3 > 0
}

/// SAT overlap of two convex CCW polygons.
pub fn polys_overlap(a: &Poly, b: &Poly) -> bool {
    for i in 0..a.pts.len() {
        let pa = a.pts[i];
        let pb = a.pts[(i + 1) % a.pts.len()];
        let normal = (-(pb.1 - pa.1), pb.0 - pa.0);
        if separated(&a.pts, &b.pts, normal) {
            return false;
        }
    }
    for i in 0..b.pts.len() {
        let pa = b.pts[i];
        let pb = b.pts[(i + 1) % b.pts.len()];
        let normal = (-(pb.1 - pa.1), pb.0 - pa.0);
        if separated(&a.pts, &b.pts, normal) {
            return false;
        }
    }
    true
}

/// Two convex polygons are separated when their projections along a normal do
/// not INTERIOR-overlap. Touching along a single point or edge (equal
/// extremes) is NOT overlap: interior intersection requires strict inequality
/// on EVERY axis, so separation is non-strict here (the f64 1e-9 band only
/// absorbed float noise on shared boundaries; integer touching is exact).
fn separated(
    a: &[(i64, i64)],
    b: &[(i64, i64)],
    normal: (i64, i64),
) -> bool {
    let (amin, amax) = project(a, normal);
    let (bmin, bmax) = project(b, normal);
    amax <= bmin || bmax <= amin
}

fn project(pts: &[(i64, i64)], normal: (i64, i64)) -> (i128, i128) {
    let mut min = i128::MAX;
    let mut max = i128::MIN;
    for (x, y) in pts {
        let d = (*x as i128) * (normal.0 as i128) + (*y as i128) * (normal.1 as i128);
        if d < min { min = d; }
        if d > max { max = d; }
    }
    (min, max)
}

/// Two areas (world-translated) overlap: AABB broad phase, then SAT per
/// convex-pair.
pub fn areas_overlap(a: &[Poly], b: &[Poly]) -> bool {
    for pa in a {
        for pb in b {
            if pa.aabb.overlaps(&pb.aabb) && polys_overlap(pa, pb) {
                return true;
            }
        }
    }
    false
}

/// A world point is inside the area.
pub fn area_contains(a: &[Poly], x: i64, y: i64) -> bool {
    for p in a {
        if !p.aabb.contains_point(x, y) {
            continue;
        }
        if point_in_poly(p, x, y) {
            return true;
        }
    }
    false
}

/// A world point is inside ONE convex piece (on-edge counts as inside) — the
/// narrow-phase primitive the visibility-graph planner's world tests count.
pub fn piece_contains(poly: &Poly, x: i64, y: i64) -> bool {
    point_in_poly(poly, x, y)
}

/// The Minkowski sum of the pieces with an axis-aligned rectangle centred on
/// the origin with half-extents (hx, hy) — the footprint inflation the
/// pathfinding bridge applies to its static obstacles, so the route keeps
/// the WALKER's footprint clear of the obstacle (mirroring the old cell
/// grid's square-overlap blocking; decision 20's contact model then owns
/// the dynamic encounters). For convex pieces the sum is the convex hull of
/// the pairwise vertex sums (a deterministic integer monotone chain); a zero
/// extent reproduces the piece.
pub fn inflated(pieces: &[Poly], hx: i64, hy: i64) -> Vec<Poly> {
    pieces
        .iter()
        .map(|piece| {
            let mut pts: Vec<(i64, i64)> = Vec::with_capacity(piece.pts.len() * 4);
            for (x, y) in &piece.pts {
                pts.push((*x + hx, *y + hy));
                pts.push((*x - hx, *y + hy));
                pts.push((*x - hx, *y - hy));
                pts.push((*x + hx, *y - hy));
            }
            let hull = convex_hull(&mut pts);
            if hull.len() < 3 {
                return piece.clone();
            }
            Poly { aabb: aabb_of(&hull), pts: hull }
        })
        .collect()
}

/// Andrew's monotone chain convex hull (CCW output; collinear points
/// dropped; deterministic on (x, y) order).
fn convex_hull(pts: &mut Vec<(i64, i64)>) -> Vec<(i64, i64)> {
    pts.sort();
    pts.dedup();
    let n = pts.len();
    if n < 3 {
        return pts.clone();
    }
    let mut hull: Vec<usize> = Vec::with_capacity(2 * n);
    for i in 0..n {
        while hull.len() >= 2
            && cross_pts(pts[hull[hull.len() - 2]], pts[hull[hull.len() - 1]], pts[i]) <= 0
        {
            hull.pop();
        }
        hull.push(i);
    }
    let lower = hull.len() + 1;
    for i in (0..n).rev() {
        while hull.len() >= lower
            && cross_pts(pts[hull[hull.len() - 2]], pts[hull[hull.len() - 1]], pts[i]) <= 0
        {
            hull.pop();
        }
        hull.push(i);
    }
    hull.pop(); // the closing vertex duplicates the first
    hull.iter().map(|&i| pts[i]).collect()
}

/// The cross product (b - a) x (c - a) in i128 (exact sign for the declared
/// integer scale).
fn cross_pts(a: (i64, i64), b: (i64, i64), c: (i64, i64)) -> i128 {
    ((b.0 - a.0) as i128) * ((c.1 - a.1) as i128) - ((b.1 - a.1) as i128) * ((c.0 - a.0) as i128)
}

/// Point in a CCW convex polygon (on-edge counts as inside — exact integer).
fn point_in_poly(poly: &Poly, x: i64, y: i64) -> bool {
    let n = poly.pts.len();
    for i in 0..n {
        let a = poly.pts[i];
        let b = poly.pts[(i + 1) % n];
        if cross(b.0 - a.0, b.1 - a.1, x - a.0, y - a.1) < 0 {
            return false;
        }
    }
    true
}

/// Dedupe consecutive duplicate vertices (closing vertex included or not)
/// and drop points collinear along a straight run (exact integer collinearity:
/// cross == 0 with the dot product pointing forward).
fn normalize(poly: &[(i64, i64)]) -> Vec<(i64, i64)> {
    let mut out: Vec<(i64, i64)> = Vec::new();
    for p in poly {
        if out.last() != Some(p) {
            out.push(*p);
        }
    }
    while out.len() > 1 && out.first().copied() == out.last().copied() {
        out.pop();
    }
    // Drop collinear middle points (a, b, c with b on segment ac).
    let mut cleaned: Vec<(i64, i64)> = Vec::new();
    let mut i = 0;
    while i < out.len() {
        let a = out[i];
        let b = out[(i + 1) % out.len()];
        let c = out[(i + 2) % out.len()];
        let col =
            cross(b.0 - a.0, b.1 - a.1, c.0 - b.0, c.1 - b.1) == 0
                && dot(b.0 - a.0, b.1 - a.1, c.0 - a.0, c.1 - a.1) > 0;
        if col {
            // b is a pass-through; skip it.
        } else {
            cleaned.push(b);
        }
        i += 1;
    }
    if cleaned.is_empty() {
        out
    } else {
        cleaned
    }
}

fn dot(ax: i64, ay: i64, bx: i64, by: i64) -> i128 {
    (ax as i128) * (bx as i128) + (ay as i128) * (by as i128)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: i64, y: i64, w: i64, h: i64) -> Vec<(i64, i64)> {
        vec![
            (x, y),
            (x + w, y),
            (x + w, y + h),
            (x, y + h),
        ]
    }

    // The plan's cliff: an L shape (concave), local units.
    const CLIFF: &[(i64, i64)] = &[
        (0, 0),
        (200, 0),
        (200, 64),
        (96, 64),
        (96, 128),
        (0, 128),
    ];

    #[test]
    fn convex_rect_is_a_single_piece() {
        let a = make_area(&rect(0, 0, 10, 5)).unwrap();
        assert_eq!(a.pieces.len(), 1);
        assert_eq!(a.pieces[0].pts.len(), 4);
        assert_eq!(a.aabb(), Aabb { min_x: 0, min_y: 0, max_x: 10, max_y: 5 });
    }

    #[test]
    fn concave_l_decomposes_into_convex_pieces() {
        let a = make_area(CLIFF).unwrap();
        assert!(a.pieces.len() >= 2, "concave polygon needs more than one piece");
        for p in &a.pieces {
            assert!(is_convex(&p.pts), "piece must be convex");
        }
        // The decomposition conserves area EXACTLY (the integer cross-product
        // sums per piece sum to the whole — no tolerance).
        let whole = signed_area(&a.local).abs();
        let sum: i128 = a.pieces.iter().map(|p| signed_area(&p.pts).abs()).sum();
        assert_eq!(whole, sum, "area conserved: {} vs {}", whole, sum);
    }

    #[test]
    fn overlapping_areas_detected() {
        let a = make_area(&rect(0, 0, 10, 10)).unwrap();
        let b = make_area(&rect(5, 5, 10, 10)).unwrap();
        assert!(areas_overlap(&a.translated(0, 0), &b.translated(0, 0)));
    }

    #[test]
    fn disjoint_areas_rejected_by_aabb() {
        let a = make_area(&rect(0, 0, 10, 10)).unwrap();
        let b = make_area(&rect(50, 50, 10, 10)).unwrap();
        assert!(!areas_overlap(&a.translated(0, 0), &b.translated(0, 0)));
    }

    #[test]
    fn concave_pocket_only_overlaps_when_reaching_it() {
        let l = make_area(CLIFF).unwrap();
        // A rectangle sitting in the pocket (x 96..200, y 64..128): touches
        // the L's inner corner only along an edge, no interior overlap.
        let pocket = make_area(&rect(96, 64, 104, 64)).unwrap();
        assert!(!areas_overlap(&l.translated(0, 0), &pocket.translated(0, 0)));
        // Nudge it into the body: real overlap now.
        let nudge = make_area(&rect(90, 60, 100, 60)).unwrap();
        assert!(areas_overlap(&l.translated(0, 0), &nudge.translated(0, 0)));
    }

    #[test]
    fn point_in_aab_but_outside_the_concave_polygon_is_not_inside() {
        // The cliff's AABB is (0,0)..(200,128). Its top-right quarter
        // (x 96..200, y 64..128) is a pocket cut out of the polygon: a point
        // there is inside the bounding box but outside every convex piece.
        let a = make_area(CLIFF).unwrap();
        let t = a.translated(0, 0);

        // The broad-phase box covering the whole area (union of the pieces'
        // AABBs) admits the point ...
        let (mut min_x, mut min_y) = (i64::MAX, i64::MAX);
        let (mut max_x, mut max_y) = (i64::MIN, i64::MIN);
        for p in &t {
            min_x = min_x.min(p.aabb.min_x);
            min_y = min_y.min(p.aabb.min_y);
            max_x = max_x.max(p.aabb.max_x);
            max_y = max_y.max(p.aabb.max_y);
        }
        let whole = Aabb { min_x, min_y, max_x, max_y };

        // ... and a point deep in the pocket is inside that AABB ...
        let (px, py) = (150, 96);
        assert!(whole.contains_point(px, py), "point should be inside the area AABB");
        // ... but is outside the polygon itself (no convex piece contains it).
        assert!(!area_contains(&t, px, py), "pocket point must not be inside the polygon");

        // A point in the solid body of the L is inside both.
        assert!(area_contains(&t, 40, 96));
    }

    #[test]
    fn translated_pieces_track_the_entity_position() {
        let a = make_area(&rect(0, 0, 10, 10)).unwrap();
        let t = a.translated(320, 128);
        assert_eq!(t[0].aabb, Aabb { min_x: 320, min_y: 128, max_x: 330, max_y: 138 });
        assert!(area_contains(&t, 325, 133));
        assert!(!area_contains(&t, 319, 127));
    }

    #[test]
    fn degenerate_input_is_rejected() {
        assert!(make_area(&[(0, 0), (1, 1)]).is_none());
        assert!(make_area(&[(0, 0), (1, 0), (2, 0)]).is_none());
        assert!(make_area(&[(0, 0), (0, 0), (1, 0), (1, 1)]).is_some());
    }

    #[test]
    fn cw_winding_is_normalized_to_ccw() {
        let cw = vec![
            (0, 0),
            (0, 10),
            (10, 10),
            (10, 0),
        ];
        let a = make_area(&cw).unwrap();
        assert!(signed_area(&a.local) > 0);
        assert_eq!(a.pieces.len(), 1);
    }
}
