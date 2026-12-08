/** Vector2 extension blueprints, scoped to one declaring module host. */
(function (root, factory) {
  if (typeof module === 'object' && module.exports) {
    module.exports = factory();
  } else {
    root.__vector2BlueprintFactory = factory();
  }
})(typeof globalThis !== 'undefined' ? globalThis : this, function () {
  'use strict';

  function duplicate(key) {
    throw new Error('runtime.extensions: duplicate vector2 key "' + key + '"');
  }

  // Views can validate a list independently, including repeated references.
  function validateList(list) {
    var seen = Object.create(null);
    for (var i = 0; i < list.length; i++) {
      var key = list[i].key;
      if (seen[key]) duplicate(key);
      seen[key] = true;
    }
    return list;
  }

  function numberOf(value) {
    if (value && typeof value === 'object') {
      if (value._raw !== undefined) value = value._raw;
      else if (value.value !== undefined) value = value.value;
    }
    return typeof value === 'number' && isFinite(value) && Math.abs(value) < 9223372036854775808 ? Math.trunc(value) : NaN;
  }

  return {
    validateList: validateList,
    create: function () {
      var keys = Object.create(null);
      return {
        vector2: function (config) {
          var key = config && config.key;
          if (typeof key !== 'string' || key.length === 0) {
            throw new Error('runtime.extensions: vector2 requires a non-empty string key');
          }
          var initial = config.initial;
          var x = initial == null ? NaN : numberOf(initial.x);
          var y = initial == null ? NaN : numberOf(initial.y);
          if (!isFinite(x) || !isFinite(y)) {
            throw new Error('runtime.extensions: vector2 "' + key + '" initial must be { x, y } finite numbers');
          }
          if (keys[key]) duplicate(key);
          keys[key] = true;
          return { key: key, initial: initial, __initial: { x: x, y: y }, state: config.state };
        }
      };
    }
  };
});
