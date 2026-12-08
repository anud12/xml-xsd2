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
            if (view.extensions.position.set || view.extensions.position.add || view.extensions.position.requestAdd) throw Error('ro');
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
            ops.set({x:host.number.of(7), y:{value:8}});
            if (ops.get().x.value !== 7 || seenX !== 7 || seenY !== 8) throw Error('set');
            ops.add({x:{_raw:2}, y:host.number.of(-3)});
            if (ops.get().x.value !== 9 || ops.get().y.value !== 5 || seenX !== 9 || seenY !== 5) throw Error('add');
            host.setEntity({id:host.string.of('ext')});
            if (ops.get().x.value !== 9) throw Error('replacement');
            let silent = __vector2BlueprintFactory.create().vector2({key:'silent',initial:{x:0,y:0}});
            let fractional = mut.withEffectExtensions({}, [silent]).extensions.silent;
            fractional.add({x:1.5,y:0});
            if (fractional.get().x.value !== 1) throw Error('truncation');
            fractional.set({x:0,y:0});
            fractional.add({x:-1.5,y:0});
            if (fractional.get().x.value !== -1) throw Error('negative truncation');
            fractional.set({x:4.9,y:-4.9});
            if (fractional.get().x.value !== 4 || fractional.get().y.value !== -4) throw Error('set truncation');
            fractional.set({x:0,y:0});
            if (fractional.distanceTo({x:{_raw:1.9},y:{value:0}}).value !== 1) throw Error('fractional distance point');
            if (fractional.distanceTo({x:3,y:4}).value !== 5) throw Error('plain number distance');
            if (fractional.distanceTo({x:1.9,y:0}).value !== 1) throw Error('plain fractional distance');
            fractional.set({x:1,y:1});
            if (fractional.length().value !== 1 || fractional.distanceTo({x:{_raw:0},y:{value:0}}).value !== 1) throw Error('length/distance truncation');
            fractional.set({x:3,y:4});
            if (fractional.length().value !== 5 || fractional.distanceTo({x:host.number.of(0),y:host.number.of(0)}).value !== 5) throw Error('length/distance 3 4');
            if (fractional.distanceTo({x:{_raw:1.9},y:{value:0}}).value !== 4) throw Error('fractional distance from 3 4');
            for (let p of [undefined, null, {}, {x:{_raw:0}}, {y:{value:0}},
                           {x:null,y:{value:0}}, {x:{},y:{value:0}}, {x:{value:'0'},y:{value:0}},
                           {x:{_raw:Infinity},y:{value:0}}, {x:{_raw:0},y:{value:NaN}}, {x:{_raw:1e20},y:{value:0}},
                           {x:Infinity,y:0}, {x:1e20,y:0}]) {
                try { fractional.distanceTo(p); throw Error('missing finite validation'); }
                catch(e) { if (e.message !== 'runtime.extensions: vector2 value must be finite numbers') throw e; }
            }
            for (let op of ['add', 'set']) {
                try { fractional[op]({x:1e20,y:0}); throw Error('missing validation'); }
                catch(e) { if (e.message !== 'runtime.extensions: vector2 value must be finite numbers') throw e; }
            }
            try { fractional.add({x:Infinity,y:0}); throw Error('missing validation'); } catch(e) { if (e.message !== 'runtime.extensions: vector2 value must be finite numbers') throw e; }
            mut.withEffectExtensions({}, [silent]).extensions.silent.set({x:1,y:2});
            if (Object.keys(__readEntity('ext').numberMap).length) throw Error('unexpected publish');
            let failing = __vector2BlueprintFactory.create().vector2({key:'failing',initial:{x:0,y:0},state:{x:()=>{throw Error('callback');},y:()=>{throw Error('unexpected');}}});
            try { mut.withEffectExtensions({}, [failing]).extensions.failing.set({x:4,y:5}); throw Error('missing failure'); }
            catch(e) { if (e.message !== 'callback') throw e; }
            if (mut.withReadOnlyExtensions([failing]).extensions.failing.get().y.value !== 5) throw Error('write before callback');
        "#)).unwrap();
        assert_eq!(entity_map().lock().unwrap()["ext"].vector2_get("module", "position", (0, 0)), (9, 5));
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
