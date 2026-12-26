use crate::state::{
    area::{self, Poly},
    collision::{
        self, occupancy_candidates, rasterize_blocked, world_union, with_table, AREA_PREFIX,
        Mover,
    },
    entity_map, entities_inside_area, set_entity_area, Entity, EntityMap,
};
use crate::js_executor::active_plans::{isqrt, Q16};
use crate::js_executor::pathfind::{a_star, polyline_arc_q16, WorldGrid};
use rquickjs::{function::Func, Context};
use std::collections::HashMap;

/// Position along a resolved polyline at `progress` Q16 arc units. Each axis
/// offsets from the segment start by trunc(delta * t / (seg_len * Q16)) — the
/// same remainder-pooling rates `advance_move_step` releases — so landings on
/// every waypoint (and on the final target) are exact.
fn position_at(polyline: &[(i64, i64)], progress: i64) -> (i64, i64) {
    match polyline.len() {
        0 => (0, 0),
        1 => polyline[0],
        _ => {
            let mut cum = 0i64;
            for i in 0..polyline.len() - 1 {
                let (dx, dy) = (polyline[i + 1].0 - polyline[i].0, polyline[i + 1].1 - polyline[i].1);
                let len = isqrt(dx * dx + dy * dy).wrapping_mul(Q16);
                if progress <= cum.wrapping_add(len) || i + 2 == polyline.len() {
                    let t = (progress - cum).max(0).min(len);
                    let ax = if len > 0 { ((dx as i128 * t as i128) / (len as i128)) as i64 } else { 0 };
                    let ay = if len > 0 { ((dy as i128 * t as i128) / (len as i128)) as i64 } else { 0 };
                    return (polyline[i].0 + ax, polyline[i].1 + ay);
                }
                cum = cum.wrapping_add(len);
            }
            *polyline.last().unwrap()
        }
    }
}

/// The collision world snapshot handed over by the JS driver: the
/// `entities`-selected participant ids (evaluated per tick) and the mover's
/// isStatic encounter verdict for the static candidates.
struct WorldSnapshot {
    participants: Vec<String>,
    statics_block: bool,
}

/// Build the collision-world snapshot for one tick from the entity store:
/// every participant's live position, its reserved-name areas (world
/// translated), its walk direction (the route's next-step vector, zero when
/// frozen or idle) and its moving flag (goal or active route).
fn build_movers(entities: &EntityMap, key: &str, participants: &[String], verdicts: &HashMap<String, bool>) -> (Vec<Mover>, HashMap<String, (f64, f64)>) {
    let mut sorted: Vec<&str> = participants.iter().map(|s| s.as_str()).collect();
    sorted.sort();
    sorted.dedup();
    let mut movers: Vec<Mover> = Vec::new();
    let mut goals: HashMap<String, (f64, f64)> = HashMap::new();
    for pid in sorted {
        let Some(entity) = entities.get(pid) else { continue };
        let (px, py) = entity.position();
        let mut areas: Vec<Poly> = Vec::new();
        for (name, poly) in &entity.polygons {
            if name.starts_with(AREA_PREFIX) {
                if let Some(local) = area::make_area(poly) {
                    areas.extend(local.translated(px, py));
                }
            }
        }
        let half = match union_aabb(&areas) {
            Some(a) => ((a.max_x - a.min_x) / 2.0, (a.max_y - a.min_y) / 2.0),
            None => (0.0, 0.0),
        };
        let (vel, moving, goal, base) = match entity.route_get("module", key) {
            Some(route) => {
                let moving = route.goal.is_some() || route.has_route;
                let goal = route.goal
                    .map(|g| (g.0 as f64, g.1 as f64))
                    .unwrap_or((px, py));
                // The walk BASE is the route's arc position, not the store:
                // mid-glide the store carries the clamped slide (the rendered
                // cell) while the base keeps advancing (the demo's basePos).
                let base = if route.has_route && route.polyline.len() >= 2 {
                    let (bx, by) = position_at(&route.polyline, route.progress);
                    (bx as f64, by as f64)
                } else {
                    (px, py)
                };
                let vel = if moving && route.has_route {
                    route_next_delta(route, base)
                } else {
                    (0.0, 0.0)
                };
                (vel, moving, goal, base)
            }
            None => ((0.0, 0.0), false, (px, py), (px, py)),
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

/// The route's next-step vector (the walk direction for contact face picks):
/// the delta from the live cell to the polyline waypoint the arc progress is
/// heading for. Zero-length or exhausted routes give the zero vector.
fn route_next_delta(route: &crate::state::RouteState, base: (f64, f64)) -> (f64, f64) {
    let poly = &route.polyline;
    if poly.len() < 2 {
        return (0.0, 0.0);
    }
    let (bx, by) = (base.0.round() as i64, base.1.round() as i64);
    let mut cum = 0i64;
    for i in 0..poly.len() - 1 {
        let (dx, dy) = (poly[i + 1].0 - poly[i].0, poly[i + 1].1 - poly[i].1);
        let len = isqrt(dx * dx + dy * dy).wrapping_mul(Q16);
        if route.progress < cum.wrapping_add(len) || i + 2 == poly.len() {
            let next = poly[(i + 1).min(poly.len() - 1)];
            return ((next.0 - bx) as f64, (next.1 - by) as f64);
        }
        cum = cum.wrapping_add(len);
    }
    (0.0, 0.0)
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
            if let Ok(mut entity) = serde_json::from_str::<Entity>(&json) {
                let mut entities = entity_map().lock().unwrap();
                // Existing runtime extension state wins over replacement declarations.
                if let Some(previous) = entities.get(&entity.id) {
                    entity.vector2_extensions = previous.vector2_extensions.clone();
                    entity.pathfinding_routes = previous.pathfinding_routes.clone();
                }
                entity.normalize();
                entity.log_dangling(&entities);
                entities.insert(entity.id.clone(), entity);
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
        // `at_goal` compares the entity's written position against the goal.
        globals.set("__nativePathState", Func::from(|id: String, key: String| {
            let entities = entity_map().lock().unwrap();
            let (has_goal, goal, group, speed, speed_override, has_route, at_goal) = match entities.get(&id).and_then(|e| e.route_get("module", &key)) {
                Some(route) => {
                    let (cx, cy) = entities[&id].position();
                    let at_goal = route.goal == Some((cx.round() as i64, cy.round() as i64));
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
        // override). A target without `speed` leaves the route's per-tick
        // rate to the blueprint's required `speed` lambda. Same goal while a
        // route is active => pure no-op (no callback, no re-path). A changed
        // or new goal clears any resolved route so the next advance
        // re-resolves.
        globals.set("__nativePathSetGoal", Func::from(|id: String, key: String, group: String, x: f64, y: f64, speed: f64| {
            let (ix, iy) = (x as i64, y as i64);
            let (speed_q16, speed_override) = if speed.is_finite() {
                ((speed * Q16 as f64) as i64, true)
            } else {
                (0i64, false)
            };
            let mut entities = entity_map().lock().unwrap();
            let Some(entity) = entities.get_mut(&id) else {
                return serde_json::to_string(&serde_json::json!({"fired": "none"})).unwrap();
            };
            let route = entity.route_get_mut("module", &key);
            let mut fired = "none";
            let same = route.goal == Some((ix, iy));
            if !(same && route.has_route) {
                if !same {
                    route.goal = Some((ix, iy));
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
        // lazy A* resolve over the world areas + occupancy and one tick of
        // Q16-arc stepping. Returns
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
                .map(|r| (r.goal, r.has_route, r.polyline.clone(), r.progress));
            let Some((Some(goal), has_route, polyline, progress)) = snapshot else { return noop };
            let (cx, cy) = entities[&id].position();
            let (cx, cy) = (cx.round() as i64, cy.round() as i64);
            let Some(entity) = entities.get_mut(&id) else { return noop };

            // 3) render order: frozen hold (no base step); the just-released
            //    entity ALSO holds this tick (the resume steps on the next
            //    advance); later the catch-up resume and the re-resolved
            //    rejoin walk fall through to the base step. Mid-glide, the
            //    base step STILL pools the route progress (the glider's
            //    tangential motion keeps advancing) while the WRITTEN cell
            //    is the clamped slide.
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
                let hold = walker.as_ref().map(|w| w.hold).unwrap_or((cx as f64, cy as f64));
                let (hx, hy) = (hold.0.round() as i64, hold.1.round() as i64);
                let moved = (hx, hy) != (cx, cy);
                if moved {
                    let (x_key, y_key) = entity.position_keys();
                    let (x_key, y_key) = (x_key.to_owned(), y_key.to_owned());
                    entity.number_map.insert(x_key, hx as f64);
                    entity.number_map.insert(y_key, hy as f64);
                }
                return serde_json::to_string(&serde_json::json!({
                    "step": moved, "x": hx, "y": hy, "arrived": false, "goal_cleared": false,
                })).unwrap();
            }
            let slide_cell = walker.as_ref().and_then(|w| w.slide)
                .map(|s| (s.0.round() as i64, s.1.round() as i64));

            // 4) base stepping: A* over the world areas + occupancy blocked
            //    set, then one tick of Q16-arc stepping along the polyline.
            let mut cleared = false;
            let mut arrived = false;
            let mut step = false;
            let mut pos = (cx, cy);
            let mut progress = progress;

            if speed_q16 <= 0 {
                // "Try, then stop": no motion, the walk ends here.
                cleared = true;
            } else {
                // Occupancy: broad-phase region around start..goal, then the
                // narrow-phase overlap rasterization of the movers/statics
                // that join the blocked set for this encounter.
                let region_min = (cx.min(goal.0), cy.min(goal.1));
                let region_max = (cx.max(goal.0), cy.max(goal.1));
                let candidates = occupancy_candidates(&movers, &id);
                let blocked = rasterize_blocked(&candidates, region_min, region_max);
                let world_areas = world_union(&movers);
                let world = WorldGrid { areas: &world_areas, blocked: &blocked };

                // Rejoin: a slid-free glider re-resolves from its glided
                // position (the recorded rejoin leg consumes the cell).
                let rejoining = walker.as_ref().map_or(false, |w| w.rejoin.is_some());
                if rejoining {
                    progress = 0;
                }
                let polyline = if has_route && !rejoining {
                    polyline
                } else if (cx, cy) == goal {
                    // Standing on the goal with no route: the arrival
                    // transition already fired goal-empty; further advances
                    // are no-ops (fires happen on transitions only).
                    return noop;
                } else {
                    // Lazy resolve: A* from the current cell to the goal.
                    let route = a_star((cx, cy), goal, &world);
                    if route.is_empty() {
                        // Unreachable: noop-with-clear (documented in pathfind.rs).
                        cleared = true;
                        Vec::new()
                    } else {
                        route
                    }
                };
                if rejoining {
                    with_table(&table_key, |table| {
                        if let Some(w) = table.walkers.get_mut(&id) { w.rejoin = None; }
                    });
                }
                if !cleared {
                    // Step one tick: pool `speed` GTU of path into the Q16
                    // arc progress (sub-GTU residue carried per segment).
                    progress = progress.wrapping_add(speed_q16);
                    let total = polyline_arc_q16(&polyline);
                    pos = position_at(&polyline, progress);
                    arrived = progress >= total;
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
            // 5) the written cell: the clamped slide overrides the base
            //    position mid-glide; otherwise the stepped base position.
            let (wx, wy) = slide_cell.unwrap_or(pos);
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
                    Ok(value) => { entity.number_map.insert(key, value); }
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
    fn pathfinding_walks_exact_waypoint_landings() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        setup_pathfinding(&ctx);
        // Unobstructed goal (2,1) from (0,0): the route is the
        // diagonal-then-straight polyline (0,0)->(1,1)->(2,1). Each waypoint
        // is landed on EXACTLY (no drift), and the final target lands exactly.
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            let view = mut.withEffectExtensions({}, [bp]).extensions.route;
            view.setGoal({groupId: 'grid', x: 2, y: 1, speed: 1});
            view.advance();
            if (__readEntity('unit').numberMap.x !== 1 || __readEntity('unit').numberMap.y !== 1) throw Error('diag1');
            view.advance();
            if (__readEntity('unit').numberMap.x !== 2 || __readEntity('unit').numberMap.y !== 1) throw Error('final');
            let r = ro.withReadOnlyExtensions([bp]).extensions.route;
            if (globalThis.__condToBool(r.arrived()) !== true) throw Error('arrived');
        "#)).unwrap();
        assert_eq!(unit_pos(&ctx), (2.0, 1.0));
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

    /// The release-tick pin: when the cause contact prunes, the bump victim
    /// renders the frozen HOLD on the release tick (no base step) and resumes
    /// stepping on the NEXT advance — no one-tick-early resume.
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
            host.setEntity({id: host.string.of('blocker'), numberMap: {x: 3, y: 0}});
            globalThis.board = globalThis.__areaFactory.create().fromRectangle(14, 14);
            // The unit's 1.4-wide footprint reaches the blocker's cell edge at
            // (2, 0); the blocker's 0.9-wide strip blocks only its own cell
            // (the goal overrides it), keeping the route straight.
            globalThis.unitArea = globalThis.__areaFactory.create().fromRectangle(1.4, 1.4);
            globalThis.blockerArea = globalThis.__areaFactory.create().fromRectangle(0.9, 1.4);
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
              speed: () => host.number.of(1),
              // The shared config never blocks; the blocker's own stamped
              // config joins the encounter (the rockAnchor pattern).
              collision: { getArea: areaOf, isStatic: () => host.condition.of(false) },
            });
            globalThis.blockerBp = __pathfindingBlueprintFactory.create().pathfinding({
              key: 'blk', initial: {x: 3, y: 0},
              entities: { filters: [] },
              speed: () => host.number.of(1),
              collision: { getArea: () => [globalThis.blockerArea], isStatic: () => host.condition.of(true) },
            });
            globalThis.mut = __entityProxy('unit', true);
        "#)).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(r#" {
            // The blocker joins the encounter under its OWN isStatic verdict.
            __entityProxy('blocker').withReadOnlyExtensions([blockerBp]);
            let view = mut.withEffectExtensions({}, [bp]).extensions.route;
            view.setGoal({groupId: 'grid', x: 3, y: 0, speed: 1});
            view.advance();
            if (__readEntity('unit').numberMap.x !== 1) throw Error('step1 ' + __readEntity('unit').numberMap.x);
            view.advance();
            if (__readEntity('unit').numberMap.x !== 2) throw Error('step2 ' + __readEntity('unit').numberMap.x);
            // The bump: the unit (the closer) freezes at the contact — the
            // hold cell (2, 0) — and never steps into the blocker.
            view.advance();
            if (__readEntity('unit').numberMap.x !== 2) throw Error('frozen ' + __readEntity('unit').numberMap.x);
            // The blocker leaves: the cause contact prunes and the unit is
            // released. THE RELEASE TICK renders the hold — no step — and the
            // resume starts on the NEXT advance.
            globalThis.__writeEntityField('blocker', 'numberMap', 'x', 8);
            view.advance();
            if (__readEntity('unit').numberMap.x !== 2) throw Error('release tick stepped ' + __readEntity('unit').numberMap.x);
            view.advance();
            if (__readEntity('unit').numberMap.x !== 3) throw Error('resume ' + __readEntity('unit').numberMap.x);
            let r = __entityProxy('unit').withReadOnlyExtensions([bp]).extensions.route;
            if (globalThis.__condToBool(r.arrived()) !== true) throw Error('arrived');
        }"#)).unwrap();
        assert_eq!(unit_pos(&ctx), (3.0, 0.0));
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
}
