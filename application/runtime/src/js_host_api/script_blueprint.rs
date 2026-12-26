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
    fn pathfinding_factory_validates_keys_initials_and_duplicates() {
        let rt = rquickjs::Runtime::new().unwrap();
        let ctx = rquickjs::Context::full(&rt).unwrap();
        ctx.with(|c| {
            c.eval::<(), _>(host_api_script_pathfinding_blueprint()).unwrap();
            c.eval::<(), _>(r#"
              function check(ok, message) { if (!ok) throw new Error(message); }
              function error(fn, expected) {
                try { fn(); } catch (e) { check(e.message === expected, e.message); return; }
                throw new Error('expected ' + expected);
              }
              var a = __pathfindingBlueprintFactory.create();
              var keyError = 'runtime.extensions: pathfinding requires a non-empty string key';
              var entities = { filters: [] };
              var speed = function () {};
              [undefined, {}, {key:''}, {key:42}].forEach(function(c) { error(function(){a.pathfinding(c);}, keyError); });
              var initialError = 'runtime.extensions: pathfinding "p" initial must be { x, y } finite numbers';
              [undefined, {}, {x:1,y:Infinity}, {x:NaN,y:1}, {x:1e20,y:1}, {x:'1',y:1}].forEach(function(v) {
                error(function(){a.pathfinding({key:'p', initial:v, entities:entities, speed:speed});}, initialError);
              });
              // Required collision surface: the entities filter + the speed lambda.
              var entitiesError = 'runtime.extensions: pathfinding "p" requires an entities filter expression';
              [undefined, null, 'grid', 5, [], {}, {filters:'x'}, {filters:[], and:[]}].forEach(function(v) {
                error(function(){a.pathfinding({key:'p', initial:{x:0,y:0}, entities:v, speed:speed});}, entitiesError);
              });
              var speedError = 'runtime.extensions: pathfinding "p" requires a speed lambda';
              [undefined, null, 1, 'fast', {}].forEach(function(v) {
                error(function(){a.pathfinding({key:'p', initial:{x:0,y:0}, entities:entities, speed:v});}, speedError);
              });
              // The optional collision object: function members only.
              error(function(){a.pathfinding({key:'p', initial:{x:0,y:0}, entities:entities, speed:speed, collision:5});},
                'runtime.extensions: pathfinding "p" collision must be { getArea?, isStatic? }');
              error(function(){a.pathfinding({key:'p', initial:{x:0,y:0}, entities:entities, speed:speed, collision:{getArea:5}});},
                'runtime.extensions: pathfinding "p" collision.getArea must be a function');
              error(function(){a.pathfinding({key:'p', initial:{x:0,y:0}, entities:entities, speed:speed, collision:{isStatic:'x'}});},
                'runtime.extensions: pathfinding "p" collision.isStatic must be a function');
              error(function(){a.pathfinding({key:'p', initial:{x:0,y:0}, entities:entities, speed:speed, state:{isMoving:5}});},
                'runtime.extensions: pathfinding "p" state.isMoving must be a function');
              var x = function() {}, y = function() {}, goal = function() {}, isMoving = function() {};
              var initial = {x:{_raw:3},y:{value:4}};
              var getArea = function() {}, isStatic = function() {};
              var collision = { getArea: getArea, isStatic: isStatic };
              var bp = a.pathfinding({key:'p', initial:initial, entities:entities, speed:speed, collision:collision, state:{x:x,y:y,goal:goal,isMoving:isMoving}});
              check(bp.key === 'p' && bp.initial === initial && bp.__initial.x === 3 && bp.__initial.y === 4 &&
                    bp.state.x === x && bp.state.y === y && bp.state.goal === goal && bp.state.isMoving === isMoving &&
                    bp.entities === entities && bp.speed === speed && bp.collision === collision, 'shape');
              // Family discriminator + the per-instance collision discriminator.
              check(bp.__family === 'pathfinding', 'family tag');
              check(typeof bp.__instance === 'string' && bp.__instance.length > 0, 'instance tag');
              var duplicate = 'runtime.extensions: duplicate pathfinding key "p"';
              error(function(){a.pathfinding({key:'p', initial:{x:1,y:2}, entities:entities, speed:speed});}, duplicate);
              // Separate factory instances have separate key scopes (same as vector2).
              var b = __pathfindingBlueprintFactory.create();
              check(b.pathfinding({key:'p', initial:{x:1,y:2}, entities:entities, speed:speed}).key === 'p', 'instance scope');
              check(b.pathfinding({key:'q', initial:{x:1,y:2}, entities:entities, speed:speed}).__instance !== bp.__instance, 'instance discriminator');
              // Fractional initials truncate toward zero like vector2.
              var plain = a.pathfinding({key:'plain', initial:{x:2.9,y:-3.9}, entities:entities, speed:speed});
              check(plain.__initial.x === 2 && plain.__initial.y === -3, 'truncation');
              // The collision members are optional (absent => collides with nothing).
              var bare = a.pathfinding({key:'bare', initial:{x:0,y:0}, entities:entities, speed:speed});
              check(bare.collision === undefined && bare.state === undefined, 'optional collision');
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
