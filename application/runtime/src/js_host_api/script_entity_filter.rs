// Shared entity-filter runtime: recursive FilterArg evaluation over the live
// entity data, installed in every host context. Filters are plain FilterArg
// objects (see plans/entity-filter.md); anything else — plain strings, bare
// functions, { id: fn }, null — is malformed (logged, no matches, never a
// first-entity fallback).
//
// FilterArg: a plain object with exactly one of four keys:
//   { filters: FilterLambda[] }  every lambda must yield a truthy condition
//   { and: FilterArg[] }         every child must match
//   { or: FilterArg[] }          at least one child must match
//   { not: FilterArg[] }         no child may match
// Empty arrays match everything (vacuous truth).
//
// FilterLambda: (e: EntityExpression) => ConditionExpression, where e is the
// per-entity query surface (__entityProxy): id StringExpression,
// number_map/string_map MaybeExpression lookups, named members and areas.
// The condition extraction idiom:
//   e.number_map.get("hp").map(v => v.isLessThan(3)).orElse(condition.of(false))
// The lookups hand the callback a value wrapper carrying the expression's
// comparison/mutation surface; comparisons return condition objects
// ({__isCondition, ifTrue, ifFalse, ...}) read by __condToBool — the raw
// boolean is reachable only through the branches, never as a property.

pub fn host_api_script_entity_filter() -> &'static str {
    r#"(function () {
  'use strict';

  var entityReference = Symbol('entityReference');
  globalThis.__entityReferenceId = function (value) {
    return value && typeof value === 'object' ? value[entityReference] : undefined;
  };
  globalThis.__markEntityReference = function (entity, id) {
    Object.defineProperty(entity, entityReference, { value: id });
    entity.isSameEntity = function (other) {
      return conditionOf(id === globalThis.__entityReferenceId(other), entity);
    };
    return entity;
  };
  globalThis.__encodeEntityReferences = function (key, value) {
    var id = globalThis.__entityReferenceId(this[key]);
    return id === undefined ? value : { __entityRef: id };
  };
  globalThis.__decodeEntityReferences = function (value) {
    if (!value || typeof value !== 'object') return value;
    if (typeof value.__entityRef === 'string' && Object.keys(value).length === 1) {
      return globalThis.__entityProxy(value.__entityRef);
    }
    if (Array.isArray(value)) return value.map(globalThis.__decodeEntityReferences);
    return Object.fromEntries(Object.keys(value).map(function (key) {
      return [key, globalThis.__decodeEntityReferences(value[key])];
    }));
  };

  function filterLog(msg) {
    try {
      globalThis.__logs = globalThis.__logs || [];
      globalThis.__logs.push(String(msg));
    } catch (e) { }
  }

  // Read a ConditionExpression as a boolean — the canonical shared reader
  // (the __lxmRejectDraw local fallback and the pending/scheduled contexts
  // mirror this contract). A plain boolean passes through; an object is read
  // ONLY through its ifTrue/ifFalse branch surface (the raw boolean is not a
  // property of the condition object — it is only reachable through the
  // branches); anything else — a bare object (e.g. a Maybe), numbers,
  // strings, null — reads as false, never by truthiness.
  globalThis.__condToBool = function (c) {
    if (typeof c === 'boolean') return c;
    if (c !== null && typeof c === 'object') {
      var out = null;
      if (typeof c.ifTrue === 'function') {
        try { c.ifTrue(function () { out = true; }); } catch (e) { }
      }
      if (typeof c.ifFalse === 'function') {
        try { c.ifFalse(function () { out = false; }); } catch (e) { }
      }
      if (out !== null) return out === true;
    }
    return false;
  };

  // A condition object over a concrete boolean (the runtime shape of
  // ConditionExpression; cf. the host's condition.of factory). Carries the
  // asserted value through the ifTrue/ifFalse branch callbacks; the
  // __isCondition marker lets hosts classify a condition without reading
  // its boolean.
  function conditionOf(b, carried) {
    b = !!b;
    return {
      __isCondition: true,
      __carried: carried,
      and: function (o) { return conditionOf(b && globalThis.__condToBool(o), carried); },
      or: function (o) { return conditionOf(b || globalThis.__condToBool(o), carried); },
      negate: function () { return conditionOf(!b, carried); },
      ifTrue: function (cb) {
        var primary = (b && typeof cb === 'function') ? cb(carried) : undefined;
        return { or: function (cb2) { return b ? primary : (typeof cb2 === 'function' ? cb2(carried) : undefined); } };
      },
      ifFalse: function (cb) {
        var primary = (!b && typeof cb === 'function') ? cb(carried) : undefined;
        return { or: function (cb2) { return !b ? primary : (typeof cb2 === 'function' ? cb2(carried) : undefined); } };
      }
    };
  }

  globalThis.__conditionOf = conditionOf;

  // ---- the collision world driver (the pathfinding family's advance()
  // walks through it; the collision family's area queries snapshot the
  // same world) ----

  // The decision-3 footprint error (mover registers no area).
  globalThis.__collisionNoAreaMessage = function (collision, id) {
    return 'runtime.extensions: collision "' + collision.key + '": mover "' + id +
      '" registers no area (getArea) — every mover needs a footprint';
  };

  // One tick's collision-world snapshot: the entities-filter-selected
  // participants (the predicates re-run against live store state), the
  // getArea registration under reserved names (absent / empty => the entity
  // collides with nothing; stale higher indices are cleared), the per-
  // encounter isStatic verdicts (each participant's OWN stamped world wins —
  // the rockAnchor pattern; the shared world's isStatic is the fallback;
  // undeclared => static blocks), the contact-table key (the COLLISION
  // __instance + key: two pathfinding declarations referencing the same
  // world share ONE table, decision 2) and the §3b passes cap.
  globalThis.__collisionWorldSnapshot = function (collision) {
    var participants = [];
    var arg = globalThis.__normalizeEntityFilter
      ? globalThis.__normalizeEntityFilter(collision.entities)
      : { malformed: true };
    if (!arg.malformed && globalThis.__evalEntityFilter) {
      globalThis.__evalEntityFilter(collision.entities, false)
        .map(function (e) { return e.value; })
        .forEach(function (v) {
          if (typeof v === 'string' && participants.indexOf(v) < 0) participants.push(v);
        });
    }
    // getArea per participant, registered under reserved names.
    if (globalThis.__nativeSetArea) {
      var getArea = collision.getArea;
      participants.forEach(function (pid) {
        var areas = [];
        if (typeof getArea === 'function') {
          try {
            var made = getArea(globalThis.__entityProxy(pid));
            if (Array.isArray(made)) areas = made;
            else if (made && typeof made.forEach === 'function') made.forEach(function (a) { areas.push(a); });
          } catch (e) { areas = []; }
        }
        var polys = (globalThis.__readEntity(pid) || {}).polygons || {};
        Object.keys(polys).forEach(function (name) {
          if (name.indexOf('__collision:') === 0) {
            var idx = parseInt(name.slice('__collision:'.length), 10);
            if (!(idx < areas.length)) globalThis.__nativeSetArea(pid, name, '[]');
          }
        });
        for (var i = 0; i < areas.length; i++) {
          var pts = areas[i] && areas[i].__points;
          globalThis.__nativeSetArea(pid, '__collision:' + i, JSON.stringify(Array.isArray(pts) ? pts : []));
        }
      });
    }
    // The isStatic encounter verdicts: each participant's OWN stamped world
    // wins; the shared world's isStatic is the fallback; undeclared =>
    // static (blocks).
    var verdicts = {};
    var ownIsStatic = typeof collision.isStatic === 'function' ? collision.isStatic : null;
    participants.forEach(function (pid) {
      var reg = globalThis.__pfCollisionConfigs && globalThis.__pfCollisionConfigs[pid];
      var fn = reg && typeof reg.isStatic === 'function' ? reg.isStatic : ownIsStatic;
      var holds = true;
      if (fn) {
        // The verdict is the PARTICIPANT's own encounter verdict (its own
        // stamped world's, else the shared world's), evaluated against the
        // participant — not the mover.
        try { holds = globalThis.__condToBool(fn(globalThis.__entityProxy(pid))); } catch (e) { holds = true; }
      }
      verdicts[pid] = holds;
    });
    var world_key = (collision.__instance || '') + '|' + (collision.key || '');
    return {
      world: JSON.stringify({
        participants: participants,
        static_verdicts: verdicts,
        max_passes: collision.__maxPasses || 4
      }),
      world_key: world_key
    };
  };

  // The absent MaybeExpression.
  var absentMaybe = {
    isPresent: function () { return conditionOf(false, undefined); },
    isEmpty: function () { return conditionOf(true, undefined); },
    orElse: function (d) { return d; },
    ifPresent: function () { },
    map: function () { return absentMaybe; },
    flatMap: function () { return absentMaybe; }
  };

  // A present MaybeExpression: orElse -> expression wrapper (carrying the
  // value's comparison/mutation surface), ifPresent -> wrapper, map ->
  // a new maybe over the transformed value.
  function presentMaybe(raw, wrapper) {
    return {
      isPresent: function () { return conditionOf(true, wrapper); },
      isEmpty: function () { return conditionOf(false, wrapper); },
      orElse: function (d) { return wrapper; },
      ifPresent: function (cb) { if (typeof cb === 'function') cb(wrapper); },
      map: function (fn) {
        var r;
        try { r = fn(wrapper); } catch (e) { return absentMaybe; }
        return {
          isPresent: function () { return conditionOf(true, r); },
          isEmpty: function () { return conditionOf(false, r); },
          orElse: function (d) { return r; },
          ifPresent: function (cb) { if (typeof cb === 'function') cb(r); },
          map: function (fn2) {
            var r2;
            try { r2 = fn2(r); } catch (e2) { return absentMaybe; }
            return presentMaybe(r2, r2);
          }
        };
      }
    };
  }

  // A NumberExpression value over a concrete number: comparisons return
  // condition objects, arithmetic returns new values. Carries _raw for
  // extraction and valueOf so plain arithmetic still coerces.
  function numValue(v) {
    v = Number(v);
    function numOf(x) {
      return (typeof x === 'object' && x !== null)
        ? (x._raw !== undefined ? x._raw : x.value) : x;
    }
    var self = {
      _raw: v,
      value: v,
      valueOf: function () { return v; },
      of: function (x) { return numValue(numOf(x)); },
      toString: function () { return String(v); },
      toJSON: function () { return v; },
      isGreaterThan: function (t) { return conditionOf(v > Number(numOf(t)), self); },
      isLessThan: function (t) { return conditionOf(v < Number(numOf(t)), self); },
      isGreaterOrEqualTo: function (t) { return conditionOf(v >= Number(numOf(t)), self); },
      isLessOrEqualTo: function (t) { return conditionOf(v <= Number(numOf(t)), self); },
      isEqualTo: function (t) { return conditionOf(v === Number(numOf(t)), self); },
      isNotEqualTo: function (t) { return conditionOf(v !== Number(numOf(t)), self); },
      sum: function (d) { return numValue(v + Number(numOf(d))); },
      subtract: function (d) { return numValue(v - Number(numOf(d))); },
      multiply: function (d) { return numValue(v * Number(numOf(d))); },
      divide: function (d) { return numValue(v / Number(numOf(d))); },
      modulo: function (d) { return numValue(v % Number(numOf(d))); },
      toStringExpression: function () { return String(v); }
    };
    return self;
  }

  // ArrayReadOnlyExpression over concrete values (mapped results): length/
  // count as number values, map transforms into a new value list,
  // exactlyOne -> a Maybe over the single element.
  globalThis.__makeValueList = function (values, elementWrap) {
    if (!Array.isArray(values)) values = [];
    elementWrap = elementWrap || function (v) { return v; };
    return {
      of: function () {
        var args = Array.prototype.slice.call(arguments);
        return globalThis.__makeValueList(args, function (v) { return v; });
      },
      map: function (cb) {
        var out = [];
        if (typeof cb === 'function') {
          for (var i = 0; i < values.length; i++) {
            try { out.push(cb(elementWrap(values[i]), i)); } catch (e) { }
          }
        }
        return globalThis.__makeValueList(out, function (v) { return v; });
      },
      findBy: function (filter) {
        var arg = globalThis.__normalizeEntityFilter(filter);
        var out = [];
        if (arg.malformed) filterLog('___filter-malformed');
        else for (var i = 0; i < values.length; i++) {
          if (elementWrap === globalThis.__entityProxy && !globalThis.__readEntity(values[i])) continue;
          if (globalThis.__evalFilterArg(arg, elementWrap(values[i]))) out.push(values[i]);
        }
        return globalThis.__makeValueList(out, elementWrap);
      },
      hasEntity: function (filter) {
        var arg = globalThis.__normalizeEntityFilter(filter);
        if (arg.malformed) { filterLog('___filter-malformed'); return conditionOf(false); }
        for (var i = 0; i < values.length; i++) {
          if (elementWrap === globalThis.__entityProxy && !globalThis.__readEntity(values[i])) continue;
          if (globalThis.__evalFilterArg(arg, elementWrap(values[i]))) return conditionOf(true);
        }
        return conditionOf(false);
      },
      forEach: function (cb) {
        if (typeof cb !== 'function') return;
        for (var i = 0; i < values.length; i++) {
          try { cb(elementWrap(values[i]), i); } catch (e) { }
        }
      },
      size: function () { return values.length; },
      length: function () { return numValue(values.length); },
      count: function () { return numValue(values.length); },
      get: function (index) {
        var i = Number(index);
        if (isNaN(i)) i = 0;
        if (i < 0 || i >= values.length) return absentMaybe;
        return presentMaybe(values[i], elementWrap(values[i]));
      },
      randomElement: function () {
        if (values.length === 0) return absentMaybe;
        var i = Math.floor(globalThis.__lxmNext() * values.length);
        if (i >= values.length) i = values.length - 1;
        return presentMaybe(values[i], elementWrap(values[i]));
      },
      exactlyOne: function () {
        if (values.length === 1) return presentMaybe(values[0], elementWrap(values[0]));
        return absentMaybe;
      }
    };
  };

  // The per-entity query surface handed to FilterLambda predicates and list
  // element accessors.
  globalThis.__entityProxy = function (id, mutable) {
    function read() { return globalThis.__readEntity(id) || {}; }
    var eid = id;

    function numberMaybe(key) {
      var nm = read().numberMap || {};
      if (!Object.prototype.hasOwnProperty.call(nm, key)) return absentMaybe;
      function numOf(x) { return (typeof x === 'object' && x !== null) ? (x._raw !== undefined ? x._raw : x.value) : x; }
      // Live read: the wrapper re-reads the entity's number map on every
      // access, so an expression held across ticks (e.g. a panel position
      // axis re-evaluated each tick) tracks later mutations of the field.
      var live = function () { return (read().numberMap || {})[key]; };
      function wrap(gv) {
        var self = {
          get _raw() { return gv(); },
          get value() { return gv(); },
          of: function (x) { return wrap(function () { return Number(numOf(x)); }); },
          toString: function () { return String(gv()); },
          toJSON: function () { return gv(); },
          isGreaterThan: function (t) { return conditionOf(Number(gv()) > Number(numOf(t)), self); },
          isLessThan: function (t) { return conditionOf(Number(gv()) < Number(numOf(t)), self); },
          isGreaterOrEqualTo: function (t) { return conditionOf(Number(gv()) >= Number(numOf(t)), self); },
          isLessOrEqualTo: function (t) { return conditionOf(Number(gv()) <= Number(numOf(t)), self); },
          isEqualTo: function (t) { return conditionOf(Number(gv()) === Number(numOf(t)), self); },
          isNotEqualTo: function (t) { return conditionOf(Number(gv()) !== Number(numOf(t)), self); },
          sum: function (d) { return wrap(function () { return Number(gv()) + Number(numOf(d)); }); },
          subtract: function (d) { return wrap(function () { return Number(gv()) - Number(numOf(d)); }); },
          multiply: function (d) { return wrap(function () { return Number(gv()) * Number(numOf(d)); }); },
          divide: function (d) { return wrap(function () { return Number(gv()) / Number(numOf(d)); }); },
          modulo: function (d) { return wrap(function () { return Number(gv()) % Number(numOf(d)); }); },
          toStringExpression: function () {
            var sv = String(gv());
            function strWrap(s) {
              return {
                _raw: s, value: s,
                of: function (x) { return strWrap(String(typeof x === 'object' && x !== null ? (x._raw !== undefined ? x._raw : x.value) : x)); },
                toString: function () { return String(s); },
                toJSON: function () { return s; },
                isContaining: function (o) { return conditionOf(String(s).indexOf(String(typeof o === 'object' && o !== null ? (o._raw !== undefined ? o._raw : o.value) : o)) >= 0, { _raw: s }); },
                isContainingExactly: function (o) { return conditionOf(String(s) === String(typeof o === 'object' && o !== null ? (o._raw !== undefined ? o._raw : o.value) : o), { _raw: s }); },
                map: function (fn) { return strWrap(String(typeof fn === 'object' && fn !== null ? (fn._raw !== undefined ? fn._raw : fn.value) : fn)); },
                concat: function (o) { return strWrap(String(s) + String(typeof o === 'object' && o !== null ? (o._raw !== undefined ? o._raw : o.value) : o)); }
              };
            }
            return strWrap(sv);
          }
        };
        return self;
      }
      return presentMaybe(live(), wrap(live));
    }

    function wrapString(v) {
        var self = {
          _raw: v,
          value: v,
          of: function (x) { return wrapString(String(typeof x === 'object' && x !== null ? (x._raw !== undefined ? x._raw : x.value) : x)); },
          toString: function () { return String(v); },
          toJSON: function () { return v; },
          isContaining: function (o) { return conditionOf(String(v).indexOf(String(typeof o === 'object' && o !== null ? (o._raw !== undefined ? o._raw : o.value) : o)) >= 0, self); },
          isContainingExactly: function (o) { return conditionOf(String(v) === String(typeof o === 'object' && o !== null ? (o._raw !== undefined ? o._raw : o.value) : o), self); },
          map: function (s) { return wrapString(String(typeof s === 'object' && s !== null ? (s._raw !== undefined ? s._raw : s.value) : s)); },
          concat: function (o) { return wrapString(String(v) + String(typeof o === 'object' && o !== null ? (o._raw !== undefined ? o._raw : o.value) : o)); }
        };
        return self;
    }

    function textMaybe(key) {
      var tm = read().stringMap || {};
      if (!Object.prototype.hasOwnProperty.call(tm, key)) return absentMaybe;
      return presentMaybe(tm[key], wrapString(tm[key]));
    }

    var entity = globalThis.__markEntityReference({
      value: eid,
      toString: function () { return eid; },
      toJSON: function () { return eid; },
      id: wrapString(eid),
      number_map: { get: numberMaybe },
      string_map: { get: textMaybe },
      // polygon(name) selects one of the entity's declared areas for
      // rendering: a live-read handle that serializes (via toJSON, which the
      // host snapshot's JSON.stringify fires) to the area's point list
      // [[x,y],...], or null when the entity declares no such area. The UI
      // engine translates those points into view-local space; a null polygon
      // draws the 1x1 fallback. Unlike number_map.get this is geometry, not a
      // filter value, so it carries no expression combinators.
      polygon: function (name) {
        return {
          get value() { var p = (read().polygons || {})[name]; return Array.isArray(p) ? p : null; },
          toJSON: function () { var p = (read().polygons || {})[name]; return Array.isArray(p) ? p : null; }
        };
      },
      getEntitiesInsideArea: function (areaName) {
        var name = globalThis.__entityId(areaName);
        var ids = name !== undefined && globalThis.__nativeInsideArea
          ? JSON.parse(globalThis.__nativeInsideArea(id, name)) : [];
        return globalThis.__makeValueList(ids, globalThis.__entityProxy);
      },
      members: function (name) {
        var lists = read().entityListMap;
        return globalThis.__makeValueList(lists && lists[name], globalThis.__entityProxy);
      },
      parentsInKey: function (keyTest) {
        var ids = globalThis.__entityIds();
        var owners = [];
        for (var i = 0; i < ids.length; i++) {
          var owner = globalThis.__readEntity(ids[i]);
          var lists = owner && owner.entityListMap || {};
          var keys = Object.keys(lists);
          for (var j = 0; j < keys.length; j++) {
            if (!Array.isArray(lists[keys[j]]) || lists[keys[j]].indexOf(eid) < 0) continue;
            try {
              var result = keyTest(wrapString(keys[j]));
              // Primitive strings and numbers are not conditions and read
              // as false (the strict branch-only condition protocol).
              if ((typeof result === 'boolean' || (result && typeof result === 'object')) &&
                  globalThis.__condToBool(result)) {
                if (owners.indexOf(ids[i]) < 0) owners.push(ids[i]);
              }
            } catch (e) { }
          }
        }
        owners.sort();
        return globalThis.__makeValueList(owners, globalThis.__entityProxy);
      }
    }, eid);
    function extensionView(list, mode) {
      globalThis.__vector2BlueprintFactory.validateList(list);
      var extensions = Object.create(null);
      function numberOf(value) {
        if (value && typeof value === 'object') value = value._raw !== undefined ? value._raw : value.value;
        return typeof value === 'number' && isFinite(value) && Math.abs(value) < 9223372036854775808 ? Math.trunc(value) : NaN;
      }
      function point(v) {
        var x = numberOf(v && v.x), y = numberOf(v && v.y);
        if (!isFinite(x) || !isFinite(y)) throw new Error('runtime.extensions: vector2 value must be finite numbers');
        return [x, y];
      }
      function magnitude(x, y) { return Math.min(Math.trunc(Math.sqrt(x*x + y*y)), 9223372036854775807); }
      function bam(x, y) {
        var v = Math.atan2(y, x) * 65536 / (2 * Math.PI);
        return ((v % 65536) + 65536) % 65536;
      }
      function roundedBam(x, y) { return Math.round(bam(x, y)) % 65536; }
      // Per-family operations builders, keyed by the blueprint's family
      // discriminator `__family` (set by the runtime blueprint factory; the
      // pathfinding factory tags 'pathfinding'). Absent => the vector2
      // family, so legacy or manually-built blueprints keep vector2 behavior
      // byte-identically. Each builder closes over (id, entity, mutable) and
      // returns the operations object for ONE blueprint in ONE mode.
      var extensionFamilies = {
        vector2: function (blueprint, mode) {
          function access(op, x, y) { return globalThis.__vector2Access(id, blueprint, op, x, y); }
          function currentAngle() {
            var v = access('get');
            return roundedBam(v[0], v[1]);
          }
          var operations = {
            get: function () { var v = access('get'); return { x: numValue(v[0]), y: numValue(v[1]) }; },
            length: function () { var v = access('get'); return numValue(magnitude(v[0], v[1])); },
            angleBinaryMeasurement: function () { return numValue(currentAngle()); },
            angleDegree: function (decimals) {
              var d = decimals === undefined ? 0 : numberOf(decimals);
              if (!isFinite(d) || d < 0 || d > 13) throw new Error('runtime.extensions: vector2 angleDegree decimals must be an integer between 0 and 13');
              return numValue(Math.trunc((currentAngle() * 45 / 8192) * Math.pow(10, d)));
            },
            distanceTo: function (p) {
              var v = access('get'), q = point(p);
              return numValue(magnitude(q[0]-v[0], q[1]-v[1]));
            }
          };
          if (mode === 'effect' && mutable) {
            function write(op, v) {
              var p = point(v);
              var next = access(op, p[0], p[1]);
              var state = blueprint.state || {};
              if (typeof state.x === 'function') state.x(entity, numValue(next[0]));
              if (typeof state.y === 'function') state.y(entity, numValue(next[1]));
            }
            operations.setCoordinates = function (v) { write('set', v); };
            function finite(value) {
              if (value && typeof value === 'object') value = value._raw !== undefined ? value._raw : value.value;
              if (typeof value !== 'number' || !isFinite(value)) throw new Error('runtime.extensions: vector2 value must be finite numbers');
              return value;
            }
            function polar(rad, length) {
              length = numberOf(length);
              if (!isFinite(length)) throw new Error('runtime.extensions: vector2 value must be finite numbers');
              write('set', {x: Math.trunc(length * Math.cos(rad)), y: Math.trunc(length * Math.sin(rad))});
            }
            operations.setAngleBinaryMeasurement = function (angle, length) {
              var value = Math.trunc(finite(angle));
              var wrapped = ((value % 65536) + 65536) % 65536;
              polar(wrapped * 2 * Math.PI / 65536, length);
            };
            operations.setAngleDegrees = function (angle, length) {
              polar(finite(angle) * Math.PI / 180, length);
            };
          }
          return operations;
        },
        // Pathfinding family: read ops (get/goal/arrived/active) are always
        // available; setGoal/clearGoal/advance exist only in effect mode on
        // mutable entities. The action phase yields NO pathfinding mutation
        // ops (actions only emit effects) — reads remain, per the mode table.
        // The collision surface (participants, getArea, isStatic, the §3b
        // contact resolution) lives on the REQUIRED collision reference
        // (`blueprint.collision` — a world from runtime.extensions.collision).
        pathfinding: function (blueprint, mode) {
          // Stamp this declaration's collision world on the entity, so a
          // walker can consult the STATIC's own isStatic verdict per
          // encounter (a separately configured static instance — the §2a
          // rockAnchor pattern — overrides the shared world's default).
          if (blueprint.collision) {
            var reg = globalThis.__pfCollisionConfigs || (globalThis.__pfCollisionConfigs = {});
            reg[id] = blueprint.collision;
          }
          function routeState() {
            if (!globalThis.__nativePathState) throw new Error('runtime.extensions: pathfinding requires the native entity bridge');
            return JSON.parse(globalThis.__nativePathState(id, blueprint.key));
          }
          // The module-facing target view: the goal x/y are the stored i64
          // INTEGER world units (decision 21 — exact in f64 up to 2^53); the
          // speed display is the stored Q16 rate divided back to world units
          // per tick.
          function targetView(s) {
            return {
              groupId: wrapString(s.group),
              x: numValue(s.goal ? s.goal[0] : 0),
              y: numValue(s.goal ? s.goal[1] : 0),
              speed: numValue(s.speed / 65536)
            };
          }
          var operations = {
            get: function () {
              var s = routeState();
              var g = s.has_goal ? s.goal : [blueprint.__initial.x, blueprint.__initial.y];
              return { x: numValue(g[0]), y: numValue(g[1]) };
            },
            goal: function () {
              var s = routeState();
              if (!s.has_goal) return absentMaybe;
              var t = targetView(s);
              return presentMaybe(t, t);
            },
            arrived: function () {
              var s = routeState();
              return conditionOf(!!(s.has_goal && !s.has_route && s.at_goal));
            },
            active: function () {
              var s = routeState();
              if (!s.has_route) return absentMaybe;
              var t = targetView(s);
              return presentMaybe(t, t);
            }
          };
          if (mode === 'effect' && mutable) {
            function fireGoal(maybeValue) {
              var state = blueprint.state || {};
              if (typeof state.goal === 'function') state.goal(entity, maybeValue);
            }
            function firePosition(x, y) {
              var state = blueprint.state || {};
              if (typeof state.x === 'function') state.x(entity, numValue(x));
              if (typeof state.y === 'function') state.y(entity, numValue(y));
            }
            function finiteNumber(value, what) {
              if (value && typeof value === 'object') value = value._raw !== undefined ? value._raw : value.value;
              if (typeof value !== 'number' || !isFinite(value)) {
                throw new Error('runtime.extensions: pathfinding target must carry finite numeric ' + what);
              }
              return value;
            }
            function routeTargetOf(t) {
              if (!t || typeof t !== 'object') throw new Error('runtime.extensions: pathfinding target must be { groupId, x, y, speed }');
              // groupId is an optional label (it no longer addresses the walk
              // world's bounds); speed is an optional per-order override — the
              // blueprint's required speed lambda supplies the rate.
              var groupId = t.groupId === undefined || t.groupId === null ? '' : globalThis.__entityId(t.groupId);
              if (groupId !== '' && (typeof groupId !== 'string' || groupId.length === 0)) {
                throw new Error('runtime.extensions: pathfinding target must carry a non-empty groupId');
              }
              return {
                groupId: groupId,
                x: finiteNumber(t.x, 'x'),
                y: finiteNumber(t.y, 'y'),
                speed: t.speed === undefined || t.speed === null ? undefined : finiteNumber(t.speed, 'speed')
              };
            }
            operations.setGoal = function (t) {
              var target = routeTargetOf(t);
              // i64 INTEGER world units (decision 21): the goal x/y are world
              // positions in integer units — the bridge rounds the f64
              // boundary values (half away from zero); the precision knob is
              // the declaration scale (bigger world/shapes => more precision).
              var r = JSON.parse(globalThis.__nativePathSetGoal(id, blueprint.key, target.groupId, target.x, target.y, target.speed === undefined ? NaN : target.speed));
              if (r.fired === 'set') fireGoal(presentMaybe(targetView(r), targetView(r)));
            };
            operations.clearGoal = function () {
              var wkey = blueprint.collision.__instance + '|' + blueprint.collision.key;
              var r = JSON.parse(globalThis.__nativePathClearGoal(id, blueprint.key, wkey));
              if (r.fired) fireGoal(absentMaybe);
            };
            // One tick: the collision world's participant snapshot (filter
            // evaluation, getArea registration under reserved names, the
            // per-encounter isStatic verdicts — the shared driver), the
            // effective rate (per-order override or the config speed
            // lambda), then the native §3b tick pipeline + A* step with the
            // chord resolved through the collision service.
            operations.advance = function () {
              var snap = globalThis.__collisionWorldSnapshot(blueprint.collision);
              // The effective rate: the per-order override, else the config
              // speed lambda (the walker's rate source). The lambda's result
              // is a number expression wrapper OR a raw number (the sim-entry
              // shim's number.of is the identity) — unwrap both. The f64 rate
              // expression converts to the i64 Q16 units/tick domain by
              // ROUNDING (the Math.round below — decision 21).
              var st = routeState();
              var rate;
              if (st.speed_override) {
                rate = st.speed / 65536;
              } else {
                var v = blueprint.speed(globalThis.__entityProxy(id));
                var raw = v && typeof v === 'object'
                  ? (v._raw !== undefined ? v._raw : v.value)
                  : v;
                rate = typeof raw === 'number' && isFinite(raw) ? raw : 0;
              }
              var r = JSON.parse(globalThis.__nativePathAdvance(id, blueprint.key, snap.world_key, Math.round(rate * 65536), snap.world));
              if (r.error === 'no_area') throw new Error(globalThis.__collisionNoAreaMessage(blueprint.collision, id));
              var state = blueprint.state || {};
              if (r.step) {
                firePosition(r.x, r.y);
                // The moving flag fires per movement step (the x/y cadence).
                if (typeof state.isMoving === 'function') state.isMoving(entity, conditionOf(true));
              }
              // Goal-empty fires on arrival (route done, goal retained inert)
              // and on any clear transition (clearGoal-equivalent inside
              // advance: speed<=0 stop, or the exhausted-open-set clear);
              // the moving flag clears with the walk.
              if (r.arrived || r.goal_cleared) {
                fireGoal(absentMaybe);
                if (typeof state.isMoving === 'function') state.isMoving(entity, conditionOf(false));
              }
            };
          }
          return operations;
        },
        // Collision family (plans/collision-extension-spec.md decisions 6
        // + 12): the READ ops `overlaps()` (the contact set — the ids frozen
        // or gliding with this entity) and the decision-10/11 area queries
        // `overlapsAny(area)` / `overlapArea(area)` / `overlappingEntities(area)`
        // are available in EVERY phase — and are the family's WHOLE surface:
        // collision is query + contact, movement is pathfinding-only
        // (decision 12 removed the `moveTo` mutation op and the world's
        // `state` config with it; the chord pipeline stays shared internally
        // — the pathfinding advance() still resolves chords through the
        // CollisionWorld service).
        collision: function (blueprint, mode) {
          // Stamp this world on the entity (the separately configured static
          // pattern: the static's OWN stamped world's isStatic verdict wins
          // the walker's per-encounter lookup).
          var reg = globalThis.__pfCollisionConfigs || (globalThis.__pfCollisionConfigs = {});
          reg[id] = blueprint;
          // The decision-10 area queries: the query area is ENTITY-LOCAL —
          // its world polygon is the points translated by the viewer's LIVE
          // x/y (the native op does the translation); the results wrap into
          // the areaBlueprint.js shape (__points / getSize / toJSON).
          function areaPoints(area, op) {
            if (!area || !Array.isArray(area.__points) || area.__points.length < 3) {
              throw new Error('runtime.extensions: collision "' + blueprint.key + '" ' + op + ' requires an area expression (runtime.area builder)');
            }
            return area.__points;
          }
          function makeAreaExpression(points) {
            var minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
            for (var i = 0; i < points.length; i++) {
              var x = points[i][0], y = points[i][1];
              if (x < minX) minX = x;
              if (x > maxX) maxX = x;
              if (y < minY) minY = y;
              if (y > maxY) maxY = y;
            }
            return {
              __area: true,
              __points: points.map(function (p) { return [p[0], p[1]]; }),
              getSize: function () {
                return { width: numValue(maxX - minX), height: numValue(maxY - minY) };
              },
              toJSON: function () { return { points: points }; }
            };
          }
          var operations = {
            overlaps: function () {
              if (!globalThis.__nativeCollisionOverlaps) throw new Error('runtime.extensions: collision requires the native entity bridge');
              var wkey = (blueprint.__instance || '') + '|' + (blueprint.key || '');
              var ids = JSON.parse(globalThis.__nativeCollisionOverlaps(id, wkey));
              return globalThis.__makeValueList(Array.isArray(ids) ? ids : [], globalThis.__entityProxy);
            },
            // Decision 10: the FAST area query — strict-interior overlap of
            // the query area with ANY registered area of ANY participant
            // (the world union), excluding the viewer's own areas; touching
            // is NOT overlap. AABB broad phase + SAT first-hit, short-circuits
            // on the first hit, never computes an intersection polygon.
            overlapsAny: function (area) {
              if (!globalThis.__nativeCollisionTouchesAny) throw new Error('runtime.extensions: collision requires the native entity bridge');
              var pts = areaPoints(area, 'overlapsAny');
              var snap = globalThis.__collisionWorldSnapshot(blueprint);
              // The native returns the JSON string "true"/"false".
              var hit = globalThis.__nativeCollisionTouchesAny(id, JSON.stringify(pts), snap.world) === 'true';
              return conditionOf(hit);
            },
            // Decision 10: the FIRST overlap's intersection polygon
            // (deterministic order: sorted participant id, then area index);
            // none when free. Sutherland–Hodgman clipped; expressed in the
            // viewer's local frame (centre-anchored, with getSize).
            overlapArea: function (area) {
              if (!globalThis.__nativeCollisionFirstOverlap) throw new Error('runtime.extensions: collision requires the native entity bridge');
              var pts = areaPoints(area, 'overlapArea');
              var snap = globalThis.__collisionWorldSnapshot(blueprint);
              var r = JSON.parse(globalThis.__nativeCollisionFirstOverlap(id, JSON.stringify(pts), snap.world));
              var poly = r && r.poly;
              if (!Array.isArray(poly) || poly.length < 3) return absentMaybe;
              var expr = makeAreaExpression(poly);
              return presentMaybe(expr, expr);
            },
            // Decision 11: the ids of ALL participants whose registered
            // areas STRICTLY overlap the query — deduped, id-ascending (the
            // getEntitiesInsideArea convention). The broad phase only (AABB +
            // SAT per participant — no clipping); the viewer's own areas
            // excluded, the whole world union checked.
            overlappingEntities: function (area) {
              if (!globalThis.__nativeCollisionEntitiesInArea) throw new Error('runtime.extensions: collision requires the native entity bridge');
              var pts = areaPoints(area, 'overlappingEntities');
              var snap = globalThis.__collisionWorldSnapshot(blueprint);
              var ids = JSON.parse(globalThis.__nativeCollisionEntitiesInArea(id, JSON.stringify(pts), snap.world));
              return globalThis.__makeValueList(Array.isArray(ids) ? ids : [], globalThis.__entityProxy);
            }
          };
          return operations;
        }
      };
      list.forEach(function (blueprint) {
        var builder = extensionFamilies[blueprint.__family || 'vector2'];
        if (!builder) throw new Error('runtime.extensions: unknown extension family "' + blueprint.__family + '"');
        extensions[blueprint.key] = builder(blueprint, mode);
      });
      var view = Object.assign({}, entity, { extensions: extensions });
      return globalThis.__markEntityReference(view, eid);
    }
    entity.withReadOnlyExtensions = function (list) { return extensionView(list, 'read'); };
    entity.withEffectExtensions = function (context, list) { return extensionView(list, 'effect'); };
    entity.withActionExtensions = function (context, list) { return extensionView(list, 'action'); };
    if (!mutable) return entity;

    function selfProxy() { return globalThis.__entityProxy(id, true); }

    Object.assign(entity.number_map, {
        put: function (key, transform) {
          var current = numberMaybe(key);
          var result;
          try { result = transform(current); } catch (e) { return selfProxy(); }
          if (!result || typeof result !== 'object') return selfProxy();
          var isPresent;
          if (typeof result.isPresent === 'function') {
            isPresent = globalThis.__condToBool(result.isPresent());
          } else if ('value' in result) {
            isPresent = result.value !== undefined;
          } else {
            return selfProxy();
          }
          if (isPresent) {
            var raw;
            if (typeof result.orElse === 'function') { raw = result.orElse(result); }
            else { raw = result.value; }
            if (raw && typeof raw === 'object' && typeof raw._raw === 'number') { raw = raw._raw; }
            globalThis.__writeEntityField(id, "numberMap", key, Number(raw));
          } else {
            globalThis.__writeEntityField(id, "numberMap", key, undefined);
          }
          return selfProxy();
        },
        remove: function (key) {
          globalThis.__writeEntityField(id, "numberMap", key, undefined);
          return selfProxy();
        }
    });
    Object.assign(entity.string_map, {
        put: function (key, transform) {
          var current = textMaybe(key);
          var result;
          try { result = transform(current); } catch (e) { return selfProxy(); }
          if (!result || typeof result !== 'object') return selfProxy();
          var isPresent;
          if (typeof result.isPresent === 'function') {
            isPresent = globalThis.__condToBool(result.isPresent());
          } else if ('value' in result) {
            isPresent = result.value !== undefined;
          } else {
            return selfProxy();
          }
          if (isPresent) {
            var raw;
            if (typeof result.orElse === 'function') { raw = result.orElse(result); }
            else { raw = result.value; }
            if (raw && typeof raw === 'object' && typeof raw._raw === 'string') { raw = raw._raw; }
            globalThis.__writeEntityField(id, "stringMap", key, String(raw));
          } else {
            globalThis.__writeEntityField(id, "stringMap", key, undefined);
          }
          return selfProxy();
        },
        remove: function (key) {
          globalThis.__writeEntityField(id, "stringMap", key, undefined);
          return selfProxy();
        }
    });
    entity.addMember = function (name, ref) {
        globalThis.__changeMembership(id, name, ref, true);
        return globalThis.__entityProxy(id);
    };
    entity.removeMember = function (name, ref) {
        globalThis.__changeMembership(id, name, ref, false);
        return selfProxy();
    };
    return entity;
  };

  // One recursive rule over the FilterArg variants.
  globalThis.__evalFilterArg = function (arg, e) {
    if (!arg || typeof arg !== 'object' || typeof arg === 'function') return false;
    var keys = ['filters', 'and', 'or', 'not'];
    var present = [];
    for (var k = 0; k < keys.length; k++) {
      if (arg[keys[k]] !== undefined) present.push(keys[k]);
    }
    if (present.length !== 1) return false;
    var kind = present[0];
    var arr = arg[kind];
    if (!Array.isArray(arr)) return false;
    if (kind === 'filters') {
      for (var i = 0; i < arr.length; i++) {
        var f = arr[i];
        if (typeof f !== 'function') return false;
        var ok;
        try { ok = globalThis.__condToBool(f(e)); } catch (err) { ok = false; }
        if (!ok) return false;
      }
      return true;
    }
    if (kind === 'and') {
      for (var i = 0; i < arr.length; i++) {
        if (!globalThis.__evalFilterArg(arr[i], e)) return false;
      }
      return true;
    }
    if (kind === 'or') {
      if (arr.length === 0) return true;
      for (var i = 0; i < arr.length; i++) {
        if (globalThis.__evalFilterArg(arr[i], e)) return true;
      }
      return false;
    }
    // not
    for (var i = 0; i < arr.length; i++) {
      if (globalThis.__evalFilterArg(arr[i], e)) return false;
    }
    return true;
  };

  // Strict FilterArg validation: only a plain object with exactly one of the
  // four variant keys (array-valued) is accepted; everything else — plain
  // strings, functions, { id: fn }, null — is malformed.
  globalThis.__normalizeEntityFilter = function (filter) {
    if (!filter || typeof filter !== 'object' || typeof filter === 'function') {
      return { malformed: true };
    }
    var known = ['filters', 'and', 'or', 'not'];
    var count = 0;
    for (var i = 0; i < known.length; i++) {
      if (filter[known[i]] !== undefined) count++;
    }
    if (count !== 1) return { malformed: true };
    for (var j = 0; j < known.length; j++) {
      if (filter[known[j]] !== undefined && !Array.isArray(filter[known[j]])) {
        return { malformed: true };
      }
    }
    return filter;
  };

  // ListExpression-shaped result over the matched ids (deterministic order).
  globalThis.__makeEntityList = function (ids, mutable) {
    function wrap(id) { return globalThis.__entityProxy(id, mutable); }
    function degraded() {
      return {
        map: function () { return { orElse: function (d) { return d; } }; },
        flatMap: function () { return { orElse: function (d) { return d; } }; }
      };
    }
    function makeElement(index) {
      if (index < 0 || index >= ids.length) return degraded();
      var ee = wrap(ids[index]);
      return {
        map: function (cb) {
          if (typeof cb === 'function') {
            try { cb(ee); } catch (e) { }
          }
          return { orElse: function (d) { return d; } };
        },
        flatMap: function (fn) {
          var r = null;
          try { r = fn(ee); } catch (e) { }
          if (r && typeof r === 'object') {
            return {
              map: function (cb) {
                if (r && typeof r.map === 'function') return r.map(cb);
                return { orElse: function (d) { return d; } };
              },
              orElse: function (d) {
                if (r && typeof r.orElse === 'function') return r.orElse(d);
                return d;
              }
            };
          }
          return degraded();
        }
      };
    }
    return {
      map: function (cb) {
        var out = [];
        if (typeof cb === 'function') {
          for (var i = 0; i < ids.length; i++) {
            try { out.push(cb(wrap(ids[i]), i)); } catch (e) { }
          }
        }
        return globalThis.__makeValueList(out, function (v) { return v; });
      },
      forEach: function (cb) {
        for (var i = 0; i < ids.length; i++) {
          try { cb(wrap(ids[i]), i); } catch (e) { }
        }
      },
      size: function () { return ids.length; },
      length: function () { return ids.length; },
      count: function () { return globalThis.host.number.of(ids.length); },
      get: function (index) {
        var i = Number(index);
        if (isNaN(i)) i = 0;
        return makeElement(i);
      },
      ifPresent: function (cb) {
        if (ids.length > 0 && typeof cb === 'function') {
          cb(wrap(ids[0]));
        }
      },
      randomElement: function () {
        return {
          ifPresent: function (cb) {
            if (typeof cb !== 'function') return;
            if (ids.length > 0) {
              cb(wrap(ids[Math.floor(globalThis.__lxmNext() * ids.length)]));
            } else {
              cb(null);
            }
          }
        };
      },
      exactlyOne: function () {
        if (ids.length === 1) return presentMaybe(ids[0], wrap(ids[0]));
        return absentMaybe;
      }
    };
  };

  // The entry point every context's getEntityBy delegates to.
  globalThis.__evalEntityFilter = function (filter, mutable) {
    var arg = globalThis.__normalizeEntityFilter(filter);
    if (arg.malformed) {
      filterLog('___filter-malformed');
      return globalThis.__makeEntityList([]);
    }
    var ids = globalThis.__entityIds();
    // Fresh simulate_action contexts may only carry raw store rows (entities
    // recorded during action execution) without declaration entries.
    if (!globalThis.__nativeEntityIds && ids.length === 0) {
      var store = globalThis.__entityStore || [];
      for (var i = 0; i < store.length; i++) {
        var row = store[i];
        if (!row || typeof row !== 'object') continue;
        var rid = (typeof row.id === 'string' && row.id) ? row.id : null;
        if (!rid) {
          for (var key in row) {
            if (Object.prototype.hasOwnProperty.call(row, key)
                && typeof row[key] === 'string') { rid = key; break; }
          }
        }
        if (rid && ids.indexOf(rid) < 0) ids.push(rid);
      }
    }
    var matched = [];
    for (var j = 0; j < ids.length; j++) {
      if (globalThis.__evalFilterArg(arg, globalThis.__entityProxy(ids[j]))) {
        matched.push(ids[j]);
      }
    }
    // Deterministic order: entity IDs are read from a Rust map whose
    // iteration order is not stable, so index-dependent operations (randomElement,
    // get(index), ifPresent) would otherwise see a different element for the
    // same seed. Sorting by id makes the list order stable across installs.
    matched.sort();
    if (matched.length === 0) filterLog('___filter-no-match');
    return globalThis.__makeEntityList(matched, mutable);
  };

})();"#
}

#[cfg(test)]
mod tests {
    use crate::state::entity_map;

    // __condToBool — the canonical shared condition reader — reads a plain
    // boolean, the ifTrue/ifFalse branch surface, and NOTHING else: a bare
    // object (e.g. a Maybe), numbers, and strings read as false, never by
    // truthiness. Mirrors the lxm_prng local-fallback contract (the active
    // reader inside __lxmRejectDraw at runtime).
    #[test]
    fn cond_to_bool_reads_booleans_and_branches_only() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            // Plain booleans pass through.
            if (globalThis.__condToBool(true) !== true) throw Error('true');
            if (globalThis.__condToBool(false) !== false) throw Error('false');
            // The branch surface is the only object read path.
            if (globalThis.__condToBool(globalThis.__conditionOf(true)) !== true) throw Error('cond-true');
            if (globalThis.__condToBool(globalThis.__conditionOf(false)) !== false) throw Error('cond-false');
            // A bare truthy object (e.g. Maybe(false)) reads as false.
            if (globalThis.__condToBool({ value: true }) !== false) throw Error('bare object');
            if (globalThis.__condToBool({}) !== false) throw Error('empty object');
            // Primitives and null read as false.
            if (globalThis.__condToBool(5) !== false) throw Error('number');
            if (globalThis.__condToBool('x') !== false) throw Error('string');
            if (globalThis.__condToBool(null) !== false) throw Error('null');
            if (globalThis.__condToBool(undefined) !== false) throw Error('undefined');
        "#)).unwrap();
    }

    // `number_map.remove(key)` on the mutable entity proxy (next to `put`):
    // removes a present key, is a no-op on an absent key, and leaves the
    // entity's other keys untouched. Follows the entity_access.rs host-API
    // test style (install host API + native entity bridge, drive JS, then
    // assert on the Rust entity store).
    #[test]
    fn number_map_remove_deletes_key_and_noops_when_absent() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        crate::js_host_api::entity_access::install(&ctx).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            host.setEntity({ id: host.string.of('unit'), numberMap: { hp: 5, mp: 3 } });
            let m = __entityProxy('unit', true);
            if (m.number_map.get('hp').orElse(null).value !== 5) throw Error('seed');
            let out = m.number_map.remove('hp');
            // Consistent with put: the mutable proxy is returned for chaining.
            if (!out || typeof out.number_map !== 'object') throw Error('chain');
            if (__readEntity('unit').numberMap.hp !== undefined) throw Error('removed');
            // Absent key: no-op, no error, nothing created.
            m.number_map.remove('ghost');
            if (__readEntity('unit').numberMap.ghost !== undefined) throw Error('ghost');
            // Untouched keys survive.
            if (__readEntity('unit').numberMap.mp !== 3) throw Error('untouched');
            // The read-only proxy never exposes remove.
            if (__entityProxy('unit').number_map.remove) throw Error('ro capability');
        "#)).unwrap();
        let unit = entity_map().lock().unwrap().get("unit").unwrap().clone();
        assert!(!unit.number_map.contains_key("hp"));
        assert!(!unit.number_map.contains_key("ghost"));
        assert_eq!(unit.number_map.get("mp"), Some(&3.0));
    }

    // Removing from an unknown entity is also a no-op (the bridge looks the
    // entity up and bails when absent), matching put's tolerant behavior.
    #[test]
    fn number_map_remove_on_unknown_entity_is_noop() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        crate::js_host_api::entity_access::install(&ctx).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            __entityProxy('missing', true).number_map.remove('hp');
        "#)).unwrap();
        assert!(!entity_map().lock().unwrap().contains_key("missing"));
    }

    // `polygon(name)` on the entity proxy: a live-read handle that the host
    // snapshot's JSON.stringify serializes to the area's declared point list,
    // or to null when the entity declares no such area (areaOutlineView draws
    // a 1x1 fallback for null). Mirrors the render-lambda access path.
    #[test]
    fn polygon_accessor_serializes_to_points_or_null() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        crate::state::set_entity_area("room", "floor", vec![
            (0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0),
        ]);
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        crate::js_host_api::entity_access::install(&ctx).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(r#"
            let room = __entityProxy('room');
            // Present area: the snapshot's JSON.stringify serializes the live
            // handle to its declared point list.
            let pts = JSON.stringify({ polygon: room.polygon('floor') });
            if (pts !== '{"polygon":[[0,0],[10,0],[10,10],[0,10]]}') throw Error('points: ' + pts);
            // Absent area: serializes to null (the engine draws a 1x1 fallback).
            let none = JSON.stringify({ polygon: room.polygon('ghost') });
            if (none !== '{"polygon":null}') throw Error('absent: ' + none);
            // The live value getter agrees with toJSON.
            if (room.polygon('floor').value.length !== 4) throw Error('value len');
            if (room.polygon('ghost').value !== null) throw Error('value null');
        "#)).unwrap();
    }
}
