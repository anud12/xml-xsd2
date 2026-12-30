use crate::state::{
    area,
    collision::world_generation,
    collision_query::{self, WorldQuery},
    collision_world::CollisionWorld,
    bump_world_generation, entity_map, entities_inside_area, set_entity_area, Entity,
};
use crate::js_executor::active_plans::Q16;
use crate::js_executor::visibility::{self, position_at, polyline_arc_q16};

use rquickjs::{function::Func, Context};
use std::collections::HashMap;

/// The f64 -> i64 integer-unit boundary conversion (decision 21): see
/// `area::unit` (rounding, half away from zero — the documented convention).
fn to_unit(v: f64) -> i64 {
    area::unit(v)
}

/// The decision-10 area-query preamble: the world JSON's participant list +
/// the viewer's world query polygon (the points translated by its LIVE x/y).
fn collision_query_of(id: &str, points_json: &str, world_json: &str) -> Option<(WorldQuery, Vec<String>)> {
    let pts: Vec<(f64, f64)> = serde_json::from_str(points_json).unwrap_or_default();
    let world: serde_json::Value =
        serde_json::from_str(world_json).unwrap_or_else(|_| serde_json::json!({}));
    let participants: Vec<String> = world.get("participants").and_then(|p| p.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_str()).map(String::from).collect())
        .unwrap_or_default();
    let entities = entity_map().lock().unwrap();
    let query = collision_query::world_query(&entities, id, &pts)?;
    Some((query, participants))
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
                let world = CollisionWorld::new(&instance, &entities, &[], &HashMap::new());
                world.with_table(|table| {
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
        // The collision world's `overlaps()` read (decision 6): the entity
        // ids currently in contact (frozen or gliding) with the mover, in
        // sorted order — the contact table keyed by the COLLISION world.
        globals.set("__nativeCollisionOverlaps", Func::from(|id: String, world_key: String| {
            let entities = entity_map().lock().unwrap();
            let world = CollisionWorld::new(&world_key, &entities, &[], &HashMap::new());
            serde_json::to_string(&world.overlaps_of(&id)).unwrap()
        }))?;
        // The decision-10/11 area-query ops: the viewer's entity-local query
        // area (the points translated by its LIVE x/y — the registration
        // convention), checked against every registered (`__collision:<i>`)
        // area of every participant EXCLUDING the viewer's own areas. All
        // three share the AABB broad phase + SAT first-hit; `overlapsAny` is
        // the FAST path (short-circuits, no clipping), `overlapArea` clips the
        // first hit Sutherland–Hodgman and returns the intersection in the
        // viewer's local frame (or null when free), and `overlappingEntities`
        // (decision 11) collects the deduped, id-ascending ids of every
        // participant that strictly-overlaps the query (no clipping).
        globals.set("__nativeCollisionTouchesAny", Func::from(|id: String, points_json: String, world_json: String| {
            let touched = match collision_query_of(&id, &points_json, &world_json) {
                Some((query, participants)) => {
                    let entities = entity_map().lock().unwrap();
                    collision_query::touches_any(&entities, &id, &query, &participants)
                }
                None => false,
            };
            serde_json::to_string(&touched).unwrap()
        }))?;
        globals.set("__nativeCollisionFirstOverlap", Func::from(|id: String, points_json: String, world_json: String| {
            let poly = match collision_query_of(&id, &points_json, &world_json) {
                Some((query, participants)) => {
                    let entities = entity_map().lock().unwrap();
                    collision_query::first_overlap(&entities, &id, &query, &participants)
                }
                None => None,
            };
            serde_json::to_string(&serde_json::json!({ "poly": poly })).unwrap()
        }))?;
        // Decision 11: `overlappingEntities` — the ids of ALL participants
        // whose registered areas strictly-overlap the query (deduped,
        // id-ascending). The broad phase only (AABB + SAT per participant) —
        // the first area hit per participant suffices, no clipping.
        globals.set("__nativeCollisionEntitiesInArea", Func::from(|id: String, points_json: String, world_json: String| {
            let ids = match collision_query_of(&id, &points_json, &world_json) {
                Some((query, participants)) => {
                    let entities = entity_map().lock().unwrap();
                    collision_query::entities_in_area(&entities, &id, &query, &participants)
                }
                None => Vec::new(),
            };
            serde_json::to_string(&ids).unwrap()
        }))?;
        // One state-machine transition (advance): the collision world's §3b
        // tick pipeline over the filter-selected participants (the service
        // keyed by the COLLISION world — two pathfinding declarations on one
        // world share the contact table), then — unless the entity is
        // sliding, frozen, or JUST released (the release tick renders the
        // frozen hold, the resume starts on the next advance) — lazy
        // visibility-graph resolve over the world areas (stale generation
        // forces a re-resolve) and one tick of Q16-arc stepping with the
        // chord resolved through the collision service (swept clamp +
        // arrival landing). Returns
        // {step, x, y, arrived, goal_cleared} or {error: "no_area"} when the
        // mover registers no footprint (the decision-3 contract; the JS
        // driver throws). `key` is the declaring pathfinding's route key;
        // `instance` is the COLLISION world key (`<collision __instance>|<
        // collision key>`). speed (Q16) <= 0 is "try, then stop" (clears
        // without moving); an unreachable goal is noop-with-clear.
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
            // The §3b passes cap (the collision config's resolve.maxPasses
            // knob, decision 7; the default 4 is the pre-knob cap).
            let max_passes = world.get("max_passes").and_then(|v| v.as_u64())
                .map(|v| v as usize).unwrap_or(4);

            let mut entities = entity_map().lock().unwrap();
            let noop = serde_json::to_string(&serde_json::json!({
                "step": false, "arrived": false, "goal_cleared": false,
            })).unwrap();

            // 1) the collision world snapshot + the tick pipeline (§3b):
            //    prune / passes / release over the store-read participant
            //    snapshot; the rendered map is the pipeline's own bookkeeping
            //    (slide -> hold -> base).
            let world = CollisionWorld::new(&instance, &entities, &participants, &verdicts);
            // The footprint contract (decision 3): every mover must resolve
            // to >= 1 registered area — no silent point-size fallback.
            if !world.has_footprint(&id) {
                return serde_json::to_string(&serde_json::json!({"error": "no_area"})).unwrap();
            }
            let (_, released) = world.tick(max_passes);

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
            let walker = world.with_table(|table| table.walkers.get(&id).cloned());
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
            let world_areas = world.world_union();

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
                    // (the Minkowski sum with the mover's half-extents — the
                    // CollisionWorld service's obstacle query): the route
                    // keeps the walker's footprint clear of the obstacles,
                    // mirroring the old cell grid's square-overlap blocking;
                    // the contact model then owns dynamic encounters.
                    let obstacles = world.static_obstacles_for(&id);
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
                    world.with_table(|table| {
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
                        world.mover(&id).is_some(),
                        "the advancing entity is a collision participant"
                    );
                    // The chord through the CollisionWorld service: swept
                    // clamp (CCD) against the footprint-inflated static
                    // rects + the arrival-landing guard when the step
                    // ARRIVES (the progress reaches the route's arc total).
                    let chord = world.resolve_chord(&id, cur, next, progress, speed_q16, Some(total));
                    progress = chord.progress;
                    let mut stepped = chord.position;
                    arrived = chord.arrived;
                    if !arrived {
                        if let Some(q) = visibility::clamp_to_world(&world_areas, stepped) {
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
                world.with_table(|table| {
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
    /// plus a unit at (0,0) with recording state callbacks. The collision
    /// world carries the surface (the migrated shape): its `entities` filter
    /// selects the grid + the unit, the board is the grid's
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
            globalThis.foot = globalThis.__areaFactory.create().fromRectangle(2, 2);
            globalThis.world = __collisionBlueprintFactory.create().collision({
              key: 'world',
              entities: { or: [
                { filters: [(e) => e.id.isContainingExactly(host.string.of('grid'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('unit'))] },
              ] },
              // The footprint contract (decision 3): the unit registers a
              // 2x2 footprint (half-extents 1 — no contact pair can form
              // with it on these single-unit lanes).
              getArea: (e) => e.id.isContainingExactly(host.string.of('grid'))
                .ifTrue(() => [globalThis.board])
                .or(() => e.id.isContainingExactly(host.string.of('unit')).ifTrue(() => [globalThis.foot]).or(() => [])),
              isStatic: () => host.condition.of(false),
            });
            globalThis.bp = __pathfindingBlueprintFactory.create().pathfinding({
              key: 'route', initial: {x: 0, y: 0},
              speed: () => host.number.of(1),
              collision: globalThis.world,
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
              speed: () => host.number.of(1.5),
              collision: globalThis.world,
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
            globalThis.foot = globalThis.__areaFactory.create().fromRectangle(2, 2);
            globalThis.world = __collisionBlueprintFactory.create().collision({
              key: 'world',
              entities: { or: [
                { filters: [(e) => e.id.isContainingExactly(host.string.of('grid'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('unit'))] },
              ] },
              getArea: (e) => e.id.isContainingExactly(host.string.of('grid'))
                .ifTrue(() => [globalThis.board])
                .or(() => e.id.isContainingExactly(host.string.of('unit')).ifTrue(() => [globalThis.foot]).or(() => [])),
              isStatic: () => host.condition.of(false),
            });
            globalThis.bp = __pathfindingBlueprintFactory.create().pathfinding({
              key: 'route', initial: {x: 0, y: 0},
              speed: () => host.number.of(2),
              collision: globalThis.world,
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
            globalThis.foot = globalThis.__areaFactory.create().fromRectangle(2, 2);
            globalThis.world = __collisionBlueprintFactory.create().collision({
              key: 'world',
              entities: { or: [
                { filters: [(e) => e.id.isContainingExactly(host.string.of('grid'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('unit'))] },
              ] },
              getArea: (e) => e.id.isContainingExactly(host.string.of('grid'))
                .ifTrue(() => [globalThis.board])
                .or(() => e.id.isContainingExactly(host.string.of('unit')).ifTrue(() => [globalThis.foot]).or(() => [])),
              isStatic: () => host.condition.of(false),
            });
            globalThis.bp = __pathfindingBlueprintFactory.create().pathfinding({
              key: 'route', initial: {x: 0, y: 0},
              speed: () => host.number.of(0),
              collision: globalThis.world,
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
                .or(() => e.id.isContainingExactly(host.string.of('rock')).ifTrue(() => [globalThis.rockArea])
                  .or(() => e.id.isContainingExactly(host.string.of('unit')).ifTrue(() => [globalThis.foot]).or(() => [])));
            }
            function makeBp(key, blocks) {
              return __pathfindingBlueprintFactory.create().pathfinding({
                key: key, initial: {x: 0, y: 0},
                speed: () => host.number.of(1),
                // The shared config never blocks (the board IS the world);
                // the rock's verdict comes from its own stamped config.
                collision: globalThis.world,
              });
            }
            globalThis.foot = globalThis.__areaFactory.create().fromRectangle(2, 2);
            globalThis.world = __collisionBlueprintFactory.create().collision({
              key: 'world',
              entities: { or: [
                { filters: [(e) => e.id.isContainingExactly(host.string.of('grid'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('unit'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('rock'))] },
              ] },
              getArea: areaOf,
              isStatic: () => host.condition.of(false),
            });
            globalThis.bpBlock = makeBp('block', true);
            globalThis.bpPass = makeBp('pass', false);
            // The rock's OWN collision world, stamped on the rock at view
            // build (the separately configured static pattern): blocking in
            // the first scenario, pass-through in the second.
            function makeRockBp(key, blocks) {
              var rockWorld = __collisionBlueprintFactory.create().collision({
                key: 'rock-world-' + key,
                entities: { filters: [] },
                getArea: () => [globalThis.rockArea],
                isStatic: () => host.condition.of(blocks),
              });
              return __pathfindingBlueprintFactory.create().pathfinding({
                key: key, initial: {x: 2, y: 0},
                speed: () => host.number.of(1),
                collision: rockWorld,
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
            // The rock (declared MID-WALK below) sits at (3, 0): with the
            // unit's 2x2 footprint the first written step (1, 0) TOUCHES the
            // rock's footprint (edge to edge, no strict overlap) — the
            // re-resolve detours around the footprint-inflated rect 1..5 x
            // -2..2 and the goal (6, 0) lands clear of the rock's x-band.
            globalThis.board = globalThis.__areaFactory.create().fromRectangle(14, 14);
            globalThis.rockArea = globalThis.__areaFactory.create().fromRectangle(1, 1);
            globalThis.rockOn = true;
            globalThis.foot = globalThis.__areaFactory.create().fromRectangle(2, 2);
            globalThis.world = __collisionBlueprintFactory.create().collision({
              key: 'world',
              entities: { or: [
                { filters: [(e) => e.id.isContainingExactly(host.string.of('grid'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('unit'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('rock'))] },
              ] },
              getArea: (e) => e.id.isContainingExactly(host.string.of('grid')).ifTrue(() => [globalThis.board])
                .or(() => e.id.isContainingExactly(host.string.of('rock'))
                  .ifTrue(() => globalThis.rockOn ? [globalThis.rockArea] : [])
                  .or(() => e.id.isContainingExactly(host.string.of('unit')).ifTrue(() => [globalThis.foot]).or(() => []))),
              isStatic: () => host.condition.of(false),
            });
            globalThis.bp = __pathfindingBlueprintFactory.create().pathfinding({
              key: 'route', initial: {x: 0, y: 0},
              speed: () => host.number.of(1),
              collision: globalThis.world,
            });
            // The rock's OWN stamped config blocks (the rockAnchor pattern).
            globalThis.__pfCollisionConfigs = globalThis.__pfCollisionConfigs || {};
            globalThis.__pfCollisionConfigs['rock'] = { isStatic: () => host.condition.of(true) };
            globalThis.mut = __entityProxy('unit', true);
        "#)).unwrap();
        let walk = r#" {
            let view = mut.withEffectExtensions({}, [bp]).extensions.route;
            view.setGoal({groupId: 'grid', x: 6, y: 0});
            // One step on the direct lane (the rock does not exist yet).
            view.advance();
            if (__readEntity('unit').numberMap.x !== 1 || __readEntity('unit').numberMap.y !== 0)
                throw Error('pre-rock step');
            // The static is ADDED between advances: the entity declare bumps
            // the world generation; the driver's getArea stamp registers the
            // footprint (another bump).
            host.setEntity({id: host.string.of('rock'), numberMap: {x: 3, y: 0}});
            // The in-flight route is stale: the next advance re-resolves
            // around the new footprint — the walker leaves the lane and still
            // arrives at (6, 0) without ever standing on the footprint.
            let offLane = false;
            let onRock = false;
            for (let i = 0; i < 12; i++) {
                view.advance();
                const x = __readEntity('unit').numberMap.x;
                const y = __readEntity('unit').numberMap.y;
                if (y !== 0) offLane = true;
                if (x === 3 && y === 0) onRock = true;
                if (x === 6 && y === 0) break;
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
        assert_eq!(unit_pos(&ctx), (6.0, 0.0));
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
            globalThis.foot = globalThis.__areaFactory.create().fromRectangle(2, 2);
            globalThis.world = __collisionBlueprintFactory.create().collision({
              key: 'world',
              entities: { or: [
                { filters: [(e) => e.id.isContainingExactly(host.string.of('grid'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('unit'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('rock'))] },
              ] },
              getArea: (e) => e.id.isContainingExactly(host.string.of('grid')).ifTrue(() => [globalThis.board])
                .or(() => e.id.isContainingExactly(host.string.of('rock'))
                  .ifTrue(() => globalThis.rockOn ? [globalThis.rockArea] : [])
                  .or(() => e.id.isContainingExactly(host.string.of('unit')).ifTrue(() => [globalThis.foot]).or(() => []))),
              isStatic: () => host.condition.of(false),
            });
            globalThis.bp = __pathfindingBlueprintFactory.create().pathfinding({
              key: 'route', initial: {x: 0, y: 0},
              speed: () => host.number.of(1),
              collision: globalThis.world,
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
            // old detour kept it or grew it) — the collapse lands within a
            // few integer ticks.
            let y2 = offY;
            for (let i = 0; i < 6; i++) {
                view.advance();
                y2 = __readEntity('unit').numberMap.y;
                if (Math.abs(y2) < Math.abs(offY)) break;
            }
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
            globalThis.foot = globalThis.__areaFactory.create().fromRectangle(2, 2);
            globalThis.world = __collisionBlueprintFactory.create().collision({
              key: 'world',
              entities: { or: [
                { filters: [(e) => e.id.isContainingExactly(host.string.of('grid'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('unit'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('rock'))] },
              ] },
              getArea: (e) => e.id.isContainingExactly(host.string.of('grid')).ifTrue(() => [globalThis.board])
                .or(() => e.id.isContainingExactly(host.string.of('rock'))
                  .ifTrue(() => [globalThis.morphed ? globalThis.bigRock : globalThis.smallRock])
                  .or(() => e.id.isContainingExactly(host.string.of('unit')).ifTrue(() => [globalThis.foot]).or(() => []))),
              isStatic: () => host.condition.of(false),
            });
            globalThis.bp = __pathfindingBlueprintFactory.create().pathfinding({
              key: 'route', initial: {x: 0, y: 0},
              speed: () => host.number.of(1),
              collision: globalThis.world,
            });
            globalThis.__pfCollisionConfigs = globalThis.__pfCollisionConfigs || {};
            globalThis.__pfCollisionConfigs['rock'] = { isStatic: () => host.condition.of(true) };
            globalThis.mut = __entityProxy('unit', true);
        "#)).unwrap();
        let walk = r#" {
            let view = mut.withEffectExtensions({}, [bp]).extensions.route;
            // The goal (4, 4) sits ABOVE the wide rock's contact band (the
            // 6x4 footprint inflated by the unit's half-extents spans
            // -2..6 x -3..3): the re-resolved route climbs out of the
            // small-rock detour and lands clear of it.
            view.setGoal({groupId: 'grid', x: 4, y: 4});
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
            // around the WIDER footprint — the excursion deepens past the
            // small-rock detour within three integer ticks.
            globalThis.morphed = true;
            view.advance();
            view.advance();
            view.advance();
            const bigY = __readEntity('unit').numberMap.y;
            if (Math.abs(bigY) <= Math.abs(smallY))
                throw Error('morph did not re-resolve wider: ' + smallY + ' -> ' + bigY);
            for (let i = 0; i < 14; i++) {
                view.advance();
                if (__readEntity('unit').numberMap.x === 4 && __readEntity('unit').numberMap.y === 4) break;
            }
            if (__readEntity('unit').numberMap.x !== 4 || __readEntity('unit').numberMap.y !== 4) throw Error('arrival');
        }"#;
        ctx.with(|ctx| {
            let wrapped = format!("try {{ {} }} catch (e) {{ globalThis.__lastErr = String(e && e.message || e); }}", walk);
            ctx.eval::<(), _>(wrapped.as_str()).unwrap();
            let msg: String = ctx.eval("globalThis.__lastErr || ''").unwrap();
            assert!(msg.is_empty(), "js: {}", msg);
        });
        assert_eq!(unit_pos(&ctx), (4.0, 4.0));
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
            globalThis.world = __collisionBlueprintFactory.create().collision({
              key: 'world',
              entities: { or: [
                { filters: [(e) => e.id.isContainingExactly(host.string.of('grid'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('unit'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('blocker'))] },
              ] },
              getArea: areaOf,
              isStatic: () => host.condition.of(false),
            });
            globalThis.bp = __pathfindingBlueprintFactory.create().pathfinding({
              key: 'route', initial: {x: 0, y: 0},
              speed: () => host.number.of(10),
              collision: globalThis.world,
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
            globalThis.world = __collisionBlueprintFactory.create().collision({
              key: 'world', entities: { or: filters },
              getArea: areaOf, isStatic: isStaticOf,
            });
            globalThis.bp = __pathfindingBlueprintFactory.create().pathfinding({
              key: 'route', initial: {x: 0, y: 0},
              speed: () => host.number.of(103),
              collision: globalThis.world,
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
            globalThis.world = __collisionBlueprintFactory.create().collision({
              key: 'world',
              entities: { or: [
                { filters: [(e) => e.id.isContainingExactly(host.string.of('map'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('mcv'))] },
                { filters: [(e) => e.id.isContainingExactly(host.string.of('resource-0'))] },
              ] },
              getArea: areaOf, isStatic: isStaticOf,
            });
            globalThis.bp = __pathfindingBlueprintFactory.create().pathfinding({
              key: 'route', initial: {x: 0, y: 0},
              speed: () => host.number.of(103),
              collision: globalThis.world,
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
            globalThis.world = __collisionBlueprintFactory.create().collision({{
              key: 'world',
              entities: {{ or: [
                {{ filters: [(e) => e.id.isContainingExactly(host.string.of('map'))] }},
                {{ filters: [(e) => e.id.isContainingExactly(host.string.of('mcv'))] }},
                {{ filters: [(e) => e.id.isContainingExactly(host.string.of('resource-0'))] }},
              ] }},
              getArea: areaOf, isStatic: isStaticOf,
            }});
            globalThis.bp = __pathfindingBlueprintFactory.create().pathfinding({{
              key: 'route', initial: {{x: 0, y: 0}},
              speed: () => host.number.of(103),
              collision: globalThis.world,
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
    // ---- the standalone collision extension (feature/collision-extension) ----

    /// The MoveToWalk + OverlapsRead pins (Stage_35 StandaloneCollision at
    /// the runtime level): the collision world stands ALONE (decision 12 —
    /// the collision family is query + contact; movement is
    /// pathfinding-only), so the movement half rides a MINIMAL pathfinding
    /// declaration (setGoal + advance) over the SAME collision world. A
    /// clear chord walks to its goal and lands EXACTLY (arrival); a chord
    /// crossing a rock face GLIDES with the normal clamped to touching (no
    /// strict overlap tick); a mover overlapping another unit BUMPS and
    /// holds (the documented contact) with `overlaps()` reporting each
    /// other's id — in EVERY phase, the read-only view included — and
    /// clearing after the contact resolves. The collision view is
    /// ALL-READ (the four read ops, no mutation op in any phase).
    /// The bump half: the chord (10,0) -> (30,0) starts INSIDE the
    /// blocker's expanded rect — the arrival-landing guard rests the
    /// landing at the start (the chord never lands; the contact stands).
    #[test]
    fn collision_standalone_world_walks_glides_and_reports_overlaps() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            const idF = (id) => ({ filters: [(e) => e.id.isContainingExactly(host.string.of(id))] });
            host.setEntity({id: host.string.of('grid'), entityListMap: {members: []}});
            host.setEntity({id: host.string.of('walker-c'), numberMap: {x: 0, y: 0}});
            host.setEntity({id: host.string.of('walker-d'), numberMap: {x: 10, y: 0}});
            host.setEntity({id: host.string.of('walker-e'), numberMap: {x: 0, y: 40}});
            host.setEntity({id: host.string.of('walker-f'), numberMap: {x: 0, y: -40}});
            host.setEntity({id: host.string.of('rock'), numberMap: {x: 100, y: 0}});
            globalThis.board = globalThis.__areaFactory.create().fromBoundingPoints([[-100,-80],[200,-80],[200,80],[-100,80]]);
            globalThis.foot = globalThis.__areaFactory.create().fromRectangle(32, 32);
            globalThis.world = __collisionBlueprintFactory.create().collision({
              key: 'world',
              entities: { or: [idF('grid'), idF('walker-c'), idF('walker-d'), idF('walker-e'), idF('walker-f'), idF('rock')] },
              // The board is the walk world (never blocks); every other
              // participant is a contactable static (the default verdict).
              getArea: (e) => e.id.isContainingExactly(host.string.of('grid'))
                .ifTrue(() => [globalThis.board]).or(() => [globalThis.foot]),
              isStatic: (e) => e.id.isContainingExactly(host.string.of('grid'))
                .ifTrue(() => host.condition.of(false)).or(() => host.condition.of(true)),
            });
            // The minimal pathfinding declaration over the SAME collision
            // world (decision 12 — movement is pathfinding-only): one
            // declaration, per-entity route stores, the config speed
            // lambda commits the stepped positions.
            globalThis.pf = __pathfindingBlueprintFactory.create().pathfinding({
              key: 'walk', initial: {x: 0, y: 0},
              speed: () => host.number.of(400),
              collision: globalThis.world,
              state: {
                x: (e, n) => e.number_map.put('x', () => n),
                y: (e, n) => e.number_map.put('y', () => n),
              },
            });
        "#)).unwrap();

        // (1) walker-f: the DIRECT chord — the corner-clip chords of the
        // rock / walker-c / walker-d inflated rects leave the step clear
        // (no rect holds the step END), and the landing is the goal
        // EXACTLY (the arrival).
        ctx.with(|ctx| {
            let walk = r#" {
            let wf = __entityProxy('walker-f', true).withEffectExtensions({}, [pf]).extensions.walk;
            wf.setGoal({groupId: 'grid', x: 200, y: 40});
            wf.advance();
            if (__readEntity('walker-f').numberMap.x !== 200 || __readEntity('walker-f').numberMap.y !== 40)
                throw Error('direct landing ' + __readEntity('walker-f').numberMap.x + ',' + __readEntity('walker-f').numberMap.y);
        }"#;
            let wrapped = format!("try {{ {} }} catch (e) {{ globalThis.__lastErr = String(e && e.message || e); }}", walk);
            ctx.eval::<(), _>(wrapped.as_str()).unwrap();
            let msg: String = ctx.eval("globalThis.__lastErr || ''").unwrap();
            assert!(msg.is_empty(), "js: {}", msg);
        });

        // (2) walker-e: the GLIDE — the chord (0,40) -> (110,8) forward-
        // entries the rock's expanded rect (68..132 x -32..32) (the end
        // rests strictly inside it): the normal component clamps to the
        // exact touching value (x = 68) while the tangent keeps its
        // progress (y = round(40 - 68/110 * 32) = 20) — the landing
        // TOUCHES the rock's west face, never strictly overlaps.
        ctx.with(|ctx| {
            let walk = r#" {
            let we = __entityProxy('walker-e', true).withEffectExtensions({}, [pf]).extensions.walk;
            we.setGoal({groupId: 'grid', x: 110, y: 8});
            we.advance();
            let x = __readEntity('walker-e').numberMap.x;
            let y = __readEntity('walker-e').numberMap.y;
            if (x !== 68 || y !== 20) throw Error('glide clamp ' + x + ',' + y);
            // The footprint (52..84) touches the rock's west face (84) —
            // exact-integer touching, no strict-overlap tick.
            if (x + 16 !== 84) throw Error('the glide does not touch the face');
        }"#;
            let wrapped = format!("try {{ {} }} catch (e) {{ globalThis.__lastErr = String(e && e.message || e); }}", walk);
            ctx.eval::<(), _>(wrapped.as_str()).unwrap();
            let msg: String = ctx.eval("globalThis.__lastErr || ''").unwrap();
            assert!(msg.is_empty(), "js: {}", msg);
        });

        // (3) walker-d overlapping walker-c at the snapshot: the chord
        // (10,0) -> (30,0) starts inside c's expanded rect — the guard
        // rests d at (10,0) (the chord never lands) and `overlaps()`
        // reports each other's id in EVERY phase (the read-only view
        // included); the collision view is ALL-READ (no mutation op in
        // any phase — decision 12); after the contact resolves (c's
        // stamp flips non-contactable) the read clears and d walks its
        // chord.
        ctx.with(|ctx| {
            let walk = r#" {
            let wd = __entityProxy('walker-d', true).withEffectExtensions({}, [pf]).extensions.walk;
            wd.setGoal({groupId: 'grid', x: 30, y: 0});
            wd.advance();
            // The hold: the guard rested d at its start (the chord never
            // landed — the contact stands).
            if (__readEntity('walker-d').numberMap.x !== 10) throw Error('bump hold ' + __readEntity('walker-d').numberMap.x);
            let names = (list) => { const out = []; list.forEach((e) => out.push(String(e.id))); return out.join(','); };
            let dv = __entityProxy('walker-d').withEffectExtensions({}, [world]).extensions.world;
            let roView = __entityProxy('walker-d').withReadOnlyExtensions([world]).extensions.world;
            let acView = __entityProxy('walker-d').withActionExtensions({}, [world]).extensions.world;
            if (typeof roView.overlaps !== 'function' || typeof acView.overlaps !== 'function' || typeof dv.overlaps !== 'function')
                throw Error('overlaps read ops in every phase');
            // The family is ALL-READ: the effect view carries the four read
            // ops and NO mutation op (decision 12).
            if (roView.moveTo || acView.moveTo || dv.moveTo) throw Error('the collision family has no mutation ops');
            if (names(roView.overlaps()) !== 'walker-c') throw Error('ro overlaps ' + names(roView.overlaps()));
            if (names(dv.overlaps()) !== 'walker-c') throw Error('d overlaps');
            let cn = names(__entityProxy('walker-c').withReadOnlyExtensions([world]).extensions.world.overlaps());
            if (cn !== 'walker-d') throw Error('c overlaps ' + cn);
            // The contact resolves: c flips non-contactable (its own
            // stamped verdict); the cause contact prunes and the read
            // clears (the re-resolved chord walks d to its goal).
            globalThis.__pfCollisionConfigs = globalThis.__pfCollisionConfigs || {};
            globalThis.__pfCollisionConfigs['walker-c'] = { isStatic: () => host.condition.of(false) };
            for (let t = 0; t < 5; t++) wd.advance();
            if (__readEntity('walker-d').numberMap.x !== 30) throw Error('released walk ' + __readEntity('walker-d').numberMap.x);
            if (names(roView.overlaps()) !== '') throw Error('overlaps cleared ' + names(roView.overlaps()));
        }"#;
            let wrapped = format!("try {{ {} }} catch (e) {{ globalThis.__lastErr = String(e && e.message || e); }}", walk);
            ctx.eval::<(), _>(wrapped.as_str()).unwrap();
            let msg: String = ctx.eval("globalThis.__lastErr || ''").unwrap();
            assert!(msg.is_empty(), "js: {}", msg);
        });
    }

    /// The footprint contract (decision 3): a mover whose `getArea` returns
    /// an empty list registers NO area — the first `advance()` (a pathfinding
    /// declaration consuming the world) throws the decision-3 error naming
    /// the mover id and the collision instance key.
    #[test]
    fn collision_footprint_contract_fails_fast() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        let expected = "runtime.extensions: collision \"world-ghost\": mover \"ghost\" registers no area (getArea) — every mover needs a footprint";
        ctx.with(|ctx| ctx.eval::<(), _>(format!(r#"
            const idF = (id) => ({{ filters: [(e) => e.id.isContainingExactly(host.string.of(id))] }});
            host.setEntity({{id: host.string.of('grid'), entityListMap: {{members: []}}}});
            host.setEntity({{id: host.string.of('ghost'), numberMap: {{x: 0, y: 0}}}});
            globalThis.board = globalThis.__areaFactory.create().fromRectangle(14, 14);
            // The world registers the board on the grid and NOTHING on the
            // ghost (the footprint-less mover).
            globalThis.ghostWorld = __collisionBlueprintFactory.create().collision({{
              key: 'world-ghost',
              entities: {{ or: [idF('grid'), idF('ghost')] }},
              getArea: (e) => e.id.isContainingExactly(host.string.of('grid'))
                .ifTrue(() => [globalThis.board]).or(() => []),
            }});
        "#))).unwrap();
        // The pathfinding advance() consuming the world throws.
        ctx.with(|ctx| {
            let walk = r#" {
                let pf = __pathfindingBlueprintFactory.create().pathfinding({
                  key: 'ghost-route', initial: {x: 0, y: 0},
                  speed: () => host.number.of(1),
                  collision: globalThis.ghostWorld,
                });
                let ops = __entityProxy('ghost', true).withEffectExtensions({}, [pf]).extensions['ghost-route'];
                ops.setGoal({groupId: 'grid', x: 5, y: 0});
                ops.advance();
            }"#;
            let wrapped = format!("try {{ {} }} catch (e) {{ globalThis.__lastErr = String(e && e.message || e); }}", walk);
            ctx.eval::<(), _>(wrapped.as_str()).unwrap();
            let msg: String = ctx.eval("globalThis.__lastErr || ''").unwrap();
            assert_eq!(msg, expected, "advance");
        });
    }

    /// SharedWorld/TwoRoutersOneWorld (decision 2): TWO pathfinding
    /// declarations (different keys, different route stores) on ONE
    /// collision world share the contact table — the follower's chord bumps
    /// the LEADER (a different declaration's mover): the follower freezes
    /// (the closer), the leader keeps walking, the contact prunes on
    /// separation and the follower releases (bump-wait-release ACROSS
    /// instances). The `overlaps()` read — keyed by the collision world,
    /// reachable from the collision extension view — reports the
    /// cross-declaration contact while the pair is frozen.
    #[test]
    fn collision_two_routers_share_one_world_bump_wait_release() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            const idF = (id) => ({ filters: [(e) => e.id.isContainingExactly(host.string.of(id))] });
            host.setEntity({id: host.string.of('grid'), entityListMap: {members: []}});
            host.setEntity({id: host.string.of('leader'), numberMap: {x: 40, y: 0}});
            host.setEntity({id: host.string.of('follower'), numberMap: {x: 0, y: 0}});
            globalThis.board = globalThis.__areaFactory.create().fromBoundingPoints([[-40,-40],[240,-40],[240,60],[-40,60]]);
            globalThis.foot = globalThis.__areaFactory.create().fromRectangle(32, 32);
            // ONE collision world for BOTH declarations.
            globalThis.world = __collisionBlueprintFactory.create().collision({
              key: 'world',
              entities: { or: [idF('grid'), idF('leader'), idF('follower')] },
              getArea: (e) => e.id.isContainingExactly(host.string.of('grid'))
                .ifTrue(() => [globalThis.board]).or(() => [globalThis.foot]),
              isStatic: (e) => e.id.isContainingExactly(host.string.of('grid'))
                .ifTrue(() => host.condition.of(false)).or(() => host.condition.of(true)),
            });
            // TWO pathfinding declarations on the shared world: the leader
            // crawls (1 unit/tick) on the y=0 lane while the follower cuts
            // diagonally to (24, 40) — its chords bump the leader (a
            // different declaration's mover) across ticks (the wait), the
            // leader's slow separation prunes the contacts (the release).
            globalThis.leadBp = __pathfindingBlueprintFactory.create().pathfinding({
              key: 'lead', initial: {x: 40, y: 0},
              speed: () => host.number.of(1), collision: globalThis.world,
            });
            globalThis.followBp = __pathfindingBlueprintFactory.create().pathfinding({
              key: 'follow', initial: {x: 0, y: 0},
              speed: () => host.number.of(12), collision: globalThis.world,
            });
        "#)).unwrap();
        let walk = r#" {
            let lv = __entityProxy('leader', true).withEffectExtensions({}, [leadBp]).extensions.lead;
            let fv = __entityProxy('follower', true).withEffectExtensions({}, [followBp]).extensions.follow;
            lv.setGoal({groupId: 'grid', x: 80, y: 0});
            fv.setGoal({groupId: 'grid', x: 24, y: 40});
            const names = (list) => { const out = []; list.forEach((e) => out.push(String(e.id))); return out.join(','); };
            let sawOverlap = false;
            let waited = false;
            let lastX = -999;
            for (let t = 0; t < 60; t++) {
                lv.advance();
                fv.advance();
                const x = __readEntity('follower').numberMap.x;
                const ov = names(__entityProxy('follower').withReadOnlyExtensions([world]).extensions.world.overlaps());
                if (ov === 'leader') sawOverlap = true;
                if (x === lastX && sawOverlap) waited = true;
                lastX = x;
                if (__readEntity('follower').numberMap.x === 24 && __readEntity('follower').numberMap.y === 40
                    && __readEntity('leader').numberMap.x === 80) break;
            }
            if (!sawOverlap) throw Error('the follower never reported the leader contact');
            if (!waited) throw Error('the follower never held (bump-wait)');
            if (__readEntity('follower').numberMap.x !== 24 || __readEntity('follower').numberMap.y !== 40
                || __readEntity('leader').numberMap.x !== 80)
                throw Error('final positions ' + __readEntity('follower').numberMap.x + ',' + __readEntity('follower').numberMap.y
                  + ' / ' + __readEntity('leader').numberMap.x);
        }"#;
        ctx.with(|ctx| {
            let wrapped = format!("try {{ {} }} catch (e) {{ globalThis.__lastErr = String(e && e.message || e); }}", walk);
            ctx.eval::<(), _>(wrapped.as_str()).unwrap();
            let msg: String = ctx.eval("globalThis.__lastErr || ''").unwrap();
            assert!(msg.is_empty(), "js: {}", msg);
        });
    }

    /// PolicyKnobs/MaxPassesOne (decision 7): `resolve: { maxPasses: 1 }`
    /// caps the §3b pair-resolution passes per tick — ONE pair resolves per
    /// tick; the default (4) resolves BOTH the crossing glide and the
    /// head-on deadlock in ONE tick. The scene: `a` crosses `b` (the glide
    /// pair — the slide clears the overlap, so a LATER pass can collect the
    /// next pair) and `d`/`e` meet head-on (the deadlock pair — both freeze)
    /// at the SAME tick: with the default cap both resolve in the tick; with
    /// maxPasses 1 only the glide resolves and d/e keep stepping one more
    /// tick before the deadlock freezes them.
    #[test]
    fn collision_max_passes_knob_feeds_the_pipeline() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            host.setEntity({id: host.string.of('a'), numberMap: {x: 0, y: 0}});
            host.setEntity({id: host.string.of('b'), numberMap: {x: 40, y: -10}});
            host.setEntity({id: host.string.of('d'), numberMap: {x: 60, y: 40}});
            host.setEntity({id: host.string.of('e'), numberMap: {x: 100, y: 40}});
            host.setEntity({id: host.string.of('grid'), entityListMap: {members: []}});
            // The walk world: the board covers every route (all four units
            // are movers — none enters the planner obstacle set) — the board
            // never blocks.
            globalThis.board = globalThis.__areaFactory.create().fromBoundingPoints([[-320,-80],[320,-80],[320,240],[-320,240]]);
            globalThis.foot = globalThis.__areaFactory.create().fromRectangle(32, 32);
            // The default-passes world and the maxPasses-1 world (two
            // separate contact tables; the SAME scene shape).
            const mkWorld = (key, resolve) => __collisionBlueprintFactory.create().collision({
              key: key, entities: { filters: [] },
              getArea: (e) => e.id.isContainingExactly(host.string.of('grid'))
                .ifTrue(() => [globalThis.board]).or(() => [globalThis.foot]),
              isStatic: (e) => e.id.isContainingExactly(host.string.of('grid'))
                .ifTrue(() => host.condition.of(false)).or(() => host.condition.of(true)),
              resolve: resolve,
            });
            globalThis.world4 = mkWorld('w4', undefined);
            globalThis.world1 = mkWorld('w1', { maxPasses: 1 });
            const mkBp = (key, world) => __pathfindingBlueprintFactory.create().pathfinding({
              key: key, initial: {x: 0, y: 0},
              speed: () => host.number.of(10), collision: world,
            });
            globalThis.bp4 = mkBp('q4', globalThis.world4);
            globalThis.bp1 = mkBp('q1', globalThis.world1);
        "#)).unwrap();
        // One scene: a crosses b (northbound vs westbound — the GLIDE pair,
        // the slide clears the overlap so a LATER pass can collect the next
        // pair); d/e meet head-on (the BUMP pair — at the deadlock tick the
        // closer d freezes). Returns (d at iteration 2, d final).
        let run_scene = |ctx: &rquickjs::Context, bp_key: &str| -> (i64, i64) {
            let script = format!(r#" {{
                host.setEntity({{id: host.string.of('a'), numberMap: {{x: 0, y: 0}}}});
                host.setEntity({{id: host.string.of('b'), numberMap: {{x: 40, y: -10}}}});
                host.setEntity({{id: host.string.of('d'), numberMap: {{x: 60, y: 40}}}});
                host.setEntity({{id: host.string.of('e'), numberMap: {{x: 100, y: 40}}}});
                let av = __entityProxy('a', true).withEffectExtensions({{}}, [bp{key}]).extensions['q{key}'];
                let bv = __entityProxy('b', true).withEffectExtensions({{}}, [bp{key}]).extensions['q{key}'];
                let dv = __entityProxy('d', true).withEffectExtensions({{}}, [bp{key}]).extensions['q{key}'];
                let ev = __entityProxy('e', true).withEffectExtensions({{}}, [bp{key}]).extensions['q{key}'];
                av.setGoal({{groupId: 'g', x: 0, y: 200}});
                bv.setGoal({{groupId: 'g', x: -200, y: -10}});
                dv.setGoal({{groupId: 'g', x: 300, y: 40}});
                ev.setGoal({{groupId: 'g', x: -300, y: 40}});
                for (let t = 0; t < 10; t++) {{
                    av.advance(); bv.advance(); dv.advance(); ev.advance();
                    if (t === 1) globalThis.__mid = __readEntity('d').numberMap.x;
                }}
                globalThis.__result = [globalThis.__mid, __readEntity('d').numberMap.x];
            }}"#, key = bp_key);
            ctx.with(|ctx| {
                let wrapped = format!("try {{ {} }} catch (e) {{ globalThis.__lastErr = String(e && e.message || e); }}", script);
                ctx.eval::<(), _>(wrapped.as_str()).unwrap();
                let msg: String = ctx.eval("globalThis.__lastErr || ''").unwrap();
                assert!(msg.is_empty(), "js: {}", msg);
            });
            let v: Vec<i64> = ctx.with(|ctx| ctx.eval("globalThis.__result").unwrap());
            (v[0], v[1])
        };
        // The default (4 passes): at the contact tick the glide resolves in
        // pass 1 and the (d,e) bump in pass 2 — d FREEZES at 70 (the
        // iteration-2 hold); e's later separation prunes the contact and d
        // resumes (final 100).
        let default = run_scene(&ctx, "4");
        assert_eq!(default, (70, 100), "the default cap resolves the glide and the bump in one tick");
        // maxPasses 1: only the glide resolves per tick — the (d,e) bump is
        // deferred a tick; d steps one further (80 at iteration 2, the
        // frozen hold of the default scene) before the contact resolves and
        // d resumes.
        let knobbed = run_scene(&ctx, "1");
        assert_eq!(knobbed, (80, 120), "maxPasses 1 defers the bump by a tick");
    }

    #[test]
    fn collision_area_query_ops_read_from_the_view() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            host.setEntity({id: host.string.of('grid'), entityListMap: {members: []}, numberMap: {x: 0, y: 0}});
            host.setEntity({id: host.string.of('mover'), numberMap: {x: 100, y: 100}});
            host.setEntity({id: host.string.of('rock-a'), numberMap: {x: 140, y: 100}});
            host.setEntity({id: host.string.of('rock-b'), numberMap: {x: 140, y: 140}});
            globalThis.foot = globalThis.__areaFactory.create().fromRectangle(32, 32);
            globalThis.world = __collisionBlueprintFactory.create().collision({
                key: 'w1',
                entities: { or: [
                    { filters: [(e) => e.id.isContainingExactly(host.string.of('grid'))] },
                    { filters: [(e) => e.id.isContainingExactly(host.string.of('mover'))] },
                    { filters: [(e) => e.id.isContainingExactly(host.string.of('rock-a'))] },
                    { filters: [(e) => e.id.isContainingExactly(host.string.of('rock-b'))] },
                ] },
                getArea: () => [globalThis.foot],
                isStatic: () => host.condition.of(false),
            });
            var v = __entityProxy('mover').withReadOnlyExtensions([globalThis.world]).extensions.w1;
            // A 60x60 query centred at the mover (100,100): world 70..130 x
            // 70..130 — rock-a (124..156 x 84..116) AND rock-b (124..156 x
            // 124..156) overlap it.
            var q = globalThis.__areaFactory.create().fromBoundingPoints([[-30, -30], [30, -30], [30, 30], [-30, 30]]);
            // The FAST query: strict-interior overlap with ANY registered
            // area of ANY participant (the mover's own footprint excluded).
            globalThis.__anyHit = globalThis.__condToBool(v.overlapsAny(q));
            // The condition shape: ifTrue/or branches.
            globalThis.__anyBranch = v.overlapsAny(q).ifTrue(function () { return 'yes'; })
                .or(function () { return 'no'; });
            // TOUCHING is NOT overlap: the query's east edge exactly on
            // rock-a's west face (x = 124) — world 70..124 x 70..130.
            var qTouch = globalThis.__areaFactory.create().fromBoundingPoints([[-30, -30], [24, -30], [24, 30], [-30, 30]]);
            globalThis.__touchHit = globalThis.__condToBool(v.overlapsAny(qTouch));
            // The FIRST overlap: rock-a (sorted participant id, before
            // rock-b); the intersection (124..130 x 84..116) world =
            // (24,-16)..(30,16) mover-local (centre-anchored, the live x/y
            // subtracted).
            var firstPts = null;
            var firstSize = null;
            v.overlapArea(q).ifPresent(function (a) {
                firstPts = JSON.stringify(a.__points.slice().sort(function (x, y) {
                    return (x[0] - y[0]) || (x[1] - y[1]);
                }));
                firstSize = JSON.stringify(a.getSize());
            });
            globalThis.__first = firstPts;
            globalThis.__firstSize = firstSize;
            // The id list (decision 11): the 60x60 query overlaps rock-a AND
            // rock-b — the deduped, id-ascending list (the mover's own
            // footprint excluded).
            var entOut = [];
            v.overlappingEntities(q).forEach(function (m) { entOut.push(String(m)); });
            globalThis.__entitiesInArea = JSON.stringify(entOut);
            // Free: none (isPresent false) — the query at world -80..-50 is
            // clear of the grid's (-16..16) area, the mover's own (excluded)
            // and both rocks.
            var qFree = globalThis.__areaFactory.create().fromBoundingPoints([[-180, -180], [-150, -180], [-150, -150], [-180, -150]]);
            globalThis.__freeEmpty = !globalThis.__condToBool(v.overlapArea(qFree).isPresent());
            // The query follows the LIVE x/y: move the mover to (200,100) —
            // the query world shifts +100 and rock-a (124..156) is clear.
            host.setEntity({id: host.string.of('mover'), numberMap: {x: 200, y: 100}});
            var v2 = __entityProxy('mover').withReadOnlyExtensions([globalThis.world]).extensions.w1;
            globalThis.__movedHit = globalThis.__condToBool(v2.overlapsAny(q));
        "#)).unwrap();
        let any_hit: bool = ctx.with(|ctx| ctx.eval("globalThis.__anyHit").unwrap());
        let any_branch: String = ctx.with(|ctx| ctx.eval("globalThis.__anyBranch").unwrap());
        let touch_hit: bool = ctx.with(|ctx| ctx.eval("globalThis.__touchHit").unwrap());
        let first: String = ctx.with(|ctx| ctx.eval("globalThis.__first").unwrap());
        let first_size: String = ctx.with(|ctx| ctx.eval("globalThis.__firstSize").unwrap());
        let entities_in_area: String = ctx.with(|ctx| ctx.eval("globalThis.__entitiesInArea").unwrap());
        let free_empty: bool = ctx.with(|ctx| ctx.eval("globalThis.__freeEmpty").unwrap());
        let moved_hit: bool = ctx.with(|ctx| ctx.eval("globalThis.__movedHit").unwrap());
        assert!(any_hit);
        assert_eq!(any_branch, "yes");
        // Touching (edge-on-edge) is NOT overlap.
        assert!(!touch_hit);
        // The exact intersection vertices (sorted) + the local-frame size.
        assert_eq!(first, "[[24,-16],[24,16],[30,-16],[30,16]]");
        assert_eq!(first_size, "{\"width\":6,\"height\":32}");
        // The id list (decision 11): rock-a + rock-b, sorted + deduped.
        assert_eq!(entities_in_area, "[\"rock-a\",\"rock-b\"]");
        // Free: none.
        assert!(free_empty);
        // The query translated by the live x/y.
        assert!(!moved_hit);
    }
}
