/**
 * List factory — the minimal `hostApi.runtime.list` root behind
 * `ListReadOnlyExpressionApi.of` (see module_types/primitives/ListExpression.d.ts).
 *
 * `list.of(...items)` builds a literal list. The runtime consumers that walk
 * lists (the pathfinding collision driver iterating `getArea` results) accept
 * either a plain array or a `__list` object with a `forEach` surface; the
 * expression-combinator surface (map/concat/get/…) lives where the full list
 * root lands.
 *
 * UMD: in Node it sets module.exports; when eval'd by the embedded runtime it
 * sets globalThis.__listFactory.
 */
(function (root, factory) {
  if (typeof module === 'object' && module.exports) {
    module.exports = factory();
  } else {
    root.__listFactory = factory();
  }
})(typeof globalThis !== 'undefined' ? globalThis : this, function () {
  'use strict';

  return {
    create: function () {
      return {
        of: function () {
          var items = Array.prototype.slice.call(arguments);
          return {
            __list: true,
            __items: items,
            forEach: function (cb) {
              if (typeof cb !== 'function') return;
              for (var i = 0; i < items.length; i++) cb(items[i], i);
            },
            get: function (index) {
              var i = Number(index);
              return i >= 0 && i < items.length ? items[i] : undefined;
            },
            size: function () { return items.length; },
            count: function () { return items.length; },
            length: function () { return items.length; }
          };
        }
      };
    }
  };
});
