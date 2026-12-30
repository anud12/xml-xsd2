import {StringReadOnlyExpression} from "../primitives/stringExpression";
import {MaybeReadOnlyExpression} from "../primitives/maybeExpression";
import {ConditionReadOnlyExpression} from "../primitives/conditionExpression";
import {AreaReadOnlyExpression} from "../primitives/areaExpression";
import {ListReadOnlyExpression} from "../primitives/ListExpression";
import {Expression} from "../Expression";
import {EntityFilter} from "../EntityFilter";
import {EntityReadOnlyExpression} from "./Entity";

/**
 * Input config for `runtime.extensions.collision` — the COLLISION extension
 * family (plans/collision-extension-spec.md). The factory stamps the
 * `__family: 'collision'` discriminator and the per-instance `__instance`
 * discriminator (the contact tables key on it: two pathfinding declarations
 * referencing the SAME world resolve contacts in ONE shared table).
 *
 * `entities` is the TOTAL participant set of the walk world, as a filter
 * expression (plain object with exactly one of filters/and/or/not, each
 * array-valued; the __normalizeEntityFilter contract; evaluated per tick
 * against the live store). The pathfinding config carries NO `entities`
 * field (decision 9) — this declaration IS the source.
 *
 * `getArea` is REQUIRED: `(entity) => areas` registered under reserved names
 * (absent/empty ⇒ the entity collides with NOTHING). The FOOTPRINT CONTRACT
 * (decision 3): every mover (an entity that calls `advance()`) must resolve
 * to >= 1 registered area — zero areas on the first chord resolve throws
 * `runtime.extensions: collision "<key>": mover "<id>"
 * registers no area (getArea) — every mover needs a footprint`.
 *
 * `isStatic` (optional) is the encounter verdict — a mover routes around a
 * static whose condition holds for it and passes through otherwise
 * (undeclared ⇒ static, blocks).
 *
 * `resolve` (optional policy knobs — semantics, not algorithm): `maxPasses`
 * (integer >= 1, default 4) caps the §3b pair-resolution passes per tick;
 * `headOn` admits only `'hold'` (the documented v1 deadlock — both closing
 * entities freeze).
 *
 * Collision is QUERY + CONTACT (decision 12): movement is pathfinding-only.
 * The config carries NO `state` member (the `state.x`/`state.y` commit
 * callbacks went with the removed standalone `moveTo` op) and the view ops
 * below are the family's WHOLE surface — all READ ops.
 */
export type CollisionBlueprintConfig<Key extends string = string> = {
  key: Key;
  entities: EntityFilter;
  getArea: (entity: EntityReadOnlyExpression) => ListReadOnlyExpression<AreaReadOnlyExpression>;
  isStatic?: (mover: EntityReadOnlyExpression) => ConditionReadOnlyExpression<Expression>;
  resolve?: {
    /** The §3b pair-resolution passes cap per tick (integer >= 1; default 4). */
    maxPasses?: number;
    /** The head-on policy — only 'hold' (the v1 deadlock) is admitted. */
    headOn?: 'hold';
  };
};

/**
 * The collision blueprint returned by `runtime.extensions.collision`.
 * Adds the `__family` discriminator on top of the config: it is the
 * NARROWING KEY of the per-family ops maps in Entity.d.ts (the conditional
 * `B extends CollisionBlueprint` resolves `extensions.<key>` to the
 * collision ops), so module code never reads it but the type must carry it.
 * The pathfinding family REQUIRES a collision blueprint as its `collision`
 * reference (an inline `{ getArea, isStatic }` object is rejected).
 *
 * The factory ALSO stamps a per-instance discriminator (`__instance`, the
 * contact-table key) — INTERNAL: modules never read it, no conditional type
 * needs it (narrowing works on `__family` alone), and the precedent is
 * `PathfindingBlueprint`, which hides its stamped `__initial` the same way.
 */
export type CollisionBlueprint<Key extends string = string> = CollisionBlueprintConfig<Key> & {
  readonly __family: 'collision';
};

/**
 * The collision extension expression — the family's WHOLE surface, READ-only
 * in EVERY phase (read, effect and action views alike; decision 12: collision
 * is query + contact, movement is pathfinding-only — the effect view carries
 * the same read ops as the read-only view).
 *
 * `overlaps()` — a list expression of the entity ids currently in contact
 * (frozen or gliding) with this entity — empty when free.
 *
 * `overlapsAny(area)` — ConditionReadOnlyExpression: the strict-INTERIOR
 * overlap of the query area with ANY registered area of ANY participant (the
 * world union: statics + movers), EXCLUDING the viewing entity's own areas.
 * The FAST path (AABB broad phase + SAT first-hit, short-circuits on the
 * first hit, never computes an intersection polygon). Touching (edge/point)
 * is NOT overlap — the `area::polys_overlap` strict-interior semantics.
 *
 * `overlapArea(area)` — MaybeReadOnlyExpression<AreaReadOnlyExpression>: `none` when
 * free; the FIRST overlap's intersection polygon otherwise (deterministic
 * order: sorted participant id, then area index; Sutherland–Hodgman clipped
 * — the registered convex pieces are the clippers, the query may be
 * concave). The returned polygon is expressed in the VIEWING ENTITY's local
 * frame (the world intersection minus the entity's live x/y), centre-anchored
 * like every area (with `getSize`).
 *
 * `overlappingEntities(area)` — ListReadOnlyExpression<StringReadOnlyExpression>
 * of the ids of ALL participants whose registered areas strictly-overlap the
 * query: deduped by id, ordered id-ascending (the `getEntitiesInsideArea`
 * convention). The broad phase only (AABB + SAT per participant — first area
 * hit per participant suffices, no clipping); the viewer's own areas are
 * excluded and the whole world union (statics + movers) is checked.
 *
 * Query area convention (the area-query ops): ENTITY-LOCAL — the world polygon
 * is the area's points translated by the viewing entity's LIVE x/y (the
 * `getArea`/registration convention).
 *
 * A non-area argument to any of the three area-query ops throws
 * `runtime.extensions: collision "<key>" <op> requires an area expression
 * (runtime.area builder)`.
 */
export type CollisionReadOnlyExtensionExpression = {
  overlaps: () => ListReadOnlyExpression<StringReadOnlyExpression>;
  overlapsAny: (area: AreaReadOnlyExpression) => ConditionReadOnlyExpression<Expression>;
  overlapArea: (area: AreaReadOnlyExpression) => MaybeReadOnlyExpression<AreaReadOnlyExpression>;
  overlappingEntities: (area: AreaReadOnlyExpression) => ListReadOnlyExpression<StringReadOnlyExpression>;
};
