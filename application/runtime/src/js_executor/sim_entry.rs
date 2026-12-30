use anyhow::{anyhow, Result};
use rquickjs::Context;

pub fn select_entry_source(
    files: &std::collections::HashMap<String, String>,
) -> String {
    use serde_json::Value;
    for (name, content) in files.iter() {
        if name.ends_with("manifest.json") ||
            (name.to_lowercase().contains("manifest") && name.ends_with(".json")) {
            if let Ok(v) = serde_json::from_str::<Value>(content) {
                if let Some(entry) = v.get("entry").and_then(|v| v.as_str()) {
                    if let Some(src) = files.get(entry) { return src.clone(); }
                }
            }
        }
    }
    if let Some(src) = files.get("index.js") { return src.clone(); }
    if let Some((_k, v)) = files.iter().next() { return v.clone(); }
    "".to_string()
}

fn transform_source(source: &str) -> String {
    if source.contains("export default") {
        source.replace("export default", "var __module_default =")
    } else { source.to_string() }
}

pub fn eval_entry_in_ctx(ctx: &Context, source: &str) -> Result<String> {
    // Multi-file modules reference one another with relative `import` statements,
    // which QuickJS cannot parse in script mode. Bundle them the same way the
    // extraction path does: resolve each relative import against the archive,
    // inline its source, and strip the `export` keywords so the entry becomes a
    // single self-contained script. For single-file modules (no imports) this
    // is a no-op.
    let bundled = super::extract::bundle_imports(source);
    let transformed = transform_source(&bundled);
    ctx.with(|c| {
        c.eval::<(), _>(transformed.clone())
    })?;
    if transformed.contains("__module_default") {
        let js = r#"
try {
var h=globalThis.host;
if(!h){throw new Error("host is undefined");}
var __registeredAnimations={};
var __animationHandles={};
var hostApi={
  ui:{
    appendErrorMessage:function(message){
      if(typeof message !== 'string') { globalThis.__logs = globalThis.__logs || []; globalThis.__logs.push('appendErrorMessage: expected string'); return; }
      (globalThis.__pendingUiMessages = globalThis.__pendingUiMessages || []).push(message);
    },
    texture:{
      of:function(p){return p;}
    },
    getSpritePNG:function(p){return p;},
    getAnimation:function(name){
      var resolvedName=typeof name==='object'?name.value:name;
      if(__animationHandles[resolvedName]){
        return __animationHandles[resolvedName];
      }
      return null;
    },
    registerPanel:h.registerPanel
  },
  world:{
    sectorGrid:function(id){
      var resolvedId=typeof id==='object'?id.value:id;
      return {
        id: resolvedId, value: resolvedId, sectorGrid: true,
        toString: function() { return resolvedId; },
        toJSON: function() { return resolvedId; }
      };
    }
  },
  runtime:{
    string:{of:function(s){return s;}},
    number:(function(){function numOf(o){return Number(typeof o==='object'&&o!==null?(o._raw!==undefined?o._raw:o.value):o);}function wrap(x){x=Number(x);return{_raw:x,value:x,of:function(y){return wrap(numOf(y));},sum:function(o){return wrap(x+numOf(o));},subtract:function(o){return wrap(x-numOf(o));},multiply:function(o){return wrap(x*numOf(o));},divide:function(o){return wrap(x/numOf(o));},modulo:function(o){return wrap(x%numOf(o));},toString:function(){return String(x);},toJSON:function(){return x;},isGreaterThan:function(o){return globalThis.hostApi.runtime.condition.of(x>numOf(o));},isLessThan:function(o){return globalThis.hostApi.runtime.condition.of(x<numOf(o));},isGreaterOrEqualTo:function(o){return globalThis.hostApi.runtime.condition.of(x>=numOf(o));},isLessOrEqualTo:function(o){return globalThis.hostApi.runtime.condition.of(x<=numOf(o));},isEqualTo:function(o){return globalThis.hostApi.runtime.condition.of(x===numOf(o));},isNotEqualTo:function(o){return globalThis.hostApi.runtime.condition.of(x!==numOf(o));},toStringExpression:function(){return globalThis.hostApi.runtime.string.of(String(x));}};}return{of:function(n){return n;},random:function(f,t,accept){return globalThis.__lxmRejectDraw(Math.floor(numOf(f)),Math.floor(numOf(t)),accept,wrap,function(v){return globalThis.hostApi.runtime.condition.of(v);});}};})(),
    temporal:{ofTicks:function(n){return{type:'ticks',ticks:n};},
      ofFrames:function(n){return{type:'frames',frames:n};},
      ofSeconds:function(n){return{type:'seconds',seconds:n};}},
    emitEvent:h.emitEvent,
    setEvent:h.setEvent,
    setAction:h.setAction,
    setEffect:h.setEffect,
    setEntity:h.setEntity,
    linkOpening:function(a,b){
      var g=globalThis.__portalLinks;
      if(!g){g=globalThis.__portalLinks=[];}
      function norm(o){
        if(!o||typeof o!=='object')return null;
        var cell=o.cell||[0,0];
        return {container:globalThis.__entityId(o.sector),
          cell:[cell[0]|0,cell[1]|0],side:String(o.side)};
      }
      var na=norm(a),nb=norm(b);
      if(!na||!nb)return;
      function key(x,y){return x.container+'|'+x.cell[0]+','+x.cell[1]+':'+x.side+
        '>>'+y.container+'|'+y.cell[0]+','+y.cell[1]+':'+y.side;}
      var ka=key(na,nb),kb=key(nb,na);
      for(var i=0;i<g.length;i++){
        var e=g[i];
        if(key(e.a,e.b)===ka||key(e.a,e.b)===kb)return;
      }
      g.push({a:na,b:nb});
    },
    setBehavior:h.setBehavior,
    setAnimation:function(name,args){
      var resolvedName=typeof name==='object'?name.value:name;
      if(typeof resolvedName==='string'){
        var handle={ name:resolvedName, value:resolvedName, toString:function(){return resolvedName;}, toJSON:function(){return resolvedName;} };
        __registeredAnimations[resolvedName]=args;
        __animationHandles[resolvedName]=handle;
        return handle;
      }
    },
    getAnimation:function(name){
      var resolvedName=typeof name==='object'?name.value:name;
      if(__animationHandles[resolvedName]){
        return __animationHandles[resolvedName];
      }
      return null;
    },
    log:h.log,
    maybe:{
        of:function(v){return{value:v};},
        none:function(){return{value:undefined};}
      },
      condition:{
        of:function(v){
          // Delegate to the full host condition (host_api_script_condition)
          // so the module-facing runtime matches the .d.ts surface: and/or,
          // negate, and ifTrue(...).or(...) chaining. The minimal object
          // below is only a fallback for contexts without the installed host.
          var host=globalThis.host;
          if(host&&host.condition&&typeof host.condition.of==='function') return host.condition.of(v);
          return{
            __isCondition:true,
            ifTrue:function(cb){
              if(v&&typeof cb==='function')cb();
            },
            ifFalse:function(cb){
              if(!v&&typeof cb==='function')cb();
            }
          };
        }
      }
  }
};
globalThis.hostApi=hostApi;
if (globalThis.__stringBlueprintFactory) {
  hostApi.runtime.stringBlueprint = globalThis.__stringBlueprintFactory.create();
}
if (globalThis.__vector2BlueprintFactory) {
  hostApi.runtime.extensions = globalThis.__vector2BlueprintFactory.create();
}
if (globalThis.__pathfindingBlueprintFactory) {
  hostApi.runtime.extensions = Object.assign(hostApi.runtime.extensions || {}, globalThis.__pathfindingBlueprintFactory.create());
}
if (globalThis.__collisionBlueprintFactory) {
  hostApi.runtime.extensions = Object.assign(hostApi.runtime.extensions || {}, globalThis.__collisionBlueprintFactory.create());
}
if (globalThis.__numberBlueprintFactory) {
  hostApi.runtime.numberBlueprint = globalThis.__numberBlueprintFactory.create();
}
if (globalThis.__entityBlueprintFactory) {
  hostApi.runtime.entityBlueprint = globalThis.__entityBlueprintFactory.create();
}
if (globalThis.__areaFactory) {
  hostApi.runtime.area = globalThis.__areaFactory.create();
}
if (globalThis.__listFactory) {
  hostApi.runtime.list = globalThis.__listFactory.create();
}
// Wire the live .ui node factories from the persistent __uiHost layer so the
// module's hostApi.ui.panel/field/window calls register real nodes.
(function(){
  var u=hostApi.ui;
  var H=globalThis.__uiHost;
  if(H){
    if(H.div)u.div=H.div;
    if(H.text)u.text=H.text;
    if(H.window)u.window=H.window;
    if(H.setScreen)u.setScreen=H.setScreen;
    if(H.field)u.field=H.field;
    if(H.setSlot)u.setSlot=H.setSlot;
    if(H.image)u.image=H.image;
    if(H.progress)u.progress=H.progress;
    if(H.canvas)u.canvas=H.canvas;
    if(H.entityList)u.entityList=H.entityList;
    if(H.sectorGrid)u.sectorGrid=H.sectorGrid;
    if(H.trackView)u.trackView=H.trackView;
    if(H.entityView)u.entityView=H.entityView;
    if(H.areaOutlineView)u.areaOutlineView=H.areaOutlineView;
    if(H.setActor)u.setActor=H.setActor;
    if(H.setFont)u.setFont=H.setFont;
    if(H.dragAndDropChannel)u.dragAndDropChannel=H.dragAndDropChannel;
  }
  // panel is a plain flow container (a division): only ui.window creates a
  // window and ui.setScreen a screen that hosts a window and fills the viewport
  // (declared size is a minimum). A standalone
  // (window-less, screen-less) node is a no-op — it registers but is never
  // added to the view.
  if(H){
    u.panel=H.div;
  }
  u.spriteMapTIFF=function(mapPath,layers){
    return {kind:'spriteMap',map:mapPath,
      layers:(layers||[]).map(function(l){return {layer:l.layer,texture:l.texture};})};
  };
  if(!u.getAnimation && hostApi.runtime && hostApi.runtime.getAnimation)
    u.getAnimation=hostApi.runtime.getAnimation;
})();
var __mod=globalThis.__module_default||__module_default;
if(typeof __mod==='function'){__mod(hostApi);}
} catch (e) {
  globalThis.__installErr = String(e && (e.message + ' || ' + e.stack) || e);
}
"#;
        ctx.with(|c| c.eval::<(), _>(js.to_string()))
            .map_err(|e| anyhow!("module entry invoke failed: {:?}", e))?;
        if let Ok(Some(err)) = ctx.with(|c| c.eval::<Option<String>, _>("globalThis.__installErr")) {
            return Err(anyhow!("module entry threw during install: {}", err));
        }
    }
    Ok(transformed)
}

#[cfg(test)]
mod tests {
    use super::eval_entry_in_ctx;
    use crate::js_host_api::install_host_api;

    /// A fresh sim context with the host API installed, seeded through the
    /// declared `globalThis.__lxmSeed` seam (read at LXM install time) — the
    /// same mechanism the persistent sim install (sim_ctx::install) uses
    /// before eval_entry_in_ctx runs the module entry.
    fn seeded_ctx(seed: u32) -> rquickjs::Context {
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(format!("globalThis.__lxmSeed = {seed};"))).unwrap();
        install_host_api(&ctx).unwrap();
        ctx
    }

    fn logs_of(ctx: &rquickjs::Context) -> Vec<String> {
        let raw = ctx.with(|c| c.eval::<String, _>(
            "JSON.stringify(globalThis.__logs || [])")).unwrap();
        serde_json::from_str(&raw).unwrap_or_default()
    }

    /// The FIRST log line starting with `prefix` must equal `golden`
    /// exactly — so a future second matching line (e.g. an extra draw)
    /// cannot mask a regression the way `any(|l| l == golden)` could.
    fn assert_first_log(logs: &[String], prefix: &str, golden: &str) {
        let first = logs.iter().find(|l| l.starts_with(prefix));
        assert_eq!(first.map(String::as_str), Some(golden), "{:?}", logs);
    }

    /// The simulation entry seam: a module entry draws number.random(0, 20,
    /// banned-rejection) and logs the first accepted value. The predicate
    /// works through the wrapped candidate surface (isNotEqualTo), so it
    /// behaves identically whether the context's number.of wraps or is the
    /// identity (in this entry context number.of is the identity, so the
    /// golden matches the extract.rs / Stage_28 pins exactly).
    const MODULE: &str = r#"
      export default function (api) {
        var banned = [3, 7, 11];
        var notBanned = function (c) {
          return banned.reduce(function (acc, b) {
            return acc.and(c.isNotEqualTo(api.runtime.number.of(b)));
          }, api.runtime.condition.of(true));
        };
        var m = api.runtime.number.random(api.runtime.number.of(0), api.runtime.number.of(20), notBanned);
        api.runtime.log("SIM:" + m.orElse(null).value);
      }
    "#;

    #[test]
    fn sim_entry_number_random_rejection_first_draw_seed_12345() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let ctx = seeded_ctx(0x12345);
        eval_entry_in_ctx(&ctx, MODULE).unwrap();
        // Golden: seed 0x12345, first acceptance over [0,20] avoiding
        // {3,7,11} is 19 — the same stream the extract.rs and Stage_28
        // goldens pin (every rejected trial consumes exactly one LXM draw).
        // The sim entry delegates to the shared __lxmRejectDraw sampler, so
        // the seam only differs in the hostApi wrapper, not the semantics.
        let logs = logs_of(&ctx);
        assert_first_log(&logs, "SIM:", "SIM:19");
    }

    #[test]
    fn sim_entry_number_random_rejection_first_draw_seed_54321() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let ctx = seeded_ctx(0x54321);
        eval_entry_in_ctx(&ctx, MODULE).unwrap();
        // Golden: seed 0x54321, same predicate, different stream.
        let logs = logs_of(&ctx);
        assert_first_log(&logs, "SIM:", "SIM:17");
    }

    #[test]
    fn sim_invoke_number_random_rejection_first_draw() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        // sim_invoke carries a second (delegating) copy of the number.random
        // wrapper; pin the same golden at that seam too (the invoke context
        // installs the hostApi without a module entry, so drive it directly).
        let ctx = seeded_ctx(0x12345);
        let invoke_js = crate::js_executor::sim_invoke::get_invoke_js().to_string();
        ctx.with(|c| c.eval::<(), _>(invoke_js)).unwrap();
        ctx.with(|c| c.eval::<(), _>(r#" {
          var api = globalThis.hostApi;
          var banned = [3, 7, 11];
          var notBanned = function (c) {
            return banned.reduce(function (acc, b) {
              return acc.and(c.isNotEqualTo(api.runtime.number.of(b)));
            }, api.runtime.condition.of(true));
          };
          var m = api.runtime.number.random(api.runtime.number.of(0), api.runtime.number.of(20), notBanned);
          api.runtime.log("INVOKE:" + m.orElse(null).value);
        } "#)).unwrap();
        let logs = logs_of(&ctx);
        assert_first_log(&logs, "INVOKE:", "INVOKE:19");
    }
}
