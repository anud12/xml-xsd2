/**
 * Area factory — the collision-area primitive behind
 * `hostApi.runtime.area` (see module_types/primitives/areaExpression.d.ts).
 *
 * An area is a polygon in entity-local units (y increases downward) with the
 * points RELATIVE TO THE ENTITY CENTER (0, 0); world placement translates the
 * polygon to the entity's live cell (centre anchor). Builders:
 *   - fromBoundingPoints(points) — vertices relative to the center;
 *   - fromRectangle(width, height) — sugar for a centred w×h rectangle
 *     (a 4-corner polygon around (0, 0)).
 *
 * `getSize()` reports the bounding-box span in entity-local units.
 *
 * This file is self-contained (no dependencies) and UMD: in Node it sets
 * module.exports; when eval'd by the embedded runtime it sets
 * globalThis.__areaFactory.
 */
(function (root, factory) {
  if (typeof module === 'object' && module.exports) {
    module.exports = factory();
  } else {
    root.__areaFactory = factory();
  }
})(typeof globalThis !== 'undefined' ? globalThis : this, function () {
  'use strict';

  var I64_MAX = 9223372036854775808;

  function pointNumber(value) {
    if (value && typeof value === 'object') {
      value = value._raw !== undefined ? value._raw : value.value;
    }
    return typeof value === 'number' && isFinite(value) && Math.abs(value) < I64_MAX ? value : NaN;
  }

  function makeArea(points) {
    // Bounding-box span in entity-local units.
    var minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
    for (var i = 0; i < points.length; i++) {
      var x = points[i][0], y = points[i][1];
      if (x < minX) minX = x;
      if (x > maxX) maxX = x;
      if (y < minY) minY = y;
      if (y > maxY) maxY = y;
    }
    function num(v) {
      return { _raw: v, value: v, toJSON: function () { return v; }, toString: function () { return String(v); } };
    }
    return {
      __area: true,
      // The raw point list (the walker registers these on the entity under
      // reserved names; module code never reads them directly).
      __points: points.map(function (p) { return [p[0], p[1]]; }),
      getSize: function () {
        return { width: num(maxX - minX), height: num(maxY - minY) };
      },
      toJSON: function () { return { points: points }; }
    };
  }

  return {
    create: function () {
      return {
        /** Vertices relative to the entity center; at least 3 finite points. */
        fromBoundingPoints: function (points) {
          if (!Array.isArray(points) || points.length < 3) {
            throw new Error('runtime.area: fromBoundingPoints requires at least 3 points');
          }
          var pts = [];
          for (var i = 0; i < points.length; i++) {
            var p = points[i];
            if (!Array.isArray(p) || p.length !== 2) {
              throw new Error('runtime.area: point must be [x, y]');
            }
            var x = pointNumber(p[0]), y = pointNumber(p[1]);
            if (!isFinite(x) || !isFinite(y)) {
              throw new Error('runtime.area: points must be finite numbers');
            }
            pts.push([x, y]);
          }
          return makeArea(pts);
        },
        /** Sugar for a centred w×h rectangle: 4 corners around (0, 0). */
        fromRectangle: function (width, height) {
          var w = pointNumber(width), h = pointNumber(height);
          if (!isFinite(w) || !isFinite(h) || w <= 0 || h <= 0) {
            throw new Error('runtime.area: fromRectangle requires finite positive width and height');
          }
          var hw = w / 2, hh = h / 2;
          return makeArea([[-hw, -hh], [hw, -hh], [hw, hh], [-hw, hh]]);
        }
      };
    }
  };
});
