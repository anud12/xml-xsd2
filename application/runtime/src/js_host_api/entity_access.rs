use crate::state::{entity_map, entities_inside_area, Entity};
use rquickjs::{function::Func, Context};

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
