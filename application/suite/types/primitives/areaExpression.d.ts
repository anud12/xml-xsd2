import {NumberReadOnlyExpression} from "./numberExpression";

/**
 * A continuous collision area attached to an entity.
 *
 * The area is a polygon in entity-local units (y increasing downward), with
 * points RELATIVE TO THE ENTITY CENTER (0, 0); world placement translates the
 * polygon to the entity's live cell (centre anchor). Built through
 * `hostApi.runtime.area.fromBoundingPoints(points)` (vertices relative to the
 * center) or `hostApi.runtime.area.fromRectangle(width, height)` (centred
 * w×h rectangle sugar emitting a 4-corner polygon).
 *
 * `getSize` is the bounding-box span of the polygon in entity-local units.
 */
export type AreaReadOnlyExpression = {
  getSize: () => { width: NumberReadOnlyExpression; height: NumberReadOnlyExpression };
};

/**
 * The `hostApi.runtime.area` factory surface. Points are entity-local and
 * center-anchored; non-finite or out-of-i64-range components are rejected.
 */
export type AreaExpressionApi = {
  /** Vertices relative to the entity center (at least 3 distinct points). */
  fromBoundingPoints: (points: readonly (readonly [number, number])[]) => AreaReadOnlyExpression;

  /** Sugar for a centred w×h rectangle: a 4-corner polygon around (0, 0). */
  fromRectangle: (width: number, height: number) => AreaReadOnlyExpression;

  /** Marker for HostApi surfaces */
  type: unknown;
};
