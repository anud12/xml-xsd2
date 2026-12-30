import {NumberReadOnlyExpression} from "../primitives/numberExpression";
import {StringReadOnlyExpression} from "../primitives/stringExpression";
import {MaybeReadOnlyExpression} from "../primitives/maybeExpression";
import {ConditionReadOnlyExpression} from "../primitives/conditionExpression";
import {Expression} from "../Expression";
import {EntityMutableExpression, EntityReadOnlyExpression} from "./Entity";
import {CollisionBlueprint} from "./collisionExtensions";

/**
 * A move target for the pathfinding extension: the goal position in WORLD
 * UNITS as i64 INTEGERS (decision 21 — `x`/`y` are world positions in raw
 * integer units, never cell indices; the runtime geometry is fixed-point
 * integer end to end), an optional label, and an optional per-tick speed
 * override in WORLD UNITS PER TICK (the f64 expression converts to the
 * Q16.16 store domain by ROUNDING, half toward +∞ — Math.round / f64::round;
 * negative speeds mean stop; fractional speeds keep their sub-unit residue
 * in the route's arc progress).
 *
 * `groupId` is an OPTIONAL LABEL — it no longer addresses the walk world's
 * bounds (extent and traversability come from the declared collision areas,
 * see the collision world's `entities`); existing `setGoal` calls keep
 * working. `speed` is likewise an optional OVERRIDE: the blueprint's required
 * `speed` lambda supplies the per-tick rate when `speed` is omitted.
 * `setGoal` accepts number expressions or plain numbers for `x`/`y`/`speed`:
 * fractional x/y round to the integer unit at the boundary (half away from
 * zero — `area::unit`), the speed override rounds half toward +∞ (negative
 * speeds mean stop). The PRECISION KNOB is the declaration scale: units are raw
 * integers, so declaring a bigger play area / collision shape buys more
 * precision (the i64 cross products stay exact while |coord| < ~3e9).
 */
export type RouteTarget = {
  groupId?: StringReadOnlyExpression;
  x: NumberReadOnlyExpression;
  y: NumberReadOnlyExpression;
  speed?: NumberReadOnlyExpression;
};

/**
 * Pathfinding extension blueprint. Runtime state lives per (entity, key) as
 * i64 INTEGER-unit route state (goal position, Q16 speed, resolved
 * visibility-graph polyline, Q16 arc progress) and survives JSON round trips
 * like the vector2 store. Presence is presence: `(0, 0)` is a valid goal —
 * there is no sentinel value.
 *
 * `initial` is the fallback position pair for `get()` before a goal is set
 * (finite, i64-range, truncated toward zero — same validation as vector2).
 *
 * `state.x`/`state.y` fire after each per-tick position write (vector2
 * cadence) with the written i64 integer-unit positions. `state.goal` fires
 * ONLY on goal set/clear transitions, receiving
 * a RAW Maybe: present(goal) ⇒ publish the intent; empty ⇒ REMOVE the
 * published keys. Empty fires on arrival, on `clearGoal`, and on the
 * clear transition inside `advance()` (speed <= 0 stop; the
 * exhausted-open-set clear remains for walled grids, effectively
 * unreachable while the grid is unobstructed).
 *
 * Input config for `runtime.extensions.pathfinding`. The factory stamps the
 * `__family` discriminator, the resolved `__initial` pair, and the collision
 * surface (`speed` / `collision`) onto the returned blueprint.
 *
 * There is NO `entities` field (decision 9): the walk world's participant
 * set lives EXCLUSIVELY on the collision declaration's `entities` (the
 * snapshot is built from it); the pathfinding config would only carry a
 * declared-but-ignored field that lies about being the source.
 *
 * `speed` is REQUIRED: the entity's movement rate in i64 integer units per
 * tick (the f64 expression converts to the Q16 store domain by rounding,
 * half toward +∞ — Math.round / f64::round; negative speeds mean stop),
 * the walker's rate source (no default, no silent fallback). Per-order
 * overrides on `setGoal` stay available (optional).
 *
 * `collision` (REQUIRED) is the walk world: a COLLISION BLUEPRINT object
 * stamped `__family === 'collision'` (the world `runtime.extensions.collision`
 * returns). The participant set / `getArea` / `isStatic` / resolve knobs
 * live on the collision declaration; pathfinding CONSUMES it by reference —
 * an inline `{ getArea, isStatic }` object is REJECTED with
 * `runtime.extensions: pathfinding "<key>" requires a collision extension
 * (declare it with runtime.extensions.collision)`. Two pathfinding
 * declarations may reference the SAME world (one shared contact table).
 */
export type PathfindingBlueprintConfig<Key extends string = string> = {
  key: Key;
  initial: { x: NumberReadOnlyExpression; y: NumberReadOnlyExpression };
  speed: (entity: EntityReadOnlyExpression) => NumberReadOnlyExpression;
  collision: CollisionBlueprint;
  state?: {
    x?: (entity: EntityMutableExpression, next: NumberReadOnlyExpression) => void;
    y?: (entity: EntityMutableExpression, next: NumberReadOnlyExpression) => void;
    goal?: (entity: EntityMutableExpression, goal: MaybeReadOnlyExpression<RouteTarget>) => void;
    /**
     * Fires per movement step (same cadence as x/y) and on the clear
     * transition (false). `next` is the moving FLAG VALUE — the existing
     * condition primitive; the lambda may transform it into a number for the
     * numeric store.
     */
    isMoving?: (entity: EntityMutableExpression, next: ConditionReadOnlyExpression<Expression>) => void;
  };
};

/**
 * The pathfinding blueprint returned by `runtime.extensions.pathfinding`.
 * Adds the required `__family` discriminator on top of the config so the
 * per-family ops-map conditional types in Entity.d.ts can tell pathfinding
 * blueprints apart from vector2 ones — structurally the two blueprints are
 * otherwise mutually assignable. The runtime dispatches on `__family`
 * (absent => vector2), so only factory-produced blueprints carry it.
 */
export type PathfindingBlueprint<Key extends string = string> = PathfindingBlueprintConfig<Key> & {
  readonly __family: 'pathfinding';
};

/**
 * The read-phase pathfinding extension expression. Read ops are available in
 * EVERY phase (read, effect and action views).
 *
 * `get` returns the stored goal position (i64 integer world units), or
 * `initial` before the first `setGoal` (never creates a store entry). `goal`
 * is the RAW stored
 * intent: present while a goal is set (including the inert post-arrival
 * goal), absent after a clear. `arrived` is true when a goal is set, no
 * route is active, and the entity stands on the goal. `active` is present
 * exactly while a resolved visibility-graph route is being walked (the effect
 * gate: absent ⇒ the schedule dies).
 */
export type PathfindingReadOnlyExtensionExpression = {
  get: () => { x: NumberReadOnlyExpression; y: NumberReadOnlyExpression };
  goal: () => MaybeReadOnlyExpression<RouteTarget>;
  arrived: () => ConditionReadOnlyExpression<Expression>;
  active: () => MaybeReadOnlyExpression<RouteTarget>;
};

/**
 * The effect-phase pathfinding extension expression: the read ops plus the
 * three state-machine ops. There is NO action phase for pathfinding — actions
 * only emit effects.
 *
 * `setGoal(target)` stores the goal (and the route-local group label / speed
 * override) and fires `state.goal` present ONLY on a set transition. Setting
 * the same goal while its route is active is a no-op (no callback, no
 * re-path). Setting a different goal clears any resolved route so the next
 * `advance` re-resolves from the current position. `target.x`/`y` are i64
 * integer world units (fractional boundary values round, half away from
 * zero); `target.speed` is an optional
 * override — the blueprint's required `speed` lambda supplies the per-tick
 * rate when it is omitted.
 *
 * `clearGoal()` clears goal and route; `state.goal` fires empty only when a
 * goal was actually set.
 *
 * `advance()` performs ONE state-machine transition: lazy visibility-graph
 * resolve when the goal has no route (or its route went stale against the
 * world generation), then one tick of Q16-arc stepping along the polyline
 * (exact landings on waypoints and on the goal). The written positions are
 * i64 INTEGER world units (decision 21 — the sub-unit residue stays pooled
 * in the arc progress, so the landings are exact on the integer lattice).
 * The walk world is the union
 * of the declared collision areas of the `entities`-selected participants (a
 * position is traversable iff it lies inside one — a point-in-area test at
 * the step position, never per cell); the static obstacle set (the
 * participants' non-moving areas at their live positions) shapes the route,
 * dynamic encounters resolve through the contact pipeline (bump / glide),
 * and goals outside the world clamp to the nearest point of the world union.
 * Speed <= 0 is "try, then stop":
 * no motion, goal and route cleared with an empty `state.goal` fire. After
 * each position write `state.x`/`state.y` fire (and `state.isMoving` with the
 * moving flag); the polyline itself never escapes to module code.
 */
export type PathfindingEffectExtensionExpression = PathfindingReadOnlyExtensionExpression & {
  setGoal: (target: RouteTarget) => void;
  clearGoal: () => void;
  advance: () => void;
};
