//! Persistent simulation context.
//!
//! The module entry is evaluated exactly once, when the archive is
//! processed, in a QuickJS context that lives for the process lifetime.
//! Effect closures and the .ui layer (the `globalThis.__uiHost` node
//! registries, container render lambdas, transport) registered during that
//! evaluation stay live, so iterations and UI ticks run against the same
//! context without re-evaluating the module entry.

use std::collections::HashMap;
use std::sync::Mutex;
use anyhow::Result;
use rquickjs::{Context, Runtime};
use crate::js_runtime::{create_context, create_runtime};
use crate::js_host_api::install_host_api;
use super::sim_entry::{eval_entry_in_ctx, select_entry_source};

/// Transport for the persistent engine: node registrations are no-ops (the
/// engine reads `__uiHost.snapshot()` directly each tick, so collecting them
/// here would accumulate duplicates), while client-state reads resolve to
/// `globalThis.__uiClientState` written through the struct FFI.
const UI_LAYER: &str = r#"
globalThis.__uiTransport = {
  registerNode: function () {},
  emitDelta: function () {},
  readClientState: function () {
    return globalThis.__uiClientState ||
      { clientId: 'local', actor: null, values: {} };
  },
  resolveResource: function (name) { return name; }
};
"#;

/// Live .ui factories on `globalThis.host.ui`, installed before the SHIM
/// fills the rest of the hostApi (its `if(!...)` guards keep these).
/// `window` and `setScreen` are the top-level surface factories. A screen hosts
/// a window, fills the viewport, and its declared size is a minimum; `panel` is a plain division. A
/// standalone (window-less, screen-less) node is a no-op — it registers but
/// is never added to the view. `__uiEntitiesFor` is the container-list
/// entity lookup the UI ticks use (a list node's `options.container` names a
/// runtime container; unknown containers render zero items).
const UI_PREWIRE: &str = r#"
var __uih = globalThis.__uiHost;
if (__uih && globalThis.host) {
  globalThis.host.ui = globalThis.host.ui || {};
  var __u = globalThis.host.ui;
  // onInputWhileHovered handlers are functions, which JSON snapshots drop.
  // Keep them in a side table keyed by node id and publish a marker string so
  // the C# side wires input and routes input events back through
  // runtime_ui_js_input.
  globalThis.__uiInputHandlers = globalThis.__uiInputHandlers || {};
  // Drag/drop handlers are functions too: stashed the same way so the C# side
  // can route drag-start / drag-end / drop events back through
  // runtime_ui_js_drag_start / _drag_end / _js_drop.
  globalThis.__uiDragHandlers = globalThis.__uiDragHandlers || {};
  globalThis.__uiDropHandlers = globalThis.__uiDropHandlers || {};
  var __uWin0 = __uih.window, __uDiv0 = __uih.div, __uAOV0 = __uih.areaOutlineView, __uSG0 = __uih.sectorGrid, __uTV0 = __uih.trackView;
  // Each feedback state (onDrag / onHover) carries a `text: { value, font }`
  // whose `font` is a setFont handle (it carries the resolved config on
  // `.__font`). Handles stringify to their bare name in the JSON snapshot, so
  // the renderer would only ever see the name, not the config. Resolve each
  // state's font to the plain config { file, size, color } before forwarding so
  // the C# renderer can load the font. `text.value` is a StringExpression which
  // stringifies to its concrete string on its own, so it is forwarded as is.
  // Returns the feedback unchanged (shared, not copied) when no state has a
  // font to resolve.
  function resolveFeedbackFont(fb) {
    if (!fb || typeof fb !== 'object') return fb;
    function stateFont(st) {
      return st && st.text && typeof st.text === 'object' && st.text.font &&
        typeof st.text.font === 'object' && st.text.font.__font;
    }
    if (!stateFont(fb.onDrag) && !stateFont(fb.onHover)) return fb;
    var c = {};
    for (var k in fb) {
      if (Object.prototype.hasOwnProperty.call(fb, k)) c[k] = fb[k];
    }
    function fixState(st) {
      if (!st || !st.text) return st;
      var t = st.text;
      var sc = {};
      for (var sk in st) {
        if (Object.prototype.hasOwnProperty.call(st, sk)) sc[sk] = st[sk];
      }
      sc.text = { value: t.value, font: (t.font && t.font.__font) ? t.font.__font : t.font };
      return sc;
    }
    if (fb.onDrag) c.onDrag = fixState(fb.onDrag);
    if (fb.onHover) c.onHover = fixState(fb.onHover);
    return c;
  }
  function __prepDragDrop(id, opts, children, inner) {
    var panel = opts.panel || null;
    if (!panel) return inner(id, opts, children);
    var needsCopy = false;
    var pcopy = panel;
    function ensurePcopy() {
      if (needsCopy) return pcopy;
      needsCopy = true;
      var c = {};
      for (var k in panel) {
        if (Object.prototype.hasOwnProperty.call(panel, k)) c[k] = panel[k];
      }
      pcopy = c;
      return c;
    }
    if (panel.droppable && typeof panel.droppable === 'object') {
      // Resolve the drop semantics from the accepted drag type (the onDrop /
      // feedback declared on dragAndDropChannel). The accepted type resolves to
      // its registry handle (globalThis.__uiDragTypes), which carries both.
      // Stash the resolved onDrop behind the "__jsHandler" marker (so the C#
      // fires the drop FFI) and forward the resolved feedback to the renderer.
      // A target only declares which type(s) it accepts — it has no per-target
      // override.
      var dro = panel.droppable;
      var effOnDrop = null;
      var effFeedback = null;
      var accepts = dro.accepts;
      var typeRefs = Array.isArray(accepts) ? accepts : (accepts != null ? [accepts] : null);
      if (typeRefs) {
        for (var ri = 0; ri < typeRefs.length; ri++) {
          var ref = typeRefs[ri];
          var tname = (ref != null && typeof ref === 'object')
            ? (ref.name != null ? ref.name : ref.value) : ref;
          var def = (typeof tname === 'string' && globalThis.__uiDragTypes)
            ? globalThis.__uiDragTypes[tname] : null;
          if (!def) continue;
          if (effOnDrop == null && typeof def.onDrop === 'function') effOnDrop = def.onDrop;
          if (effFeedback == null && def.feedback != null) effFeedback = def.feedback;
        }
      }
      if (effOnDrop != null || effFeedback != null) {
        var d = ensurePcopy();
        var dcopy = {};
        for (var dk in dro) {
          if (Object.prototype.hasOwnProperty.call(dro, dk)) dcopy[dk] = dro[dk];
        }
        if (typeof effOnDrop === 'function') {
          globalThis.__uiDropHandlers[id] = effOnDrop;
          dcopy.onDrop = '__jsHandler';
        }
        if (effFeedback != null) dcopy.feedback = resolveFeedbackFont(effFeedback);
        d.droppable = dcopy;
      }
    }
    if (panel.draggable && typeof panel.draggable === 'object') {
      var src = panel.draggable;
      var hasStart = typeof src.onDragStart === 'function';
      var hasEnd = typeof src.onDragEnd === 'function';
      if (hasStart || hasEnd) {
        var stashed = {};
        if (hasStart) stashed.onDragStart = src.onDragStart;
        if (hasEnd) stashed.onDragEnd = src.onDragEnd;
        globalThis.__uiDragHandlers[id] = stashed;
        var dr = ensurePcopy();
        var drcopy = {};
        for (var drk in src) {
          if (Object.prototype.hasOwnProperty.call(src, drk)) drcopy[drk] = src[drk];
        }
        if (hasStart) drcopy.onDragStart = '__jsHandler';
        if (hasEnd) drcopy.onDragEnd = '__jsHandler';
        dr.draggable = drcopy;
      }
    }
    if (!needsCopy) return inner(id, opts, children);
    var ocopy = {};
    for (var k2 in opts) {
      if (Object.prototype.hasOwnProperty.call(opts, k2)) ocopy[k2] = opts[k2];
    }
    ocopy.panel = pcopy;
    return inner(id, ocopy, children);
  }
  function __prepInput(id, options, children, inner) {
    var opts = options || {};
    var panel = opts.panel || null;
    if (panel && typeof panel.onInputWhileHovered === 'function') {
      globalThis.__uiInputHandlers[id] = panel.onInputWhileHovered;
      var pcopy = {};
      for (var k in panel) {
        if (Object.prototype.hasOwnProperty.call(panel, k)) pcopy[k] = panel[k];
      }
      pcopy.onInputWhileHovered = '__jsHandler';
      var ocopy = {};
      for (var k2 in opts) {
        if (Object.prototype.hasOwnProperty.call(opts, k2)) ocopy[k2] = opts[k2];
      }
      ocopy.panel = pcopy;
      opts = ocopy;
    }
    return inner(id, opts, children);
  }
  // The drag/drop prep runs first so its copies (if any) are the ones
  // __prepInput then reads from; either order works because each only
  // rewrites its own key, but keeping drag/drop first avoids __prepInput
  // rebuilding a fresh panel copy on top of an already-prepared one.
  function __prepBoth(id, options, children, inner) {
    return __prepDragDrop(id, options || {}, children, function (i, o, c) {
      return __prepInput(i, o, c, inner);
    });
  }
  __uih.window = function (id, options, children) {
    return __prepBoth(id, options, children, __uWin0);
  };
  __uih.div = function (id, options, children) {
    return __prepBoth(id, options, children, __uDiv0);
  };
  __uih.sectorGrid = function (name, args, render) {
    return __prepBoth(name, args, render, __uSG0);
  };
  __uih.trackView = function (name, args, render) {
    return __prepBoth(name, args, render, __uTV0);
  };
  __uih.areaOutlineView = function (name, args, render) {
    return __prepBoth(name, args, render, __uAOV0);
  };
  __u.div = __uih.div;
  __u.text = __uih.text;
  __u.setFont = __uih.setFont;
  __u.window = __uih.window;
  // setScreen creates the single global screen, which hosts a window, fills
  // the viewport, and treats declared size as a minimum; each call replaces it.
  __u.setScreen = __uih.setScreen;
  __u.field = __uih.field;
  __u.image = __uih.image;
  __u.progress = __uih.progress;
  __u.canvas = __uih.canvas;
  __u.entityList = __uih.entityList;
  // entityView is not a node: its handle embeds into a host's children and
  // the per-tick expansion splices filter-matched items in (no click/drag prep
  // of its own — item windows are ordinary ui.window calls, already prepped).
  __u.entityView = __uih.entityView;
  __u.sectorGrid = __uih.sectorGrid;
  __u.trackView = __uih.trackView;
  // areaOutlineView IS a node (a window hosting one item per container
  // entity); the per-tick expansion splices the render lambda's item ids in.
  // Wrapped with the shared click/drag prep, so a view node may
  // carry their own onInputWhileHovered; the items are ordinary ui.window calls, prepped.
  __u.areaOutlineView = __uih.areaOutlineView;
  // panel is a plain flow container (a division): only ui.window creates a
  // window and ui.setScreen a screen that hosts a window and fills the viewport
  // (declared size is a minimum). A standalone (window-less,
  // screen-less) node is a no-op — it registers but is never added to the
  // view.
  __u.panel = __uih.div;
  __u.spriteMapTIFF = function (mapPath, layers) {
    return {
      kind: 'spriteMap',
      map: mapPath,
      layers: (layers || []).map(function (l) {
        return { layer: l.layer, texture: l.texture };
      })
    };
  };
  globalThis.__uiEntitiesFor = function (group, list) {
    var data = group == null ? null : globalThis.__readEntity(group);
    return (data && data.entityListMap && data.entityListMap[list]) || [];
  };
}

// Declarative input API for onInputWhileHovered handlers: the ctx.input
// surface. Every event field is a runtime expression — strings become
// StringReadOnlyExpression, numbers NumberReadOnlyExpression, booleans
// ConditionReadOnlyExpression, and vectors {x, y} an x/y pair of number
// expressions — mirroring the expression system the rest of the API uses.
// The `type` field carries a direct kind test: `is` always returns a view
// with the type-match condition plus every assertion available for that
// kind. The isMousePress / isMouseRelease / isMouseMotion / isKey guards narrow by
// event kind (returning the surface itself when it matches, undefined
// otherwise), instead of discriminating on the raw `type` field. The context's onInput applies the
// entity-filter rule (a predicates array — every predicate must yield a
// truthy condition — or a {filters|and|or|not} combination) against the
// surface and returns a guard whose execute branch reacts to the input.
// (The evaluator lives in __uiInputEvaluate, wired onto the handler ctx.)
globalThis.__uiInputValue = function (v) {
  // Use the rich host factories (globalThis.host.string.of / .number.of /
  // .condition.of — real read-only expressions, per the Ui.d.ts surface), not
  // hostApi.runtime: there, string.of / number.of are identities (raw wire
  // values), which would contradict the declared expression types. No
  // hostApi.runtime fallback: the host-script parts install globalThis.host
  // before the module entry, which throws when it is absent — so the host
  // surface is guaranteed here and one guarded factory path suffices.
  var host = globalThis.host;
  var sOf = host && host.string && typeof host.string.of === 'function' ? host.string.of : null;
  var nOf = host && host.number && typeof host.number.of === 'function' ? host.number.of : null;
  var cOf = host && host.condition && typeof host.condition.of === 'function' ? host.condition.of : null;
  if (typeof v === 'string' && sOf) return sOf(v);
  if (typeof v === 'number' && nOf) return nOf(v);
  if (typeof v === 'boolean' && cOf) return cOf(v);
  // Vector shape {x, y}: an x/y pair of number expressions.
  if (v !== null && typeof v === 'object' && typeof v.x === 'number' && typeof v.y === 'number' && nOf) {
    return { x: nOf(v.x), y: nOf(v.y) };
  }
  // No-factory sentinel: {} is deliberately truthy (truthy({}) === true in
  // __uiInputEvaluate below), so a missing factory yields a match-everything
  // field rather than a silent false.
  return {};
};
globalThis.__uiInputType = function (input) {
  function cond(b) {
    // Host-first, the same rationale as __uiInputValue above: host.condition.of
    // is a real read-only condition expression (unlike string/number, which are
    // identities in hostApi.runtime), so a single guarded factory path suffices
    // and the minimal fallback below only covers an absent host surface.
    b = !!b;
    var host = globalThis.host;
    if (host && host.condition && typeof host.condition.of === 'function') return host.condition.of(b);
    var read = function (o) {
      // One contract everywhere (canonical reader: __condToBool): a plain
      // boolean passes through; an object is read ONLY through its
      // ifTrue/ifFalse branch surface; anything else reads as false, never
      // by truthiness.
      if (typeof o === 'boolean') return o;
      // __condToBool (the host-api entity filter's reader) is the canonical
      // shared protocol reader; prefer it when installed, fall back to the
      // local reader below for standalone contexts.
      if (typeof globalThis.__condToBool === 'function' && o && typeof o === 'object' && typeof o.ifTrue === 'function') {
        return globalThis.__condToBool(o) === true;
      }
      if (o && typeof o === 'object' && typeof o.ifTrue === 'function') {
        var out;
        try { o.ifTrue(function () { out = true; }); } catch (e) { }
        if (out === undefined && typeof o.ifFalse === 'function') {
          try { o.ifFalse(function () { out = false; }); } catch (e) { }
        }
        return out === true;
      }
      // Strict condition protocol (same contract as __condToBool): a bare
      // object without the ifTrue/ifFalse branch surface reads as false,
      // never by truthiness.
      return false;
    };
    return {
      __isCondition: true,
      and: function (o) { return cond(b && read(o)); },
      or: function (o) { return cond(b || read(o)); },
      negate: function () { return cond(!b); },
      ifTrue: function (cb) { var p = (b && cb) ? cb() : undefined; return { or: function (cb2) { return b ? p : (cb2 ? cb2() : undefined); } }; },
      ifFalse: function (cb) { var p = (!b && cb) ? cb() : undefined; return { or: function (cb2) { return !b ? p : (cb2 ? cb2() : undefined); } }; }
    };
  }
  // One test function per InputEvent kind: always returns that kind's view.
  function build(kind) {
      var m = kind === input.type;
      var mc = cond(m);
      var conj = function (b) { return cond(m && b); };
      var view = {
        // Protocol-only condition shape (the mouse-button/keyboard state view):
        // no `value` key — the boolean is reachable only through the
        // ifTrue/ifFalse branches — and marked __isCondition like every other
        // condition, so ui/host.js's stateLeafType classifies it as 'condition'.
        __isCondition: true,
        and: function (o) { return mc.and(o); },
        or: function (o) { return mc.or(o); },
        negate: function () { return mc.negate(); },
        ifTrue: function (cb) { return mc.ifTrue(cb); },
        ifFalse: function (cb) { return mc.ifFalse(cb); }
      };
      if (kind === 'InputEventMouseButton') {
        view.pressed = conj(input.pressed);
        view.doubleClick = conj(input.doubleClick);
        view.canceled = conj(input.canceled);
        view.buttonIndex = globalThis.__uiInputValue(input.buttonIndex);
        view.button = globalThis.__uiInputValue(input.button);
        view.buttonMask = globalThis.__uiInputValue(input.buttonMask);
        view.factor = globalThis.__uiInputValue(input.factor);
        view.position = globalThis.__uiInputValue(input.position);
        view.globalPosition = globalThis.__uiInputValue(input.globalPosition);
      } else if (kind === 'InputEventMouseMotion') {
        view.position = globalThis.__uiInputValue(input.position);
        view.globalPosition = globalThis.__uiInputValue(input.globalPosition);
        view.relative = globalThis.__uiInputValue(input.relative);
        view.screenRelative = globalThis.__uiInputValue(input.screenRelative);
        view.velocity = globalThis.__uiInputValue(input.velocity);
        view.screenVelocity = globalThis.__uiInputValue(input.screenVelocity);
        view.pressure = globalThis.__uiInputValue(input.pressure);
        view.tilt = globalThis.__uiInputValue(input.tilt);
        view.penInverted = conj(input.penInverted);
        view.buttonMask = globalThis.__uiInputValue(input.buttonMask);
      } else if (kind === 'InputEventKey') {
        view.pressed = conj(input.pressed);
        view.keycode = globalThis.__uiInputValue(input.keycode);
        view.key = globalThis.__uiInputValue(input.key);
        view.physicalKeycode = globalThis.__uiInputValue(input.physicalKeycode);
        view.physicalKey = globalThis.__uiInputValue(input.physicalKey);
        view.keyLabel = globalThis.__uiInputValue(input.keyLabel);
        view.unicode = globalThis.__uiInputValue(input.unicode);
        view.unicodeChar = globalThis.__uiInputValue(input.unicodeChar);
        view.location = globalThis.__uiInputValue(input.location);
        view.echo = conj(input.echo);
      }
      return view;
  }
  return {
    isMouseButton: function () { return build('InputEventMouseButton'); },
    isMouseMotion: function () { return build('InputEventMouseMotion'); },
    isKey: function () { return build('InputEventKey'); }
  };
};
globalThis.__uiInputEvaluate = function (s, combination) {
  // Self-contained evaluation of the entity-filter rule: a combination is a
  // plain object with exactly one of {filters|and|or|not} (anything else —
  // several keys, none, or a bare function — is malformed and fails, mirroring
  // the entity filter's FilterArg). A predicate (inside a filters leaf) may
  // yield a condition expression, the surface itself (what the narrowing
  // guards return), or any plain truthy/falsy value; and/or/not take
  // combination objects only. (The shared __evalFilterArg demands the strict
  // condition protocol, which the bare-surface guards do not satisfy.)
  // (__condToBool is the canonical shared condition reader; this reader also
  // accepts Maybe-wrapped booleans and the bare narrowing-guard surface.)
  // Deliberate exception to the strict condition-reader contract (boolean or
  // ifTrue/ifFalse branch surface only, anything else false): the UI-input
  // predicate results are NOT all conditions — a filters-leaf predicate may
  // yield a condition expression, the narrowing-guard surface, a raw boolean,
  // a Maybe-wrapped boolean, or any plain truthy/falsy value (including the
  // no-factory {} sentinel from __uiInputValue, deliberately truthy), so
  // this reader keeps the general truthiness semantics for those inputs.
  var truthy = function (r) {
    if (r === undefined || r === null || r === false) return false;
    if (r === true) return true;
    if (typeof r === 'object') {
      if (typeof r.value === 'boolean') return r.value;
      var out = null;
      if (typeof r.ifTrue === 'function') { try { r.ifTrue(function () { out = true; }); } catch (e) { } }
      if (typeof r.ifFalse === 'function') { try { r.ifFalse(function () { out = false; }); } catch (e) { } }
      if (out !== null) return out === true;
      return true;
    }
    if (typeof r === 'number' || typeof r === 'string') return !!r;
    return false;
  };
  var evalArg = function (a) {
    if (!a || typeof a !== 'object' || typeof a === 'function') return false;
    var keys = ['filters', 'and', 'or', 'not'];
    var present = [];
    for (var k = 0; k < keys.length; k++) { if (a[keys[k]] !== undefined) present.push(keys[k]); }
    if (present.length !== 1) return false;
    var kind = present[0];
    var arr = a[kind];
    if (!Array.isArray(arr)) return false;
    var i;
    if (kind === 'filters') {
      for (i = 0; i < arr.length; i++) {
        var r;
        try { r = typeof arr[i] === 'function' ? arr[i](s) : false; } catch (e) { r = false; }
        if (!truthy(r)) return false;
      }
      return true;
    }
    if (kind === 'and') {
      for (i = 0; i < arr.length; i++) {
        var ra;
        try { ra = evalArg(arr[i]); } catch (e) { ra = false; }
        if (!ra) return false;
      }
      return true;
    }
    if (kind === 'or') {
      if (arr.length === 0) return true;
      for (i = 0; i < arr.length; i++) {
        var ro;
        try { ro = evalArg(arr[i]); } catch (e) { ro = false; }
        if (ro) return true;
      }
      return false;
    }
    for (i = 0; i < arr.length; i++) {
      var rn;
      try { rn = evalArg(arr[i]); } catch (e) { rn = false; }
      if (rn) return false;
    }
    return true;
  };
  var arg = Array.isArray(combination) ? { filters: combination } : combination;
  var ok = false;
  try { ok = evalArg(arg); } catch (e) { ok = false; }
  return {
    execute: function (cb) { if (ok && typeof cb === 'function') cb(s); return ok; }
  };
};
globalThis.__uiInputSurface = function (input) {
  var s = {};
  for (var k in input) {
    if (!Object.prototype.hasOwnProperty.call(input, k)) continue;
    // cursor stays a raw handle (getX/getY); `type` carries the direct kind
    // test; every other field is wrapped as an expression.
    s[k] = k === 'cursor' ? input[k]
         : k === 'type' ? globalThis.__uiInputType(input)
         : globalThis.__uiInputValue(input[k]);
  }
  // Narrowing guards: return the surface itself when the event matches the
  // kind, undefined otherwise.
  var t = input.type;
  s.isMousePress = function () { return (t === 'InputEventMouseButton' && input.pressed) ? s : undefined; };
  s.isMouseRelease = function () { return (t === 'InputEventMouseButton' && !input.pressed) ? s : undefined; };
  s.isMouseMotion = function () { return t === 'InputEventMouseMotion' ? s : undefined; };
  s.isKey = function () { return t === 'InputEventKey' ? s : undefined; };
  return s;
};
"#;

/// Owns a QuickJS runtime and its context. The context is declared before
/// the runtime so it is dropped first.
pub struct SimHost {
    pub ctx: Context,
    pub rt: Runtime,
}

static mut SIM_HOST: Option<&'static SimHost> = None;

fn replace_host(rt: Runtime, ctx: Context) -> &'static SimHost {
    unsafe {
        if let Some(old) = SIM_HOST {
            drop(Box::from_raw(old as *const SimHost as *mut SimHost));
        }
        let host = Box::leak(Box::new(SimHost { ctx, rt }));
        SIM_HOST = Some(host);
        host
    }
}

/// Evaluate the module entry from `files` once, in a fresh persistent
/// context, keeping the effect closures live for later iterations.
pub fn install(files: &HashMap<String, String>) -> Result<()> {
    let source = select_entry_source(files);
    if source.is_empty() {
        reset();
        return Ok(());
    }
    let rt = create_runtime()?;
    let ctx = create_context(&rt)?;
    // Seed the LXM PRNG (number.random) before the host is built, so the
    // IIFE that initializes the PRNG state reads it. When the host never set a
    // seed this is skipped and the PRNG keeps its 0x7FFFFFFF default.
    if let Some(seed) = crate::state::lxm_seed() {
        ctx.with(|c| c.eval::<(), _>(format!("globalThis.__lxmSeed = {seed};")))
            .map_err(|e| anyhow::anyhow!("lxm seed install failed: {:?}", e))?;
    }
    install_host_api(&ctx)?;
    // .ui layer: transport + node registries + live host.ui factories, all
    // installed before the module entry declares nodes.
    let bundle = [
        UI_LAYER,
        include_str!("../../../ui/ui/host.js"),
        UI_PREWIRE,
    ]
    .join("\n");
    ctx.with(|c| c.eval::<(), _>(bundle))
        .map_err(|e| anyhow::anyhow!("ui layer install failed: {:?}", e))?;
    eval_entry_in_ctx(&ctx, &source)
        .map_err(|e| anyhow::anyhow!("module entry install failed: {:?}", e))?;
    // The module's own log lines are already surfaced by the extraction
    // pipeline; flushing them here would duplicate them. The install-time
    // entries are dropped by the per-run `__logs` reset in the effect path.
    crate::js_host_api::entity_access::install(&ctx)?;
    replace_host(rt, ctx);
    runtime_log!("sim: module installed in persistent context");
    Ok(())
}

/// Install while holding the ctx guard so the persistent-context swap in
/// `replace_host` cannot race an in-flight `sim_with` on the iteration thread.
pub fn install_locked(files: &HashMap<String, String>) -> Result<()> {
    let _guard = CTX_GUARD.lock().unwrap();
    install(files)
}

/// The persistent context, if a module has been installed.
pub fn ctx() -> Option<&'static Context> {
    unsafe { SIM_HOST.map(|h| &h.ctx) }
}

/// The persistent QuickJS `Context` is shared by the background iteration
/// thread (behavior machine, effect dispatch) and the main/UI thread (`.ui`
/// tick, clicks, actor/client-state writes). rquickjs `Context::with` borrows
/// an interior `RefCell`, so two threads calling it at once panic with
/// "RefCell already borrowed". This guard is the single serialization point:
/// every sim-context `with` below goes through `sim_with`, which holds it.
/// `sim_with` is a leaf (it never re-enters itself), so the guard is never
/// held across a nested acquisition and no call deadlocks on it.
static CTX_GUARD: Mutex<()> = Mutex::new(());

/// Run `f` against the shared sim Context while holding `CTX_GUARD`.
pub fn sim_with<R, F>(ctx: &Context, f: F) -> R
where
    F: FnOnce(rquickjs::Ctx<'_>) -> R,
{
    let _guard = CTX_GUARD.lock().unwrap();
    ctx.with(|c| {
        let result = f(c.clone());
        // Registration-time messages are delivered at the next persistent sim
        // invocation (normally the next game-loop tick, at most one tick late).
        // Take them under the guard alongside action/effect/behavior/UI messages.
        drain_ui_messages(&c);
        result
    })
}

/// Take pending messages from either a persistent or fresh QuickJS context.
pub(crate) fn drain_ui_messages(c: &rquickjs::Ctx<'_>) {
    let raw = c.eval::<String, _>("JSON.stringify((function(){var m=globalThis.__pendingUiMessages; globalThis.__pendingUiMessages=[]; return m == null ? [] : m;})())");
    match raw.ok().and_then(|s| serde_json::from_str::<Vec<serde_json::Value>>(&s).ok()) {
        Some(messages) => {
            let mut queue = crate::state::action_messages().lock().unwrap();
            for message in messages {
                if let Some(message) = message.as_str() {
                    queue.push(serde_json::json!({"message": message}));
                } else {
                    runtime_log!("appendErrorMessage: ignoring malformed message");
                }
            }
        }
        None => runtime_log!("appendErrorMessage: ignoring malformed message queue"),
    }
}

/// Stash a typed input payload for the named effect in the persistent sim
/// context, so that when the effect fires, `prepare(context, input)` receives
/// `input` = payload. No-op if no module is installed. Used by the action
/// paths (FFI publish, plan walker) that queue an effect by name and must also
/// carry its payload into the typed `prepare` flow.
pub fn stash_effect_input(name: &str, payload: serde_json::Value) {
    if let Some(ctx) = ctx() {
        let name_json = serde_json::to_string(name).unwrap_or_else(|_| "\"\"".to_string());
        let payload_json = serde_json::to_string(&payload)
            .unwrap_or_else(|_| "{}".to_string());
        let _ = sim_with(ctx, |c| c.eval::<(), _>(format!(
            "globalThis.__effectInputs = globalThis.__effectInputs || {{}};\
             globalThis.__effectInputs[{name_json}] = {payload_json};"
        )));
    }
}

/// Drop the persistent context, if any.
pub fn reset() {
    unsafe {
        if let Some(old) = SIM_HOST {
            SIM_HOST = None;
            drop(Box::from_raw(old as *const SimHost as *mut SimHost));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::UI_PREWIRE;

    /// The input-view condition reader (the local `read` inside `cond()`,
    /// reached through the view's `and`/`or`) shares one contract with
    /// `__condToBool`: a plain boolean passes through; an object is read
    /// ONLY through its ifTrue/ifFalse branch surface; anything else —
    /// bare objects, numbers, null — reads as false, never by truthiness.
    #[test]
    fn ui_input_cond_reader_passes_plain_booleans() {
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        let out = ctx.with(|c| {
            c.eval::<(), _>(UI_PREWIRE).unwrap();
            c.eval::<String, _>(r#"
              (function () {
                var input = { type: 'InputEventMouseButton', pressed: true, doubleClick: false, canceled: false };
                var view = globalThis.__uiInputType(input).isMouseButton();
                function readOf(o) {
                  var out;
                  view.and(o).ifTrue(function () { out = 'T'; }).or(function () { out = 'F'; });
                  return out;
                }
                return JSON.stringify([
                  readOf(true),
                  readOf(false),
                  readOf({}),
                  readOf(null),
                  readOf(1)
                ]);
              })()
            "#).unwrap()
        });
        // m = (kind === input.type) = true, so `and(o)` reduces to read(o):
        // booleans pass through; a bare object / null / number read false.
        assert_eq!(out, r#"["T","F","F","F","F"]"#);
    }
}
