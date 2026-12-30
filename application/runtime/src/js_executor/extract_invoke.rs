pub fn get_invoke_js() -> &'static str {
    r#"
var h=globalThis.host;
if(!h){throw new Error("host is undefined");}
var __registeredAnimations={};
var __animationHandles={};
var hostApi={
  ui:{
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
    setSlot: globalThis.__uiHost.setSlot,
    registerPanel:h.registerPanel
  },
  // World/sector namespace. `sectorGrid(id)` declares a named grid; sectors
  // attach later via a container's optional `sector` field (captured in
  // setEntity). The returned object only needs a stable id reference.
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
    number:{of:function(n){return n;},random:function(f,t,accept){return globalThis.__lxmRejectDraw(Math.floor(f),Math.floor(t),accept,function(x){return x;},function(v){return globalThis.hostApi.runtime.condition.of(v);});}},
    emitEvent:h.emitEvent,
    setEvent:h.setEvent,
    setAction:h.setAction,
    setEffect:h.setEffect,
    setEntity:h.setEntity,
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
// Extraction only needs the module to run to completion so its runtime
// declarations (containers/entities/actions) are baked; UI nodes are captured
// by the persistent sim install path, not here. Provide no-op ui factories so
// the module does not abort on hostApi.ui.panel/field/window.
(function(){
  var u=hostApi.ui;
  var noop=function(){return null;};
  if(!u.panel)u.panel=noop;
  if(!u.window)u.window=noop;
  if(!u.div)u.div=noop;
  if(!u.field)u.field=noop;
  if(!u.text)u.text=noop;
  if(!u.image)u.image=noop;
  if(!u.progress)u.progress=noop;
  if(!u.canvas)u.canvas=noop;
  if(!u.sectorGrid)u.sectorGrid=noop;
  if(!u.trackView)u.trackView=noop;
  if(!u.entityList)u.entityList=noop;
  if(!u.getSpritePNG)u.getSpritePNG=function(p){return p;};
  if(!u.getAnimation)u.getAnimation=function(){return null;};
  if(!u.setFont)u.setFont=function(){return {name:'',value:'',toString:function(){return ''},toJSON:function(){return ''}};};
  // dragAndDropChannel: extraction only needs the module to run to completion so
  // its runtime declarations (containers/entities/actions) are baked. The
  // returned handle carries .name and serializes (toJSON) to the name string,
  // so it flows through draggable/droppable options unchanged. It also exposes
  // no-op draggable/droppable config factories (mirroring the sim path) so a
  // module that calls them on the handle does not abort. Idempotent by name so
  // repeated calls yield the same handle.
  if(!u.dragAndDropChannel)u.dragAndDropChannel=function(args){
    var name=(args&&typeof args.name==='string')?args.name:'';
    globalThis.__uiDragTypes=globalThis.__uiDragTypes||{};
    if(globalThis.__uiDragTypes[name])return globalThis.__uiDragTypes[name];
    var copyOwn=function(src,dst){if(src&&typeof src==='object'){for(var k in src){if(Object.prototype.hasOwnProperty.call(src,k))dst[k]=src[k];}}return dst;};
    var handle={__dragType:name,name:name,value:name,
      toString:function(){return name;},toJSON:function(){return name;},
      draggable:function(config){var cfg={};copyOwn(config,cfg);cfg.type=handle;return cfg;},
      droppable:function(){return {accepts:[handle]};}};
    globalThis.__uiDragTypes[name]=handle;
    return handle;
  };
})();
var __mod=globalThis.__module_default||__module_default;
if(typeof __mod==='function'){__mod(hostApi);}
"#
}
