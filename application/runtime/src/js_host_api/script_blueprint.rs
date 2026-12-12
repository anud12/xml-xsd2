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
              [undefined, {}, {key:''}, {key:42}].forEach(function(c) { error(function(){a.pathfinding(c);}, keyError); });
              var initialError = 'runtime.extensions: pathfinding "p" initial must be { x, y } finite numbers';
              [undefined, {}, {x:1,y:Infinity}, {x:NaN,y:1}, {x:1e20,y:1}, {x:'1',y:1}].forEach(function(v) {
                error(function(){a.pathfinding({key:'p', initial:v});}, initialError);
              });
              var x = function() {}, y = function() {}, goal = function() {};
              var initial = {x:{_raw:3},y:{value:4}};
              var bp = a.pathfinding({key:'p', initial:initial, state:{x:x,y:y,goal:goal}});
              check(bp.key === 'p' && bp.initial === initial && bp.__initial.x === 3 && bp.__initial.y === 4 &&
                    bp.state.x === x && bp.state.y === y && bp.state.goal === goal, 'shape');
              // Family discriminator: present and 'pathfinding'.
              check(bp.__family === 'pathfinding', 'family tag');
              var duplicate = 'runtime.extensions: duplicate pathfinding key "p"';
              error(function(){a.pathfinding({key:'p', initial:{x:1,y:2}});}, duplicate);
              // Separate factory instances have separate key scopes (same as vector2).
              var b = __pathfindingBlueprintFactory.create();
              check(b.pathfinding({key:'p', initial:{x:1,y:2}}).key === 'p', 'instance scope');
              // Fractional initials truncate toward zero like vector2.
              var plain = a.pathfinding({key:'plain', initial:{x:2.9,y:-3.9}});
              check(plain.__initial.x === 2 && plain.__initial.y === -3, 'truncation');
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
