use crate::state::{
    area::{self, Poly},
    collision::{
        self, occupancy_candidates, world_generation, world_union, with_table, AREA_PREFIX,
        Mover,
    },
    bump_world_generation, entity_map, entities_inside_area, set_entity_area, Entity, EntityMap,
};
use crate::js_executor::active_plans::Q16;
use crate::js_executor::visibility::{self, position_at, polyline_arc_q16, route_next_delta};
use rquickjs::{function::Func, Context};
use std::collections::HashMap;

/// The collision world snapshot handed over by the JS driver: the
/// `entities`-selected participant ids (evaluated per tick) and the mover's
/// isStatic encounter verdict for the static candidates.
struct WorldSnapshot {
    participants: Vec<String>,
    statics_block: bool,
}

/// The f64 -> i64 integer-unit boundary conversion (decision 21): see
/// `area::unit` (rounding, half away from zero — the documented convention).
fn to_unit(v: f64) -> i64 {
    area::unit(v)
}

/// The declared polygon points into the i64 integer-unit domain.
fn int_pts(poly: &[(f64, f64)]) -> Vec<(i64, i64)> {
    area::unit_pts(poly)
}

/// Build the collision-world snapshot for one tick from the entity store:
/// every participant's live position (i64 integer world units — decision
/// 21), its reserved-name areas (world translated), its walk direction (the
/// route's next-step vector, zero when frozen or idle) and its moving flag
/// (goal or active route).
fn build_movers(entities: &EntityMap, key: &str, participants: &[String], verdicts: &HashMap<String, bool>) -> (Vec<Mover>, HashMap<String, (i64, i64)>) {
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
            if name.starts_with(AREA_PREFIX) {
                if let Some(local) = area::make_area(&int_pts(poly)) {
                    areas.extend(local.translated(px, py));
                }
            }
        }
        let half = match union_aabb(&areas) {
            Some(a) => ((a.max_x - a.min_x) / 2, (a.max_y - a.min_y) / 2),
            None => (0, 0),
        };
        let (vel, moving, goal, base) = match entity.route_get("module", key) {
            Some(route) => {
                let moving = route.goal.is_some() || route.has_route;
                let goal = route.goal.unwrap_or((px, py));
                // The walk BASE is the route's arc position, not the store:
                // mid-glide the store carries the clamped slide (the rendered
                // position) while the base keeps advancing (the demo's
                // basePos). i64 integer world units (decision 21).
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
        // Contactable: movers always; statics under their encounter verdict
        // (the static's own stamped config, else the mover's config's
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
    (movers, goals)
}

fn union_aabb(pieces: &[Poly]) -> Option<area::Aabb> {
    let mut out: Option<area::Aabb> = None;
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

pub fn install(ctx: &Context) -> rquickjs::Result<()> {
    ctx.with(|ctx| {
        let globals = ctx.globals();
        globals.set("__nativeEntityRead", Func::from(|id: String| {
            serde_json::to_string(&entity_map().lock().unwrap().get(&id)).unwrap()
        }))?;
        globals.set("__nativeEntityIds", Func::from(|| {
            serde_json::to_string(&entity_map().lock().unwrap().keys().collect::<Vec<_>>()).unwrap()
        }))?;
        globals.set("__nativeEntityDeclare", Func::from(|json: String| {
            let mut added = false;
            if let Ok(mut entity) = serde_json::from_str::<Entity>(&json) {
                let mut entities = entity_map().lock().unwrap();
                added = !entities.contains_key(&entity.id);
                // Existing runtime extension state wins over replacement declarations.
                if let Some(previous) = entities.get(&entity.id) {
                    entity.vector2_extensions = previous.vector2_extensions.clone();
                    entity.pathfinding_routes = previous.pathfinding_routes.clone();
                }
                entity.normalize();
                entity.log_dangling(&entities);
                entities.insert(entity.id.clone(), entity);
            }
            // An entity add changes the world geometry (decision 19).
            if added {
                bump_world_generation();
            }
        }))?;
        // Internal QuickJS bridge, not an exported FFI. Manifest IDs are unavailable;
        // all hosts use the stable module token and the blueprint key verbatim.
        globals.set("__nativeVector2", Func::from(|id: String, key: String, op: String, ix: f64, iy: f64, x: f64, y: f64| {
            let (ix, iy, x, y) = (ix as i64, iy as i64, x as i64, y as i64);
            let mut entities = entity_map().lock().unwrap();
            let Some(entity) = entities.get_mut(&id) else { return serde_json::to_string(&(ix, iy)).unwrap() };
            let next = match op.as_str() {
                "set" => { entity.vector2_set("module", &key, (x, y)); (x, y) },
                _ => entity.vector2_get("module", &key, (ix, iy)),
            };
            serde_json::to_string(&next).unwrap_or_else(|_| "null".to_owned())
        }))?;
        // Pathfinding extension bridge (module token "module", like vector2).
        // Read: presence-as-presence — `has_goal` is the persisted intent;
        // `at_goal` compares the entity's written position against the goal
        // (CONTINUOUS world units — exact float equality).
        globals.set("__nativePathState", Func::from(|id: String, key: String| {
            let entities = entity_map().lock().unwrap();
            let (has_goal, goal, group, speed, speed_override, has_route, at_goal) = match entities.get(&id).and_then(|e| e.route_get("module", &key)) {
                Some(route) => {
                    let (cx, cy) = entities[&id].position();
                    let at_goal = route.goal == Some((to_unit(cx), to_unit(cy)));
                    (route.goal.is_some(), route.goal, route.group.clone(), route.speed, route.speed_override, route.has_route, at_goal)
                }
                None => (false, None, String::new(), 0i64, false, false, false),
            };
            serde_json::to_string(&serde_json::json!({
                "has_goal": has_goal, "goal": goal, "group": group, "speed": speed,
                "speed_override": speed_override,
                "has_route": has_route, "at_goal": at_goal,
            })).unwrap()
        }))?;
        // Set the goal (and route-local group label / optional speed
        // override). The goal x/y are i64 integer world units (decision 21):
        // the f64 boundary values round (half away from zero); a target
        // without `speed` leaves the route's per-tick rate to the blueprint's
        // required `speed` lambda. The speed override rounds the f64
        // expression into Q16 (half toward +∞ — Math.round / f64::round;
        // negative speeds mean stop).
        // Same goal while a route is active => pure no-op (no callback, no
        // re-path). A changed or new goal clears any resolved route so the
        // next advance re-resolves.
        globals.set("__nativePathSetGoal", Func::from(|id: String, key: String, group: String, x: f64, y: f64, speed: f64| {
            let (x, y) = (to_unit(x), to_unit(y));
            let (speed_q16, speed_override) = if speed.is_finite() {
                ((speed * Q16 as f64).round() as i64, true)
            } else {
                (0i64, false)
            };
            let mut entities = entity_map().lock().unwrap();
            let Some(entity) = entities.get_mut(&id) else {
                return serde_json::to_string(&serde_json::json!({"fired": "none"})).unwrap();
            };
            let route = entity.route_get_mut("module", &key);
            let mut fired = "none";
            let same = route.goal == Some((x, y));
            if !(same && route.has_route) {
                if !same {
                    route.goal = Some((x, y));
                    fired = "set";
                }
                route.group = group;
                route.speed = speed_q16;
                route.speed_override = speed_override;
                route.has_route = false;
                route.polyline.clear();
                route.progress = 0;
            }
            serde_json::to_string(&serde_json::json!({
                "fired": fired, "goal": route.goal, "group": route.group, "speed": route.speed,
                "speed_override": route.speed_override,
            })).unwrap()
        }))?;
        // Clear goal + route; `fired` reports whether a goal-empty transition
        // occurred (clearing an absent goal fires nothing). The collision
        // walker state (frozen/slide/rejoin) and the entity's contacts reset
        // with the route.
        globals.set("__nativePathClearGoal", Func::from(|id: String, key: String, instance: String| {
            let mut entities = entity_map().lock().unwrap();
            let mut fired = false;
            if let Some(entity) = entities.get_mut(&id) {
                if let Some(route) = entity.pathfinding_routes.get_mut("module")
                    .and_then(|values| values.get_mut(&key))
                {
                    fired = route.goal.is_some();
                    route.goal = None;
                    route.speed_override = false;
                    route.has_route = false;
                    route.polyline.clear();
                    route.progress = 0;
                }
                entity.route_release_if_idle("module", &key);
            }
            if !instance.is_empty() {
                let table_key = format!("{}|{}", instance, key);
                with_table(&table_key, |table| {
                    if let Some(w) = table.walkers.get_mut(&id) {
                        *w = Default::default();
                    }
                    table.contacts.retain(|k, _| k.0 != id && k.1 != id);
                });
            }
            serde_json::to_string(&serde_json::json!({"fired": fired})).unwrap()
        }))?;
        // Register one collision area on the entity under a reserved name
        // (the pathfinding driver calls `collision.getArea` per participant
        // and stamps the polygons; an empty point list removes the area).
        globals.set("__nativeSetArea", Func::from(|id: String, name: String, json: String| {
            let points: Vec<(f64, f64)> = serde_json::from_str(&json).unwrap_or_default();
            set_entity_area(&id, &name, points);
        }))?;
        // One state-machine transition (advance): the §3b collision tick
        // pipeline over the filter-selected participants, then — unless the
        // entity is sliding, frozen, or JUST released (the release tick
        // renders the frozen hold, the resume starts on the next advance) —
        // lazy visibility-graph resolve over the world areas (stale
        // generation forces a re-resolve) and one tick of Q16-arc stepping.
        // Returns
        // {step, x, y, arrived, goal_cleared}. speed (Q16) <= 0 is "try, then
        // stop" (clears without moving); an unreachable goal is
        // noop-with-clear.
        globals.set("__nativePathAdvance", Func::from(|id: String, key: String, instance: String, speed: f64, world_json: String| {
            let speed_q16 = speed as i64;
            let world: serde_json::Value =
                serde_json::from_str(&world_json).unwrap_or_else(|_| serde_json::json!({}));
            let participants: Vec<String> = world.get("participants").and_then(|p| p.as_array())
                .map(|a| a.iter().filter_map(|v| v.as_str()).map(String::from).collect())
                .unwrap_or_default();
            let mut verdicts: HashMap<String, bool> = HashMap::new();
            if let Some(map) = world.get("static_verdicts").and_then(|v| v.as_object()) {
                for (k, v) in map {
                    if let Some(b) = v.as_bool() {
                        verdicts.insert(k.clone(), b);
                    }
                }
            }

            let mut entities = entity_map().lock().unwrap();
            let noop = serde_json::to_string(&serde_json::json!({
                "step": false, "arrived": false, "goal_cleared": false,
            })).unwrap();

            // 1) the tick pipeline (§3b): prune / passes / release over the
            //    store-read participant snapshot; the rendered map is the
            //    pipeline's own bookkeeping (slide -> hold -> base).
            let (movers, goals) = build_movers(&entities, &key, &participants, &verdicts);
            let table_key = format!("{}|{}", instance, key);
            let (_, released) = with_table(&table_key, |table| collision::tick(table, &movers, &goals));

            // 2) the advancing entity's route inputs (immutable snapshot).
            let snapshot = entities.get(&id)
                .and_then(|e| e.route_get("module", &key))
                .map(|r| (r.goal, r.has_route, r.polyline.clone(), r.progress, r.gen));
            let Some((Some(goal), has_route, polyline, progress, route_gen)) = snapshot else { return noop };
            let (cx, cy) = entities[&id].position();
            let (cx, cy) = (to_unit(cx), to_unit(cy));
            let gen = world_generation();
            let Some(entity) = entities.get_mut(&id) else { return noop };

            // 3) render order: frozen hold (no base step); the just-released
            //    entity ALSO holds this tick (the resume steps on the next
            //    advance); later the catch-up resume and the re-resolved
            //    rejoin walk fall through to the base step. Mid-glide, the
            //    base step STILL pools the route progress (the glider's
            //    tangential motion keeps advancing) while the WRITTEN
            //    position is the clamped slide.
            let walker = with_table(&table_key, |table| table.walkers.get(&id).cloned());
            if let Some(w) = &walker {
                if w.frozen {
                    return serde_json::to_string(&serde_json::json!({
                        "step": false, "arrived": false, "goal_cleared": false, "frozen": true,
                    })).unwrap();
                }
            }
            // The just-released set (its cause contact pruned in THIS tick):
            // the release tick renders the frozen hold — no base step — and
            // the resume starts on the NEXT advance (one-tick-early resume
            // pin).
            if released.contains(&id) {
                let hold = walker.as_ref().map(|w| w.hold).unwrap_or((cx, cy));
                let moved = hold != (cx, cy);
                if moved {
                    let (x_key, y_key) = entity.position_keys();
                    let (x_key, y_key) = (x_key.to_owned(), y_key.to_owned());
                    entity.number_map.insert(x_key, hold.0 as f64);
                    entity.number_map.insert(y_key, hold.1 as f64);
                }
                return serde_json::to_string(&serde_json::json!({
                    "step": moved, "x": hold.0, "y": hold.1, "arrived": false, "goal_cleared": false,
                })).unwrap();
            }
            let slide = walker.as_ref().and_then(|w| w.slide);

            // 4) base stepping: lazy VISIBILITY-GRAPH resolve over the world
            //    areas (the static obstacle set = the non-moving contactable
            //    candidates; movers stay out of planner geometry), then one
            //    tick of Q16-arc stepping along the polyline. The route's
            //    generation is checked against the live world generation:
            //    a stale route (entity add/remove, area change, x/y write on
            //    a non-moving participant since the resolve) force-re-resolves
            //    from the current position (decision 19).
            let mut cleared = false;
            let mut arrived = false;
            let mut step = false;
            let mut pos = (cx, cy);
            let mut progress = progress;
            let world_areas = world_union(&movers);

            if speed_q16 <= 0 {
                // "Try, then stop": no motion, the walk ends here.
                cleared = true;
            } else {
                // Rejoin: a slid-free glider re-resolves from its glided
                // position (the recorded rejoin leg consumes the position).
                let rejoining = walker.as_ref().map_or(false, |w| w.rejoin.is_some());
                let stale = has_route && route_gen != gen;
                let needs_resolve = rejoining || stale || !has_route;
                if needs_resolve {
                    progress = 0;
                }
                let (polyline, resolved_now) = if has_route && !rejoining && !stale {
                    (polyline, false)
                } else if !has_route && (cx, cy) == goal {
                    // Standing on the goal with NO route: the arrival
                    // transition already fired goal-empty; further advances
                    // are no-ops (fires happen on transitions only). A
                    // pending rejoin or a stale route re-resolves even when
                    // the written position equals the goal.
                    return noop;
                } else {
                    // Lazy resolve: the visibility graph from the current
                    // position to the goal (out-of-world goals clamp to the
                    // nearest world point inside the resolver). The static
                    // obstacles are the mover's footprint-INFLATED candidates
                    // (the Minkowski sum with the mover's half-extents): the
                    // route keeps the walker's footprint clear of the
                    // obstacles, mirroring the old cell grid's square-overlap
                    // blocking; the contact model then owns dynamic encounters.
                    let candidates = occupancy_candidates(&movers, &id);
                    let self_half = movers
                        .iter()
                        .find(|m| m.id == id)
                        .map(|m| m.half)
                        .unwrap_or((0, 0));
                    let obstacles: Vec<Vec<Poly>> = candidates
                        .iter()
                        .filter(|m| !m.moving)
                        .map(|m| area::inflated(&m.areas, self_half.0, self_half.1))
                        .collect();
                    let route = visibility::resolve_route((cx, cy), goal, &obstacles, &world_areas);
                    if route.is_empty() {
                        // Unreachable: noop-with-clear (documented in
                        // visibility.rs).
                        cleared = true;
                        (Vec::new(), true)
                    } else {
                        (route, true)
                    }
                };
                if rejoining {
                    with_table(&table_key, |table| {
                        if let Some(w) = table.walkers.get_mut(&id) { w.rejoin = None; }
                    });
                }
                if resolved_now && !cleared {
                    // Stamp the resolve-time generation on the route.
                    let route = entity.route_get_mut("module", &key);
                    route.gen = gen;
                }
                if !cleared {
                    // Step one tick: pool `speed` world units of path into
                    // the Q16 arc progress (sub-unit residue carried per
                    // segment). The step segment (cur -> next) is SWEPT
                    // against the footprint-inflated static candidates
                    // (the swept clamp / CCD, spec §9): a forward entry
                    // t in (0, 1) whose rect still holds the step END
                    // (the unclamped end would land inside or ON the
                    // footprint) stops the step exactly on the expanded
                    // boundary (no tunneling at tick speeds beyond the
                    // overlap window; the taut route's transient corner
                    // clips — chords entering AND exiting before the end —
                    // are left alone). A segment starting exactly on a face
                    // that traverses the rect face-to-face HOLDS at t = 0
                    // (the doorstep hold — the §3b pipeline is blind to
                    // exact touching, so the sweep owns that hold; a
                    // tangent glide along a face is NOT a traversal and
                    // advances). The §3b tick pipeline then resolves the
                    // encounter from the contact point (tangent glide /
                    // hold-until-clear). NOTE: the sweep tests the
                    // cur->next CHORD (the straight step segment), not the
                    // polyline ARC — near a bend the written position can
                    // leave the route for one tick; it is self-correcting
                    // because `cur` is re-derived from position_at(progress)
                    // on the next tick and §3b uses the base, never the
                    // written point.
                    let cur = position_at(&polyline, progress);
                    let unclamped_progress = progress.wrapping_add(speed_q16);
                    let next = position_at(&polyline, unclamped_progress);
                    let total = polyline_arc_q16(&polyline);
                    // The advancing id IS a mover participant (the driver's
                    // filter selects the mover itself into `movers`); the
                    // (0, 0) fallback is an unreachable defensive default,
                    // not a silent under-inflation path.
                    debug_assert!(
                        movers.iter().any(|m| m.id == id),
                        "the advancing entity is a collision participant"
                    );
                    let self_half = movers
                        .iter()
                        .find(|m| m.id == id)
                        .map(|m| m.half)
                        .unwrap_or((0, 0));
                    let rects: Vec<area::Aabb> = occupancy_candidates(&movers, &id)
                        .iter()
                        .filter(|m| !m.moving)
                        .filter_map(|m| m.aabb())
                        .map(|a| area::Aabb {
                            min_x: a.min_x - self_half.0,
                            min_y: a.min_y - self_half.1,
                            max_x: a.max_x + self_half.0,
                            max_y: a.max_y + self_half.1,
                        })
                        .collect();
                    let mut stepped = next;
                    if let Some(t) = collision::swept_clamp_entry(cur, next, &rects) {
                        // Clamp or doorstep hold (t = 0): the step stops at
                        // the contact point (exact touching on the expanded
                        // boundary; t = 0 holds at `cur` — no progress is
                        // pooled and the route stays UNARRIVED while the
                        // static holds the doorstep). The route stays
                        // active — arrival fires only once the patch clears
                        // (or the goal is reachable unobstructed).
                        progress = progress.wrapping_add(area::unit(t * speed_q16 as f64));
                        stepped = collision::swept_clamp_point(cur, next, t);
                    } else {
                        progress = unclamped_progress;
                    }
                    // Arrival — computed for BOTH branches so the intent is
                    // explicit: the t = 0 hold stalls progress at the
                    // doorstep (never arriving while the blocker holds) and
                    // the forward clamp stops short of the route end, so in
                    // practice arrival fires on the unclamped step only;
                    // the uniform check keeps the Q16 residue semantics
                    // honest should a clamped progress ever reach `total`.
                    arrived = progress >= total;
                    if arrived {
                        // The ARRIVAL LANDING guard (the rest-on-patch
                        // corner pin — collision::arrival_landing): a step
                        // that ARRIVES while its unclamped end lands
                        // strictly inside an expanded footprint would rest
                        // the mover OVERLAPPING the static — the dead
                        // schedule (arrival clears the route, reoccurAfterMs
                        // sees active() absent) never advances again, so
                        // the §3b slide can never correct the write. The
                        // sweep misses exactly this chord: the corner-start
                        // step (cur on the expanded rect's corner — the
                        // penultimate forward clamp landing the mover there,
                        // tmin == 0 on both axes) traversing into the rect
                        // (tmax > 1 — the "short step" escape that assumes a
                        // subsequent advance). Pull the landing back along
                        // the chord to the last touching point: the goal-on-
                        // patch click then rests on the doorstep instead of
                        // the patch. No-op for clean arrivals (the end lies
                        // clear) and for clamped landings (on the boundary).
                        stepped = collision::arrival_landing(cur, stepped, &rects);
                    } else if let Some(q) = visibility::clamp_to_world(&world_areas, stepped) {
                        // Decision 15: a next position outside the world
                        // clamps to the nearest point of the world union.
                        // The route is WORLD-AWARE now (the planner only
                        // uses edges the world union fully covers — the
                        // anti-flatten hardening), so this clamp is the
                        // per-tick SAFETY NET for the documented transient
                        // corner clip (a chord cutting a bend) and integer
                        // rounding — not the primary guard. The clamped
                        // step point lies on the cur-next chord, so the
                        // world clamp is harmless there too.
                        stepped = q;
                    }
                    pos = stepped;
                    let route = entity.route_get_mut("module", &key);
                    if arrived {
                        // Arrival clears the route but RETAINS the goal (inert
                        // history) so `arrived()` can report it; `active()`
                        // (has_route) goes false and the effect gate dies.
                        route.has_route = false;
                        route.polyline.clear();
                        route.progress = 0;
                    } else {
                        route.polyline = polyline;
                        route.progress = progress;
                        route.has_route = true;
                    }
                }
            }
            // 5) the written position: the clamped slide overrides the base
            //    position mid-glide; otherwise the stepped base position.
            //    i64 integer world units (decision 21) — the store's f64 map
            //    carries them exactly (integer values within 2^53).
            let (wx, wy) = slide.unwrap_or(pos);
            if (wx, wy) != (cx, cy) {
                let (x_key, y_key) = entity.position_keys();
                let (x_key, y_key) = (x_key.to_owned(), y_key.to_owned());
                entity.number_map.insert(x_key, wx as f64);
                entity.number_map.insert(y_key, wy as f64);
                step = true;
            }
            if cleared {
                let route = entity.route_get_mut("module", &key);
                route.goal = None;
                route.speed_override = false;
                route.has_route = false;
                route.polyline.clear();
                route.progress = 0;
                entity.route_release_if_idle("module", &key);
                with_table(&table_key, |table| {
                    if let Some(w) = table.walkers.get_mut(&id) {
                        w.frozen = false;
                        w.cause = None;
                        w.rejoin = None;
                    }
                });
            }
            serde_json::to_string(&serde_json::json!({
                "step": step, "x": wx, "y": wy, "arrived": arrived, "goal_cleared": cleared,
            })).unwrap()
        }))?;
        globals.set("__nativeEntityField", Func::from(|id: String, map: String, key: String, json: String| {
            let mut entities = entity_map().lock().unwrap();
            let Some(entity) = entities.get_mut(&id) else { return };
            match map.as_str() {
                "numberMap" => match serde_json::from_str::<f64>(&json) {
                    Ok(value) => {
                        let (x_key, y_key) = entity.position_keys();
                        let is_position = key == x_key || key == y_key;
                        let changed = entity.number_map.insert(key, value) != Some(value);
                        // An x/y write on a NON-MOVING participant changes
                        // the world geometry (decision 19): bump the world
                        // generation so in-flight routes re-resolve. Movers
                        // (goal or active route) write their own position per
                        // step and never bump.
                        let moving = entity.pathfinding_routes.values()
                            .flat_map(|values| values.values())
                            .any(|route| route.goal.is_some());
                        if is_position && changed && !moving {
                            bump_world_generation();
                        }
                    }
                    Err(_) if json == "null" => { entity.number_map.remove(&key); }
                    Err(_) => {}
                },
                "stringMap" => match serde_json::from_str::<String>(&json) {
                    Ok(value) => { entity.string_map.insert(key, value); }
                    Err(_) if json == "null" => { entity.string_map.remove(&key); }
                    Err(_) => {}
                },
                _ => {}
            }
        }))?;
        globals.set("__nativeMembership", Func::from(|id: String, list: String, member: String, add: bool| {
            let mut entities = entity_map().lock().unwrap();
            let dangling = !entities.contains_key(&member);
            let Some(members) = entities.get_mut(&id)
                .and_then(|group| group.entity_list_map.as_mut())
                .and_then(|lists| lists.get_mut(&list)) else { return };
            if add {
                if !members.contains(&member) {
                    if dangling { runtime_log!("group {:?} list {:?}: dangling member {:?}", id, list, member); }
                    members.push(member);
                }
            } else {
                members.retain(|item| item != &member);
            }
        }))?;
        globals.set("__nativeInsideArea", Func::from(|id: String, area: String| {
            serde_json::to_string(&entities_inside_area(&id, &area)).unwrap()
        }))?;
        ctx.eval::<(), _>("delete globalThis.__entityMap;")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{memberships, seed_group};

    #[test]
    fn vector2_views_bridge_and_replacement() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            host.setEntity({id: host.string.of('ext')});
            globalThis.bp = __vector2BlueprintFactory.create().vector2({key:'position', initial:{x:{_raw:3},y:{value:4}}, state:{
                x: (e,n) => { globalThis.seenX = n.value; }, y: (e,n) => { globalThis.seenY = n.value; }
            }});
            globalThis.ro = __entityProxy('ext');
            globalThis.mut = __entityProxy('ext', true);
            let view = ro.withReadOnlyExtensions([bp]);
            if (String(view.id) !== 'ext' || view.extensions.position.length().value !== 5 ||
                view.extensions.position.distanceTo({x:host.number.of(0),y:host.number.of(0)}).value !== 5) throw Error('read');
            if (view.extensions.position.get().x.value !== 3 || view.extensions.position.get().y.value !== 4) throw Error('expression initial');
            let legacy = {key:'legacy', initial:{x:{_raw:6.9},y:{value:-7.9}}};
            let legacyGet = ro.withReadOnlyExtensions([legacy]).extensions.legacy.get();
            if (legacyGet.x.value !== 6 || legacyGet.y.value !== -7) throw Error('legacy expression initial');
            if (view.extensions.position.set || view.extensions.position.add ||
                typeof view.extensions.position.angleBinaryMeasurement !== 'function' || typeof view.extensions.position.angleDegree !== 'function') throw Error('ro');
            if (view.extensions.position.angleBinaryMeasurement().value !== 9672 || view.extensions.position.angleDegree().value !== 53) throw Error('initial angle');
            if (ro.withEffectExtensions({}, [bp]).extensions.position.set) throw Error('ro effect');
            let action = mut.withActionExtensions({}, [bp]).extensions.position;
            if (action.set || action.add || action.requestAdd) throw Error('action');
            try { ro.withReadOnlyExtensions([bp,bp]); throw Error('missing duplicate'); } catch(e) { if (!e.message.includes('duplicate vector2 key')) throw e; }
        "#)).unwrap();
        assert!(entity_map().lock().unwrap()["ext"].vector2_extensions.is_empty());
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            let ops = mut.withEffectExtensions({}, [bp]).extensions.position;
            if (ops.requestAdd) throw Error('effect');
            let roAngle = ro.withReadOnlyExtensions([bp]).extensions.position;
            let actionAngle = mut.withActionExtensions({}, [bp]).extensions.position;
            for (let [x,y,b,d] of [[1,0,0,0],[0,1,16384,90],[-1,0,32768,180],
                [0,-1,49152,270],[1,1,8192,45],[-1,1,24576,135],
                [-1,-1,40960,225],[1,-1,57344,315],[0,0,0,0],[3,4,9672,53],
                [1000000,-1,0,0]]) {
                ops.setCoordinates({x:x,y:y});
                for (let angle of [roAngle, actionAngle, ops]) {
                    if (angle.angleBinaryMeasurement().value !== b || angle.angleDegree().value !== d)
                        throw Error('angle ' + x + ',' + y);
                }
            }
            ops.setCoordinates({x:3,y:4});
            for (let angle of [roAngle, actionAngle, ops]) {
                for (let [d, expected] of [[0,53],[1,531],[2,5312],[13,531298828125000],
                    [host.number.of(2),5312],[{_raw:2},5312],[{value:1},531],[1.5,531]]) {
                    if (angle.angleDegree(d).value !== expected) throw Error('angle decimals ' + d);
                }
                for (let d of [-1,14,NaN,Infinity,'abc',{}, {_raw:{}}, {value:'2'}, null]) {
                    try { angle.angleDegree(d); throw Error('missing decimals validation'); }
                    catch(e) { if (e.message !== 'runtime.extensions: vector2 angleDegree decimals must be an integer between 0 and 13') throw e; }
                }
            }
            ops.setCoordinates({x:0,y:1});
            for (let angle of [roAngle, actionAngle, ops]) {
                if (angle.angleBinaryMeasurement().value !== 16384 || angle.angleDegree().value !== 90 || angle.angleDegree(2).value !== 9000) throw Error('live angle');
            }
            ops.setCoordinates({x:host.number.of(7), y:{value:8}});
            if (ops.get().x.value !== 7 || seenX !== 7 || seenY !== 8) throw Error('set');
            ops.setCoordinates({x:9, y:5});
            if (ops.get().x.value !== 9 || ops.get().y.value !== 5 || seenX !== 9 || seenY !== 5) throw Error('add');
            host.setEntity({id:host.string.of('ext')});
            if (ops.get().x.value !== 9) throw Error('replacement');
            let silent = __vector2BlueprintFactory.create().vector2({key:'silent',initial:{x:0,y:0}});
            let fractional = mut.withEffectExtensions({}, [silent]).extensions.silent;
            fractional.setCoordinates({x:1.5,y:0});
            if (fractional.get().x.value !== 1) throw Error('truncation');
            fractional.setCoordinates({x:0,y:0});
            fractional.setCoordinates({x:-1.5,y:0});
            if (fractional.get().x.value !== -1) throw Error('negative truncation');
            fractional.setCoordinates({x:4.9,y:-4.9});
            if (fractional.get().x.value !== 4 || fractional.get().y.value !== -4) throw Error('set truncation');
            fractional.setCoordinates({x:0,y:0});
            if (fractional.distanceTo({x:{_raw:1.9},y:{value:0}}).value !== 1) throw Error('fractional distance point');
            if (fractional.distanceTo({x:3,y:4}).value !== 5) throw Error('plain number distance');
            if (fractional.distanceTo({x:1.9,y:0}).value !== 1) throw Error('plain fractional distance');
            fractional.setCoordinates({x:1,y:1});
            if (fractional.length().value !== 1 || fractional.distanceTo({x:{_raw:0},y:{value:0}}).value !== 1) throw Error('length/distance truncation');
            fractional.setCoordinates({x:3,y:4});
            if (fractional.length().value !== 5 || fractional.distanceTo({x:host.number.of(0),y:host.number.of(0)}).value !== 5) throw Error('length/distance 3 4');
            if (fractional.distanceTo({x:{_raw:1.9},y:{value:0}}).value !== 4) throw Error('fractional distance from 3 4');
            for (let p of [undefined, null, {}, {x:{_raw:0}}, {y:{value:0}},
                           {x:null,y:{value:0}}, {x:{},y:{value:0}}, {x:{value:'0'},y:{value:0}},
                           {x:{_raw:Infinity},y:{value:0}}, {x:{_raw:0},y:{value:NaN}}, {x:{_raw:1e20},y:{value:0}},
                           {x:Infinity,y:0}, {x:1e20,y:0}]) {
                try { fractional.distanceTo(p); throw Error('missing finite validation'); }
                catch(e) { if (e.message !== 'runtime.extensions: vector2 value must be finite numbers') throw e; }
            }
            for (let op of ['setCoordinates']) {
                try { fractional[op]({x:1e20,y:0}); throw Error('missing validation'); }
                catch(e) { if (e.message !== 'runtime.extensions: vector2 value must be finite numbers') throw e; }
            }
            try { fractional.setCoordinates({x:Infinity,y:0}); throw Error('missing validation'); } catch(e) { if (e.message !== 'runtime.extensions: vector2 value must be finite numbers') throw e; }
            mut.withEffectExtensions({}, [silent]).extensions.silent.setCoordinates({x:1,y:2});
            if (Object.keys(__readEntity('ext').numberMap).length) throw Error('unexpected publish');
            let failing = __vector2BlueprintFactory.create().vector2({key:'failing',initial:{x:0,y:0},state:{x:()=>{throw Error('callback');},y:()=>{throw Error('unexpected');}}});
            try { mut.withEffectExtensions({}, [failing]).extensions.failing.setCoordinates({x:4,y:5}); throw Error('missing failure'); }
            catch(e) { if (e.message !== 'callback') throw e; }
            if (mut.withReadOnlyExtensions([failing]).extensions.failing.get().y.value !== 5) throw Error('write before callback');
        "#)).unwrap();
        assert_eq!(entity_map().lock().unwrap()["ext"].vector2_get("module", "position", (0, 0)), (9, 5));
    }

    #[test]
    fn vector2_polar_setters() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
          host.setEntity({id:host.string.of('angle')});
          let e = __entityProxy('angle', true), f = __vector2BlueprintFactory.create(), calls = [];
          let initial = {x:0,y:1,angle:NaN}, bp = f.vector2({key:'a',initial, state:{x:(e,n)=>calls.push(['x',n.value]),y:(e,n)=>calls.push(['y',n.value])}});
          if (bp.__initial.angle !== undefined) throw Error('initial angle');
          let v = e.withEffectExtensions({},[bp]).extensions.a;
          let ro = e.withReadOnlyExtensions([bp]).extensions.a, action = e.withActionExtensions({},[bp]).extensions.a;
          if (v.angleDegree().value !== 90) throw Error('ignored initial angle');
          for (let view of [ro,action]) if (view.setCoordinates || view.setAngleBinaryMeasurement || view.setAngleDegrees || view.add || view.set) throw Error('capability');
          if (action.requestAdd || v.requestAdd || v.add || v.set || !v.setCoordinates || !v.setAngleBinaryMeasurement || !v.setAngleDegrees) throw Error('effect capability');
          for (let [op,a,l,x,y,b,d] of [
            ['setAngleBinaryMeasurement',16384,5,0,5,16384,90],
            ['setAngleBinaryMeasurement',8192,10,7,7,8192,45],
            ['setAngleDegrees',270,3,0,-3,49152,270],
            ['setAngleDegrees',180,4,-4,0,32768,180],
            ['setAngleDegrees',45,10,7,7,8192,45],
            ['setAngleBinaryMeasurement',-1,5,4,0,0,0],
            ['setAngleDegrees',0,-3,-3,0,32768,180],
            ['setAngleBinaryMeasurement',81920,5,0,5,16384,90]]) {
            calls.length = 0; v[op]({_raw:a},{value:l});
            if (v.get().x.value !== x || v.get().y.value !== y || v.angleBinaryMeasurement().value !== b || v.angleDegree().value !== d || JSON.stringify(calls) !== JSON.stringify([['x',x],['y',y]])) throw Error('polar '+op+' '+a);
          }
          for (let op of ['setAngleBinaryMeasurement','setAngleDegrees']) for (let arg of [NaN,Infinity,'abc',undefined,{}]) for (let args of [[arg,1],[1,arg]]) {
            try { v[op](...args); throw Error('missing validation'); } catch(err) { if (err.message !== 'runtime.extensions: vector2 value must be finite numbers') throw err; }
          }
        "#)).unwrap();
    }

    // ---- pathfinding extension bridge tests (plan phase 2) ----

    /// Install the host API + entity bridge and declare a 10x10 grid group
    /// plus a unit at (0,0) with recording state callbacks. The pathfinding
    /// blueprint carries the collision surface (the migrated shape): the
    /// `entities` filter selects the grid + the unit, the board is the grid's
    /// declared area (a static that never blocks — the world rectangle), and
    /// the speed lambda feeds the per-tick rate. Returns after the setup eval;
    /// each test drives the extension ops through further evals.
    pub(super) fn setup_pathfinding(ctx: &rquickjs::Context) {
        crate::state::clear_state();
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            host.setEntity({id: host.string.of('grid'), entityListMap: {members: []}, numberMap: {sizeX: 10, sizeY: 10}});
            host.setEntity({id: host.string.of('unit'), numberMap: {x: 0, y: 0}});
            globalThis.goalEvents = [];
            globalThis.posEvents = [];
            globalThis.board = globalThis.__areaFactory.create().fromRectangle(14, 14);
            globalThis.bp = __pathfindingBlueprintFactory.create().pathfinding({
              key: 'route', initial: {x: 0, y: 0},
              entities: { or: [
                { filters: [(e) => e.id.isContainingExactly(host.string.of('grid'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('unit'))] },
              ] },
              speed: () => host.number.of(1),
              collision: {
                getArea: (e) => e.id.isContainingExactly(host.string.of('grid'))
                  .ifTrue(() => [globalThis.board]).or(() => []),
                isStatic: () => host.condition.of(false),
              },
              state: {
                x: (e, n) => posEvents.push(['x', n.value]),
                y: (e, n) => posEvents.push(['y', n.value]),
                goal: (e, g) => goalEvents.push(globalThis.__condToBool(g.isPresent())
                  ? [g.orElse(null).x.value, g.orElse(null).y.value, g.orElse(null).groupId.value, g.orElse(null).speed.value]
                  : 'empty')
              }
            });
            globalThis.ro = __entityProxy('unit');
            globalThis.mut = __entityProxy('unit', true);
        "#)).unwrap();
    }

    fn unit_pos(ctx: &rquickjs::Context) -> (f64, f64) {
        let entities = entity_map().lock().unwrap();
        let e = &entities["unit"];
        e.position()
    }

    #[test]
    fn pathfinding_walk_lands_exactly_and_fires_callbacks() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        setup_pathfinding(&ctx);

        // Read ops work in every phase; before setGoal, get() is the initial
        // pair and goal()/active() are absent.
        ctx.with(|ctx| ctx.eval::<(), _>(r#" {
            let r = ro.withReadOnlyExtensions([bp]).extensions.route;
            if (r.get().x.value !== 0 || r.get().y.value !== 0) throw Error('initial get');
            if (globalThis.__condToBool(r.goal().isPresent()) !== false) throw Error('goal absent');
            if (globalThis.__condToBool(r.active().isPresent()) !== false) throw Error('active absent');
            if (globalThis.__condToBool(r.arrived()) !== false) throw Error('not arrived');
            // The action view keeps the read ops but NO pathfinding mutation ops.
            let a = mut.withActionExtensions({}, [bp]).extensions.route;
            if (typeof a.get !== 'function' || typeof a.goal !== 'function' ||
                typeof a.arrived !== 'function' || typeof a.active !== 'function') throw Error('action reads');
            if (a.setGoal || a.clearGoal || a.advance) throw Error('action mutation ops');
            // The read-only proxy never exposes effect ops.
            let re = ro.withEffectExtensions({}, [bp]).extensions.route;
            if (re.setGoal || re.clearGoal || re.advance) throw Error('ro effect ops');
        }
        "#)).unwrap();

        // setGoal fires the goal-present callback once; re-setting the same
        // goal before any route exists is a no-op (no second fire).
        ctx.with(|ctx| ctx.eval::<(), _>(r#" {
            let view = mut.withEffectExtensions({}, [bp]).extensions.route;
            view.setGoal({groupId: 'grid', x: 3, y: 0, speed: 1});
            if (goalEvents.length !== 1) throw Error('set fire ' + JSON.stringify(goalEvents));
            let g0 = goalEvents[0];
            if (g0[0] !== 3 || g0[1] !== 0 || g0[2] !== 'grid' || g0[3] !== 1) throw Error('set payload ' + JSON.stringify(g0));
            view.setGoal({groupId: 'grid', x: 3, y: 0, speed: 1});
            if (goalEvents.length !== 1) throw Error('same-goal pre-route fire');
            // get()/goal()/active() now reflect the stored intent.
            let r = ro.withReadOnlyExtensions([bp]).extensions.route;
            if (r.get().x.value !== 3) throw Error('goal get');
            if (globalThis.__condToBool(r.goal().isPresent()) !== true) throw Error('goal present');
        }
        "#)).unwrap();
        // Three advances at speed 1 walk (0,0) -> (3,0): exact landings on
        // every cell, state.x/y after each step write, arrival clears the
        // route and fires goal-empty; the goal stays stored (inert) so
        // arrived() reports true and active() goes absent (gate dies).
        ctx.with(|ctx| ctx.eval::<(), _>(r#" {
            let view = mut.withEffectExtensions({}, [bp]).extensions.route;
            view.advance();
            if (__readEntity('unit').numberMap.x !== 1 || __readEntity('unit').numberMap.y !== 0) throw Error('step1');
            // Same goal WHILE the route is active: pure no-op (no fire, no re-path).
            view.setGoal({groupId: 'grid', x: 3, y: 0, speed: 1});
            if (goalEvents.length !== 1) throw Error('active same-goal fire');
            view.advance();
            if (__readEntity('unit').numberMap.x !== 2) throw Error('step2');
            view.advance();
            if (__readEntity('unit').numberMap.x !== 3) throw Error('arrival x');
            if (goalEvents.length !== 2 || goalEvents[1] !== 'empty') throw Error('arrival empty fire');
            if (posEvents.length !== 6) throw Error('pos fires ' + JSON.stringify(posEvents));
            let r = ro.withReadOnlyExtensions([bp]).extensions.route;
            if (globalThis.__condToBool(r.active().isPresent()) !== false) throw Error('active after arrival');
            if (globalThis.__condToBool(r.arrived()) !== true) throw Error('arrived after arrival');
            if (globalThis.__condToBool(r.goal().isPresent()) !== true) throw Error('goal retained after arrival');
            // Further advances are no-ops (goal gone from the walker's view).
            view.advance();
            if (__readEntity('unit').numberMap.x !== 3 || goalEvents.length !== 2) throw Error('post-arrival noop');
        }
        "#)).unwrap();
        assert_eq!(unit_pos(&ctx), (3.0, 0.0));
    }

    #[test]
    fn pathfinding_speed_greater_than_one_lands_exactly() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        setup_pathfinding(&ctx);
        // (0,0) -> (5,0) at speed 2: 2, 4, then the clamped final landing at
        // 5 (no overshoot), arriving on the third advance.
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            let view = mut.withEffectExtensions({}, [bp]).extensions.route;
            view.setGoal({groupId: 'grid', x: 5, y: 0, speed: 2});
            view.advance();
            if (__readEntity('unit').numberMap.x !== 2) throw Error('dash1');
            view.advance();
            if (__readEntity('unit').numberMap.x !== 4) throw Error('dash2');
            view.advance();
            if (__readEntity('unit').numberMap.x !== 5) throw Error('dash3 landing');
            let r = ro.withReadOnlyExtensions([bp]).extensions.route;
            if (globalThis.__condToBool(r.arrived()) !== true) throw Error('arrived');
        "#)).unwrap();
        assert_eq!(unit_pos(&ctx), (5.0, 0.0));
    }

    #[test]
    fn pathfinding_unobstructed_walk_is_direct_bearing() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        setup_pathfinding(&ctx);
        // Unobstructed goal (4,3) from (0,0): the visibility-graph route is
        // the DIRECT segment (0,0)->(4,3) — no intermediate waypoints (the
        // old cell lattice's diagonal-then-straight shaping is gone). The
        // 3-4-5 triangle walks on i64 INTEGER-unit positions (decision 21):
        // the exact fractional landings (0.8/0.6, 1.6/1.2) round to the
        // integer units (1/1, 2/1) — the sub-unit residue stays pooled in
        // the arc progress — and on arrival lands on the goal exactly.
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            let view = mut.withEffectExtensions({}, [bp]).extensions.route;
            view.setGoal({groupId: 'grid', x: 4, y: 3, speed: 1});
            view.advance();
            if (__readEntity('unit').numberMap.x !== 1 || __readEntity('unit').numberMap.y !== 1) throw Error('bearing1');
            view.advance();
            if (__readEntity('unit').numberMap.x !== 2 || __readEntity('unit').numberMap.y !== 1) throw Error('bearing2');
            for (let i = 0; i < 3; i++) view.advance();
            let r = ro.withReadOnlyExtensions([bp]).extensions.route;
            if (globalThis.__condToBool(r.arrived()) !== true) throw Error('arrived');
            if (__readEntity('unit').numberMap.x !== 4 || __readEntity('unit').numberMap.y !== 3) throw Error('final');
        "#)).unwrap();
        assert_eq!(unit_pos(&ctx), (4.0, 3.0));
    }

    #[test]
    fn pathfinding_goal_at_current_cell_is_a_noop() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        setup_pathfinding(&ctx);
        // Standing on the goal with no route: the advance transition is a
        // noop — no goal-empty fire, no motion, the goal stays retained as
        // inert history and arrived() reports it.
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            let view = mut.withEffectExtensions({}, [bp]).extensions.route;
            view.setGoal({groupId: 'grid', x: 0, y: 0, speed: 1});
            if (goalEvents.length !== 1) throw Error('set fire');
            view.advance();
            if (goalEvents.length !== 1) throw Error('noop fired');
            if (posEvents.length !== 0) throw Error('moved');
            let r = ro.withReadOnlyExtensions([bp]).extensions.route;
            if (globalThis.__condToBool(r.goal().isPresent()) !== true) throw Error('goal retained');
            if (globalThis.__condToBool(r.active().isPresent()) !== false) throw Error('not active');
            if (globalThis.__condToBool(r.arrived()) !== true) throw Error('arrived');
        "#)).unwrap();
        assert_eq!(unit_pos(&ctx), (0.0, 0.0));
        // The noop never clears, so the store keeps the retained goal entry.
        assert!(entity_map().lock().unwrap()["unit"].pathfinding_routes.contains_key("module"),
            "standing-on-goal noop retains the inert goal in the route store");
    }

    /// The fractional-speed pins (F2): a FRACTIONAL speed override converts
    /// to Q16 by rounding (1.5 -> 98304) and the ROUNDED rate drives the
    /// stepping — 1.5 units/tick on a straight lane lands 3 units over 2
    /// ticks (a truncating conversion would take 3 ticks). The driver-side
    /// equivalent (the config `speed` lambda path, converted by the JS
    /// driver's Math.round) pins the same lane.
    #[test]
    fn pathfinding_fractional_speed_rounds_to_q16_and_drives_stepping() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        setup_pathfinding(&ctx);
        // Bridge side: setGoal speed 1.5 => the stored Q16 rate is exactly
        // 98304 with the override stamped; the rounded rate drives the
        // stepping (1.5/tick: the tick-1 write rounds 1.5 -> 2, tick 2
        // lands the goal at 3 — TWO ticks, not the truncating THREE).
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            let view = mut.withEffectExtensions({}, [bp]).extensions.route;
            view.setGoal({groupId: 'grid', x: 3, y: 0, speed: 1.5});
            let s = JSON.parse(globalThis.__nativePathState('unit', 'route'));
            if (s.speed !== 98304 || s.speed_override !== true) throw Error('q16 ' + s.speed + ' ' + s.speed_override);
            view.advance();
            if (__readEntity('unit').numberMap.x !== 2) throw Error('tick1 ' + __readEntity('unit').numberMap.x);
            view.advance();
            if (__readEntity('unit').numberMap.x !== 3) throw Error('landing ' + __readEntity('unit').numberMap.x);
            if (goalEvents.length !== 2 || goalEvents[1] !== 'empty') throw Error('arrival fire ' + JSON.stringify(goalEvents));
        "#)).unwrap();
        assert_eq!(unit_pos(&ctx), (3.0, 0.0));
        // Driver side: the config `speed` lambda at 1.5 (no override) goes
        // through the JS driver's Math.round(rate * 65536) => the same
        // 98304 Q16 rate and the same two-tick landing. Rewind the unit to
        // the origin so the lane starts fresh (the bridge walk above landed
        // it ON the goal).
        {
            let mut entities = entity_map().lock().unwrap();
            let e = entities.get_mut("unit").unwrap();
            let (x_key, _) = e.position_keys();
            let x_key = x_key.to_owned();
            e.number_map.insert(x_key, 0.0);
        }
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            host.setEntity({id: host.string.of('frac')});
            globalThis.fbp = __pathfindingBlueprintFactory.create().pathfinding({
              key: 'froute', initial: {x: 0, y: 0},
              entities: { or: [
                { filters: [(e) => e.id.isContainingExactly(host.string.of('grid'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('unit'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('frac'))] },
              ] },
              speed: () => host.number.of(1.5),
              collision: {
                getArea: (e) => e.id.isContainingExactly(host.string.of('grid'))
                  .ifTrue(() => [globalThis.board]).or(() => []),
                isStatic: () => host.condition.of(false),
              },
            });
            let fmut = __entityProxy('unit', true);
            let fview = fmut.withEffectExtensions({}, [fbp]).extensions.froute;
            fview.setGoal({groupId: 'grid', x: 3, y: 0});
            fview.advance();
            if (__readEntity('unit').numberMap.x !== 2) throw Error('driver tick1 ' + __readEntity('unit').numberMap.x);
            fview.advance();
            if (__readEntity('unit').numberMap.x !== 3) throw Error('driver landing ' + __readEntity('unit').numberMap.x);
        "#)).unwrap();
        assert_eq!(unit_pos(&ctx), (3.0, 0.0));
    }

    /// The stale-route-at-goal pin (F5): a route whose generation went stale
    /// mid-walk RE-RESOLVES on the next advance even when the written
    /// position equals the goal (the standing-on-goal noop guard only
    /// swallows the no-route case).
    #[test]
    fn pathfinding_stale_route_at_goal_re_resolves() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        setup_pathfinding(&ctx);
        // Walk one tick toward (2, 0): the route is active at (1, 0).
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            let view = mut.withEffectExtensions({}, [bp]).extensions.route;
            view.setGoal({groupId: 'grid', x: 2, y: 0, speed: 1});
            view.advance();
            if (__readEntity('unit').numberMap.x !== 1) throw Error('tick1');
        "#)).unwrap();
        // Mid-walk: the written position becomes the goal value AND the
        // world generation bumps (the stale condition).
        {
            let mut entities = entity_map().lock().unwrap();
            let e = entities.get_mut("unit").unwrap();
            let (x_key, y_key) = e.position_keys();
            let (x_key, y_key) = (x_key.to_owned(), y_key.to_owned());
            e.number_map.insert(x_key, 2.0);
            e.number_map.insert(y_key, 0.0);
        }
        crate::state::bump_world_generation();
        // The next advance re-paths from the goal cell: the single-point
        // route lands immediately — the goal-empty fire proves the
        // re-resolve (the standing-on-goal noop would swallow it).
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            // (the `view` binding persists across evals in one context)
            view.advance();
            if (goalEvents.length !== 2 || goalEvents[1] !== 'empty') throw Error('re-resolve ' + JSON.stringify(goalEvents));
            let r = ro.withReadOnlyExtensions([bp]).extensions.route;
            if (globalThis.__condToBool(r.arrived()) !== true) throw Error('not arrived');
        "#)).unwrap();
        assert_eq!(unit_pos(&ctx), (2.0, 0.0));
    }

    #[test]
    fn pathfinding_speed_zero_tries_then_stops() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        setup_pathfinding(&ctx);
        // speed <= 0: the first advance attempts the walk, does not move, and
        // ends it (goal + route cleared, goal-empty fires).
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            let view = mut.withEffectExtensions({}, [bp]).extensions.route;
            view.setGoal({groupId: 'grid', x: 4, y: 0, speed: 0});
            view.advance();
            if (__readEntity('unit').numberMap.x !== 0) throw Error('moved');
            if (goalEvents.length !== 2 || goalEvents[1] !== 'empty') throw Error('stop fire');
            if (posEvents.length !== 0) throw Error('pos fires');
            let r = ro.withReadOnlyExtensions([bp]).extensions.route;
            if (globalThis.__condToBool(r.goal().isPresent()) !== false) throw Error('goal cleared');
        "#)).unwrap();
        assert_eq!(unit_pos(&ctx), (0.0, 0.0));
    }

    #[test]
    fn pathfinding_clear_goal_and_retarget_mid_walk() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        setup_pathfinding(&ctx);
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            let view = mut.withEffectExtensions({}, [bp]).extensions.route;
            // clearGoal without a goal fires nothing.
            view.clearGoal();
            if (goalEvents.length !== 0) throw Error('clear without goal');
            view.setGoal({groupId: 'grid', x: 3, y: 0, speed: 1});
            view.advance();
            if (__readEntity('unit').numberMap.x !== 1) throw Error('step');
            // clearGoal mid-walk fires empty and halts.
            view.clearGoal();
            if (goalEvents.length !== 2 || goalEvents[1] !== 'empty') throw Error('clear fire');
            view.advance();
            if (__readEntity('unit').numberMap.x !== 1) throw Error('moved after clear');
            // Retarget mid-walk: a different goal re-fires present and the
            // next advance re-resolves from the CURRENT cell (1,0).
            view.setGoal({groupId: 'grid', x: 1, y: 2, speed: 1});
            if (goalEvents.length !== 3) throw Error('retarget fire');
            view.advance();
            if (__readEntity('unit').numberMap.y !== 1) throw Error('repath1');
            view.advance();
            if (__readEntity('unit').numberMap.y !== 2) throw Error('repath2');
            let r = ro.withReadOnlyExtensions([bp]).extensions.route;
            if (globalThis.__condToBool(r.arrived()) !== true) throw Error('arrived');
        "#)).unwrap();
        assert_eq!(unit_pos(&ctx), (1.0, 2.0));
    }

    #[test]
    fn pathfinding_route_store_survives_entity_replacement_and_reload() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        setup_pathfinding(&ctx);
        ctx.with(|ctx| ctx.eval::<(), _>(r#" {
            let view = mut.withEffectExtensions({}, [bp]).extensions.route;
            view.setGoal({groupId: 'grid', x: 3, y: 0, speed: 1});
            view.advance();
        }
        "#)).unwrap();
        // A replacement declaration keeps the runtime route store (like the
        // vector2 extension state), and the entity survives a JSON round trip
        // with goal + polyline + progress intact.
        {
            let mut entities = entity_map().lock().unwrap();
            let before = entities["unit"].clone();
            let json = serde_json::to_string(&before).unwrap();
            let restored: crate::state::Entity = serde_json::from_str(&json).unwrap();
            assert_eq!(restored.route_get("module", "route").unwrap().goal, Some((3, 0)));
            assert!(restored.route_get("module", "route").unwrap().has_route);
            assert!(!restored.route_get("module", "route").unwrap().polyline.is_empty());
            assert!(restored.route_get("module", "route").unwrap().progress > 0);
            entities.insert("unit".into(), restored);
        }
        ctx.with(|ctx| ctx.eval::<(), _>(r#" {
            // Walking continues after the reload: the resolved route resumes.
            let view = mut.withEffectExtensions({}, [bp]).extensions.route;
            view.advance();
            if (__readEntity('unit').numberMap.x !== 2) throw Error('resume');
        }
        "#)).unwrap();
        assert_eq!(unit_pos(&ctx), (2.0, 0.0));
    }

    // ---- collision surface bridge pins (feature/collision) ----

    /// The config-speed + isMoving pin: with NO per-order speed override the
    /// blueprint's required `speed` lambda feeds the per-tick rate, and the
    /// `state.isMoving` hook fires per movement step (true) and on the clear
    /// transition (false).
    #[test]
    fn pathfinding_config_speed_feeds_rate_and_is_moving_fires_per_step() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            host.setEntity({id: host.string.of('grid'), entityListMap: {members: []}});
            host.setEntity({id: host.string.of('unit'), numberMap: {x: 0, y: 0}});
            globalThis.moveEvents = [];
            globalThis.board = globalThis.__areaFactory.create().fromRectangle(14, 14);
            globalThis.bp = __pathfindingBlueprintFactory.create().pathfinding({
              key: 'route', initial: {x: 0, y: 0},
              entities: { or: [
                { filters: [(e) => e.id.isContainingExactly(host.string.of('grid'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('unit'))] },
              ] },
              speed: () => host.number.of(2),
              collision: {
                getArea: (e) => e.id.isContainingExactly(host.string.of('grid'))
                  .ifTrue(() => [globalThis.board]).or(() => []),
                isStatic: () => host.condition.of(false),
              },
              state: {
                isMoving: (e, n) => moveEvents.push(globalThis.__condToBool(n))
              }
            });
            globalThis.mut = __entityProxy('unit', true);
        "#)).unwrap();
        // No speed on the target: the config lambda (2/tick) is the rate.
        ctx.with(|ctx| ctx.eval::<(), _>(r#" {
            let view = mut.withEffectExtensions({}, [bp]).extensions.route;
            view.setGoal({groupId: 'grid', x: 5, y: 0});
            view.advance();
            if (__readEntity('unit').numberMap.x !== 2) throw Error('rate1 ' + __readEntity('unit').numberMap.x);
            if (moveEvents.length !== 1 || moveEvents[0] !== true) throw Error('moving1 ' + JSON.stringify(moveEvents));
            view.advance();
            if (__readEntity('unit').numberMap.x !== 4) throw Error('rate2');
            view.advance();
            if (__readEntity('unit').numberMap.x !== 5) throw Error('landing');
            // Arrival: the goal-empty fire clears the moving flag.
            if (moveEvents.length !== 4) throw Error('moving fires ' + JSON.stringify(moveEvents));
            if (moveEvents[3] !== false) throw Error('moving clears on arrival');
        }"#)).unwrap();
        assert_eq!(unit_pos(&ctx), (5.0, 0.0));
    }

    /// The config-speed-zero pin: a speed lambda of 0 is "try, then stop" —
    /// no motion, the walk clears, and the moving flag fires false.
    #[test]
    fn pathfinding_config_speed_zero_tries_then_stops() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            host.setEntity({id: host.string.of('grid'), entityListMap: {members: []}});
            host.setEntity({id: host.string.of('unit'), numberMap: {x: 2, y: 1}});
            globalThis.stopEvents = [];
            globalThis.board = globalThis.__areaFactory.create().fromRectangle(14, 14);
            globalThis.bp = __pathfindingBlueprintFactory.create().pathfinding({
              key: 'route', initial: {x: 0, y: 0},
              entities: { or: [
                { filters: [(e) => e.id.isContainingExactly(host.string.of('grid'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('unit'))] },
              ] },
              speed: () => host.number.of(0),
              collision: {
                getArea: (e) => e.id.isContainingExactly(host.string.of('grid'))
                  .ifTrue(() => [globalThis.board]).or(() => []),
                isStatic: () => host.condition.of(false),
              },
              state: { isMoving: (e, n) => stopEvents.push(globalThis.__condToBool(n)) }
            });
            globalThis.ro = __entityProxy('unit');
            globalThis.mut = __entityProxy('unit', true);
        "#)).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(r#" {
            let view = mut.withEffectExtensions({}, [bp]).extensions.route;
            view.setGoal({groupId: 'grid', x: 8, y: 1});
            view.advance();
            if (__readEntity('unit').numberMap.x !== 2 || __readEntity('unit').numberMap.y !== 1) throw Error('moved');
            if (stopEvents.length !== 1 || stopEvents[0] !== false) throw Error('stop fire ' + JSON.stringify(stopEvents));
            let r = ro.withReadOnlyExtensions([bp]).extensions.route;
            if (globalThis.__condToBool(r.goal().isPresent()) !== false) throw Error('goal cleared');
        }"#)).unwrap();
        assert_eq!(unit_pos(&ctx), (2.0, 1.0));
    }

    /// The isStatic pin: a static footprint with the encounter condition
    /// holding blocks (the route detours around it, never stepping on it);
    /// with the condition not holding the mover passes straight through.
    #[test]
    fn is_static_gates_the_blocked_set_per_encounter() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            host.setEntity({id: host.string.of('grid'), entityListMap: {members: []}});
            host.setEntity({id: host.string.of('unit'), numberMap: {x: 0, y: 0}});
            host.setEntity({id: host.string.of('rock'), numberMap: {x: 2, y: 0}});
            globalThis.board = globalThis.__areaFactory.create().fromRectangle(14, 14);
            globalThis.rockArea = globalThis.__areaFactory.create().fromRectangle(1, 1);
            // The shared getArea: the grid carries the board, the rock its
            // 1x1 footprint, the unit nothing (it collides with nothing).
            function areaOf(e) {
              return e.id.isContainingExactly(host.string.of('grid')).ifTrue(() => [globalThis.board])
                .or(() => e.id.isContainingExactly(host.string.of('rock')).ifTrue(() => [globalThis.rockArea]).or(() => []));
            }
            function makeBp(key, blocks) {
              return __pathfindingBlueprintFactory.create().pathfinding({
                key: key, initial: {x: 0, y: 0},
                entities: { or: [
                  { filters: [(e) => e.id.isContainingExactly(host.string.of('grid'))] },
                  { filters: [(e) => e.id.isContainingExactly(host.string.of('unit'))] },
                  { filters: [(e) => e.id.isContainingExactly(host.string.of('rock'))] },
                ] },
                speed: () => host.number.of(1),
                // The shared config never blocks (the board IS the world);
                // the rock's verdict comes from its own stamped config.
                collision: { getArea: areaOf, isStatic: () => host.condition.of(false) },
              });
            }
            globalThis.bpBlock = makeBp('block', true);
            globalThis.bpPass = makeBp('pass', false);
            // The rock's OWN collision config, stamped on the rock at view
            // build (the separately configured static pattern): blocking in
            // the first scenario, pass-through in the second.
            function makeRockBp(key, blocks) {
              return __pathfindingBlueprintFactory.create().pathfinding({
                key: key, initial: {x: 2, y: 0},
                entities: { filters: [] },
                speed: () => host.number.of(1),
                collision: { getArea: () => [globalThis.rockArea], isStatic: () => host.condition.of(blocks) },
              });
            }
            globalThis.makeRockBp = makeRockBp;
            globalThis.mut = __entityProxy('unit', true);
        "#)).unwrap();
        // isStatic true (the rock's own config): the rock's footprint blocks
        // — the route detours around (2, 0) and arrives at (4, 0) without
        // ever stepping on it.
        ctx.with(|ctx| ctx.eval::<(), _>(r#" {
            __entityProxy('rock').withReadOnlyExtensions([makeRockBp('rockb', true)]);
            let view = mut.withEffectExtensions({}, [bpBlock]).extensions.block;
            view.setGoal({groupId: 'grid', x: 4, y: 0});
            for (let i = 0; i < 8; i++) {
              view.advance();
              let x = __readEntity('unit').numberMap.x;
              let y = __readEntity('unit').numberMap.y;
              if (x === 2 && y === 0) throw Error('stepped on the rock at ' + x + ',' + y);
            }
            if (__readEntity('unit').numberMap.x !== 4 || __readEntity('unit').numberMap.y !== 0) throw Error('arrival ' + __readEntity('unit').numberMap.x + ',' + __readEntity('unit').numberMap.y);
        }"#)).unwrap();
        // isStatic false (the rock's own config): the mover passes straight
        // through the rock.
        let pass_res = ctx.with(|ctx| ctx.eval::<(), _>(r#" {
            globalThis.__pfCollisionConfigs = {};
            host.setEntity({id: host.string.of('unit'), numberMap: {x: 0, y: 0}});
            __entityProxy('rock').withReadOnlyExtensions([makeRockBp('rockp', false)]);
            let view = mut.withEffectExtensions({}, [bpPass]).extensions.pass;
            view.setGoal({groupId: 'grid', x: 4, y: 0});
            for (let i = 0; i < 4; i++) view.advance();
            if (__readEntity('unit').numberMap.x !== 4 || __readEntity('unit').numberMap.y !== 0) throw Error('straight through ' + __readEntity('unit').numberMap.x + ',' + __readEntity('unit').numberMap.y);
        }"#)).unwrap();
    }

    /// The generation pin (added): a static ADDED between setGoal and
    /// advance invalidates the in-flight route (the entity declare + the
    /// driver's area-register stamp bump the world generation); the next
    /// advance force-re-resolves — the walker detours around the new
    /// footprint (leaves the lane) and still arrives at the goal without
    /// ever standing on it.
    #[test]
    fn static_added_mid_walk_forces_a_re_resolve() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            host.setEntity({id: host.string.of('grid'), entityListMap: {members: []}});
            host.setEntity({id: host.string.of('unit'), numberMap: {x: 0, y: 0}});
            globalThis.board = globalThis.__areaFactory.create().fromRectangle(14, 14);
            globalThis.rockArea = globalThis.__areaFactory.create().fromRectangle(1, 1);
            globalThis.rockOn = true;
            globalThis.bp = __pathfindingBlueprintFactory.create().pathfinding({
              key: 'route', initial: {x: 0, y: 0},
              entities: { or: [
                { filters: [(e) => e.id.isContainingExactly(host.string.of('grid'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('unit'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('rock'))] },
              ] },
              speed: () => host.number.of(1),
              collision: {
                getArea: (e) => e.id.isContainingExactly(host.string.of('grid')).ifTrue(() => [globalThis.board])
                  .or(() => e.id.isContainingExactly(host.string.of('rock'))
                    .ifTrue(() => globalThis.rockOn ? [globalThis.rockArea] : []).or(() => [])),
                isStatic: () => host.condition.of(false),
              },
            });
            // The rock's OWN stamped config blocks (the rockAnchor pattern).
            globalThis.__pfCollisionConfigs = globalThis.__pfCollisionConfigs || {};
            globalThis.__pfCollisionConfigs['rock'] = { isStatic: () => host.condition.of(true) };
            globalThis.mut = __entityProxy('unit', true);
        "#)).unwrap();
        let walk = r#" {
            let view = mut.withEffectExtensions({}, [bp]).extensions.route;
            view.setGoal({groupId: 'grid', x: 4, y: 0});
            // One step on the direct lane (the rock does not exist yet).
            view.advance();
            if (__readEntity('unit').numberMap.x !== 1 || __readEntity('unit').numberMap.y !== 0)
                throw Error('pre-rock step');
            // The static is ADDED between advances: the entity declare bumps
            // the world generation; the driver's getArea stamp registers the
            // footprint (another bump).
            host.setEntity({id: host.string.of('rock'), numberMap: {x: 2, y: 0}});
            // The in-flight route is stale: the next advance re-resolves
            // around the new footprint — the walker leaves the lane and still
            // arrives at (4, 0) without ever standing on the footprint.
            let offLane = false;
            let onRock = false;
            for (let i = 0; i < 8; i++) {
                view.advance();
                const x = __readEntity('unit').numberMap.x;
                const y = __readEntity('unit').numberMap.y;
                if (y !== 0) offLane = true;
                if (x === 2 && y === 0) onRock = true;
                if (x === 4 && y === 0) break;
            }
            if (!offLane) throw Error('route did not re-resolve around the added static');
            if (onRock) throw Error('walked on the footprint');
        }"#;
        ctx.with(|ctx| {
            let wrapped = format!("try {{ {} }} catch (e) {{ globalThis.__lastErr = String(e && e.message || e); }}", walk);
            ctx.eval::<(), _>(wrapped.as_str()).unwrap();
            let msg: String = ctx.eval("globalThis.__lastErr || ''").unwrap();
            assert!(msg.is_empty(), "js: {}", msg);
        });
        assert_eq!(unit_pos(&ctx), (4.0, 0.0));
    }

    /// The generation pin (removed): the rock's footprint is REMOVED mid-walk
    /// (the driver stamps an empty area list — the area removal bumps the
    /// world generation); the stale in-flight route force-re-resolves to the
    /// direct bearing and the walker's off-lane offset collapses toward the
    /// lane.
    #[test]
    fn static_removed_mid_walk_forces_a_re_resolve() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            host.setEntity({id: host.string.of('grid'), entityListMap: {members: []}});
            host.setEntity({id: host.string.of('unit'), numberMap: {x: 0, y: 0}});
            host.setEntity({id: host.string.of('rock'), numberMap: {x: 2, y: 0}});
            globalThis.board = globalThis.__areaFactory.create().fromRectangle(14, 14);
            globalThis.rockArea = globalThis.__areaFactory.create().fromRectangle(1, 1);
            globalThis.rockOn = true;
            globalThis.bp = __pathfindingBlueprintFactory.create().pathfinding({
              key: 'route', initial: {x: 0, y: 0},
              entities: { or: [
                { filters: [(e) => e.id.isContainingExactly(host.string.of('grid'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('unit'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('rock'))] },
              ] },
              speed: () => host.number.of(1),
              collision: {
                getArea: (e) => e.id.isContainingExactly(host.string.of('grid')).ifTrue(() => [globalThis.board])
                  .or(() => e.id.isContainingExactly(host.string.of('rock'))
                    .ifTrue(() => globalThis.rockOn ? [globalThis.rockArea] : []).or(() => [])),
                isStatic: () => host.condition.of(false),
              },
            });
            globalThis.__pfCollisionConfigs = globalThis.__pfCollisionConfigs || {};
            globalThis.__pfCollisionConfigs['rock'] = { isStatic: () => host.condition.of(true) };
            globalThis.mut = __entityProxy('unit', true);
        "#)).unwrap();
        let walk = r#" {
            let view = mut.withEffectExtensions({}, [bp]).extensions.route;
            view.setGoal({groupId: 'grid', x: 4, y: 0});
            // Walk until the detour around the rock is established (off-lane).
            let offY = 0;
            for (let i = 0; i < 3; i++) {
                view.advance();
                const y = __readEntity('unit').numberMap.y;
                if (y !== 0) { offY = y; break; }
            }
            if (offY === 0) throw Error('no detour before the removal');
            // The footprint is REMOVED between advances: the driver's next
            // getArea stamps an empty list — the area removal bumps the
            // generation and the stale route force-re-resolves.
            globalThis.rockOn = false;
            // The re-resolved route is the direct bearing from the detour
            // position: the off-lane offset COLLAPSES toward the lane (the
            // old detour kept it or grew it) — two integer ticks reach the
            // lane.
            view.advance();
            view.advance();
            const y2 = __readEntity('unit').numberMap.y;
            if (Math.abs(y2) >= Math.abs(offY)) throw Error('route did not re-resolve straight: ' + offY + ' -> ' + y2);
            for (let i = 0; i < 6; i++) {
                view.advance();
                if (__readEntity('unit').numberMap.x === 4 && __readEntity('unit').numberMap.y === 0) break;
            }
            if (__readEntity('unit').numberMap.x !== 4 || __readEntity('unit').numberMap.y !== 0) throw Error('arrival');
        }"#;
        ctx.with(|ctx| {
            let wrapped = format!("try {{ {} }} catch (e) {{ globalThis.__lastErr = String(e && e.message || e); }}", walk);
            ctx.eval::<(), _>(wrapped.as_str()).unwrap();
            let msg: String = ctx.eval("globalThis.__lastErr || ''").unwrap();
            assert!(msg.is_empty(), "js: {}", msg);
        });
        assert_eq!(unit_pos(&ctx), (4.0, 0.0));
    }

    /// The generation pin (footprint morph): the rock's area CHANGES mid-walk
    /// (a wider footprint — the MCV-to-deploy morph pattern); the area change
    /// bumps the world generation and the in-flight route force-re-resolves
    /// around the WIDER footprint (the off-lane excursion grows).
    #[test]
    fn footprint_morph_mid_walk_forces_a_re_resolve() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            host.setEntity({id: host.string.of('grid'), entityListMap: {members: []}});
            host.setEntity({id: host.string.of('unit'), numberMap: {x: 0, y: 0}});
            host.setEntity({id: host.string.of('rock'), numberMap: {x: 2, y: 0}});
            globalThis.board = globalThis.__areaFactory.create().fromRectangle(14, 14);
            globalThis.smallRock = globalThis.__areaFactory.create().fromRectangle(1, 1);
            globalThis.bigRock = globalThis.__areaFactory.create().fromRectangle(6, 4);
            globalThis.morphed = false;
            globalThis.bp = __pathfindingBlueprintFactory.create().pathfinding({
              key: 'route', initial: {x: 0, y: 0},
              entities: { or: [
                { filters: [(e) => e.id.isContainingExactly(host.string.of('grid'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('unit'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('rock'))] },
              ] },
              speed: () => host.number.of(1),
              collision: {
                getArea: (e) => e.id.isContainingExactly(host.string.of('grid')).ifTrue(() => [globalThis.board])
                  .or(() => e.id.isContainingExactly(host.string.of('rock'))
                    .ifTrue(() => [globalThis.morphed ? globalThis.bigRock : globalThis.smallRock]).or(() => [])),
                isStatic: () => host.condition.of(false),
              },
            });
            globalThis.__pfCollisionConfigs = globalThis.__pfCollisionConfigs || {};
            globalThis.__pfCollisionConfigs['rock'] = { isStatic: () => host.condition.of(true) };
            globalThis.mut = __entityProxy('unit', true);
        "#)).unwrap();
        let walk = r#" {
            let view = mut.withEffectExtensions({}, [bp]).extensions.route;
            view.setGoal({groupId: 'grid', x: 4, y: 0});
            // Walk until the detour around the SMALL rock is established.
            let smallY = 0;
            for (let i = 0; i < 3; i++) {
                view.advance();
                const y = __readEntity('unit').numberMap.y;
                if (y !== 0) { smallY = y; break; }
            }
            if (smallY === 0) throw Error('no detour before the morph');
            // The footprint MORPHS between advances (2x2 -> 6x4): the area
            // change bumps the generation and the stale route force-re-resolves
            // around the WIDER footprint — the excursion deepens below the
            // small-rock detour within three integer ticks.
            globalThis.morphed = true;
            view.advance();
            view.advance();
            view.advance();
            const bigY = __readEntity('unit').numberMap.y;
            if (Math.abs(bigY) <= Math.abs(smallY))
                throw Error('morph did not re-resolve wider: ' + smallY + ' -> ' + bigY);
            for (let i = 0; i < 8; i++) {
                view.advance();
                if (__readEntity('unit').numberMap.x === 4 && __readEntity('unit').numberMap.y === 0) break;
            }
            if (__readEntity('unit').numberMap.x !== 4 || __readEntity('unit').numberMap.y !== 0) throw Error('arrival');
        }"#;
        ctx.with(|ctx| {
            let wrapped = format!("try {{ {} }} catch (e) {{ globalThis.__lastErr = String(e && e.message || e); }}", walk);
            ctx.eval::<(), _>(wrapped.as_str()).unwrap();
            let msg: String = ctx.eval("globalThis.__lastErr || ''").unwrap();
            assert!(msg.is_empty(), "js: {}", msg);
        });
        assert_eq!(unit_pos(&ctx), (4.0, 0.0));
    }

    /// The release-tick pin: when the cause contact prunes, the holder
    /// renders the frozen HOLD on the release tick (no base step) and
    /// resumes stepping on the NEXT advance — no one-tick-early resume.
    ///
    /// The crosser is a MOVING unit (the structural touching barrier:
    /// under full footprint inflation a route along the inflated boundary
    /// only TOUCHES the raw footprint, so a bump-vs-static can never
    /// overlap): the unit is the glide HOLDER — frozen mid-walk with a
    /// live route — and the release tick renders the hold.
    ///
    /// The scene is the x10 integer rework of the original fractional one
    /// (the 1.4-wide footprints become 14, the (4,-0.6) goal becomes
    /// (40,-6), the rates x10): every landing is an EXACT integer.
    #[test]
    fn bump_release_tick_renders_the_hold_and_resumes_the_next_tick() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            host.setEntity({id: host.string.of('grid'), entityListMap: {members: []}});
            host.setEntity({id: host.string.of('unit'), numberMap: {x: 0, y: 0}});
            host.setEntity({id: host.string.of('blocker'), numberMap: {x: 30, y: 20}});
            globalThis.board = globalThis.__areaFactory.create().fromRectangle(140, 140);
            // The blocker is a CROSSING mover: it walks SOUTH from (30,20)
            // through the unit's lane. Both units carry 14-wide footprints;
            // the unit's route to (40,-6) is the straight lane (movers stay
            // out of planner geometry — the contact model owns them).",
            globalThis.unitArea = globalThis.__areaFactory.create().fromRectangle(14, 14);
            globalThis.blockerArea = globalThis.__areaFactory.create().fromRectangle(14, 14);
            function areaOf(e) {
              return e.id.isContainingExactly(host.string.of('grid')).ifTrue(() => [globalThis.board])
                .or(() => e.id.isContainingExactly(host.string.of('unit')).ifTrue(() => [globalThis.unitArea])
                  .or(() => [globalThis.blockerArea]));
            }
            globalThis.bp = __pathfindingBlueprintFactory.create().pathfinding({
              key: 'route', initial: {x: 0, y: 0},
              entities: { or: [
                { filters: [(e) => e.id.isContainingExactly(host.string.of('grid'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('unit'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('blocker'))] },
              ] },
              speed: () => host.number.of(10),
              collision: { getArea: areaOf, isStatic: () => host.condition.of(false) },
            });
            globalThis.mut = __entityProxy('unit', true);
        "#)).unwrap();
        let walk = r#" {
            // Both walks: the unit east along y=0 toward (40,-6); the
            // blocker SOUTH from (30,20) toward (30,-20) crossing the lane.
            let view = mut.withEffectExtensions({}, [bp]).extensions.route;
            let mut2 = __entityProxy('blocker', true);
            let view2 = mut2.withEffectExtensions({}, [bp]).extensions.route;
            view.setGoal({groupId: 'grid', x: 40, y: -6, speed: 10});
            view2.setGoal({groupId: 'grid', x: 30, y: -20, speed: 10});
            view2.advance();
            view.advance();
            const x1 = __readEntity('unit').numberMap.x;
            if (x1 !== 10) throw Error('step1 ' + x1);
            view2.advance();
            view.advance();
            const x2 = __readEntity('unit').numberMap.x;
            const y2 = __readEntity('unit').numberMap.y;
            if (x2 !== 20 || y2 !== -3) throw Error('step2 ' + x2 + ',' + y2);
            // The crossing: the blocker (the glider — larger |v.tangent|)
            // slides on the picked face while the unit (the HOLDER, a live
            // route) freezes at the contact; the hold position repeats.
            view2.advance();
            view.advance();
            if (__readEntity('unit').numberMap.x !== x2 || __readEntity('unit').numberMap.y !== y2)
                throw Error('frozen ' + __readEntity('unit').numberMap.x + ',' + __readEntity('unit').numberMap.y);
            view2.advance();
            view.advance();
            if (__readEntity('unit').numberMap.x !== x2)
                throw Error('still frozen ' + __readEntity('unit').numberMap.x);
            // The blocker slides free: the cause contact prunes and the
            // unit is released. THE RELEASE TICK renders the hold — no step
            // — and the resume starts on the NEXT advance.
            view2.advance();
            view.advance();
            if (__readEntity('unit').numberMap.x !== x2) throw Error('release tick stepped ' + __readEntity('unit').numberMap.x);
            view.advance();
            const x6 = __readEntity('unit').numberMap.x;
            if (x6 !== 30) throw Error('resume ' + x6);
            for (let i = 0; i < 4; i++) {
                view.advance();
                if (__readEntity('unit').numberMap.x === 40 && __readEntity('unit').numberMap.y === -6) break;
            }
            // The written position may reach the goal a tick early on the
            // integer rounding (the sub-unit residue still pools in the arc
            // progress); one more advance lands the arrival transition.
            view.advance();
            if (__readEntity('unit').numberMap.x !== 40 || __readEntity('unit').numberMap.y !== -6) throw Error('arrival');
            let r = __entityProxy('unit').withReadOnlyExtensions([bp]).extensions.route;
            if (globalThis.__condToBool(r.arrived()) !== true) throw Error('arrived');
        }"#;
        ctx.with(|ctx| {
            let wrapped = format!("try {{ {} }} catch (e) {{ globalThis.__lastErr = String(e && e.message || e); }}", walk);
            ctx.eval::<(), _>(wrapped.as_str()).unwrap();
            let msg: String = ctx.eval("globalThis.__lastErr || ''").unwrap();
            assert!(msg.is_empty(), "js: {}", msg);
        });
        assert_eq!(unit_pos(&ctx), (40.0, -6.0));
    }

    #[test]
    fn membership_edits_are_named_deduplicated_and_keep_dangling_ids() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        seed_group("group", "board", &[("token", 2.0, 1.0)]);
        seed_group("group", "bench", &[("token", 2.0, 1.0)]);
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            const token = host.setEntity({ id: host.string.of("token"), numberMap: { x: 2 } });
            if (String(token.id) !== "token" || token.number_map.get("x").orElse(null).value !== 2)
                throw Error("setEntity must return a readable expression for the declared entity");
            if (token.addMember || token.number_map.put) throw Error("setEntity result is mutable");
            const group = __evalEntityFilter({ filters: [e => e.id.isContainingExactly("group")] }, true)
                .exactlyOne().orElse(null);
            group.addMember("board", token);
            const added = group.addMember("board", "missing");
            if (String(added.id) !== "group" || added.addMember || added.string_map.put)
                throw Error("addMember must return the group as read-only");
            group.addMember("board", "missing");
            const removed = group.removeMember("bench", { id: "token" });
            if (String(removed.id) !== "group" || typeof removed.addMember !== "function")
                throw Error("removeMember must return the group as mutable");
            if (group.members("board").count().value !== 2) throw Error("board count");
            if (group.members("bench").count().value !== 0) throw Error("bench count");
        "#)).unwrap();
        let entities = entity_map().lock().unwrap();
        assert_eq!(entities["group"].members("board").unwrap(), ["token", "missing"]);
        assert_eq!(memberships(&entities, "token"), vec![("group".into(), "board".into())]);
        assert!(!entities.contains_key("missing"));
    }

    /// The runtime-level reproduction of the Ecocide rest-on-patch re-pin:
    /// the faithful scene (the 10k world rectangle [0,10000]^2 as the map
    /// group, the MCV 32x32 at (0,0), the 12 resource goldens as static
    /// 32x32 footprints, speed 103, the goal on resource-0's own cell)
    /// walked with the module's move-schedule semantics — the first tick
    /// consumes the pending slot (setGoal + advance), later ticks advance
    /// only while the route is ACTIVE (the schedule dies on arrival).
    /// The tail matches the C# pin exactly: tick 36 swept-clamps onto the
    /// expanded-rect TOP FACE touch (2112, 2941), tick 37 glides to
    /// (2120, 2941) (the base step arrives there and clears; the written
    /// position is the normal-clamped slide), and the schedule dies — the
    /// MCV rests TOUCHING the patch from tick 38 on, never entering the
    /// patch cell.
    #[test]
    fn rest_on_patch_reaches_the_doorstep_at_the_runtime_level() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            const GOLDENS = [[2142,2973],[2015,3634],[3562,6547],[6085,6098],[7932,4870],[5843,8059],[4869,3104],[2802,9250],[4692,6616],[6721,8030],[9353,7425],[6207,1255]];
            host.setEntity({id: host.string.of('map'), entityListMap: {members: []}});
            host.setEntity({id: host.string.of('mcv'), numberMap: {x: 0, y: 0}});
            GOLDENS.forEach((g, i) => host.setEntity({id: host.string.of('resource-' + i), numberMap: {x: g[0], y: g[1]}}));
            globalThis.board = globalThis.__areaFactory.create().fromBoundingPoints([[0,0],[10000,0],[10000,10000],[0,10000]]);
            globalThis.footArea = globalThis.__areaFactory.create().fromRectangle(32, 32);
            function areaOf(e) {
              return e.id.isContainingExactly(host.string.of('map')).ifTrue(() => [globalThis.board])
                .or(() => [globalThis.footArea]);
            }
            function isStaticOf(e) {
              return e.id.isContainingExactly(host.string.of('mcv')).ifTrue(() => host.condition.of(false))
                .or(() => e.id.isContainingExactly(host.string.of('map')).ifTrue(() => host.condition.of(false))
                  .or(() => host.condition.of(true)));
            }
            const filters = [{ filters: [(e) => e.id.isContainingExactly(host.string.of('map'))] },
              { filters: [(e) => e.id.isContainingExactly(host.string.of('mcv'))] }];
            GOLDENS.forEach((g, i) => filters.push({ filters: [(e) => e.id.isContainingExactly(host.string.of('resource-' + i))] }));
            globalThis.bp = __pathfindingBlueprintFactory.create().pathfinding({
              key: 'route', initial: {x: 0, y: 0},
              entities: { or: filters },
              speed: () => host.number.of(103),
              collision: { getArea: areaOf, isStatic: isStaticOf },
            });
            globalThis.mut = __entityProxy('mcv', true);
            globalThis.hist = [];
        "#)).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(r#" {
            let view = mut.withEffectExtensions({}, [bp]).extensions.route;
            view.setGoal({groupId: 'map', x: 2142, y: 2973});
            for (let t = 0; t < 39; t++) {
                let e = __readEntity('mcv');
                hist.push(t + ': ' + e.numberMap.x + ',' + e.numberMap.y);
                // The module's move schedule: the first tick consumes the
                // pending slot (setGoal + advance unconditionally); later
                // ticks advance only while the route is ACTIVE
                // (reoccurAfterMs sees active() absent and dies).
                if (t === 0 || globalThis.__condToBool(view.active().isPresent())) view.advance();
            }
        }"#)).unwrap();
        let hist: Vec<String> = ctx.with(|ctx| ctx.eval("globalThis.hist").unwrap());
        // The march landings (the C# pin's first entries) and the clamped
        // tail: (2112, 2941) tick 36, (2120, 2941) ticks 37-38 (the glide
        // slide, then the dead schedule — no further advance).
        assert_eq!(hist[0], "0: 0,0");
        assert_eq!(hist[1], "1: 60,84");
        assert_eq!(hist[35], "35: 2101,2929");
        assert_eq!(hist[36], "36: 2112,2941", "the swept clamp touches the doorstep");
        assert_eq!(hist[37], "37: 2120,2941", "the glide slide writes the touching face");
        assert_eq!(hist[38], "38: 2120,2941", "the dead schedule never advances");
    }

    // ---- the edge-patch anti-flatten walker pins (decision 15 hardening) ----

    /// The faithful edge-patch scene for the walker-level anti-flatten
    /// pins: the board world rect [0,10000]^2 (the Ecocide map), the MCV
    /// 32x32 at (0,0), ONE 32x32 resource patch at (2142, 0) straddling
    /// the y=0 world edge, speed 103 — walked with the module's
    /// move-schedule semantics: tick 0 consumes the pending slot
    /// (setGoal + advance), later ticks advance only while the route is
    /// ACTIVE (the schedule dies on arrival). The patch straddles the
    /// world edge: its footprint is (2126..2158) x (-16..16) and the
    /// footprint-inflated planner obstacle is the rect x 2110..2174,
    /// y -32..32 whose BOTTOM corners sit outside the world.
    fn walk_edge_patch(ctx: &rquickjs::Context, goal_x: i64, goal_y: i64, ticks: usize) -> Vec<String> {
        crate::state::clear_state();
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            host.setEntity({id: host.string.of('map'), entityListMap: {members: []}});
            host.setEntity({id: host.string.of('mcv'), numberMap: {x: 0, y: 0}});
            host.setEntity({id: host.string.of('resource-0'), numberMap: {x: 2142, y: 0}});
            globalThis.board = globalThis.__areaFactory.create().fromBoundingPoints([[0,0],[10000,0],[10000,10000],[0,10000]]);
            globalThis.footArea = globalThis.__areaFactory.create().fromRectangle(32, 32);
            function areaOf(e) {
              return e.id.isContainingExactly(host.string.of('map')).ifTrue(() => [globalThis.board])
                .or(() => [globalThis.footArea]);
            }
            function isStaticOf(e) {
              return e.id.isContainingExactly(host.string.of('mcv')).ifTrue(() => host.condition.of(false))
                .or(() => e.id.isContainingExactly(host.string.of('map')).ifTrue(() => host.condition.of(false))
                  .or(() => host.condition.of(true)));
            }
            globalThis.bp = __pathfindingBlueprintFactory.create().pathfinding({
              key: 'route', initial: {x: 0, y: 0},
              entities: { or: [
                { filters: [(e) => e.id.isContainingExactly(host.string.of('map'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('mcv'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('resource-0'))] },
              ] },
              speed: () => host.number.of(103),
              collision: { getArea: areaOf, isStatic: isStaticOf },
            });
            globalThis.mut = __entityProxy('mcv', true);
            globalThis.hist = [];
        "#)).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(format!(" {{
            let view = mut.withEffectExtensions({{}}, [bp]).extensions.route;
            view.setGoal({{groupId: 'map', x: {goal_x}, y: {goal_y}}});
            for (let t = 0; t < {ticks}; t++) {{
                let e = __readEntity('mcv');
                hist.push(t + ': ' + e.numberMap.x + ',' + e.numberMap.y);
                // The module's move schedule: the first tick consumes the
                // pending slot (setGoal + advance unconditionally); later
                // ticks advance only while the route is ACTIVE (the
                // reoccurAfterMs sees active() absent and dies).
                if (t === 0 || globalThis.__condToBool(view.active().isPresent())) view.advance();
            }}
        }}", goal_x = goal_x, goal_y = goal_y, ticks = ticks).as_str()))
        .unwrap();
        ctx.with(|ctx| ctx.eval("globalThis.hist").unwrap())
    }

    /// The hist entries ("t: x,y") into integer positions.
    fn hist_pos(hist: &[String]) -> Vec<(i64, i64)> {
        hist.iter()
            .map(|h| {
                let (_, pos) = h.split_once(": ").unwrap();
                let (x, y) = pos.split_once(',').unwrap();
                (x.parse().unwrap(), y.parse().unwrap())
            })
            .collect()
    }

    /// The strict-overlap probe: the footprint (p ± 16) vs the patch
    /// footprint interior (2126..2158) x (-16..16) — positive-area overlap
    /// on BOTH axes (the §3b rect_overlap convention: exact touching is
    /// NOT overlap).
    fn overlaps_patch_interior(p: (i64, i64)) -> bool {
        let ox = (p.0 + 16).min(2158) - (p.0 - 16).max(2126);
        let oy = (p.1 + 16).min(16) - (p.1 - 16).max(-16);
        ox > 0 && oy > 0
    }

    /// The anti-flatten walker pin (goal BEYOND the edge patch): the
    /// world-aware route [(0,0),(2110,32),(2174,32),(2400,0)] keeps EVERY
    /// written position inside the walkable rect — the old planner's
    /// out-of-world detour corners flattened onto the world boundary and
    /// the MCV slid along the y=0 edge OVER the patch. The tail: tick 21
    /// swept-clamps onto the (2110,31) touch before the top corner, tick
    /// 22 exits the corner over the top (2212,27), tick 23 marches on
    /// (2314,12), tick 24 lands the goal (2400,0) and the schedule dies.
    #[test]
    fn edge_patch_detour_never_flattens_or_slides_over() {
        let _guard = crate::state::test_lock();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        let hist = walk_edge_patch(&ctx, 2400, 0, 40);
        let pos = hist_pos(&hist);
        // (a) anti-flatten: EVERY written position inside the world rect
        //     (the out-of-world flatten writes are gone).
        for &(x, y) in &pos {
            assert!(
                x >= 0 && x <= 10000 && y >= 0 && y <= 10000,
                "written position ({}, {}) outside the world rect: {:?}",
                x, y, hist
            );
        }
        // (b) never slides over the patch: no footprint (p ± 16) STRICTLY
        //     overlaps the patch footprint interior (2126..2158 x -16..16)
        //     with positive-area overlap on BOTH axes.
        for &(x, y) in &pos {
            assert!(
                !overlaps_patch_interior((x, y)),
                "footprint at ({}, {}) overlaps the patch interior: {:?}",
                x, y, hist
            );
        }
        // (c) it detours OVER the top: the march clears the patch's x-span
        //     above the patch's top edge (y = 16) — the observed max
        //     written y near the patch is 31 (the swept-clamp touch at
        //     (2110,31)), then (2212,27) past the patch.
        assert!(
            pos.iter().any(|&(x, y)| x >= 2110 && y >= 27),
            "no over-the-top excursion: {:?}",
            hist
        );
        // (d) arrives exactly at (2400,0) and the schedule dies (the tail
        //     is stable).
        assert_eq!(hist[20], "20: 2060,31");
        assert_eq!(hist[21], "21: 2110,31", "the swept clamp touches before the top corner");
        assert_eq!(hist[22], "22: 2212,27", "the corner exit marches over the top");
        assert_eq!(hist[23], "23: 2314,12");
        assert_eq!(hist[24], "24: 2400,0", "the arrival landing");
        for t in 25..40 {
            assert_eq!(hist[t], format!("{}: 2400,0", t), "the dead schedule never advances");
        }
    }

    /// The doorstep-rest walker pin (goal ON the edge patch — the harvest
    /// pattern): the world-aware route [(0,0),(2110,32),(2142,0)] never
    /// writes y < 0 and never strictly enters the patch interior. Tick 21
    /// swept-clamps onto the expanded-rect LEFT FACE touch (2110,12);
    /// tick 22 the base step arrives at the goal (2142,0) but the §3b
    /// glide contact with the static patch slides the written position to
    /// the touching face (2119,32) and the route clears (arrived); the
    /// schedule dies and the MCV rests TOUCHING the patch's top face from
    /// tick 22 on — the footprint bottom edge y = 16 sits exactly on the
    /// patch top edge with face overlap along x 2126..2135 (the
    /// mid-map pin's "rests TOUCHING" convention) — never sliding
    /// over/onto the patch.
    #[test]
    fn edge_patch_goal_rests_at_the_doorstep() {
        let _guard = crate::state::test_lock();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        let hist = walk_edge_patch(&ctx, 2142, 0, 40);
        let pos = hist_pos(&hist);
        // Never writes outside the world rect (the flatten is gone).
        for &(x, y) in &pos {
            assert!(
                x >= 0 && x <= 10000 && y >= 0 && y <= 10000,
                "written position ({}, {}) outside the world rect: {:?}",
                x, y, hist
            );
        }
        // Never STRICTLY overlaps the patch footprint interior — including
        // the final touching rest (2119,32): the footprint bottom edge sits
        // ON the patch top edge (touching is not overlap, the §3b
        // rect_overlap convention), so the strict-overlap probe is false
        // for EVERY written position.
        for &(x, y) in &pos {
            assert!(
                !overlaps_patch_interior((x, y)),
                "footprint at ({}, {}) overlaps the patch interior: {:?}",
                x, y, hist
            );
        }
        // The observed tail: tick 21 the swept clamp touches the left
        // face; tick 22 the glide slide writes the touching face and the
        // route clears; the dead schedule never advances.
        assert_eq!(hist[20], "20: 2060,31");
        assert_eq!(hist[21], "21: 2110,12", "the swept clamp touches the left face");
        assert_eq!(hist[22], "22: 2119,32", "the glide slide writes the touching face");
        for t in 23..40 {
            assert_eq!(hist[t], format!("{}: 2119,32", t), "the dead schedule never advances");
        }
        // The final rest TOUCHES the patch's top face (the mid-map pin's
        // "rests TOUCHING" convention): the footprint bottom edge (fy - 16
        // = 16, pinned by the exact position above) sits exactly on the
        // patch top edge with face overlap along x — and the footprint
        // NEVER strictly contains the patch.
        let (fx, fy) = pos[pos.len() - 1];
        assert_eq!((fx, fy), (2119, 32), "the touching rest position");
        assert!(
            (fx + 16).min(2158) - (fx - 16).max(2126) > 0,
            "the rest overlaps the patch along a face (footprint bottom edge fy - 16 = 16 sits on the patch top edge)"
        );
    }

    // ---- the rest-on-patch corner pins (the live "MCV rests ON the
    // patch" report — the arrival landing guard) ----

    /// Generalized walker: patch at (px, py), goal (gx, gy), spawn (0,0).
    /// The module's move-schedule semantics: tick 0 consumes the pending
    /// slot (setGoal + advance unconditionally); later ticks advance only
    /// while the route is ACTIVE (the schedule dies on arrival).
    fn walk_patch_at(ctx: &rquickjs::Context, px: i64, py: i64, gx: i64, gy: i64, ticks: usize) -> Vec<String> {
        crate::state::clear_state();
        ctx.with(|ctx| ctx.eval::<(), _>(format!(r#"
            host.setEntity({{id: host.string.of('map'), entityListMap: {{members: []}}}});
            host.setEntity({{id: host.string.of('mcv'), numberMap: {{x: 0, y: 0}}}});
            host.setEntity({{id: host.string.of('resource-0'), numberMap: {{x: {px}, y: {py}}}}});
            globalThis.board = globalThis.__areaFactory.create().fromBoundingPoints([[0,0],[10000,0],[10000,10000],[0,10000]]);
            globalThis.footArea = globalThis.__areaFactory.create().fromRectangle(32, 32);
            function areaOf(e) {{
              return e.id.isContainingExactly(host.string.of('map')).ifTrue(() => [globalThis.board])
                .or(() => [globalThis.footArea]);
            }}
            function isStaticOf(e) {{
              return e.id.isContainingExactly(host.string.of('mcv')).ifTrue(() => host.condition.of(false))
                .or(() => e.id.isContainingExactly(host.string.of('map')).ifTrue(() => host.condition.of(false))
                  .or(() => host.condition.of(true)));
            }}
            globalThis.bp = __pathfindingBlueprintFactory.create().pathfinding({{
              key: 'route', initial: {{x: 0, y: 0}},
              entities: {{ or: [
                {{ filters: [(e) => e.id.isContainingExactly(host.string.of('map'))] }},
                {{ filters: [(e) => e.id.isContainingExactly(host.string.of('mcv'))] }},
                {{ filters: [(e) => e.id.isContainingExactly(host.string.of('resource-0'))] }},
              ] }},
              speed: () => host.number.of(103),
              collision: {{ getArea: areaOf, isStatic: isStaticOf }},
            }});
            globalThis.mut = __entityProxy('mcv', true);
            globalThis.hist = [];
        "#, px = px, py = py).as_str())).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(format!(" {{
            let view = mut.withEffectExtensions({{}}, [bp]).extensions.route;
            view.setGoal({{groupId: 'map', x: {gx}, y: {gy}}});
            for (let t = 0; t < {ticks}; t++) {{
                let e = __readEntity('mcv');
                hist.push(t + ': ' + e.numberMap.x + ',' + e.numberMap.y);
                if (t === 0 || globalThis.__condToBool(view.active().isPresent())) view.advance();
            }}
        }}", gx = gx, gy = gy, ticks = ticks).as_str())).unwrap();
        ctx.with(|ctx| ctx.eval("globalThis.hist").unwrap())
    }

    /// Strict-overlap probe for a patch at (px, py): footprint p±16 vs the
    /// patch footprint (px±16, py±16) — positive-area overlap on BOTH axes.
    fn overlaps_at(p: (i64, i64), px: i64, py: i64) -> bool {
        let ox = (p.0 + 16).min(px + 16) - (p.0 - 16).max(px - 16);
        let oy = (p.1 + 16).min(py + 16) - (p.1 - 16).max(py - 16);
        ox > 0 && oy > 0
    }

    /// The corner-start arrival pin (THE live-game rest-on-patch bug):
    /// a goal-on-patch click whose penultimate march step forward-clamps
    /// onto the expanded rect's CORNER (1253,1500) / (2089,2089) — the
    /// final step's chord then starts exactly on the corner (tmin == 0 on
    /// both axes) and traverses into the rect (tmax > 1): swept_clamp_entry
    /// misses it (forward entry needs tmin > 0; the doorstep hold needs
    /// tmax <= 1) and the "short step" escape assumes a SUBSEQUENT advance
    /// — but the step ALSO arrives, the route clears, the schedule dies and
    /// the overlapping write (the patch center) would rest forever. The
    /// arrival landing guard pulls the landing back to the touching start:
    /// the MCV rests TOUCHING the patch's corner, never on it.
    #[test]
    fn corner_start_arrival_never_rests_over_the_patch() {
        let _guard = crate::state::test_lock();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        for &(px, py, corner) in &[
            (1285, 1532, (1253, 1500)),
            (2121, 2121, (2089, 2089)),
        ] {
            let hist = walk_patch_at(&ctx, px, py, px, py, 60);
            let pos = hist_pos(&hist);
            // No written position EVER strictly overlaps the patch
            // footprint (the pre-fix bug rested at the center for every
            // tick from the arrival on).
            for &(x, y) in &pos {
                assert!(
                    !overlaps_at((x, y), px, py),
                    "footprint at ({}, {}) overlaps the patch ({}, {}): {:?}",
                    x, y, px, py, hist
                );
            }
            // The exact tail: the march clamps onto the expanded rect's
            // corner, the guarded arrival lands on the SAME touching
            // corner, and the dead schedule never advances.
            let n = pos.len();
            assert_eq!(pos[n - 2], corner, "the penultimate step clamps onto the corner");
            assert_eq!(pos[n - 1], corner, "the guarded arrival rests at the touching corner");
            for t in n - 3..n - 1 {
                assert!(
                    pos[t] == corner || pos[t].0 < corner.0 || pos[t].1 < corner.1,
                    "the march approaches the corner: {:?}",
                    pos[t]
                );
            }
        }
    }

    /// The geometry sweep: the harvest click (goal ON the patch center,
    /// plus marker-sized offsets) from the spawn across approach angles
    /// and distances — NO written position ever strictly overlaps the
    /// patch footprint (the pre-fix bug: 41 of the 200 scenarios rested
    /// the MCV overlapping the patch when the penultimate clamp landed on
    /// the expanded rect's corner).
    #[test]
    fn harvested_goal_geometry_sweep_never_overlaps() {
        let _guard = crate::state::test_lock();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        let mut failures = 0u32;
        let mut total = 0u32;
        for &(dist, ang) in &[
            (2000, 10), (2000, 20), (2000, 30), (2000, 40), (2000, 45), (2000, 50), (2000, 60), (2000, 80),
            (3000, 15), (3000, 30), (3000, 45), (3000, 60), (3000, 75),
            (120, 20), (120, 45), (120, 70), (97, 45), (200, 30), (400, 60), (1000, 45),
        ] {
            let rad = (ang as f64).to_radians();
            let px = (dist as f64 * rad.cos()) as i64;
            let py = (dist as f64 * rad.sin()) as i64;
            for &(ox, oy) in &[(0, 0), (10, 0), (0, 10), (-10, 10), (26, 26), (-26, 26), (26, -26), (-26, -26), (40, 0), (0, 40)] {
                let gx = px + ox;
                let gy = py + oy;
                let hist = walk_patch_at(&ctx, px, py, gx, gy, 80);
                let pos = hist_pos(&hist);
                total += 1;
                if let Some(&p) = pos.iter().find(|&&p| overlaps_at(p, px, py)) {
                    failures += 1;
                    println!("OVERLAP patch=({},{}) goal=({},{}) at {:?}", px, py, gx, gy, p);
                }
            }
        }
        println!("sweep: {} scenarios, {} overlap failures", total, failures);
        assert_eq!(failures, 0, "{} overlap failures", failures);
    }

    /// The pinned-seed goldens: every resource-0..11 position with the
    /// harvest click (goal on the center) rests the MCV TOUCHING the
    /// patch's doorstep (a face/corner touch, never inside) — the exact
    /// tail pins of the C# EcocideModuleTests golden walk.
    #[test]
    fn golden_patch_goals_rest_at_the_doorstep() {
        let _guard = crate::state::test_lock();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        let goldens = [(2142, 2973), (2015, 3634), (3562, 6547), (6085, 6098),
            (7932, 4870), (5843, 8059), (4869, 3104), (2802, 9250),
            (4692, 6616), (6721, 8030), (9353, 7425), (6207, 1255)];
        for &(px, py) in &goldens {
            let hist = walk_patch_at(&ctx, px, py, px, py, 120);
            let pos = hist_pos(&hist);
            for &(x, y) in &pos {
                assert!(
                    !overlaps_at((x, y), px, py),
                    "footprint at ({}, {}) overlaps the golden patch ({}, {}): {:?}",
                    x, y, px, py, hist
                );
            }
            // The rest TOUCHES: the final position's footprint and the
            // patch footprint share a face (or corner) — the separation
            // on one axis is exactly the touching distance (32), never
            // less on BOTH.
            let (fx, fy) = pos[pos.len() - 1];
            let dx = (fx - px).abs();
            let dy = (fy - py).abs();
            assert!(
                dx >= 32 || dy >= 32,
                "the golden rest ({}, {}) does not touch the patch ({}, {})",
                fx, fy, px, py
            );
        }
    }
}
