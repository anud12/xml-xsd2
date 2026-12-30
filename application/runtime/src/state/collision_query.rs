//! The decision-10/11 area-query ops of the collision extension view.
//!
//! Three READ ops on the collision family's entity view, every phase:
//!   - `overlapsAny(area)` — strict-INTERIOR overlap of the query area with
//!     ANY registered area of ANY participant (the world union: statics +
//!     movers), EXCLUDING the viewing entity's own areas. The FAST path:
//!     AABB broad phase + SAT first-hit (`area::polys_overlap`), short-
//!     circuits on the first hit, never computes an intersection polygon.
//!   - `overlapArea(area)` — `none` when free; the FIRST overlap's
//!     intersection polygon otherwise.
//!   - `overlappingEntities(area)` — the ids of ALL participants whose
//!     registered areas strictly-overlap the query, deduped by id and
//!     ordered id-ascending. The broad phase only (AABB + SAT per
//!     participant, first area hit per participant suffices — no clipping).
//!
//! Shared semantics:
//!   - the query area is ENTITY-LOCAL (the viewing entity's centre) — its
//!     world polygon is the points translated by the entity's LIVE x/y (the
//!     `getArea`/registration convention);
//!   - touching (edge/point) is NOT overlap — strict interior intersection,
//!     consistent with `area::polys_overlap` (no epsilon band anywhere);
//!   - multiple hits resolve in a deterministic order (sorted participant id,
//!     then the registered area's NUMERIC index — the BTreeMap's lexicographic
//!     order would put `__collision:10` before `__collision:2`);
//!   - the intersection polygon is clipped Sutherland–Hodgman (the registered
//!     convex pieces are the clippers — the query may be concave); the result
//!     is expressed in the VIEWING ENTITY's local frame (world intersection
//!     minus the entity's live x/y), centre-anchored like every area.
//!
//! FIXED-POINT INTEGER MATH (decision 21): the query points and the live
//! position cross the f64 boundary through `area::unit` (rounding, half away
//! from zero). The SH clip runs in EXACT RATIONALS (i128 numerators over
//! i128 positive denominators, gcd-normalised): the registered pieces and the
//! query points are integer, so every intermediate vertex is a rational — the
//! final vertices round back to integer units (the same half-away-from-zero
//! convention) before the dedupe/collinear/area cleanup. Touching is exact —
//! there is no epsilon anywhere.

use super::{
    area::{self, Poly},
    collision,
    EntityMap,
};

/// The viewing entity's query area in world units.
pub struct WorldQuery {
    /// The whole (possibly concave) polygon, world-translated — the
    /// Sutherland–Hodgman SUBJECT.
    pub whole: Vec<(i64, i64)>,
    /// Its convex pieces, world-translated — the broad/SAT phase.
    pub pieces: Vec<Poly>,
}

/// The viewing entity's query area translated to world space by its LIVE x/y.
/// `None` when the entity is absent or the points are degenerate (fewer than
/// 3 distinct points / zero area — the `make_area` contract).
pub fn world_query(entities: &EntityMap, viewer: &str, pts: &[(f64, f64)]) -> Option<WorldQuery> {
    let local = area::make_area(&area::unit_pts(pts))?;
    let (x, y) = entities.get(viewer)?.position();
    let (x, y) = (area::unit(x), area::unit(y));
    let whole: Vec<(i64, i64)> = local.local.iter().map(|(px, py)| (px + x, py + y)).collect();
    Some(WorldQuery {
        whole,
        pieces: local.translated(x, y),
    })
}

/// The participant areas in deterministic order: sorted participant id (the
/// viewer's OWN areas excluded — symmetric with the mover's footprint vs its
/// own chord), then the registered area's numeric index (`__collision:<i>`).
/// Each entry carries the participant id + one registered area's
/// world-translated convex pieces.
fn participant_areas(entities: &EntityMap, viewer: &str, participants: &[String]) -> Vec<(String, Vec<Poly>)> {
    let mut sorted: Vec<&str> = participants.iter().map(|s| s.as_str()).collect();
    sorted.sort();
    sorted.dedup();
    let mut out = Vec::new();
    for id in sorted {
        if id == viewer {
            continue;
        }
        let Some(entity) = entities.get(id) else { continue };
        let (x, y) = entity.position();
        let (x, y) = (area::unit(x), area::unit(y));
        let mut indexed: Vec<(i64, &Vec<(f64, f64)>)> = Vec::new();
        for (name, poly) in &entity.polygons {
            if let Some(rest) = name.strip_prefix(collision::AREA_PREFIX) {
                if let Ok(idx) = rest.parse::<i64>() {
                    indexed.push((idx, poly));
                }
            }
        }
        indexed.sort_by_key(|(idx, _)| *idx);
        for (_, poly) in indexed {
            if let Some(shape) = area::make_area(&area::unit_pts(poly)) {
                out.push((id.to_string(), shape.translated(x, y)));
            }
        }
    }
    out
}

/// `overlapsAny` — the FAST path: AABB broad phase + SAT first-hit,
/// short-circuits on the first hit, never computes an intersection polygon.
pub fn touches_any(entities: &EntityMap, viewer: &str, query: &WorldQuery, participants: &[String]) -> bool {
    for (_, areas) in participant_areas(entities, viewer, participants) {
        // areas_overlap is the AABB broad phase + the per-pair SAT, with the
        // strict-interior (touching-is-not-overlap) semantics baked in.
        if area::areas_overlap(&query.pieces, &areas) {
            return true;
        }
    }
    false
}

/// `overlapArea` — the FIRST overlap (deterministic order) clipped
/// Sutherland–Hodgman, in the VIEWER's local frame (world intersection minus
/// the entity's live x/y). `None` when free (or when every clip degenerates).
pub fn first_overlap(entities: &EntityMap, viewer: &str, query: &WorldQuery, participants: &[String]) -> Option<Vec<(i64, i64)>> {
    let (x, y) = entities.get(viewer)?.position();
    let (x, y) = (area::unit(x), area::unit(y));
    for (_, areas) in participant_areas(entities, viewer, participants) {
        // The hit determination mirrors areas_overlap (AABB + SAT first-hit).
        let hit = query.pieces.iter().any(|pa| {
            areas.iter().any(|pb| pa.aabb.overlaps(&pb.aabb) && area::polys_overlap(pa, pb))
        });
        if !hit {
            continue;
        }
        if let Some(poly) = clip_intersection(&query.whole, &areas) {
            // The world intersection minus the viewer's live x/y (the local
            // frame; centre-anchored like every area).
            return Some(poly.iter().map(|(px, py)| (px - x, py - y)).collect());
        }
    }
    None
}

/// `overlappingEntities` — the ids of ALL participants whose registered
/// areas STRICTLY overlap the query: deduped by id, ordered id-ascending
/// (the `participant_areas` order), the viewer's own areas excluded. The
/// broad phase only (AABB + SAT per participant) — the first area hit per
/// participant suffices, no clipping.
pub fn entities_in_area(entities: &EntityMap, viewer: &str, query: &WorldQuery, participants: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    // The entries arrive sorted + contiguous per participant (participant_areas
    // dedups the ids), so comparing against the last pushed id dedups without
    // a set.
    for (id, areas) in participant_areas(entities, viewer, participants) {
        if area::areas_overlap(&query.pieces, &areas) && out.last() != Some(&id) {
            out.push(id);
        }
    }
    out
}

// ---- the Sutherland–Hodgman clip (exact rationals) -------------------------

/// A rational point: (x_num, y_num, den) with den > 0, gcd-normalised.
type Rp = (i128, i128, i128);

fn gcd(a: i128, b: i128) -> i128 {
    let mut a = a.abs();
    let mut b = b.abs();
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    if a == 0 { 1 } else { a }
}

fn norm(p: (i128, i128, i128)) -> Rp {
    let (mut xn, mut yn, mut d) = p;
    if d < 0 {
        xn = -xn;
        yn = -yn;
        d = -d;
    }
    let g = gcd(gcd(xn, yn), d);
    if g > 1 {
        (xn / g, yn / g, d / g)
    } else {
        (xn, yn, d)
    }
}

fn rp(x: i64, y: i64) -> Rp {
    (x as i128, y as i128, 1)
}

/// cross(b-a, p-a) as an integer numerator over p's (positive) denominator —
/// the sign is what the half-plane test needs.
fn cross_with(a: (i64, i64), b: (i64, i64), p: &Rp) -> i128 {
    (b.0 - a.0) as i128 * (p.1 - (a.1 as i128) * p.2) - (b.1 - a.1) as i128 * (p.0 - (a.0 as i128) * p.2)
}

/// The intersection of the segment p→q with the line through a,b (the clip
/// edge), as an exact rational point (a shared denominator).
fn line_intersection(a: (i64, i64), b: (i64, i64), p: &Rp, q: &Rp) -> Rp {
    let cp = cross_with(a, b, p);
    let cq = cross_with(a, b, q);
    // t = cp / (cp - cq) over the rational numerators:
    // t = (cp * q.d) / (cp * q.d - cq * p.d)
    let a_num = cp * q.2;
    let b_num = cq * p.2;
    let t_den = a_num - b_num;
    // point = p + t * (q - p); (q - p) over (p.d * q.d):
    let dx_num = q.0 * p.2 - p.0 * q.2;
    let dy_num = q.1 * p.2 - p.1 * q.2;
    let den = p.2 * t_den;
    let x_num = p.0 * t_den + a_num * dx_num;
    let y_num = p.1 * t_den + a_num * dy_num;
    norm((x_num, y_num, den))
}

/// Round a rational to the integer-unit domain: half away from zero (the
/// `area::unit` convention).
fn round_ratio(n: i128, d: i128) -> i64 {
    let n2 = n * 2;
    if n >= 0 {
        ((n2 + d) / (2 * d)) as i64
    } else {
        -(((-n2 + d) / (2 * d)) as i64)
    }
}

/// The clipped polygon: round the rationals to integer units, then dedupe
/// consecutive duplicates, drop collinear midpoints and reject a degenerate
/// result (fewer than 3 vertices or zero area).
fn clean(poly: &[Rp]) -> Option<Vec<(i64, i64)>> {
    let pts: Vec<(i64, i64)> = poly.iter().map(|(x, y, d)| (round_ratio(*x, *d), round_ratio(*y, *d))).collect();
    let mut deduped: Vec<(i64, i64)> = Vec::with_capacity(pts.len());
    for p in &pts {
        if deduped.last() != Some(p) {
            deduped.push(*p);
        }
    }
    if deduped.len() > 1 && deduped.first() == deduped.last() {
        deduped.pop();
    }
    if deduped.len() < 3 {
        return None;
    }
    // drop collinear midpoints (cross == 0)
    let mut out: Vec<(i64, i64)> = Vec::with_capacity(deduped.len());
    let n = deduped.len();
    for i in 0..n {
        let a = deduped[(i + n - 1) % n];
        let b = deduped[i];
        let c = deduped[(i + 1) % n];
        let cross = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
        if cross != 0 {
            out.push(b);
        }
    }
    if out.len() < 3 {
        return None;
    }
    // zero area?
    let mut s: i128 = 0;
    for i in 0..out.len() {
        let (x1, y1) = out[i];
        let (x2, y2) = out[(i + 1) % out.len()];
        s += (x1 as i128) * (y2 as i128) - (x2 as i128) * (y1 as i128);
    }
    if s == 0 {
        return None;
    }
    Some(out)
}

/// The clip: the subject (the whole query polygon) clipped by the hit area's
/// convex pieces. Sequential clipping by the pieces is the direct reading
/// ("the registered convex pieces are the clippers"); when it degenerates
/// (the pieces partition a concave area — the sequential intersection of
/// disjoint pieces is empty), fall back to clipping the subject by each piece
/// independently and keep the FIRST non-degenerate piece (deterministic:
/// index order).
fn clip_intersection(subject: &[(i64, i64)], pieces: &[Poly]) -> Option<Vec<(i64, i64)>> {
    let sub: Vec<Rp> = subject.iter().map(|(x, y)| rp(*x, *y)).collect();
    let clipper = |piece: &Poly| -> Vec<Rp> { piece.pts.iter().map(|(x, y)| rp(*x, *y)).collect() };

    // 1) the sequential clip (all pieces in index order).
    let mut acc = sub.clone();
    'sequential: for piece in pieces {
        acc = clip_halfplanes(&acc, &clipper(piece));
        if acc.len() < 3 {
            break 'sequential;
        }
    }
    if acc.len() >= 3 {
        if let Some(poly) = clean(&acc) {
            return Some(poly);
        }
    }
    // 2) the per-piece fallback (the first non-degenerate piece wins).
    for piece in pieces {
        let one = clip_halfplanes(&sub, &clipper(piece));
        if one.len() >= 3 {
            if let Some(poly) = clean(&one) {
                return Some(poly);
            }
        }
    }
    None
}

/// One Sutherland–Hodgman pass: clip `subject` by the convex `clip` polygon
/// (inside = cross >= 0 for the clip's CCW winding — `make_area` normalises).
fn clip_halfplanes(subject: &[Rp], clip: &[Rp]) -> Vec<Rp> {
    let mut output = subject.to_vec();
    let n = clip.len();
    for i in 0..n {
        let a = (clip[i].0 as i64, clip[i].1 as i64);
        let b = (clip[(i + 1) % n].0 as i64, clip[(i + 1) % n].1 as i64);
        let input = std::mem::take(&mut output);
        output = Vec::with_capacity(input.len() + 1);
        let m = input.len();
        for k in 0..m {
            let p = input[k];
            let q = input[(k + 1) % m];
            let p_in = cross_with(a, b, &p) >= 0;
            if p_in {
                output.push(p);
            }
            if p_in != (cross_with(a, b, &q) >= 0) {
                output.push(line_intersection(a, b, &p, &q));
            }
        }
        if output.is_empty() {
            break;
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{area_query::set_entity_area, ensure_entity, entity_map, test_lock};

    /// The scene: the viewer "mover" at (100, 100) with a 32x32 footprint;
    /// "rock-a" at (140, 100) and "rock-b" at (140, 140), both 32x32.
    /// Registered areas are entity-local (centre-anchored); the world
    /// placement translates by the live x/y (the registration convention).
    /// Returns the serialising guard — the CALLER holds it for the whole test
    /// (the store is global and the tests run in parallel).
    fn scene() -> std::sync::MutexGuard<'static, ()> {
        let g = test_lock();
        crate::state::clear_state();
        {
            let mut entities = entity_map().lock().unwrap();
            for (id, x, y) in [("mover", 100.0, 100.0), ("rock-a", 140.0, 100.0), ("rock-b", 140.0, 140.0)] {
                let e = ensure_entity(&mut entities, id);
                e.number_map.insert("x".into(), x);
                e.number_map.insert("y".into(), y);
            }
        }
        let foot = vec![(-16.0, -16.0), (16.0, -16.0), (16.0, 16.0), (-16.0, 16.0)];
        for id in ["mover", "rock-a", "rock-b"] {
            set_entity_area(id, "__collision:0", foot.clone());
        }
        g
    }

    fn parts(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    fn query(pts: &[(f64, f64)]) -> WorldQuery {
        let entities = entity_map().lock().unwrap();
        world_query(&entities, "mover", pts).expect("query")
    }

    /// The vertices as a sorted set (the SH output order is deterministic but
    /// not the order the pins read best in).
    fn sorted(mut poly: Vec<(i64, i64)>) -> Vec<(i64, i64)> {
        poly.sort();
        poly
    }

    #[test]
    fn touches_any_is_strict_interior_and_excludes_self() {
        let _g = scene();
        let participants = parts(&["mover", "rock-a", "rock-b"]);
        // A 60x60 query centred at the mover's (100,100): world 70..130 x
        // 70..130 — rock-a (124..156 x 84..116) overlaps it (124..130 x
        // 84..116).
        let q = query(&[(-30.0, -30.0), (30.0, -30.0), (30.0, 30.0), (-30.0, 30.0)]);
        assert!(touches_any(&entity_map().lock().unwrap(), "mover", &q, &participants));
        // The query's EAST edge exactly on rock-a's west face (x = 124):
        // TOUCHING is NOT overlap.
        let q = query(&[(-30.0, -30.0), (24.0, -30.0), (24.0, 30.0), (-30.0, 30.0)]);
        assert!(!touches_any(&entity_map().lock().unwrap(), "mover", &q, &participants));
        // A query far from every rock: free.
        let q = query(&[(-90.0, -90.0), (-60.0, -90.0), (-60.0, -60.0), (-90.0, -60.0)]);
        assert!(!touches_any(&entity_map().lock().unwrap(), "mover", &q, &participants));
        // SELF-area exclusion: the query IS the mover's own 32x32 footprint
        // (world 84..116) — it overlaps the mover's OWN registered area but
        // no other participant (rock-a starts at 124).
        let q = query(&[(-16.0, -16.0), (16.0, -16.0), (16.0, 16.0), (-16.0, 16.0)]);
        assert!(!touches_any(&entity_map().lock().unwrap(), "mover", &q, &participants));
    }

    #[test]
    fn first_overlap_is_deterministic_and_exact() {
        let _g = scene();
        let participants = parts(&["mover", "rock-a", "rock-b"]);
        // A query spanning BOTH rocks (world 70..130 x 60..140): the sorted
        // participant id order picks rock-a (124..156 x 84..116) — the
        // intersection (124..130 x 84..116) in the mover's local frame.
        let q = query(&[(-30.0, -40.0), (30.0, -40.0), (30.0, 40.0), (-30.0, 40.0)]);
        let got = first_overlap(&entity_map().lock().unwrap(), "mover", &q, &participants).expect("overlap");
        assert_eq!(sorted(got), vec![(24, -16), (24, 16), (30, -16), (30, 16)]);
        // Free: none.
        let q = query(&[(-90.0, -90.0), (-60.0, -90.0), (-60.0, -60.0), (-90.0, -60.0)]);
        assert!(first_overlap(&entity_map().lock().unwrap(), "mover", &q, &participants).is_none());
        // The query translated by the LIVE x/y: moving the mover to (200,100)
        // shifts the query world +100 — rock-a (124..156) no longer overlaps
        // (180..230).
        {
            let mut entities = entity_map().lock().unwrap();
            ensure_entity(&mut entities, "mover").number_map.insert("x".into(), 200.0);
        }
        let q = query(&[(-30.0, -30.0), (30.0, -30.0), (30.0, 30.0), (-30.0, 30.0)]);
        assert!(first_overlap(&entity_map().lock().unwrap(), "mover", &q, &participants).is_none());
    }

    #[test]
    fn first_overlap_order_is_participant_id_then_area_index() {
        let _g = scene();
        // "dual" carries TWO registered areas whose lexicographic order
        // (__collision:10 < __collision:2) disagrees with the NUMERIC order:
        // area 2 at world (116..124 x 86..94) and area 10 at world
        // (126..134 x 96..104) — both overlap the query; the numeric order
        // picks area 2.
        {
            let mut entities = entity_map().lock().unwrap();
            let e = ensure_entity(&mut entities, "dual");
            e.number_map.insert("x".into(), 120.0);
            e.number_map.insert("y".into(), 90.0);
        }
        set_entity_area("dual", "__collision:2", vec![(-4.0, -4.0), (4.0, -4.0), (4.0, 4.0), (-4.0, 4.0)]);
        set_entity_area("dual", "__collision:10", vec![(6.0, 6.0), (14.0, 6.0), (14.0, 14.0), (6.0, 14.0)]);
        let participants = parts(&["mover", "dual"]);
        // The query (world 70..130 x 70..130): area 2 (116..124 x 86..94)
        // overlaps; area 10 (126..134 x 96..104) overlaps too — area 2 wins
        // (numeric index order). The intersection in the mover's local frame:
        // world (116..124 x 86..94) minus (100, 100).
        let q = query(&[(-30.0, -30.0), (30.0, -30.0), (30.0, 30.0), (-30.0, 30.0)]);
        let got = first_overlap(&entity_map().lock().unwrap(), "mover", &q, &participants).expect("overlap");
        assert_eq!(sorted(got), vec![(16, -14), (16, -6), (24, -14), (24, -6)]);
    }

    #[test]
    fn concave_query_clips_to_the_arm_intersection() {
        let _g = scene();
        let participants = parts(&["mover", "rock-a"]);
        // The L query (local): the top bar (-50..30 x -10..10) + the left
        // stub (-50..-30 x 10..30) — world (50..130 x 90..110) + (50..70 x
        // 110..130). Only the top bar's right end reaches rock-a
        // (124..156 x 84..116): the intersection (124..130 x 90..110) — the
        // concave subject clips cleanly (the notch lies outside the clip).
        let q = query(&[
            (-50.0, -10.0), (30.0, -10.0), (30.0, 10.0), (-30.0, 10.0), (-30.0, 30.0), (-50.0, 30.0),
        ]);
        let got = first_overlap(&entity_map().lock().unwrap(), "mover", &q, &participants).expect("overlap");
        assert_eq!(sorted(got), vec![(24, -10), (24, 10), (30, -10), (30, 10)]);
    }

    #[test]
    fn query_follows_the_live_position() {
        let _g = scene();
        let participants = parts(&["mover", "rock-a"]);
        // The same query at (100,100) overlaps rock-a; at (60,100) it is
        // clear (world 30..90 x 70..130 vs rock-a 124..156).
        let q = query(&[(-30.0, -30.0), (30.0, -30.0), (30.0, 30.0), (-30.0, 30.0)]);
        assert!(touches_any(&entity_map().lock().unwrap(), "mover", &q, &participants));
        {
            let mut entities = entity_map().lock().unwrap();
            ensure_entity(&mut entities, "mover").number_map.insert("x".into(), 60.0);
        }
        let q = query(&[(-30.0, -30.0), (30.0, -30.0), (30.0, 30.0), (-30.0, 30.0)]);
        assert!(!touches_any(&entity_map().lock().unwrap(), "mover", &q, &participants));
    }

    #[test]
    fn entities_in_area_is_sorted_and_deduped() {
        let _g = scene();
        // "dual" carries TWO registered areas whose lexicographic order
        // (__collision:10 < __collision:2) disagrees with the NUMERIC order —
        // BOTH overlap the 60x60 query, but the dedup yields ONE id.
        {
            let mut entities = entity_map().lock().unwrap();
            let e = ensure_entity(&mut entities, "dual");
            e.number_map.insert("x".into(), 120.0);
            e.number_map.insert("y".into(), 90.0);
        }
        set_entity_area("dual", "__collision:2", vec![(-4.0, -4.0), (4.0, -4.0), (4.0, 4.0), (-4.0, 4.0)]);
        set_entity_area("dual", "__collision:10", vec![(6.0, 6.0), (14.0, 6.0), (14.0, 14.0), (6.0, 14.0)]);
        let participants = parts(&["mover", "rock-a", "rock-b", "dual"]);
        // The 60x60 query (world 70..130 x 70..130) overlaps rock-a, rock-b
        // AND the dual's two areas — the result is the sorted, deduped id
        // list (the dual's two areas collapse to ONE id).
        let q = query(&[(-30.0, -30.0), (30.0, -30.0), (30.0, 30.0), (-30.0, 30.0)]);
        let got = entities_in_area(&entity_map().lock().unwrap(), "mover", &q, &participants);
        assert_eq!(got, vec!["dual".to_string(), "rock-a".to_string(), "rock-b".to_string()]);
    }

    #[test]
    fn entities_in_area_strict_exclusion_and_live_position() {
        let _g = scene();
        let participants = parts(&["mover", "rock-a", "rock-b"]);
        // VIEWER-EXCLUSION: the query IS the mover's own 32x32 footprint
        // (world 84..116) — it overlaps the mover's OWN registered area but
        // no other participant (rock-a starts at x=124) -> empty.
        let q = query(&[(-16.0, -16.0), (16.0, -16.0), (16.0, 16.0), (-16.0, 16.0)]);
        assert!(entities_in_area(&entity_map().lock().unwrap(), "mover", &q, &participants).is_empty());
        // TOUCHING is NOT overlap: the query's east edge exactly on rock-a's
        // west face (x = 124) — world 70..124 — both rocks touch, neither
        // strictly overlaps -> empty.
        let q = query(&[(-30.0, -30.0), (24.0, -30.0), (24.0, 30.0), (-30.0, 30.0)]);
        assert!(entities_in_area(&entity_map().lock().unwrap(), "mover", &q, &participants).is_empty());
        // LIVE-POSITION: the query translated by the LIVE x/y — at (100,100)
        // the 60x60 query hits both rocks; moving the mover to (200,100)
        // shifts the query world to 170..230, clear of both (124..156).
        let q = query(&[(-30.0, -30.0), (30.0, -30.0), (30.0, 30.0), (-30.0, 30.0)]);
        assert_eq!(entities_in_area(&entity_map().lock().unwrap(), "mover", &q, &participants),
            vec!["rock-a".to_string(), "rock-b".to_string()]);
        {
            let mut entities = entity_map().lock().unwrap();
            ensure_entity(&mut entities, "mover").number_map.insert("x".into(), 200.0);
        }
        let q = query(&[(-30.0, -30.0), (30.0, -30.0), (30.0, 30.0), (-30.0, 30.0)]);
        assert!(entities_in_area(&entity_map().lock().unwrap(), "mover", &q, &participants).is_empty());
    }
}
