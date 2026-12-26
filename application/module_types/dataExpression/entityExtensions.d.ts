import {NumberReadOnlyExpression} from "../primitives/numberExpression";
import {StringReadOnlyExpression} from "../primitives/stringExpression";
import {MaybeReadOnlyExpression} from "../primitives/maybeExpression";
import {ConditionReadOnlyExpression} from "../primitives/conditionExpression";
import {AreaReadOnlyExpression} from "../primitives/areaExpression";
import {ListReadOnlyExpression} from "../primitives/ListExpression";
import {Expression} from "../Expression";
import {EntityFilter} from "../EntityFilter";
import {EntityMutableExpression, EntityReadOnlyExpression} from "./Entity";

export type Vector2Expression = { x: NumberReadOnlyExpression; y: NumberReadOnlyExpression };

/**
 * Runtime extension state is stored per (entity, extension key) as two signed
 * 64-bit integers (i64), lazily initialized from `initial` on the first write.
 * `initial` components, `setCoordinates` values, and `distanceTo` points must be
 * finite and within the i64 range; non-finite values and values with absolute
 * magnitude greater than 9223372036854775807 are rejected at validation time.
 * Fractional inputs are truncated toward zero to the i64 domain (1.5 becomes 1,
 * and -1.5 becomes -1). Values above 2^53 may lose precision when read back
 * through number expressions at the JavaScript boundary.
 */
export type Vector2Blueprint<Key extends string = string> = {
  key: Key;
  initial: Vector2Expression;
  state?: {
    x?: (entity: EntityMutableExpression, next: NumberReadOnlyExpression) => void;
    y?: (entity: EntityMutableExpression, next: NumberReadOnlyExpression) => void;
  };
};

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
 * see `PathfindingBlueprintConfig.entities`); existing `setGoal` calls keep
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
 */
/**
 * Input config for `runtime.extensions.pathfinding`. The factory stamps the
 * `__family` discriminator, the resolved `__initial` pair, and the collision
 * surface (`entities` / `speed` / `collision`) onto the returned blueprint.
 *
 * `entities` is the TOTAL participant set of this pathfinding world, as a
 * filter expression: occupancy rasterization, contact pairing and the
 * broad-phase all iterate the entities this filter selects — nothing else.
 * Evaluated PER TICK (the conditions themselves are fixed at declaration).
 *
 * `speed` is REQUIRED: the entity's movement rate in i64 integer units per
 * tick (the f64 expression converts to the Q16 store domain by rounding,
 * half toward +∞ — Math.round / f64::round; negative speeds mean stop),
 * the walker's rate source (no default, no silent fallback). Per-order
 * overrides on `setGoal` stay available (optional).
 *
 * `collision` (optional) carries the per-entity collision surface:
 * `getArea(entity)` registers the entity's collision areas under reserved
 * names (absent/empty ⇒ the entity collides with NOTHING); `isStatic(mover)`
 * is the static side — a mover routes around a static whose encounter
 * condition holds for it and passes through otherwise (undeclared ⇒ static,
 * blocks).
 */
export type PathfindingBlueprintConfig<Key extends string = string> = {
  key: Key;
  initial: { x: NumberReadOnlyExpression; y: NumberReadOnlyExpression };
  entities: EntityFilter;
  speed: (entity: EntityReadOnlyExpression) => NumberReadOnlyExpression;
  collision?: {
    getArea?: (entity: EntityReadOnlyExpression) => ListReadOnlyExpression<AreaReadOnlyExpression>;
    isStatic?: (mover: EntityReadOnlyExpression) => ConditionReadOnlyExpression<Expression>;
  };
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

export type ExtensionsApi = {
  vector2: <Key extends string>(config: Vector2Blueprint<Key>) => Vector2Blueprint<Key>;
  pathfinding: <Key extends string>(config: PathfindingBlueprintConfig<Key>) => PathfindingBlueprint<Key>;
};

/**
 * `get` returns the stored integer components, or `initial` before the first
 * write, and never creates a store entry. `distanceTo` point components must be
 * number expressions. Number expressions are wrapper objects in host/extract
 * contexts and plain numbers in simulation contexts (where `number.of` is the
 * identity); both representations are accepted and unwrapped identically.
 * Non-numeric, non-unwrapable, non-finite, or out-of-i64-range values are
 * rejected with `runtime.extensions: vector2 value must be finite numbers`.
 * After unwrapping, point components are truncated toward zero to the i64
 * domain before distance is computed. `length` and `distanceTo` compute
 * the Euclidean result in 64-bit floating point (f64), then truncate it toward
 * zero to i64 before returning a number expression: (3, 4) gives 5 and
 * (1, 1) gives 1. The result saturates at i64::MAX (9223372036854775807).
 * The canonical angle form is BAM (Binary Angle Measurement), a 16.16
 * binary fixed point with 65536 units per full turn. `angleBinaryMeasurement()`
 * returns the direction as an integer in 0...65535, derived from the current
 * stored (x, y): atan2(y, x), wrapped to [0, 2π), scaled by 65536/(2π),
 * and rounded to the nearest integer. The zero vector yields 0.
 * `angleDegree(decimals?)` converts the derived integer BAM to degrees in
 * [0, 360): bam × 360/65536. The factor 360/65536 = 45/8192 is exactly
 * representable. It returns an integer (i64-domain) number expression: the
 * degree value scaled by 10^decimals and truncated toward zero, integral like
 * `length` and `distanceTo`. `decimals` is optional (default 0) and specifies
 * the decimal places preserved in the scaled integer: for 125.01°,
 * `angleDegree()` gives 125 and `angleDegree(2)` gives 12501. `decimals` is
 * truncated toward zero to an integer and must be in 0...13; 13 is the
 * exactness ceiling of the BAM-to-degree conversion. Out-of-range or
 * non-numeric values are rejected with `runtime.extensions: vector2 angleDegree decimals must be an integer between 0 and 13`.
 * Both angles are pure reads, like `length`: no store writes and no state
 * callbacks.
 */
export type Vector2ReadOnlyExtensionExpression = {
  get: () => Vector2Expression;
  length: () => NumberReadOnlyExpression;
  distanceTo: (v: { x: NumberReadOnlyExpression; y: NumberReadOnlyExpression }) => NumberReadOnlyExpression;
  angleBinaryMeasurement: () => NumberReadOnlyExpression;
  angleDegree: (decimals?: number) => NumberReadOnlyExpression;
};

/**
 * `setCoordinates` replaces the stored i64 pair immediately and synchronously
 * in the current effect application. After the store update, the blueprint's `state.x`
 * and `state.y` callbacks fire in x-then-y order, each receiving the mutable
 * entity and a number expression holding the next integral component.
 * Publishing (for example, `number_map.put`) is the callback's job; callback
 * failure does not roll back the store update. Writes return void, and the
 * stored vector is authoritative over any published field of the same name.
 * Both polar setters write the same stored (x, y) vector through the normal
 * write path, firing state callbacks exactly as `setCoordinates` does:
 * x = trunc(length · cos θ), y = trunc(length · sin θ).
 * `setAngleBinaryMeasurement(angle, length)` takes BAM (65536 units per full
 * turn), truncates angle toward zero and wraps it into 0...65535 (-1 becomes
 * 65535). `setAngleDegrees(angle, length)` takes degrees kept as 64-bit
 * floating point, without truncation. Both truncate length toward zero to the
 * i64 domain; a negative length flips the direction by 180°. Non-numeric or
 * non-finite arguments are rejected with
 * `runtime.extensions: vector2 value must be finite numbers`.
 * After any of the three writers, `angleBinaryMeasurement` and `angleDegree`
 * derive from the new stored components as always.
 */
export type Vector2EffectExtensionExpression = Vector2ReadOnlyExtensionExpression & {
  setCoordinates: (v: Vector2Expression) => void;
  setAngleBinaryMeasurement: (angle: number, length: number) => void;
  setAngleDegrees: (angle: number, length: number) => void;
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

export type EntityExtensionsView<K extends Vector2Blueprint, Operations> = {
  extensions: { [Key in K["key"]]: Operations };
};
