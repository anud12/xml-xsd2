use crate::state::{entity_map, entities_inside_area, Entity, EntityMap};
use crate::js_executor::pathfind::{a_star, polyline_arc_q16, GridBounds};
use crate::js_executor::active_plans::{isqrt, Q16};
use rquickjs::{function::Func, Context};

/// The group's `sizeX`/`sizeY` as inclusive per-axis maximum cells (the
/// `active_plans.rs` bounds pattern). An unknown group or a missing size
/// leaves that axis unbounded.
fn grid_bounds(entities: &EntityMap, group: &str) -> GridBounds {
    let group = entities.get(group).filter(|g| g.entity_list_map.is_some());
    GridBounds {
        max_x: group.and_then(|g| g.number("sizeX")).map(|v| v.round() as i64),
        max_y: group.and_then(|g| g.number("sizeY")).map(|v| v.round() as i64),
    }
}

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

pub fn install(ctx: &Context) -> rquickjs::Result<()> {
    ctx.with(|ctx| {
        let globals = ctx.globals();
        globals.set("__nativeEntityRead", Func::from(|id: String| {
            serde_json::to_string(&entity_map().lock().unwrap().get(&id)).unwrap()
        }))?;
        globals.set("__queueExtensionEffect", Func::from(|| {
            crate::state::pending_effects().lock().unwrap().push("\u{0}extension-vector2".to_owned());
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
                "add" => entity.vector2_add("module", &key, (ix, iy), (x, y)),
                _ => entity.vector2_get("module", &key, (ix, iy)),
            };
            serde_json::to_string(&next).unwrap_or_else(|_| "null".to_owned())
        }))?;
        // Pathfinding extension bridge (module token "module", like vector2).
        // Read: presence-as-presence — `has_goal` is the persisted intent;
        // `at_goal` compares the entity's written position against the goal.
        globals.set("__nativePathState", Func::from(|id: String, key: String| {
            let entities = entity_map().lock().unwrap();
            let (has_goal, goal, group, speed, has_route, at_goal) = match entities.get(&id).and_then(|e| e.route_get("module", &key)) {
                Some(route) => {
                    let (cx, cy) = entities[&id].position();
                    let at_goal = route.goal == Some((cx.round() as i64, cy.round() as i64));
                    (route.goal.is_some(), route.goal, route.group.clone(), route.speed, route.has_route, at_goal)
                }
                None => (false, None, String::new(), 0i64, false, false),
            };
            serde_json::to_string(&serde_json::json!({
                "has_goal": has_goal, "goal": goal, "group": group, "speed": speed,
                "has_route": has_route, "at_goal": at_goal,
            })).unwrap()
        }))?;
        // Set the goal (and route-local group/speed). Same goal while a route
        // is active => pure no-op (no callback, no re-path). A changed or new
        // goal clears any resolved route so the next advance re-resolves.
        globals.set("__nativePathSetGoal", Func::from(|id: String, key: String, group: String, x: f64, y: f64, speed: f64| {
            let (ix, iy) = (x as i64, y as i64);
            let speed_q16 = (speed * Q16 as f64) as i64;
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
                route.has_route = false;
                route.polyline.clear();
                route.progress = 0;
            }
            serde_json::to_string(&serde_json::json!({
                "fired": fired, "goal": route.goal, "group": route.group, "speed": route.speed,
            })).unwrap()
        }))?;
        // Clear goal + route; `fired` reports whether a goal-empty transition
        // occurred (clearing an absent goal fires nothing).
        globals.set("__nativePathClearGoal", Func::from(|id: String, key: String| {
            let mut entities = entity_map().lock().unwrap();
            let mut fired = false;
            if let Some(entity) = entities.get_mut(&id) {
                if let Some(route) = entity.pathfinding_routes.get_mut("module")
                    .and_then(|values| values.get_mut(&key))
                {
                    fired = route.goal.is_some();
                    route.goal = None;
                    route.has_route = false;
                    route.polyline.clear();
                    route.progress = 0;
                }
                entity.route_release_if_idle("module", &key);
            }
            serde_json::to_string(&serde_json::json!({"fired": fired})).unwrap()
        }))?;
        // One state-machine transition (advance): lazy A* resolve when the
        // goal has no route, then one tick of Q16-arc stepping. `blocked` is
        // the per-request static-obstacle list (JSON [[x,y],...]). Returns
        // {step, x, y, arrived, goal_cleared}. speed <= 0 is "try, then stop"
        // (clears without moving); an unreachable goal is noop-with-clear.
        globals.set("__nativePathAdvance", Func::from(|id: String, key: String, blocked: String| {
            let blocked: Vec<(i64, i64)> = serde_json::from_str(&blocked).unwrap_or_default();
            let mut entities = entity_map().lock().unwrap();
            let noop = serde_json::to_string(&serde_json::json!({
                "step": false, "arrived": false, "goal_cleared": false,
            })).unwrap();
            // Snapshot the route inputs first (immutable borrows end here),
            // then mutate in discrete phases — the walker interleaves route
            // state, the published position map and the group bounds.
            let snapshot = entities.get(&id)
                .and_then(|e| e.route_get("module", &key))
                .map(|r| (r.goal, r.speed, r.has_route, r.group.clone(), r.polyline.clone(), r.progress));
            let Some((Some(goal), speed, has_route, group, polyline, mut progress)) = snapshot else { return noop };
            let (cx, cy) = entities[&id].position();
            let (cx, cy) = (cx.round() as i64, cy.round() as i64);
            let bounds = grid_bounds(&entities, &group);
            let Some(entity) = entities.get_mut(&id) else { return noop };

            let mut cleared = false;
            let mut arrived = false;
            let mut step = false;
            let mut pos = (cx, cy);

            if speed <= 0 {
                // "Try, then stop": no motion, the walk ends here.
                cleared = true;
            } else {
                let polyline = if has_route {
                    polyline
                } else if (cx, cy) == goal {
                    // Standing on the goal with no route: the arrival
                    // transition already fired goal-empty; further advances
                    // are no-ops (fires happen on transitions only).
                    return noop;
                } else {
                    // Lazy resolve: A* from the current cell to the goal.
                    let route = a_star((cx, cy), goal, &bounds, &blocked);
                    if route.is_empty() {
                        // Unreachable: noop-with-clear (documented in pathfind.rs).
                        cleared = true;
                        Vec::new()
                    } else {
                        route
                    }
                };
                if !cleared {
                    // Step one tick: pool `speed` GTU of path into the Q16
                    // arc progress (sub-GTU residue carried per segment).
                    progress = progress.wrapping_add(speed);
                    let total = polyline_arc_q16(&polyline);
                    pos = position_at(&polyline, progress);
                    arrived = progress >= total;
                    if pos != (cx, cy) {
                        let (x_key, y_key) = entity.position_keys();
                        let (x_key, y_key) = (x_key.to_owned(), y_key.to_owned());
                        entity.number_map.insert(x_key, pos.0 as f64);
                        entity.number_map.insert(y_key, pos.1 as f64);
                        step = true;
                    }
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
            if cleared {
                let route = entity.route_get_mut("module", &key);
                route.goal = None;
                route.has_route = false;
                route.polyline.clear();
                route.progress = 0;
                entity.route_release_if_idle("module", &key);
            }
            serde_json::to_string(&serde_json::json!({
                "step": step, "x": pos.0, "y": pos.1, "arrived": arrived, "goal_cleared": cleared,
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
            if (view.extensions.position.set || view.extensions.position.add || view.extensions.position.requestAdd ||
                typeof view.extensions.position.angleBinaryMeasurement !== 'function' || typeof view.extensions.position.angleDegree !== 'function') throw Error('ro');
            if (view.extensions.position.angleBinaryMeasurement().value !== 9672 || view.extensions.position.angleDegree().value !== 53) throw Error('initial angle');
            if (ro.withEffectExtensions({}, [bp]).extensions.position.set) throw Error('ro effect');
            let action = mut.withActionExtensions({}, [bp]).extensions.position;
            if (action.set || action.add) throw Error('action');
            try { action.requestAdd({}); throw Error('missing validation'); } catch(e) { if (e.message !== 'runtime.extensions: vector2 value must be finite numbers') throw e; }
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
          if (!action.requestAdd || v.requestAdd || v.add || v.set || !v.setCoordinates || !v.setAngleBinaryMeasurement || !v.setAngleDegrees) throw Error('effect capability');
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
    /// plus a unit at (0,0) with recording state callbacks. Returns after the
    /// setup eval; each test drives the extension ops through further evals.
    pub(super) fn setup_pathfinding(ctx: &rquickjs::Context) {
        crate::state::clear_state();
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            host.setEntity({id: host.string.of('grid'), entityListMap: {members: []}, numberMap: {sizeX: 10, sizeY: 10}});
            host.setEntity({id: host.string.of('unit'), numberMap: {x: 0, y: 0}});
            globalThis.goalEvents = [];
            globalThis.posEvents = [];
            globalThis.bp = __pathfindingBlueprintFactory.create().pathfinding({
              key: 'route', initial: {x: 0, y: 0},
              state: {
                x: (e, n) => posEvents.push(['x', n.value]),
                y: (e, n) => posEvents.push(['y', n.value]),
                goal: (e, g) => goalEvents.push(g.isPresent().value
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
            if (r.goal().isPresent().value !== false) throw Error('goal absent');
            if (r.active().isPresent().value !== false) throw Error('active absent');
            if (r.arrived().value !== false) throw Error('not arrived');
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
            if (r.goal().isPresent().value !== true) throw Error('goal present');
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
            if (r.active().isPresent().value !== false) throw Error('active after arrival');
            if (r.arrived().value !== true) throw Error('arrived after arrival');
            if (r.goal().isPresent().value !== true) throw Error('goal retained after arrival');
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
            if (r.arrived().value !== true) throw Error('arrived');
        "#)).unwrap();
        assert_eq!(unit_pos(&ctx), (5.0, 0.0));
    }

    #[test]
    fn pathfinding_detours_around_blocked_cells_with_exact_corner_landings() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        setup_pathfinding(&ctx);
        // Goal (2,1) with (1,1) blocked: the route becomes the L
        // (0,0)->(1,0)->(2,0)->(2,1). Each intermediate waypoint is landed on
        // EXACTLY (no corner drift), and the final target lands exactly.
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            let view = mut.withEffectExtensions({}, [bp]).extensions.route;
            view.setGoal({groupId: 'grid', x: 2, y: 1, speed: 1});
            view.advance([[1, 1]]);
            if (__readEntity('unit').numberMap.x !== 1 || __readEntity('unit').numberMap.y !== 0) throw Error('corner1');
            view.advance([[1, 1]]);
            if (__readEntity('unit').numberMap.x !== 2 || __readEntity('unit').numberMap.y !== 0) throw Error('corner2');
            view.advance([[1, 1]]);
            if (__readEntity('unit').numberMap.x !== 2 || __readEntity('unit').numberMap.y !== 1) throw Error('final');
            let r = ro.withReadOnlyExtensions([bp]).extensions.route;
            if (r.arrived().value !== true) throw Error('arrived');
            // Blocked-cell validation rejects non-finite entries.
            try { view.advance([{x: 1.5, y: 'a'}]); throw Error('missing validation'); }
            catch (e) { if (e.message !== 'runtime.extensions: pathfinding blocked cells must be finite numbers') throw e; }
        "#)).unwrap();
        assert_eq!(unit_pos(&ctx), (2.0, 1.0));
    }

    #[test]
    fn pathfinding_unreachable_goal_clears_without_moving() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        install(&ctx).unwrap();
        setup_pathfinding(&ctx);
        // A full wall at x=5 (bounds are inclusive 0..10) makes (6,0)
        // unreachable: advance is noop-with-clear — goal and route cleared,
        // goal-empty fires, the unit never moves.
        let wall: Vec<(i64, i64)> = (0..=10).map(|y| (5i64, y)).collect();
        let wall_json = serde_json::to_string(&wall).unwrap();
        // The JS op takes the blocked list per call; JSON [[x,y],...] is
        // accepted as well as the {x,y} form.
        ctx.with(|ctx| ctx.eval::<(), _>(format!(
            r#"
            let view = mut.withEffectExtensions({{}}, [bp]).extensions.route;
            view.setGoal({{groupId: 'grid', x: 6, y: 0, speed: 1}});
            if (goalEvents.length !== 1) throw Error('set fire');
            view.advance({blocked_placeholder});
            if (goalEvents.length !== 2 || goalEvents[1] !== 'empty') throw Error('unreachable empty fire');
            if (posEvents.length !== 0) throw Error('moved');
            let r = ro.withReadOnlyExtensions([bp]).extensions.route;
            if (r.goal().isPresent().value !== false) throw Error('goal cleared');
            if (r.active().isPresent().value !== false) throw Error('not active');
            if (r.arrived().value !== false) throw Error('not arrived');
            if (__readEntity('unit').numberMap.x !== 0) throw Error('moved x');
            "#,
            blocked_placeholder = wall_json))
        ).unwrap();
        assert_eq!(unit_pos(&ctx), (0.0, 0.0));
        assert!(entity_map().lock().unwrap()["unit"].pathfinding_routes.is_empty(),
            "unreachable-clear releases the idle route store");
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
            if (r.goal().isPresent().value !== false) throw Error('goal cleared');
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
            if (r.arrived().value !== true) throw Error('arrived');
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
