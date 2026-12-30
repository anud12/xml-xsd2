//! The CollisionWorld service — the per-collision-`__instance` contact world
//! (plans/collision-extension-spec.md decision 4).
//!
//! Extraction of the collision surface out of the pathfinding extension: the
//! §3b contact pipeline (prune / passes / release), the swept clamp (CCD),
//! the touching predicate (the Minkowski footprint inflation) and the contact
//! table live BEHIND this service, keyed by the collision world's table key
//! (`<collision __instance>|<collision key>`). `js_host_api/entity_access.rs`
//! routes `__nativePathAdvance`'s chord pipeline and the `overlaps()` read
//! through it; `js_executor/visibility.rs` keeps its planner obstacle query
//! on [`CollisionWorld::static_obstacles_for`]. Behaviour parity with the
//! pre-extraction pipeline is the contract (the Stage_29/30/31/32 reference
//! crops stay byte-identical).
//!
//! Responsibility split (the spec's table): the participant set, `getArea`,
//! `isStatic`, the contact resolution (freeze / glide / head-on-hold), the
//! swept clamp and the touching predicate are collision's; goal semantics,
//! the planner, the chord generation (direction x speed) and the graph cache
//! generation stay with pathfinding.
//!
//! FIXED-POINT INTEGER MATH (decision 21): positions, velocities, half-
//! extents and contact axes are i64 integer units; TOUCHING IS EXACT (see
//! `collision.rs`).

use std::collections::{HashMap, HashSet};

use super::{EntityMap, area::{self, Aabb, Poly}, collision::{self, occupancy_candidates, world_generation, world_union, with_table, Mover, WorldTable}};
use crate::js_executor::visibility::{position_at, route_next_delta};

/// The f64 -> i64 integer-unit boundary conversion (decision 21): see
/// `area::unit` (rounding, half away from zero — the documented convention).
fn to_unit(v: f64) -> i64 {
    area::unit(v)
}

/// The contact outcome of a resolved chord (the `resolveChord` second
/// component — the sweep branch that produced the landing, for the cargo
/// pins).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContactOutcome {
    /// A clear chord: the unclamped end stands.
    Free,
    /// A forward-entry clamp (0 < t < 1): the step stopped on the expanded
    /// boundary (exact touching).
    Clamped,
    /// The doorstep hold (t = 0): the chord stalls on the touching start.
    Hold,
    /// The arrival-landing guard pulled the landing back to the last safe
    /// point on the chord (the boundary touch).
    Landed,
}

/// The resolved chord of a step: the written position, the absolute Q16 arc
/// progress after the step (advance semantics), the arrival flag and the
/// contact outcome.
#[derive(Debug, Clone)]
pub struct Chord {
    pub position: (i64, i64),
    pub progress: i64,
    pub arrived: bool,
    pub outcome: ContactOutcome,
}

/// One collision world: the snapshot of the `entities`-selected participants
/// for one tick, their goals, and the table key of the contact table.
pub struct CollisionWorld {
    /// The contact-table key (`<collision __instance>|<collision key>`): two
    /// pathfinding declarations referencing the SAME collision blueprint
    /// resolve contacts in ONE shared table (decision 2).
    key: String,
    movers: Vec<Mover>,
    goals: HashMap<String, (i64, i64)>,
}

impl CollisionWorld {
    /// Build the world snapshot from the entity store: every participant's
    /// live position (i64 integer world units — decision 21), its
    /// reserved-name areas (world translated), its walk direction (its
    /// route's next-step vector, zero when frozen or idle) and its moving
    /// flag (goal or active route).
    ///
    /// The walk state is read across ALL of the participant's route keys
    /// (deterministic key order): two pathfinding declarations referencing
    /// the SAME collision world resolve contacts in a single shared pass
    /// (decision 2) — the other declaration's mover must present its real
    /// walk direction (and leave the planner obstacle set), not look like
    /// a static.
    pub fn new(
        key: &str,
        entities: &EntityMap,
        participants: &[String],
        verdicts: &HashMap<String, bool>,
    ) -> CollisionWorld {
        let mut sorted: Vec<&str> = participants.iter().map(|s| s.as_str()).collect();
        sorted.sort();
        sorted.dedup();
        let mut movers: Vec<Mover> = Vec::new();
        let mut goals: HashMap<String, (i64, i64)> = HashMap::new();
        for pid in sorted {
            let Some(entity) = entities.get(pid) else { continue };
            let (px, py) = entity.position();
            let (px, py) = (to_unit(px), to_unit(py));
            let mut areas: Vec<Poly> = Vec::new();
            for (name, poly) in &entity.polygons {
                if name.starts_with(collision::AREA_PREFIX) {
                    if let Some(local) = area::make_area(&area::unit_pts(poly)) {
                        areas.extend(local.translated(px, py));
                    }
                }
            }
            let half = match union_aabb(&areas) {
                Some(a) => ((a.max_x - a.min_x) / 2, (a.max_y - a.min_y) / 2),
                None => (0, 0),
            };
            // The participant's walk state: the first ACTIVE route across
            // its declaring keys (sorted for determinism); a participant
            // without one is a static (no goal, no route).
            let walk = entity.pathfinding_routes.get("module").and_then(|values| {
                let mut keys: Vec<&String> = values.keys().collect();
                keys.sort();
                keys.into_iter()
                    .filter_map(|k| values.get(k))
                    .find(|r| r.goal.is_some() || r.has_route)
            });
            let (vel, moving, goal, base) = match walk {
                Some(route) => {
                    let moving = route.goal.is_some() || route.has_route;
                    let goal = route.goal.unwrap_or((px, py));
                    // The walk BASE is the route's arc position, not the
                    // store: mid-glide the store carries the clamped slide
                    // (the rendered position) while the base keeps advancing
                    // (the demo's basePos). i64 integer world units
                    // (decision 21).
                    let base = if route.has_route && route.polyline.len() >= 2 {
                        position_at(&route.polyline, route.progress)
                    } else {
                        (px, py)
                    };
                    let vel = if moving && route.has_route {
                        route_next_delta(&route.polyline, route.progress, base)
                    } else {
                        (0, 0)
                    };
                    (vel, moving, goal, base)
                }
                None => ((0, 0), false, (px, py), (px, py)),
            };
            goals.insert(pid.to_string(), goal);
            // Contactable: movers always; statics under their encounter
            // verdict (the static's own stamped config, else the world's
            // isStatic; undeclared => static blocks).
            let contactable = moving || verdicts.get(pid).copied().unwrap_or(true);
            movers.push(Mover {
                id: pid.to_string(),
                base,
                vel,
                half,
                areas,
                moving,
                contactable,
            });
        }
        CollisionWorld { key: key.to_owned(), movers, goals }
    }

    /// The contact-table key of this world.
    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn mover(&self, id: &str) -> Option<&Mover> {
        self.movers.iter().find(|m| m.id == id)
    }

    /// The footprint contract (decision 3): the mover resolves to >= 1
    /// registered area. Zero areas => the caller throws (no silent
    /// point-size fallback).
    pub fn has_footprint(&self, id: &str) -> bool {
        self.mover(id).map_or(false, |m| !m.areas.is_empty())
    }

    /// The mover's union half-extents (the sweep inflation), (0, 0) when
    /// area-less (the unreachable defensive default — the footprint contract
    /// fails fast first).
    fn self_half(&self, id: &str) -> (i64, i64) {
        self.mover(id).map(|m| m.half).unwrap_or((0, 0))
    }

    /// The traversable world: the union of every participant's areas.
    pub fn world_union(&self) -> Vec<Vec<Poly>> {
        world_union(&self.movers)
    }

    /// Run the contact table behind this world's key.
    pub fn with_table<T>(&self, f: impl FnOnce(&mut WorldTable) -> T) -> T {
        with_table(&self.key, f)
    }

    /// One §3b pipeline tick over the snapshot (the passes capped by
    /// `max_passes` — the collision config's `resolve.maxPasses` knob,
    /// decision 7; the default 4 is today's hardcoded cap). Returns the
    /// rendered position map plus the just-released set.
    pub fn tick(&self, max_passes: usize) -> (HashMap<String, (i64, i64)>, HashSet<String>) {
        self.with_table(|table| collision::tick_with(table, &self.movers, &self.goals, max_passes))
    }

    /// The planner's obstacle query (decision 4): the mover's
    /// footprint-INFLATED static polygons (the Minkowski sum with the
    /// mover's half-extents) over the contactable non-moving candidates
    /// (movers stay out of planner geometry — the contact model owns them).
    pub fn static_obstacles_for(&self, mover_id: &str) -> Vec<Vec<Poly>> {
        let self_half = self.self_half(mover_id);
        occupancy_candidates(&self.movers, mover_id)
            .iter()
            .filter(|m| !m.moving)
            .map(|m| area::inflated(&m.areas, self_half.0, self_half.1))
            .collect()
    }

    /// The swept-clamp candidate rects: the contactable non-moving
    /// candidates' AABBs EXPANDED by the mover's half-extents (the
    /// Minkowski sum — footprint inflation as AABBs).
    pub fn sweep_rects_for(&self, mover_id: &str) -> Vec<Aabb> {
        let self_half = self.self_half(mover_id);
        occupancy_candidates(&self.movers, mover_id)
            .iter()
            .filter(|m| !m.moving)
            .filter_map(|m| m.aabb())
            .map(|a| Aabb {
                min_x: a.min_x - self_half.0,
                min_y: a.min_y - self_half.1,
                max_x: a.max_x + self_half.0,
                max_y: a.max_y + self_half.1,
            })
            .collect()
    }

    /// The TOUCHING predicate (decision 4): the point `at` lies STRICTLY
    /// inside one of the mover's expanded static rects — the footprint
    /// (at ± half) strictly overlaps the static footprint (touching is NOT
    /// overlap — the §3b rect_overlap convention). The arrival-landing
    /// guard's rects are exactly these; the predicate is the shared
    /// boundary-touch test the guard is built on.
    pub fn touches(&self, mover_id: &str, at: (i64, i64)) -> bool {
        self.sweep_rects_for(mover_id)
            .iter()
            .any(|r| at.0 > r.min_x && at.0 < r.max_x && at.1 > r.min_y && at.1 < r.max_y)
    }

    /// The mover's CURRENT touching verdict (its base position against the
    /// expanded static rects).
    pub fn touching(&self, mover_id: &str) -> bool {
        match self.mover(mover_id) {
            Some(m) => self.touches(mover_id, m.base),
            None => false,
        }
    }

    /// Resolve one step CHORD (the `resolveChord` service op): swept clamp
    /// (CCD, spec §9) against the footprint-inflated static rects, then —
    /// when the step ARRIVES (`total` is Some and the pooled progress
    /// reaches it, or the caller lands the chord as a final commitment
    /// (`total` None — the direct-chord semantics) — the arrival-landing
    /// guard pulls the landing back to the last touching point.
    pub fn resolve_chord(
        &self,
        mover_id: &str,
        cur: (i64, i64),
        next: (i64, i64),
        progress: i64,
        speed_q16: i64,
        total: Option<i64>,
    ) -> Chord {
        let rects = self.sweep_rects_for(mover_id);
        let (stepped, progress, outcome) = match collision::swept_clamp_entry(cur, next, &rects) {
            Some(t) => (
                collision::swept_clamp_point(cur, next, t),
                progress.wrapping_add(area::unit(t * speed_q16 as f64)),
                if t == 0.0 { ContactOutcome::Hold } else { ContactOutcome::Clamped },
            ),
            None => (next, progress.wrapping_add(speed_q16), ContactOutcome::Free),
        };
        let arrived = match total {
            Some(total) => progress >= total,
            None => true,
        };
        let mut position = stepped;
        let mut outcome = outcome;
        if arrived {
            let guarded = collision::arrival_landing(cur, stepped, &rects);
            if guarded != stepped {
                outcome = ContactOutcome::Landed;
            }
            position = guarded;
        }
        Chord { position, progress, arrived, outcome }
    }

    /// The current contact set of the mover (the `overlaps()` read —
    /// decision 6): the ids in contact (frozen or gliding) with it, sorted.
    pub fn overlaps_of(&self, mover_id: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        self.with_table(|table| {
            for (a, b) in table.contacts.keys() {
                if a == mover_id {
                    out.push(b.clone());
                } else if b == mover_id {
                    out.push(a.clone());
                }
            }
        });
        out.sort();
        out.dedup();
        out
    }

    /// The area/registration generation (decision 5): bumps on entity
    /// add/remove, area register/change and x/y writes on non-moving
    /// participants. The pathfinding graph cache keys on it (plus its own
    /// participant changes) — a registered-area change invalidates ROUTES
    /// but not contacts, and a contact change does not invalidate routes.
    pub fn generation() -> u64 {
        world_generation()
    }
}

fn union_aabb(pieces: &[Poly]) -> Option<Aabb> {
    let mut out: Option<Aabb> = None;
    for p in pieces {
        out = Some(match out {
            None => p.aabb,
            Some(acc) => area::Aabb {
                min_x: acc.min_x.min(p.aabb.min_x),
                min_y: acc.min_y.min(p.aabb.min_y),
                max_x: acc.max_x.max(p.aabb.max_x),
                max_y: acc.max_y.max(p.aabb.max_y),
            },
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::state::{set_entity_area, Entity};
    use super::*;

    /// A 32x32-footprint entity at (x, y) (half-extents 16 — the Stage_30/31
    /// scene scale), registered under the reserved collision name.
    fn footed(id: &str, x: i64, y: i64) -> Entity {
        let mut e = Entity {
            id: id.into(),
            ..Entity::default()
        };
        e.number_map.insert("x".into(), x as f64);
        e.number_map.insert("y".into(), y as f64);
        e.polygons.insert(
            "__collision:0".into(),
            vec![(-16.0, -16.0), (16.0, -16.0), (16.0, 16.0), (-16.0, 16.0)],
        );
        e
    }

    fn scene(entries: &[(&str, i64, i64)]) -> EntityMap {
        let mut entities = EntityMap::new();
        for (id, x, y) in entries {
            entities.insert(id.to_string(), footed(id, *x, *y));
        }
        entities
    }

    // -- resolve_chord: parity with the pre-extraction pipeline ---------------

    /// The swept clamp is the shared pipeline's: a 103-unit step across a
    /// 32x32 static at (100, 0) clamps EXACTLY at the expanded boundary
    /// (68, 0) — the Minkowski rect 68..132 x -32..32 — and the outcome is
    /// Clamped; a clear chord lands Free.
    #[test]
    fn resolve_chord_clamps_like_the_pre_extraction_pipeline() {
        let entities = scene(&[("m", 0, 0), ("s", 100, 0)]);
        let world = CollisionWorld::new("svc-clamp|w", &entities, &["m".into(), "s".into()], &HashMap::new());
        let chord = world.resolve_chord("m", (0, 0), (103, 0), 0, 103, Some(103));
        assert_eq!(chord.position, (68, 0));
        assert_eq!(chord.outcome, ContactOutcome::Clamped);
        assert!(!chord.arrived);
        // A clear chord lands unchanged (Free).
        let chord = world.resolve_chord("m", (200, 0), (260, 0), 0, 60, None);
        assert_eq!(chord.position, (260, 0));
        assert_eq!(chord.outcome, ContactOutcome::Free);
        // The doorstep hold: the chord starts exactly on the face and
        // traverses it (t = 0 hold).
        let chord = world.resolve_chord("m", (68, 0), (171, 0), 0, 103, Some(103));
        assert_eq!(chord.position, (68, 0));
        assert_eq!(chord.outcome, ContactOutcome::Hold);
    }

    /// The arrival-landing guard: a corner-start chord whose end lands
    /// strictly inside the expanded rect rests at the TOUCHING start
    /// (outcome Landed) — the rest-on-patch convention.
    #[test]
    fn resolve_chord_arrival_guard_rests_touching() {
        let entities = scene(&[("m", 68, 0), ("s", 100, 0)]);
        let world = CollisionWorld::new("svc-guard|w", &entities, &["m".into(), "s".into()], &HashMap::new());
        let chord = world.resolve_chord("m", (68, 0), (100, 0), 0, 32, None);
        assert_eq!(chord.position, (68, 0), "the guarded landing rests at the touching start");
        assert_eq!(chord.outcome, ContactOutcome::Landed);
    }

    // -- the touching predicate + the static obstacle query -------------------

    #[test]
    fn touching_is_strict_interior_of_the_expanded_rects() {
        let entities = scene(&[("m", 90, 0), ("s", 100, 0)]);
        let world = CollisionWorld::new("svc-touch|w", &entities, &["m".into(), "s".into()], &HashMap::new());
        // m (90, 0) foot 74..106 vs s foot 84..116: strict overlap.
        assert!(world.touching("m"), "the footprints strictly overlap");
        assert!(world.touches("m", (90, 0)));
        // Exact touching (m at (68, 0): foot 52..84, s foot 84..116) is NOT
        // overlap (the rect_overlap convention).
        assert!(!world.touches("m", (68, 0)));
        // The static obstacle query: the footprint-inflated static polygons
        // (the Minkowski sum) over the contactable non-moving candidates.
        let obstacles = world.static_obstacles_for("m");
        assert_eq!(obstacles.len(), 1);
        let pts: Vec<(i64, i64)> = obstacles[0][0].pts.clone();
        assert!(pts.contains(&(68, -32)) && pts.contains(&(132, 32)), "the inflated rect: {:?}", pts);
    }

    // -- overlaps_of: the frozen/gliding contact set --------------------------

    /// The mover bumps a static (the closer freezes); the contact table then
    /// reports the pair BOTH ways, in id order.
    #[test]
    fn overlaps_of_reports_the_contact_set() {
        // The contact table is a process-wide static: take the state lock so
        // the parallel clear_state callers (collision_query, area_query, the
        // JS-driven tests) cannot wipe it mid-assertion.
        let _guard = crate::state::test_lock();
        let mut entities = scene(&[("mover", 90, 0), ("static", 100, 0)]);
        // The mover walks (a live route gives it the walk direction).
        let route = entities.get_mut("mover").unwrap().route_get_mut("module", "walk");
        route.goal = Some((300, 0));
        route.has_route = true;
        route.polyline = vec![(90, 0), (300, 0)];
        route.progress = 0;
        let mut world = CollisionWorld::new("svc-overlap|w", &entities,
            &["mover".into(), "static".into()], &HashMap::new());
        let (_, _) = world.tick(4);
        // The tick over the overlapping snapshot freezes the mover (the
        // closer); both sides report each other.
        assert_eq!(world.overlaps_of("mover"), vec!["static".to_string()]);
        assert_eq!(world.overlaps_of("static"), vec!["mover".to_string()]);
        // The frozen hold is the advance pipeline's contract (the closer
        // holds at its position; the release resumes on a later tick) —
        // pinned at the JS level by the bump-wait-release tests.
        let walker = world.with_table(|table| table.walkers.get("mover").cloned());
        assert!(walker.map_or(false, |w| w.frozen), "the closer freezes on the static");
    }

    // -- resolve_chord: the glide clamp ------------------------------------------

    /// The glide (decision 12 — the chord pipeline survives the moveTo
    /// removal; the pathfinding advance() steps resolve through it): an
    /// oblique chord crossing the rock's face clamps the NORMAL component to
    /// the exact touching value while the TANGENT keeps its progress — the
    /// glide emerges from the per-tick normal clamp (the oblique_step pin's
    /// chord semantics).
    #[test]
    fn resolve_chord_glide_clamps_the_normal_to_touching() {
        // The contact table is a process-wide static: take the state lock so
        // the parallel clear_state callers cannot wipe it mid-assertion.
        let _guard = crate::state::test_lock();
        let entities = scene(&[("m", 0, 40), ("s", 100, 0)]);
        let mut world = CollisionWorld::new("svc-glide|w", &entities, &["m".into(), "s".into()], &HashMap::new());
        let chord = world.resolve_chord("m", (0, 40), (110, 8), 0, 110, Some(110));
        // The forward-entry clamp lands on the west face (x = 68) with the
        // tangent progress kept: y = round(40 - 68/110 * 32) = 20.
        assert_eq!(chord.position, (68, 20));
        assert_eq!(chord.outcome, ContactOutcome::Clamped);
        // The landing TOUCHES the rock's face (never strictly overlaps).
        assert!(!world.touches("m", chord.position));
    }

    // -- the generation split (decision 5) ------------------------------------

    #[test]
    fn generation_bumps_on_area_change_and_re_stamps_are_quiet() {
        // The generation is a process-wide static: take the state lock so
        // the parallel JS-driven tests cannot bump it mid-assertion.
        let _guard = crate::state::test_lock();
        let before = CollisionWorld::generation();
        set_entity_area("gen-m", "__collision:0", vec![(0.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0)]);
        assert!(CollisionWorld::generation() > before, "an area change bumps the registration generation");
        // An identical re-stamp is a no-op (the per-advance re-registration).
        let stable = CollisionWorld::generation();
        set_entity_area("gen-m", "__collision:0", vec![(0.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0)]);
        assert_eq!(CollisionWorld::generation(), stable, "an unchanged re-stamp is quiet");
        // A contact change does not bump (the table is separate from the
        // registration generation).
        let entities = scene(&[("gen-m2", 0, 0)]);
        let world = CollisionWorld::new("svc-gen|w", &entities, &["gen-m2".into()], &HashMap::new());
        let g = CollisionWorld::generation();
        let (_, _) = world.tick(4);
        assert_eq!(CollisionWorld::generation(), g, "a pipeline tick never bumps the generation");
    }
}
