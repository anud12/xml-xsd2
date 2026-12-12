/** Pathfinding extension blueprints, scoped to one declaring module host.
 *
 * Family discriminator: blueprints created here carry `__family: 'pathfinding'`;
 * the entity extensionView dispatches on it (absent => the vector2 family, so
 * legacy/manual blueprints keep their existing behavior). Validation mirrors
 * vector2Blueprint.js: non-empty string key, `initial` {x, y} unwrapable to
 * finite numbers (fractional inputs truncate toward zero), duplicate keys
 * rejected per factory instance (the view's validateList catches duplicates
 * across families and instances at list level).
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
          if (keys[key]) duplicate(key);
          keys[key] = true;
          return {
            key: key,
            initial: initial,
            __initial: { x: x, y: y },
            __family: 'pathfinding',
            state: config.state
          };
        }
      };
    }
  };
});