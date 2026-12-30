/** Collision extension blueprints, scoped to one declaring module host.
 *
 * Family discriminator: blueprints created here carry `__family: 'collision'`;
 * the entity extensionView dispatches on it (the pathfinding family CONSUMES a
 * collision blueprint by reference — `collision: <world>` on the pathfinding
 * config is REQUIRED and accepts only one of these). Validation mirrors
 * pathfindingBlueprint.js: non-empty string key, `entities` filter contract,
 * duplicate keys rejected per factory instance. Each factory instance also
 * stamps `__instance` (a per-instance discriminator so the runtime contact
 * tables of separate declarations stay separate; two pathfinding declarations
 * referencing the SAME collision blueprint share ONE contact table — one
 * physical world, decision 2 of plans/collision-extension-spec.md).
 *
 * Collision surface (the config):
 *   - `entities` (REQUIRED) — the world's total participant set as a filter
 *     expression (plain object with exactly one of filters/and/or/not, each
 *     array-valued; mirrors the __normalizeEntityFilter contract);
 *   - `getArea` (REQUIRED) — `(entity) => areas` under reserved names; every
 *     mover must resolve to >= 1 registered area (the footprint contract,
 *     decision 3 — the runtime throws on the first chord resolve);
 *   - `isStatic` (optional) — the encounter verdict; undeclared => static,
 *     blocks;
 *   - `resolve` (optional policy knobs, decision 7) — `{ maxPasses?: integer
 *     >= 1 (default 4), headOn?: 'hold' (the only value; the v1 deadlock) }`;
 *     the resolution order / normal choice / glide mechanics stay hardcoded.
 *
 * The collision family is QUERY + CONTACT: the view ops (overlaps and the
 * three area queries) are all READ ops — movement is pathfinding-only
 * (decision 12; the collision config's `state` went with the removed
 * `moveTo` op).
 */
(function (root, factory) {
  if (typeof module === 'object' && module.exports) {
    module.exports = factory();
  } else {
    root.__collisionBlueprintFactory = factory();
  }
})(typeof globalThis !== 'undefined' ? globalThis : this, function () {
  'use strict';

  function duplicate(key) {
    throw new Error('runtime.extensions: duplicate collision key "' + key + '"');
  }

  // FilterArg shape validation (mirrors globalThis.__normalizeEntityFilter):
  // a plain object with exactly one of the four variant keys, array-valued.
  function validFilter(filter) {
    if (!filter || typeof filter !== 'object' || Array.isArray(filter) || typeof filter === 'function') return false;
    var known = ['filters', 'and', 'or', 'not'];
    var count = 0;
    for (var i = 0; i < known.length; i++) {
      if (filter[known[i]] !== undefined) {
        count++;
        if (!Array.isArray(filter[known[i]])) return false;
      }
    }
    return count === 1;
  }

  // The instance discriminator is unique across factory instances too (the
  // runtime contact tables key on it, and a shared world must not collide).
  var seq = 0;
  return {
    create: function () {
      var keys = Object.create(null);
      return {
        collision: function (config) {
          var key = config && config.key;
          if (typeof key !== 'string' || key.length === 0) {
            throw new Error('runtime.extensions: collision requires a non-empty string key');
          }
          // Required participant set + the area source.
          if (!validFilter(config.entities)) {
            throw new Error('runtime.extensions: collision "' + key + '" requires an entities filter expression');
          }
          if (typeof config.getArea !== 'function') {
            throw new Error('runtime.extensions: collision "' + key + '" requires a getArea lambda');
          }
          // Optional encounter verdict.
          if (config.isStatic !== undefined && typeof config.isStatic !== 'function') {
            throw new Error('runtime.extensions: collision "' + key + '" isStatic must be a function');
          }
          // Optional policy knobs (decision 7 — semantics, not algorithm).
          var resolve = config.resolve;
          var maxPasses = 4;
          if (resolve !== undefined && resolve !== null) {
            if (typeof resolve !== 'object' || Array.isArray(resolve)) {
              throw new Error('runtime.extensions: collision "' + key + '" resolve must be { maxPasses?, headOn? }');
            }
            if (resolve.maxPasses !== undefined) {
              var mp = resolve.maxPasses;
              if (typeof mp === 'object' && mp !== null) mp = mp._raw !== undefined ? mp._raw : mp.value;
              if (typeof mp !== 'number' || !isFinite(mp) || mp < 1 || Math.floor(mp) !== mp) {
                throw new Error('runtime.extensions: collision "' + key + '" resolve.maxPasses must be an integer >= 1');
              }
              maxPasses = mp;
            }
            if (resolve.headOn !== undefined && resolve.headOn !== 'hold') {
              throw new Error('runtime.extensions: collision "' + key + '" resolve.headOn must be \'hold\'');
            }
          }
          if (keys[key]) duplicate(key);
          keys[key] = true;
          return {
            key: key,
            __family: 'collision',
            __instance: 'col' + (++seq),
            entities: config.entities,
            getArea: config.getArea,
            isStatic: config.isStatic,
            resolve: resolve,
            __maxPasses: maxPasses
          };
        }
      };
    }
  };
});
