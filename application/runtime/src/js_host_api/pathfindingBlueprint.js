/** Pathfinding extension blueprints, scoped to one declaring module host.
 *
 * Family discriminator: blueprints created here carry `__family: 'pathfinding'`;
 * the entity extensionView dispatches on it (absent => the vector2 family, so
 * legacy/manual blueprints keep their existing behavior). Validation mirrors
 * vector2Blueprint.js: non-empty string key, `initial` {x, y} unwrapable to
 * finite numbers (fractional inputs truncate toward zero), duplicate keys
 * rejected per factory instance (the view's validateList catches duplicates
 * across families and instances at list level).
 *
 * Collision surface (stamped onto the blueprint):
 *   - `entities` (REQUIRED) — the world's total participant set as a filter
 *     expression (plain object with exactly one of filters/and/or/not, each
 *     array-valued; mirrors the __normalizeEntityFilter contract);
 *   - `speed` (REQUIRED) — `(entity) => NumberReadOnlyExpression`, the
 *     per-tick rate source (no default, no silent fallback);
 *   - `collision` (optional) — `{ getArea?, isStatic? }` function members;
 *   - `state.isMoving` (optional) — fires per movement step like x/y.
 * Each factory instance also stamps `__instance` (a per-instance discriminator
 * so the runtime contact tables of separate declarations stay separate).
 */
(function (root, factory) {
  if (typeof module === 'object' && module.exports) {
    module.exports = factory();
  } else {
    root.__pathfindingBlueprintFactory = factory();
  }
})(typeof globalThis !== 'undefined' ? globalThis : this, function () {
  'use strict';

  function duplicate(key) {
    throw new Error('runtime.extensions: duplicate pathfinding key "' + key + '"');
  }

  function numberOf(value) {
    if (value && typeof value === 'object') {
      if (value._raw !== undefined) value = value._raw;
      else if (value.value !== undefined) value = value.value;
    }
    return typeof value === 'number' && isFinite(value) && Math.abs(value) < 9223372036854775808 ? Math.trunc(value) : NaN;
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
        pathfinding: function (config) {
          var key = config && config.key;
          if (typeof key !== 'string' || key.length === 0) {
            throw new Error('runtime.extensions: pathfinding requires a non-empty string key');
          }
          var initial = config.initial;
          var x = initial == null ? NaN : numberOf(initial.x);
          var y = initial == null ? NaN : numberOf(initial.y);
          if (!isFinite(x) || !isFinite(y)) {
            throw new Error('runtime.extensions: pathfinding "' + key + '" initial must be { x, y } finite numbers');
          }
          // Required collision surface: the participant filter + the rate.
          if (!validFilter(config.entities)) {
            throw new Error('runtime.extensions: pathfinding "' + key + '" requires an entities filter expression');
          }
          if (typeof config.speed !== 'function') {
            throw new Error('runtime.extensions: pathfinding "' + key + '" requires a speed lambda');
          }
          // Optional collision object: function members only.
          var collision = config.collision;
          if (collision !== undefined && collision !== null) {
            if (typeof collision !== 'object' || Array.isArray(collision)) {
              throw new Error('runtime.extensions: pathfinding "' + key + '" collision must be { getArea?, isStatic? }');
            }
            if (collision.getArea !== undefined && typeof collision.getArea !== 'function') {
              throw new Error('runtime.extensions: pathfinding "' + key + '" collision.getArea must be a function');
            }
            if (collision.isStatic !== undefined && typeof collision.isStatic !== 'function') {
              throw new Error('runtime.extensions: pathfinding "' + key + '" collision.isStatic must be a function');
            }
          }
          var state = config.state;
          if (state !== undefined && state !== null) {
            if (typeof state !== 'object' || Array.isArray(state)) {
              throw new Error('runtime.extensions: pathfinding "' + key + '" state must be an object');
            }
            if (state.isMoving !== undefined && typeof state.isMoving !== 'function') {
              throw new Error('runtime.extensions: pathfinding "' + key + '" state.isMoving must be a function');
            }
          }
          if (keys[key]) duplicate(key);
          keys[key] = true;
          return {
            key: key,
            initial: initial,
            __initial: { x: x, y: y },
            __family: 'pathfinding',
            __instance: 'pf' + (++seq),
            entities: config.entities,
            speed: config.speed,
            collision: collision,
            state: state
          };
        }
      };
    }
  };
});
