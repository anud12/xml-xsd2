/// The stringBlueprint factory as a UMD script. When eval'd by the runtime it
/// registers `globalThis.__stringBlueprintFactory`, which the hostApi builders
/// use to install `runtime.stringBlueprint`. The JS source is the single source
/// of truth (also required directly by the Node unit tests).
pub fn host_api_script_string_blueprint() -> &'static str {
    include_str!("stringBlueprint.js")
}

/// The numberBlueprint factory as a UMD script. When eval'd by the runtime it
/// registers `globalThis.__numberBlueprintFactory`, which the hostApi builders
/// use to install `runtime.numberBlueprint`.
pub fn host_api_script_number_blueprint() -> &'static str {
    include_str!("numberBlueprint.js")
}

/// The vector2 extension blueprint factory as a UMD script.
pub fn host_api_script_vector2_blueprint() -> &'static str {
    include_str!("vector2Blueprint.js")
}

/// The pathfinding extension blueprint factory as a UMD script. When eval'd
/// by the runtime it registers `globalThis.__pathfindingBlueprintFactory`,
/// which the hostApi builders merge into `runtime.extensions`.
pub fn host_api_script_pathfinding_blueprint() -> &'static str {
    include_str!("pathfindingBlueprint.js")
}

/// The collision extension blueprint factory as a UMD script. When eval'd
/// by the runtime it registers `globalThis.__collisionBlueprintFactory`,
/// which the hostApi builders merge into `runtime.extensions` (the world the
/// pathfinding family CONSUMES by reference — plans/collision-extension-spec).
pub fn host_api_script_collision_blueprint() -> &'static str {
    include_str!("collisionBlueprint.js")
}

/// The entityBlueprint factory as a UMD script. When eval'd by the runtime it
/// registers `globalThis.__entityBlueprintFactory`, which the hostApi builders
/// use to install `runtime.entityBlueprint`.
pub fn host_api_script_entity_blueprint() -> &'static str {
    include_str!("entityBlueprint.js")
}

/// The area factory as a UMD script. When eval'd by the runtime it registers
/// `globalThis.__areaFactory`, which the hostApi builders use to install
/// `runtime.area` (the collision-area primitive: fromBoundingPoints /
/// fromRectangle).
pub fn host_api_script_area() -> &'static str {
    include_str!("areaBlueprint.js")
}

/// The list factory as a UMD script. When eval'd by the runtime it registers
/// `globalThis.__listFactory`, which the hostApi builders use to install
/// `runtime.list` (the literal-list constructor behind
/// ListReadOnlyExpressionApi.of).
pub fn host_api_script_list() -> &'static str {
    include_str!("listFactory.js")
}

#[cfg(test)]
mod vector2_tests {
    use super::*;

    #[test]
    fn validates_blueprints_and_module_and_list_duplicates() {
        let rt = rquickjs::Runtime::new().unwrap();
        let ctx = rquickjs::Context::full(&rt).unwrap();
        ctx.with(|c| {
            c.eval::<(), _>(host_api_script_vector2_blueprint()).unwrap();
            c.eval::<(), _>(r#"
              function check(ok, message) { if (!ok) throw new Error(message); }
              function error(fn, expected) {
                try { fn(); } catch (e) { check(e.message === expected, e.message); return; }
                throw new Error('expected ' + expected);
              }
              var a = __vector2BlueprintFactory.create();
              var b = __vector2BlueprintFactory.create();
              var keyError = 'runtime.extensions: vector2 requires a non-empty string key';
              [undefined, {}, {key:''}, {key:42}].forEach(function(c) { error(function(){a.vector2(c);}, keyError); });
              var initialError = 'runtime.extensions: vector2 "p" initial must be { x, y } finite numbers';
              [undefined, {}, {x:1,y:Infinity}, {x:NaN,y:1}, {x:1e20,y:1}, {x:'1',y:1}].forEach(function(v) {
                error(function(){a.vector2({key:'p', initial:v});}, initialError);
              });
              var x = function() {}, y = function() {};
              var initial = {x:{_raw:3},y:{value:4}};
              var bp = a.vector2({key:'p', initial:initial, state:{x:x,y:y}});
              check(bp.key === 'p' && bp.initial === initial && bp.__initial.x === 3 && bp.__initial.y === 4 && bp.state.x === x && bp.state.y === y, 'shape');
              var plain = {x:2.9,y:-3.9};
              var plainBp = a.vector2({key:'plain', initial:plain});
              check(plainBp.initial === plain && plainBp.__initial.x === 2 && plainBp.__initial.y === -3, 'plain shape');
              var duplicate = 'runtime.extensions: duplicate vector2 key "p"';
              error(function(){a.vector2({key:'p', initial:{x:1,y:2}});}, duplicate);
              var other = b.vector2({key:'p', initial:{x:1,y:2}});
              error(function(){__vector2BlueprintFactory.validateList([bp, other]);}, duplicate);
              check(__vector2BlueprintFactory.validateList([bp]) [0] === bp, 'list');
            "#).unwrap();
        });
    }

    #[test]
    fn collision_factory_validates_keys_and_surfaces() {
        let rt = rquickjs::Runtime::new().unwrap();
        let ctx = rquickjs::Context::full(&rt).unwrap();
        ctx.with(|c| {
            c.eval::<(), _>(host_api_script_collision_blueprint()).unwrap();
            c.eval::<(), _>(r#"
              function check(ok, message) { if (!ok) throw new Error(message); }
              function error(fn, expected) {
                try { fn(); } catch (e) { check(e.message === expected, e.message); return; }
                throw new Error('expected ' + expected);
              }
              var a = __collisionBlueprintFactory.create();
              var keyError = 'runtime.extensions: collision requires a non-empty string key';
              [undefined, {}, {key:''}, {key:42}].forEach(function(c) { error(function(){a.collision(c);}, keyError); });
              var entities = { filters: [] };
              var getArea = function() {};
              var entitiesError = 'runtime.extensions: collision "w" requires an entities filter expression';
              [undefined, null, 'grid', 5, [], {}, {filters:'x'}, {filters:[], and:[]}].forEach(function(v) {
                error(function(){a.collision({key:'w', entities:v, getArea:getArea});}, entitiesError);
              });
              var getAreaError = 'runtime.extensions: collision "w" requires a getArea lambda';
              [undefined, null, 1, 'x', {}].forEach(function(v) {
                error(function(){a.collision({key:'w', entities:entities, getArea:v});}, getAreaError);
              });
              error(function(){a.collision({key:'w', entities:entities, getArea:getArea, isStatic:'x'});},
                'runtime.extensions: collision "w" isStatic must be a function');
              error(function(){a.collision({key:'w', entities:entities, getArea:getArea, resolve:5});},
                'runtime.extensions: collision "w" resolve must be { maxPasses?, headOn? }');
              error(function(){a.collision({key:'w', entities:entities, getArea:getArea, resolve:{maxPasses:0}});},
                'runtime.extensions: collision "w" resolve.maxPasses must be an integer >= 1');
              error(function(){a.collision({key:'w', entities:entities, getArea:getArea, resolve:{maxPasses:1.5}});},
                'runtime.extensions: collision "w" resolve.maxPasses must be an integer >= 1');
              error(function(){a.collision({key:'w', entities:entities, getArea:getArea, resolve:{maxPasses:'x'}});},
                'runtime.extensions: collision "w" resolve.maxPasses must be an integer >= 1');
              error(function(){a.collision({key:'w', entities:entities, getArea:getArea, resolve:{headOn:'yield'}});},
                "runtime.extensions: collision \"w\" resolve.headOn must be 'hold'");
              // The full shape: required + optional members, family + instance stamps.
              var isStatic = function() {};
              var bp = a.collision({key:'w', entities:entities, getArea:getArea, isStatic:isStatic,
                resolve:{maxPasses:2, headOn:'hold'}});
              check(bp.key === 'w' && bp.entities === entities && bp.getArea === getArea && bp.isStatic === isStatic,
                    'shape');
              check(bp.__family === 'collision', 'family tag');
              check(typeof bp.__instance === 'string' && bp.__instance.length > 0, 'instance tag');
              check(bp.__maxPasses === 2, 'maxPasses knob');
              // The defaults: maxPasses 4; the other members absent.
              var bare = a.collision({key:'bare', entities:entities, getArea:getArea});
              check(bare.__maxPasses === 4 && bare.isStatic === undefined && bare.resolve === undefined, 'defaults');
              // A numeric expression maxPasses unwraps.
              var wrapped = a.collision({key:'wrapped', entities:entities, getArea:getArea, resolve:{maxPasses:{_raw:3}}});
              check(wrapped.__maxPasses === 3, 'expression unwrap');
              var duplicate = 'runtime.extensions: duplicate collision key "w"';
              error(function(){a.collision({key:'w', entities:entities, getArea:getArea});}, duplicate);
              // Separate factory instances have separate key scopes AND separate
              // instance discriminators (two declarations sharing a blueprint
              // share the table; two blueprints never do).
              var b = __collisionBlueprintFactory.create();
              var w2 = b.collision({key:'w', entities:entities, getArea:getArea});
              check(w2.key === 'w' && w2.__instance !== bp.__instance, 'instance scope');
            "#).unwrap();
        });
    }

    #[test]
    fn pathfinding_factory_requires_a_collision_extension() {
        let rt = rquickjs::Runtime::new().unwrap();
        let ctx = rquickjs::Context::full(&rt).unwrap();
        ctx.with(|c| {
            c.eval::<(), _>(host_api_script_pathfinding_blueprint()).unwrap();
            c.eval::<(), _>(host_api_script_collision_blueprint()).unwrap();
            c.eval::<(), _>(r#"
              function check(ok, message) { if (!ok) throw new Error(message); }
              function error(fn, expected) {
                try { fn(); } catch (e) { check(e.message === expected, e.message); return; }
                throw new Error('expected ' + expected);
              }
              var a = __pathfindingBlueprintFactory.create();
              // The shared collision world the pathfinding configs reference.
              globalThis.__colBp = __collisionBlueprintFactory.create().collision({
                key: 'world', entities: { filters: [] }, getArea: function () {}
              });
              var keyError = 'runtime.extensions: pathfinding requires a non-empty string key';
              var entities = { filters: [] };
              var speed = function () {};
              [undefined, {}, {key:''}, {key:42}].forEach(function(c) { error(function(){a.pathfinding(c);}, keyError); });
              var initialError = 'runtime.extensions: pathfinding "p" initial must be { x, y } finite numbers';
              [undefined, {}, {x:1,y:Infinity}, {x:NaN,y:1}, {x:1e20,y:1}, {x:'1',y:1}].forEach(function(v) {
                error(function(){a.pathfinding({key:'p', initial:v, speed:speed, collision:globalThis.__colBp});}, initialError);
              });
              // Required collision surface: the speed lambda + the world reference.
              var speedError = 'runtime.extensions: pathfinding "p" requires a speed lambda';
              [undefined, null, 1, 'fast', {}].forEach(function(v) {
                error(function(){a.pathfinding({key:'p', initial:{x:0,y:0}, speed:v, collision:globalThis.__colBp});}, speedError);
              });
              // The REQUIRED collision reference: a family-stamped collision
              // blueprint only (decision 1 — the inline { getArea, isStatic }
              // sugar is rejected).
              var collisionError = 'runtime.extensions: pathfinding "p" requires a collision extension (declare it with runtime.extensions.collision)';
              [undefined, null, 5, 'world', [], {getArea:function(){}, isStatic:function(){}},
               {__family:'collision'}, {__instance:'col1'}, {__family:'pathfinding', __instance:'pf1'},
               {__family:'collision', __instance:''}].forEach(function(v) {
                error(function(){a.pathfinding({key:'p', initial:{x:0,y:0}, speed:speed, collision:v});}, collisionError);
              });
              error(function(){a.pathfinding({key:'p', initial:{x:0,y:0}, speed:speed, state:{isMoving:5}, collision:globalThis.__colBp});},
                'runtime.extensions: pathfinding "p" state.isMoving must be a function');
              var x = function() {}, y = function() {}, goal = function() {}, isMoving = function() {};
              var initial = {x:{_raw:3},y:{value:4}};
              var bp = a.pathfinding({key:'p', initial:initial, speed:speed, collision:globalThis.__colBp, state:{x:x,y:y,goal:goal,isMoving:isMoving}});
              check(bp.key === 'p' && bp.initial === initial && bp.__initial.x === 3 && bp.__initial.y === 4 &&
                    bp.state.x === x && bp.state.y === y && bp.state.goal === goal && bp.state.isMoving === isMoving &&
                    bp.speed === speed && bp.collision === globalThis.__colBp, 'shape');
              // Decision 9: the config carries NO entities field — a declared
              // field is simply ignored (the participant set lives on the
              // collision world's `entities`).
              var declared = a.pathfinding({key:'declared', initial:{x:0,y:0}, entities:entities, speed:speed, collision:globalThis.__colBp});
              check(declared.entities === undefined, 'entities ignored (decision 9)');
              // Family discriminator + the per-instance route discriminator.
              check(bp.__family === 'pathfinding', 'family tag');
              check(typeof bp.__instance === 'string' && bp.__instance.length > 0, 'instance tag');
              var duplicate = 'runtime.extensions: duplicate pathfinding key "p"';
              error(function(){a.pathfinding({key:'p', initial:{x:1,y:2}, speed:speed, collision:globalThis.__colBp});}, duplicate);
              // Separate factory instances have separate key scopes (same as vector2).
              var b = __pathfindingBlueprintFactory.create();
              check(b.pathfinding({key:'p', initial:{x:1,y:2}, speed:speed, collision:globalThis.__colBp}).key === 'p', 'instance scope');
              check(b.pathfinding({key:'q', initial:{x:1,y:2}, speed:speed, collision:globalThis.__colBp}).__instance !== bp.__instance, 'instance discriminator');
              // Fractional initials truncate toward zero like vector2.
              var plain = a.pathfinding({key:'plain', initial:{x:2.9,y:-3.9}, speed:speed, collision:globalThis.__colBp});
              check(plain.__initial.x === 2 && plain.__initial.y === -3, 'truncation');
              // The state stays optional; the collision reference is required.
              var bare = a.pathfinding({key:'bare', initial:{x:0,y:0}, speed:speed, collision:globalThis.__colBp});
              check(bare.state === undefined, 'optional state');
              // TWO pathfinding declarations sharing ONE world keep the same
              // collision reference (decision 2: one shared contact table).
              var twin = a.pathfinding({key:'twin', initial:{x:0,y:0}, speed:speed, collision:globalThis.__colBp});
              check(twin.collision === globalThis.__colBp && twin.__instance !== bp.__instance, 'shared world');
            "#).unwrap();
        });
    }

    #[test]
    fn extraction_installs_extensions_and_reports_errors() {
        let dec = crate::js_executor::extract_from_source(r#"
          export default function(api) {
            var v = api.runtime.extensions.vector2;
            v({key:'position', initial:{x:1,y:2}});
            v({key:'position', initial:{x:1,y:2}});
          }
        "#).unwrap();
        assert!(dec.logs.iter().any(|s| s.contains("runtime.extensions: duplicate vector2 key \"position\"")), "{:?}", dec.logs);
    }
}
