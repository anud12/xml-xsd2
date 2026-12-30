pub fn get_invoke_js() -> &'static str {
    r#"
var h=globalThis.host;
if(!h){throw new Error("host is undefined");}
var hostApi={
  ui:{
    texture:{of:function(p){return p;}},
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
        return {container:String(o.container),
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
"#
}
