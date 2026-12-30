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
 *   - `speed` (REQUIRED) — `(entity) => NumberReadOnlyExpression`, the
 *     per-tick rate source (no default, no silent fallback);
 *   - `collision` (REQUIRED) — a COLLISION BLUEPRINT object (stamped
 *     `__family === 'collision'` with a `__instance` discriminator; the
 *     world `runtime.extensions.collision(...)` returns). The participant
 *     set / getArea / isStatic / resolve knobs live on the collision
 *     declaration; pathfinding CONSUMES it by reference (decision 1 of
 *     plans/collision-extension-spec.md — the inline `{ getArea, isStatic }`
 *     sugar is retired). Two pathfinding declarations may reference the SAME
 *     world (one shared contact table, decision 2). The participant set
 *     comes EXCLUSIVELY from `collision.entities` — the pathfinding config
 *     carries NO `entities` field (decision 9); a declared one is silently
 *     IGNORED (no validation, no stamp — pinned by the cargo test
 *     `declared.entities === undefined`), it is not the source.
 *   - `state.isMoving` (optional) — fires per movement step like x/y.
 * Each factory instance also stamps `__instance` (a per-instance discriminator
 * so the route stores of separate declarations stay separate).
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
          // Required collision surface: the rate + the world reference.
          if (typeof config.speed !== 'function') {
            throw new Error('runtime.extensions: pathfinding "' + key + '" requires a speed lambda');
          }
          // REQUIRED collision reference: an object stamped
          // `__family === 'collision'` carrying its `__instance` discriminator
          // (the world runtime.extensions.collision(...) returns). Anything
          // else — absent, an inline { getArea, isStatic } sugar — is
          // rejected (decision 1: FULL migration, no inline sugar).
          var collision = config.collision;
          if (!collision || typeof collision !== 'object' || Array.isArray(collision)
              || collision.__family !== 'collision'
              || typeof collision.__instance !== 'string' || collision.__instance.length === 0) {
            throw new Error('runtime.extensions: pathfinding "' + key + '" requires a collision extension (declare it with runtime.extensions.collision)');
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
            speed: config.speed,
            collision: collision,
            state: state
          };
        }
      };
    }
  };
});
